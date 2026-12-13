import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

let vaultCounter = 0;

function getVaultsRoot(): string {
  const root =
    process.env.OPEN_NOTES_E2E_VAULTS_DIR ??
    join(tmpdir(), "open-notes-e2e-vaults");
  mkdirSync(root, { recursive: true });
  return root;
}

export function createTempVault(
  prefix: string,
  initialFiles: Record<string, string> = {},
): string {
  vaultCounter += 1;
  const vaultPath = join(
    getVaultsRoot(),
    `${prefix}-${Date.now()}-${vaultCounter}`,
  );
  mkdirSync(vaultPath, { recursive: true });

  for (const [relativePath, content] of Object.entries(initialFiles)) {
    const fullPath = join(vaultPath, relativePath);
    mkdirSync(dirname(fullPath), { recursive: true });
    writeFileSync(fullPath, content, "utf8");
  }

  return vaultPath;
}

export function createTempFixturesDir(prefix: string): string {
  vaultCounter += 1;
  const dir = join(
    getVaultsRoot(),
    `fixtures-${prefix}-${Date.now()}-${vaultCounter}`,
  );
  mkdirSync(dir, { recursive: true });
  return dir;
}

/** Valid 1x1 red PNG image bytes for real WebKitGTK rendering assertions. */
const SAMPLE_PNG_BASE64 =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";

export function writeSamplePng(filePath: string): string {
  mkdirSync(dirname(filePath), { recursive: true });
  writeFileSync(filePath, Buffer.from(SAMPLE_PNG_BASE64, "base64"));
  return filePath;
}

export function writeSamplePdf(filePath: string): string {
  mkdirSync(dirname(filePath), { recursive: true });
  writeFileSync(filePath, "%PDF-1.4\n1 0 obj<<>>endobj\n%%EOF\n", "utf8");
  return filePath;
}

export async function queueFolderPick(folderPath: string | null) {
  await browser.execute((nextPath: string | null) => {
    const win = window as Window & {
      __OPEN_NOTES_E2E_DIALOG__?: {
        folders?: Array<string | null>;
        files?: Array<string[]>;
      };
    };
    win.__OPEN_NOTES_E2E_DIALOG__ ??= {};
    win.__OPEN_NOTES_E2E_DIALOG__.folders ??= [];
    win.__OPEN_NOTES_E2E_DIALOG__.folders.push(nextPath);
  }, folderPath);
}

export async function queueFilePick(filePaths: string[]) {
  await browser.execute((nextFiles: string[]) => {
    const win = window as Window & {
      __OPEN_NOTES_E2E_DIALOG__?: {
        folders?: Array<string | null>;
        files?: Array<string[]>;
      };
    };
    win.__OPEN_NOTES_E2E_DIALOG__ ??= {};
    win.__OPEN_NOTES_E2E_DIALOG__.files ??= [];
    win.__OPEN_NOTES_E2E_DIALOG__.files.push(nextFiles);
  }, filePaths);
}

export async function openVaultFromWelcome(vaultPath: string) {
  const openBtn = await $("button*=Open Vault");
  await openBtn.waitForDisplayed();
  await queueFolderPick(vaultPath);
  await openBtn.click();
  const tree = await $('[role="tree"][aria-label="Vault Notes"]');
  await tree.waitForDisplayed();
}

export async function createVaultFromWelcome(vaultPath: string) {
  const createBtn = await $("button*=Create Vault");
  await createBtn.waitForDisplayed();
  await queueFolderPick(vaultPath);
  await createBtn.click();
  const tree = await $('[role="tree"][aria-label="Vault Notes"]');
  await tree.waitForDisplayed();
}

export function readVaultFile(vaultPath: string, relativePath: string): string {
  return readFileSync(join(vaultPath, relativePath), "utf8");
}

export function vaultFileExists(
  vaultPath: string,
  relativePath: string,
): boolean {
  return existsSync(join(vaultPath, relativePath));
}

export function listIsolatedTrashFiles(): string[] {
  const xdgData = process.env.XDG_DATA_HOME;
  if (!xdgData) {
    return [];
  }
  const trashFilesDir = join(xdgData, "Trash", "files");
  if (!existsSync(trashFilesDir)) {
    return [];
  }
  return readdirSync(trashFilesDir);
}
