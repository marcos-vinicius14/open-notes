import { strict as assert } from "node:assert";
import { join } from "node:path";
import {
  createTempFixturesDir,
  createTempVault,
  openVaultFromWelcome,
  queueFilePick,
  readVaultFile,
  vaultFileExists,
  writeSamplePdf,
  writeSamplePng,
} from "../helpers.ts";

describe("Attachments & Vault Settings E2E", () => {
  it("configures attachmentsFolder in Vault Settings, attaches image & PDF, hides attachments folder, and renders local image in Live Preview", async () => {
    const vaultPath = createTempVault("attachments-vault", {
      "study/lesson.md": "# Study Lesson\n\n",
    });
    const fixturesDir = createTempFixturesDir("attach");
    const pngPath = writeSamplePng(join(fixturesDir, "diagram.png"));
    const pdfPath = writeSamplePdf(join(fixturesDir, "reference.pdf"));

    await openVaultFromWelcome(vaultPath);

    // 1. Open Vault Settings and test validation + saving custom attachmentsFolder
    const settingsBtn = await $('button[aria-label="Vault Settings"]');
    await settingsBtn.waitForDisplayed();
    await settingsBtn.click();

    const settingsDialog = await $("dialog[open]");
    await settingsDialog.waitForDisplayed();

    const folderInput = await settingsDialog.$("input");
    await folderInput.waitForDisplayed();

    // Reject invalid path traversal
    await folderInput.setValue("../outside");
    await settingsDialog.$("button=Save").click();
    const alert = await settingsDialog.$('[role="alert"]');
    await alert.waitForDisplayed();

    // Save valid custom folder
    await folderInput.setValue("assets/media");
    await settingsDialog.$("button=Save").click();
    await settingsDialog.waitForDisplayed({ reverse: true });

    const persistedConfig = JSON.parse(
      readVaultFile(vaultPath, ".open-notes/config.json"),
    ) as { attachmentsFolder?: string };
    assert.equal(persistedConfig.attachmentsFolder, "assets/media");

    // 2. Open study/lesson.md
    const studyFolder = await $('[role="treeitem"]*=study');
    await studyFolder.waitForDisplayed();
    await studyFolder.click();

    const lessonItem = await $('[role="treeitem"]*=lesson');
    await lessonItem.waitForDisplayed();
    await lessonItem.click();

    const cmContent = await $(".cm-content");
    await cmContent.waitForDisplayed();

    // 3. Attach both PNG image and PDF via "Attach file" button
    await queueFilePick([pngPath, pdfPath]);
    const attachBtn = await $('button[aria-label="Attach file"]');
    await attachBtn.waitForDisplayed();
    await attachBtn.click();

    // Verify files copied to configured attachments folder on disk
    await browser.waitUntil(
      () =>
        vaultFileExists(vaultPath, "assets/media/diagram.png") &&
        vaultFileExists(vaultPath, "assets/media/reference.pdf"),
      {
        timeout: 6_000,
        timeoutMsg:
          "Expected attached PNG and PDF to be saved inside assets/media/",
      },
    );

    // Verify Note on disk contains portable relative Markdown embed and link
    await browser.waitUntil(
      () => {
        const content = readVaultFile(vaultPath, "study/lesson.md");
        return (
          content.includes("![diagram](../assets/media/diagram.png)") &&
          content.includes("[reference.pdf](../assets/media/reference.pdf)")
        );
      },
      {
        timeout: 6_000,
        timeoutMsg:
          "Expected Note on disk to contain relative Markdown image embed and PDF link",
      },
    );

    // Verify attachments folder stays hidden from the FileTree
    const assetsTreeItem = await $('[role="treeitem"]*=assets');
    assert.equal(
      await assetsTreeItem.isExisting(),
      false,
      "Configured attachments folder must stay hidden from the file tree",
    );

    // 4. Move cursor to the end of the Note (off the image line) so Live Preview renders the inline image widget
    await cmContent.click();
    await browser.keys(["Control", "End"]);

    const inlineImage = await $("img.cm-lp-image");
    await inlineImage.waitForDisplayed({ timeout: 6_000 });

    await browser.waitUntil(
      async () =>
        browser.execute(() => {
          const img =
            document.querySelector<HTMLImageElement>("img.cm-lp-image");
          return Boolean(img && img.complete && img.naturalWidth > 0);
        }),
      {
        timeout: 6_000,
        timeoutMsg:
          "Expected local Attachment image to load via Tauri asset protocol with naturalWidth > 0",
      },
    );
  });
});
