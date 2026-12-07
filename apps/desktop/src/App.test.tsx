import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "./App";
import { FakeVaultClient } from "./test/fakeVaultClient";

describe("App UI Seam", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("renders Welcome screen when no recent Vault exists and opens a Vault via folder picker", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/StudyVault",
          name: "StudyVault",
          notes: { "Intro.md": "# Intro\n\nHello world.\n" },
        },
      ],
      recentOrder: [],
      activePath: null,
    });
    client.queueFolderPick("/tmp/StudyVault");

    render(<App client={client} />);

    expect(
      await screen.findByRole("heading", { name: "Open Notes" }),
    ).toBeInTheDocument();
    const openBtn = screen.getByRole("button", { name: /open vault/i });
    await user.click(openBtn);

    expect(
      await screen.findByRole("button", { name: /StudyVault/i }),
    ).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "Intro" })).toBeInTheDocument();
  });

  it("creates a new Vault from Welcome screen and opens it with empty editor state", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [],
      recentOrder: [],
      activePath: null,
    });
    client.queueFolderPick("/tmp/FreshVault");

    render(<App client={client} />);

    const createBtn = await screen.findByRole("button", {
      name: /create vault/i,
    });
    await user.click(createBtn);

    expect(
      await screen.findByRole("button", { name: /FreshVault/i }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/select a note from the sidebar or create a new one/i),
    ).toBeInTheDocument();
  });

  it("auto-opens the last active Vault on startup and supports keyboard navigation in the file tree", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Garden",
          name: "Garden",
          notes: {
            "Projects/Roadmap.md": "# Roadmap\n\nShip v0.1.\n",
            "Inbox.md": "# Inbox\n\nCapture thoughts.\n",
          },
        },
      ],
      activePath: "/tmp/Garden",
    });

    render(<App client={client} />);

    const projectsFolder = await screen.findByRole("treeitem", {
      name: "Projects",
    });
    expect(projectsFolder).toHaveAttribute("aria-expanded", "false");

    projectsFolder.focus();
    await user.keyboard("{ArrowRight}");
    expect(projectsFolder).toHaveAttribute("aria-expanded", "true");

    await user.keyboard("{ArrowDown}{Enter}");

    expect(
      await screen.findByRole("textbox", { name: /Note editor: Roadmap/i }),
    ).toBeInTheDocument();
    expect(screen.getByText(/Ship v0\.1\./)).toBeInTheDocument();
  });

  it("creates a new Note via inline input (Ctrl+N), adds it to the tree, and opens it", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Existing.md": "Existing content" },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    await screen.findByRole("treeitem", { name: "Existing" });

    fireEvent.keyDown(window, { key: "n", ctrlKey: true });

    const input = await screen.findByRole("textbox", {
      name: /new note name/i,
    });
    expect(input).toHaveFocus();

    await user.type(input, "Daily Log{Enter}");

    expect(
      await screen.findByRole("treeitem", { name: "Daily Log" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("textbox", { name: /Note editor: Daily Log/i }),
    ).toBeInTheDocument();
  });

  it("edits a Note in CodeMirror 6, saves with Ctrl+S and debounced auto-save, and flushes before switching Notes", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: {
            "Alpha.md": "Alpha body",
            "Beta.md": "Beta body",
          },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Alpha" }));
    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Alpha/i,
    });

    await user.click(editor);
    await user.keyboard("{End} updated");

    // Ctrl+S saves immediately
    fireEvent.keyDown(window, { key: "s", ctrlKey: true });

    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Alpha.md")).toBe(
        "Alpha body updated",
      );
    });
    expect(screen.getByText("Saved")).toBeInTheDocument();

    // Edit again without Ctrl+S, then switch to Beta: must flush Alpha before opening Beta.
    await user.keyboard(" again");
    await user.click(screen.getByRole("treeitem", { name: "Beta" }));

    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Alpha.md")).toBe(
        "Alpha body updated again",
      );
    });
    expect(
      await screen.findByRole("textbox", { name: /Note editor: Beta/i }),
    ).toBeInTheDocument();
  });

  it("preserves CRLF line endings through full App edit and save cycle", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/WinVault",
          name: "WinVault",
          notes: {
            "Win.md": "Line 1\r\nLine 2\r\n",
          },
        },
      ],
      activePath: "/tmp/WinVault",
    });

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Win" }));
    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Win/i,
    });

    await user.click(editor);
    await user.keyboard("{End}!");
    fireEvent.keyDown(window, { key: "s", ctrlKey: true });

    await waitFor(() => {
      const saved = client.getNoteContent("/tmp/WinVault", "Win.md");
      expect(saved).toBe("Line 1!\r\nLine 2\r\n");
    });
  });

  it("shows inline alert banner on write failure, preserves unsaved text, and succeeds on Retry", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Draft.md": "Initial" },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Draft" }));
    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Draft/i,
    });

    client.failNextWriteError = new Error("Disk is read-only");
    await user.click(editor);
    await user.keyboard("{End} draft edit");
    fireEvent.keyDown(window, { key: "s", ctrlKey: true });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Disk is read-only");
    expect(editor.textContent).toContain("Initial draft edit");

    const retryBtn = screen.getByRole("button", { name: /retry/i });
    await user.click(retryBtn);

    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Draft.md")).toBe(
        "Initial draft edit",
      );
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("toggles Live Preview/Source (Ctrl+E), sidebar (Ctrl+\\), and Light/Dark theme", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Doc.md": "Line 1\n\n**Bold**" },
        },
      ],
      activePath: "/tmp/Notes",
    });

    const { container } = render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Doc" }));
    await screen.findByRole("textbox", { name: /Note editor: Doc/i });

    // Default is Live Preview
    expect(
      container.querySelector('[data-editor-mode="livePreview"]'),
    ).toBeInTheDocument();

    // Ctrl+E toggles to Source mode
    fireEvent.keyDown(window, { key: "e", ctrlKey: true });
    expect(
      container.querySelector('[data-editor-mode="source"]'),
    ).toBeInTheDocument();

    // Ctrl+\ collapses sidebar
    expect(screen.getByRole("tree")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "\\", ctrlKey: true });
    expect(screen.queryByRole("tree")).not.toBeInTheDocument();

    // Ctrl+\ expands sidebar again
    fireEvent.keyDown(window, { key: "\\", ctrlKey: true });
    expect(screen.getByRole("tree")).toBeInTheDocument();

    // Theme cycle button: System -> Light -> Dark
    const themeBtn = screen.getByRole("button", { name: /theme:/i });
    expect(themeBtn).toHaveTextContent(/system/i);
    await user.click(themeBtn);
    expect(themeBtn).toHaveTextContent(/light/i);
    await user.click(themeBtn);
    expect(themeBtn).toHaveTextContent(/dark/i);
    expect(container.querySelector('[data-theme="dark"]')).toBeInTheDocument();
  });

  it("auto-saves edits after debounce without pressing Ctrl+S", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Journal.md": "Day 1" },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Journal" }));
    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Journal/i,
    });

    await user.click(editor);
    await user.keyboard("{End} entry");

    await waitFor(
      () => {
        expect(client.getNoteContent("/tmp/Notes", "Journal.md")).toBe(
          "Day 1 entry",
        );
      },
      { timeout: 1500 },
    );
    expect(screen.getByText("Saved")).toBeInTheDocument();
  });

  it("switches between Recent Vaults via the Vault switcher menu", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/FirstVault",
          name: "FirstVault",
          notes: { "One.md": "First" },
        },
        {
          path: "/tmp/SecondVault",
          name: "SecondVault",
          notes: { "Two.md": "Second" },
        },
      ],
      recentOrder: ["/tmp/FirstVault", "/tmp/SecondVault"],
      activePath: "/tmp/FirstVault",
    });

    render(<App client={client} />);

    const switcher = await screen.findByRole("button", { name: "FirstVault" });
    await user.click(switcher);

    const secondItem = screen.getByRole("menuitem", { name: "SecondVault" });
    await user.click(secondItem);

    expect(
      await screen.findByRole("button", { name: "SecondVault" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "Two" })).toBeInTheDocument();
  });

  it("flushes edits arriving while a previous writeNote is still in flight without deadlocking", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Draft.md": "Start" },
        },
      ],
      activePath: "/tmp/Notes",
    });

    let releaseFirstWrite: (() => void) | null = null;
    const originalWrite = client.writeNote.bind(client);
    let writeCount = 0;
    client.writeNote = async (relativePath: string, content: string) => {
      writeCount += 1;
      if (writeCount === 1) {
        await new Promise<void>((resolve) => {
          releaseFirstWrite = resolve;
        });
      }
      await originalWrite(relativePath, content);
    };

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Draft" }));
    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Draft/i,
    });

    await user.click(editor);
    await user.keyboard("{End} one");
    await user.keyboard("{Control>}s{/Control}");

    await waitFor(() => {
      expect(releaseFirstWrite).not.toBeNull();
    });

    // Type additional text while the first write is still in flight.
    await user.keyboard(" two");
    releaseFirstWrite!();

    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Draft.md")).toBe(
        "Start one two",
      );
    });
    expect(screen.getByText("Saved")).toBeInTheDocument();
  });
});
