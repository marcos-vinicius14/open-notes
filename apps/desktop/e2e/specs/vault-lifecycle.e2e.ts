import { strict as assert } from "node:assert";
import { basename } from "node:path";
import {
  createTempVault,
  createVaultFromWelcome,
  queueFolderPick,
  readVaultFile,
  vaultFileExists,
} from "../helpers.ts";

describe("Vault Lifecycle E2E", () => {
  it("creates a Vault from Welcome, opens an existing Vault, switches recent Vaults, and auto-reopens on restart", async () => {
    const newVaultPath = createTempVault("created-vault");
    const existingVaultPath = createTempVault("existing-vault", {
      "index.md": "# Existing Vault\n\nPreserved content.\n",
      "guides/intro.md": "# Intro Guide\n",
    });

    // 1. Welcome screen -> Create Vault
    const heading = await $("h1=Open Notes");
    await heading.waitForDisplayed();

    await createVaultFromWelcome(newVaultPath);

    assert.equal(
      vaultFileExists(newVaultPath, ".open-notes/config.json"),
      true,
      "Creating a Vault should initialize .open-notes/config.json on disk",
    );

    const switcherTrigger = await $(`button*=${basename(newVaultPath)}`);
    await switcherTrigger.waitForDisplayed();

    // 2. Open existing Vault via Vault Switcher -> Open another Vault…
    await switcherTrigger.click();
    const switcherMenu = await $('[role="menu"][aria-label="Vault switcher"]');
    await switcherMenu.waitForDisplayed();

    await queueFolderPick(existingVaultPath);
    const openAnotherItem = await $('[role="menuitem"]*=Open Vault');
    await openAnotherItem.click();

    const existingSwitcher = await $(`button*=${basename(existingVaultPath)}`);
    await existingSwitcher.waitForDisplayed();

    const indexItem = await $('[role="treeitem"]*=index');
    await indexItem.waitForDisplayed();
    const guidesItem = await $('[role="treeitem"]*=guides');
    await guidesItem.waitForDisplayed();

    assert.equal(
      readVaultFile(existingVaultPath, "index.md"),
      "# Existing Vault\n\nPreserved content.\n",
      "Opening an existing Vault must leave existing Notes byte-identical",
    );

    // 3. Switch back to the first Vault via Recent Vaults menu
    await existingSwitcher.click();
    await switcherMenu.waitForDisplayed();
    const createdMenuItem = await $(
      `[role="menuitem"]*=${basename(newVaultPath)}`,
    );
    await createdMenuItem.click();

    const backToCreated = await $(`button*=${basename(newVaultPath)}`);
    await backToCreated.waitForDisplayed();

    // Switch back to existingVaultPath so it is the last active Vault
    await backToCreated.click();
    await switcherMenu.waitForDisplayed();
    const existingMenuItem = await $(
      `[role="menuitem"]*=${basename(existingVaultPath)}`,
    );
    await existingMenuItem.click();
    await $(`button*=${basename(existingVaultPath)}`).waitForDisplayed();

    // 4. Restart the desktop app and verify auto-reopen of the last active Vault
    await browser.reloadSession();

    const reopenedSwitcher = await $(`button*=${basename(existingVaultPath)}`);
    await reopenedSwitcher.waitForDisplayed();
    const reopenedIndex = await $('[role="treeitem"]*=index');
    await reopenedIndex.waitForDisplayed();
  });
});
