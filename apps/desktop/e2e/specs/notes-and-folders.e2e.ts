import { strict as assert } from "node:assert";
import {
  createTempVault,
  listIsolatedTrashFiles,
  openVaultFromWelcome,
  readVaultFile,
  vaultFileExists,
} from "../helpers.ts";

describe("Notes, Folders & Vim Shortcuts E2E", () => {
  it("creates nested folders and Notes, edits/saves to disk, renames, moves, and deletes to isolated OS Trash", async () => {
    const vaultPath = createTempVault("notes-folders", {
      "welcome.md": "# Welcome\n",
    });

    await openVaultFromWelcome(vaultPath);

    // 1. Create a root folder via New Folder button (then nested folder via Vim 'A')
    const newFolderBtn = await $('button[aria-label="New Folder"]');
    await newFolderBtn.click();

    const folderInput = await $('input[aria-label="New Folder name"]');
    await folderInput.waitForDisplayed();
    await folderInput.setValue("projects");
    await browser.keys("Enter");

    const projectsItem = await $('[role="treeitem"]*=projects');
    await projectsItem.waitForDisplayed();
    assert.equal(vaultFileExists(vaultPath, "projects"), true);

    // Focus projects in tree and press 'A' to create nested folder "specs"
    await projectsItem.click();
    await browser.keys("A");

    const nestedFolderInput = await $('input[aria-label="New Folder name"]');
    await nestedFolderInput.waitForDisplayed();
    await nestedFolderInput.setValue("specs");
    await browser.keys("Enter");

    const specsItem = await $('[role="treeitem"]*=specs');
    await specsItem.waitForDisplayed();
    assert.equal(vaultFileExists(vaultPath, "projects/specs"), true);

    // 2. Focus "specs" and press 'a' to create Note "roadmap" (auto-appends .md)
    await specsItem.click();
    await browser.keys("a");

    const nestedNoteInput = await $('input[aria-label="New Note name"]');
    await nestedNoteInput.waitForDisplayed();
    await nestedNoteInput.setValue("roadmap");
    await browser.keys("Enter");

    const roadmapItem = await $('[role="treeitem"]*=roadmap');
    await roadmapItem.waitForDisplayed();
    assert.equal(vaultFileExists(vaultPath, "projects/specs/roadmap.md"), true);

    // 3. Edit the newly opened Note in CodeMirror 6 and verify autosave + Ctrl+S to disk
    const cmContent = await $(".cm-content");
    await cmContent.waitForDisplayed();
    await cmContent.click();
    await browser.keys("# Roadmap\nInitial line");

    await browser.waitUntil(
      () =>
        readVaultFile(vaultPath, "projects/specs/roadmap.md").includes(
          "Initial line",
        ),
      {
        timeout: 6_000,
        timeoutMsg: "Expected debounced autosave to write edits to disk",
      },
    );

    await browser.keys("\nSaved now");
    await browser.keys(["Control", "s"]);

    await browser.waitUntil(
      () =>
        readVaultFile(vaultPath, "projects/specs/roadmap.md").includes(
          "Saved now",
        ),
      {
        timeout: 5_000,
        timeoutMsg: "Expected Ctrl+S to persist edits to disk",
      },
    );

    // 4. Rename open Note inline using Vim 'r'
    await roadmapItem.click();
    await browser.keys("r");

    const renameNoteInput = await $('input[aria-label="Rename roadmap"]');
    await renameNoteInput.waitForDisplayed();
    await renameNoteInput.setValue("plan");
    await browser.keys("Enter");

    const planItem = await $('[role="treeitem"]*=plan');
    await planItem.waitForDisplayed();
    assert.equal(vaultFileExists(vaultPath, "projects/specs/plan.md"), true);
    assert.equal(
      vaultFileExists(vaultPath, "projects/specs/roadmap.md"),
      false,
    );

    // 5. Rename ancestor folder "projects" -> "work" using Vim 'r'
    await projectsItem.click();
    await browser.keys("r");

    const renameFolderInput = await $('input[aria-label="Rename projects"]');
    await renameFolderInput.waitForDisplayed();
    await renameFolderInput.setValue("work");
    await browser.keys("Enter");

    const workItem = await $('[role="treeitem"]*=work');
    await workItem.waitForDisplayed();
    assert.equal(vaultFileExists(vaultPath, "work/specs/plan.md"), true);
    assert.equal(vaultFileExists(vaultPath, "projects"), false);

    // 6. Verify Vim tree navigation (h collapses work, l expands work)
    await workItem.click();
    await browser.keys("h");
    await browser.waitUntil(async () => !(await specsItem.isExisting()), {
      timeout: 5_000,
      timeoutMsg: "Pressing 'h' should collapse the focused folder",
    });

    await browser.keys("l");
    const expandedSpecs = await $('[role="treeitem"]*=specs');
    await expandedSpecs.waitForDisplayed();

    // 7. Verify Move modal excludes self & descendants for folder "work"
    await workItem.click();
    await browser.keys("m");
    const moveDialog = await $("dialog[open]");
    await moveDialog.waitForDisplayed();

    const moveDialogText = await moveDialog.getText();
    assert.equal(
      moveDialogText.includes("work/specs"),
      false,
      "Move dialog must exclude descendants of a folder being moved",
    );
    await browser.keys("Escape");
    await moveDialog.waitForDisplayed({ reverse: true });

    // 8. Expand "work" and "specs" (if collapsed) and move plan.md to Vault root via Move modal ('m')
    const workToExpand = await $('[role="treeitem"]*=work');
    if ((await workToExpand.getAttribute("aria-expanded")) !== "true") {
      await workToExpand.click();
    }
    const specsToExpand = await $('[role="treeitem"]*=specs');
    await specsToExpand.waitForDisplayed();
    if ((await specsToExpand.getAttribute("aria-expanded")) !== "true") {
      await specsToExpand.click();
    }
    const planItemAfter = await $('[role="treeitem"]*=plan');
    await planItemAfter.waitForDisplayed();
    await planItemAfter.click();
    await browser.keys("m");

    const moveNoteDialog = await $("dialog[open]");
    await moveNoteDialog.waitForDisplayed();

    const vaultRootRadio = await $('[role="radio"]*=Vault root');
    await vaultRootRadio.waitForDisplayed();
    await vaultRootRadio.click();

    const moveConfirmBtn = await moveNoteDialog.$("button=Move here");
    await moveConfirmBtn.click();
    await moveNoteDialog.waitForDisplayed({ reverse: true });

    await browser.waitUntil(() => vaultFileExists(vaultPath, "plan.md"), {
      timeout: 5_000,
      timeoutMsg: "Expected plan.md to be moved to Vault root on disk",
    });
    assert.equal(vaultFileExists(vaultPath, "work/specs/plan.md"), false);

    // 9. Delete active Note plan.md ('d') -> confirm -> verify moved to isolated OS Trash
    const rootPlanItem = await $('[role="treeitem"]*=plan');
    await rootPlanItem.waitForDisplayed();
    await rootPlanItem.click();
    await browser.keys("d");

    const deleteDialog = await $("dialog[open]");
    await deleteDialog.waitForDisplayed();
    const confirmDeleteBtn = await deleteDialog.$("button=Move to Trash");
    await confirmDeleteBtn.click();
    await deleteDialog.waitForDisplayed({ reverse: true });

    await browser.waitUntil(() => !vaultFileExists(vaultPath, "plan.md"), {
      timeout: 5_000,
      timeoutMsg: "Expected plan.md to be removed from Vault after deletion",
    });

    await browser.waitUntil(
      () => listIsolatedTrashFiles().some((name) => name.startsWith("plan")),
      {
        timeout: 5_000,
        timeoutMsg:
          "Expected deleted Note to appear in isolated XDG_DATA_HOME/Trash/files",
      },
    );

    // Editor should have closed the deleted Note (empty state visible)
    await browser.waitUntil(
      async () => !(await $(".cm-content").isExisting()),
      {
        timeout: 5_000,
        timeoutMsg: "Deleting the active Note should close the editor",
      },
    );
  });
});
