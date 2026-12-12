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

  it("supports Vim-style FileTree shortcuts (j/k/l/h/o/a/A/r) and flushes active Note on rename", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: {
            "Study/Rust.md": "# Rust",
            "Welcome.md": "# Welcome",
          },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    const studyItem = await screen.findByRole("treeitem", { name: "Study" });
    studyItem.focus();

    // `l` expands folder, `j` moves to child Rust, `o` opens it.
    await user.keyboard("l");
    const rustItem = await screen.findByRole("treeitem", { name: "Rust" });
    await user.keyboard("j");
    expect(rustItem).toHaveFocus();
    await user.keyboard("o");

    const editor = await screen.findByRole("textbox", {
      name: /Note editor: Rust/i,
    });
    await user.click(editor);
    await user.keyboard("{End} updated");

    // Rename active Note via `r` in FileTree; pending edit must flush before rename.
    rustItem.focus();
    await user.keyboard("r");
    const renameInput = await screen.findByRole("textbox", {
      name: /Rename Rust/i,
    });
    await user.clear(renameInput);
    await user.type(renameInput, "Ownership{Enter}");

    await waitFor(() => {
      expect(
        screen.getByRole("treeitem", { name: "Ownership" }),
      ).toBeInTheDocument();
    });
    expect(client.getNoteContent("/tmp/Notes", "Study/Ownership.md")).toBe(
      "# Rust updated",
    );
    expect(screen.getByText("Study / Ownership")).toBeInTheDocument();

    // `A` creates a nested folder inside Study, `a` creates a Note inside it.
    const studyAgain = screen.getByRole("treeitem", { name: "Study" });
    studyAgain.focus();
    await user.keyboard("A");
    const folderInput = await screen.findByRole("textbox", {
      name: /New Folder name/i,
    });
    await user.type(folderInput, "Notes{Enter}");

    const nestedFolder = await screen.findByRole("treeitem", { name: "Notes" });
    nestedFolder.focus();
    await user.keyboard("a");
    const noteInput = await screen.findByRole("textbox", {
      name: /New Note name/i,
    });
    await user.type(noteInput, "Day1{Enter}");

    expect(
      await screen.findByRole("treeitem", { name: "Day1" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Study / Notes / Day1")).toBeInTheDocument();
  });

  it("moves a Note via the Move to modal and filters invalid destinations for folders", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: {
            "Inbox/Task.md": "todo",
            "Archive/2026/Old.md": "old",
          },
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    // Open Move dialog for folder Archive: must NOT list Archive or Archive/2026.
    const archiveActions = await screen.findByRole("button", {
      name: "Actions for Archive",
    });
    await user.click(archiveActions);
    await user.click(screen.getByRole("menuitem", { name: /Move to/i }));

    expect(
      await screen.findByRole("radio", { name: "Inbox" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("radio", { name: "Archive" }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("radio", { name: "Archive/2026" }),
    ).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    // Open Inbox/Task.md and move it to Vault root via `m`.
    await user.click(screen.getByRole("treeitem", { name: "Inbox" }));
    const taskItem = await screen.findByRole("treeitem", { name: "Task" });
    await user.click(taskItem);
    expect(
      await screen.findByRole("textbox", { name: /Note editor: Task/i }),
    ).toBeInTheDocument();

    taskItem.focus();
    await user.keyboard("m");
    await user.click(
      await screen.findByRole("radio", { name: "Vault root (/)" }),
    );
    await user.click(screen.getByRole("button", { name: "Move here" }));

    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Task.md")).toBe("todo");
    });
    expect(screen.queryByText("Inbox / Task")).not.toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "Task" })).toHaveAttribute(
      "aria-level",
      "1",
    );
  });

  it("confirms deletion, cancels autosave on active Note, and handles TrashUnavailable explicitly", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: {
            "Folder/One.md": "original",
          },
        },
      ],
      activePath: "/tmp/Notes",
    });
    client.trashUnavailable = true;

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Folder" }));
    const oneItem = await screen.findByRole("treeitem", { name: "One" });
    await user.click(oneItem);

    // Trigger Delete on non-empty Folder via `d`.
    const folderItem = screen.getByRole("treeitem", { name: "Folder" });
    folderItem.focus();
    await user.keyboard("d");

    expect(
      await screen.findByText(/all of its contents \(1 item\)/i),
    ).toBeInTheDocument();

    // First attempt hits TRASH_UNAVAILABLE and does NOT delete permanently.
    await user.click(screen.getByRole("button", { name: "Move to Trash" }));
    expect(
      await screen.findByText(/Operating system Trash is unavailable/i),
    ).toBeInTheDocument();
    expect(client.getNoteContent("/tmp/Notes", "Folder/One.md")).toBe(
      "original",
    );

    // Explicit permanent deletion removes the folder and closes the active Note.
    await user.click(
      screen.getByRole("button", { name: "Delete permanently" }),
    );
    await waitFor(() => {
      expect(
        screen.queryByRole("treeitem", { name: "Folder" }),
      ).not.toBeInTheDocument();
    });
    expect(
      screen.queryByRole("textbox", { name: /Note editor/i }),
    ).not.toBeInTheDocument();
    expect(client.deleteCalls).toEqual([
      { relativePath: "Folder", permanent: false },
      { relativePath: "Folder", permanent: true },
    ]);
  });

  it("opens Keyboard Shortcuts help via ? and sidebar button, and updates attachmentsFolder in Vault Settings", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Welcome.md": "# Hi" },
          folders: ["media", "attachments"],
        },
      ],
      activePath: "/tmp/Notes",
    });

    render(<App client={client} />);

    // Default `attachments` folder is hidden, while `media` is visible.
    expect(
      await screen.findByRole("treeitem", { name: "media" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("treeitem", { name: "attachments" }),
    ).not.toBeInTheDocument();

    // Press `?` outside inputs/editor to open Keyboard Shortcuts modal.
    await user.keyboard("?");
    expect(
      await screen.findByRole("heading", { name: "Keyboard Shortcuts" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Move focus down")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Close dialog" }));

    // Open Vault Settings, change attachmentsFolder to `media`, and verify tree hides `media`.
    await user.click(screen.getByRole("button", { name: "Vault Settings" }));
    const input = await screen.findByLabelText("Attachments folder");
    await user.clear(input);
    await user.type(input, "media");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(
        screen.queryByRole("treeitem", { name: "media" }),
      ).not.toBeInTheDocument();
    });
    expect(
      screen.getByRole("treeitem", { name: "attachments" }),
    ).toBeInTheDocument();
  });

  it("attaches a file via the EditorHeader Attach file button and inserts a Markdown link", async () => {
    const user = userEvent.setup();
    const client = new FakeVaultClient({
      vaults: [
        {
          path: "/tmp/Notes",
          name: "Notes",
          notes: { "Study/Guide.md": "See: " },
        },
      ],
      activePath: "/tmp/Notes",
    });
    client.queueFilePick(["/home/user/Reference Sheet.pdf"]);

    render(<App client={client} />);

    await user.click(await screen.findByRole("treeitem", { name: "Study" }));
    await user.click(await screen.findByRole("treeitem", { name: "Guide" }));
    await screen.findByRole("textbox", { name: /Note editor: Guide/i });

    await user.click(screen.getByRole("button", { name: "Attach file" }));

    await waitFor(() => {
      expect(client.getAttachments("/tmp/Notes")).toEqual([
        "attachments/Reference Sheet.pdf",
      ]);
    });

    await user.keyboard("{Control>}s{/Control}");
    await waitFor(() => {
      expect(client.getNoteContent("/tmp/Notes", "Study/Guide.md")).toContain(
        "[Reference Sheet.pdf](../attachments/Reference%20Sheet.pdf)",
      );
    });
  });
});
