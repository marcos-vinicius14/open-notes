import { strict as assert } from "node:assert";
import { createTempVault, openVaultFromWelcome } from "../helpers.ts";

describe("Editor Modes, Layout & Keyboard Shortcuts E2E", () => {
  it("toggles Live Preview/Source, sidebar, theme, and Keyboard Shortcuts without intercepting editor typing", async () => {
    const vaultPath = createTempVault("editor-shortcuts", {
      "sample.md": "# Title\n\nSome **bold** text.\n",
    });

    await openVaultFromWelcome(vaultPath);

    const sampleItem = await $('[role="treeitem"]*=sample');
    await sampleItem.waitForDisplayed();
    await sampleItem.click();

    const cmContent = await $(".cm-content");
    await cmContent.waitForDisplayed();

    // 1. Toggle Live Preview / Source mode via Ctrl+E
    const sourceBtn = await $("button=Source");
    const livePreviewBtn = await $("button=Live Preview");
    await livePreviewBtn.waitForDisplayed();
    assert.equal(await livePreviewBtn.getAttribute("aria-pressed"), "true");

    await browser.keys(["Control", "e"]);
    await browser.waitUntil(
      async () => (await sourceBtn.getAttribute("aria-pressed")) === "true",
      {
        timeout: 5_000,
        timeoutMsg: "Ctrl+E should switch editor to Source mode",
      },
    );

    await browser.keys(["Control", "e"]);
    await browser.waitUntil(
      async () =>
        (await livePreviewBtn.getAttribute("aria-pressed")) === "true",
      {
        timeout: 5_000,
        timeoutMsg: "Ctrl+E should switch editor back to Live Preview mode",
      },
    );

    // 2. Typing Vim shortcut keys and '?' inside editor must NOT trigger tree shortcuts or modal
    await cmContent.click();
    await browser.keys("jkd?");
    const modalWhileTyping = await $("dialog[open]");
    assert.equal(
      await modalWhileTyping.isExisting(),
      false,
      "Pressing '?' inside the editor must not open Keyboard Shortcuts",
    );
    const editorText = await cmContent.getText();
    assert.equal(
      editorText.includes("jkd?"),
      true,
      "Editor should receive typed characters j, k, d, ?",
    );

    // 3. Toggle sidebar via Ctrl+\
    const sidebar = await $('aside[aria-label="Vault sidebar"]');
    await sidebar.waitForDisplayed();

    await browser.keys(["Control", "\\"]);
    await browser.waitUntil(async () => !(await sidebar.isExisting()), {
      timeout: 5_000,
      timeoutMsg: "Ctrl+\\ should collapse the sidebar",
    });

    await browser.keys(["Control", "\\"]);
    await $('aside[aria-label="Vault sidebar"]').waitForDisplayed();

    // 4. Toggle Light/Dark theme
    const themeBtn = await $('button[aria-label^="Theme:"]');
    await themeBtn.waitForDisplayed();
    const initialThemeLabel = await themeBtn.getAttribute("aria-label");
    await themeBtn.click();
    await browser.waitUntil(
      async () =>
        (await themeBtn.getAttribute("aria-label")) !== initialThemeLabel,
      {
        timeout: 5_000,
        timeoutMsg: "Clicking theme toggle should change theme preference",
      },
    );

    // 5. Open Keyboard Shortcuts modal via '?' when focused outside editor/inputs
    await sampleItem.click();
    await browser.keys("?");

    const shortcutsDialog = await $("dialog[open]");
    await shortcutsDialog.waitForDisplayed();
    const dialogText = await shortcutsDialog.getText();
    assert.equal(dialogText.includes("Keyboard Shortcuts"), true);

    await browser.keys("Escape");
    await shortcutsDialog.waitForDisplayed({ reverse: true });
  });
});
