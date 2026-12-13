import type {
  CreateNoteResult,
  EntryMutationResult,
  NoteDocument,
  RecentVault,
  SavedAttachment,
  StartupState,
  TreeEntry,
  VaultClient,
  VaultConfigResult,
  VaultSession,
  VaultSwitchResult,
} from "../ipc";

export interface FakeVaultData {
  path: string;
  name: string;
  notes: Record<string, string>;
  folders?: string[];
  attachmentsFolder?: string;
  attachments?: Record<string, Uint8Array>;
  exists?: boolean;
  lastOpenedMs?: number;
}

const IMAGE_EXTENSIONS = new Set([
  "png",
  "jpg",
  "jpeg",
  "gif",
  "webp",
  "svg",
  "bmp",
  "avif",
]);

function isImageFile(fileName: string): boolean {
  const ext = fileName.split(".").pop()?.toLowerCase() ?? "";
  return IMAGE_EXTENSIONS.has(ext);
}

function extensionFromMime(mime?: string | null): string {
  const normalized = (mime ?? "").split(";")[0].trim().toLowerCase();
  switch (normalized) {
    case "image/png":
      return "png";
    case "image/jpeg":
    case "image/jpg":
      return "jpg";
    case "image/gif":
      return "gif";
    case "image/webp":
      return "webp";
    case "image/svg+xml":
      return "svg";
    case "application/pdf":
      return "pdf";
    default:
      return "png";
  }
}

function computeRelativeUrl(
  noteRelativePath: string,
  targetRelativePath: string,
): string {
  const noteParts = noteRelativePath.split("/").filter(Boolean);
  const noteDir = noteParts.slice(0, -1);
  const targetParts = targetRelativePath.split("/").filter(Boolean);

  let common = 0;
  while (
    common < noteDir.length &&
    common < targetParts.length - 1 &&
    noteDir[common] === targetParts[common]
  ) {
    common++;
  }

  const parts: string[] = [];
  for (let i = common; i < noteDir.length; i++) {
    parts.push("..");
  }
  for (let i = common; i < targetParts.length; i++) {
    parts.push(encodeURIComponent(targetParts[i]));
  }
  return parts.join("/");
}

function validateAttachmentsFolder(raw: string): string {
  const trimmed = raw.trim();
  if (
    !trimmed ||
    trimmed.startsWith("/") ||
    trimmed.endsWith("/") ||
    trimmed.includes("\\")
  ) {
    throw {
      code: "INVALID_CONFIG_VALUE",
      message: "attachments folder must be a relative path inside the Vault",
    };
  }
  for (const seg of trimmed.split("/")) {
    if (!seg || seg === "." || seg === ".." || seg.startsWith(".")) {
      throw {
        code: "INVALID_CONFIG_VALUE",
        message: "attachments folder cannot use hidden or parent directories",
      };
    }
  }
  return trimmed;
}

function buildTreeFromVault(vault: FakeVaultData): TreeEntry[] {
  const excluded = vault.attachmentsFolder ?? "attachments";

  interface FolderNode {
    name: string;
    relativePath: string;
    folders: Map<string, FolderNode>;
    notes: Array<{ kind: "note"; name: string; relativePath: string }>;
  }

  const root: FolderNode = {
    name: "",
    relativePath: "",
    folders: new Map(),
    notes: [],
  };

  const ensureFolder = (folderPath: string): FolderNode | null => {
    if (!folderPath) {
      return root;
    }
    const parts = folderPath.split("/").filter(Boolean);
    let current = root;
    for (const segment of parts) {
      const nextRel = current.relativePath
        ? `${current.relativePath}/${segment}`
        : segment;
      if (nextRel === excluded) {
        return null;
      }
      let folder = current.folders.get(segment);
      if (!folder) {
        folder = {
          name: segment,
          relativePath: nextRel,
          folders: new Map(),
          notes: [],
        };
        current.folders.set(segment, folder);
      }
      current = folder;
    }
    return current;
  };

  for (const folderPath of vault.folders ?? []) {
    ensureFolder(folderPath);
  }

  for (const relPath of Object.keys(vault.notes)) {
    const parts = relPath.split("/");
    const parentPath = parts.slice(0, -1).join("/");
    const parent = ensureFolder(parentPath);
    if (!parent) {
      continue;
    }
    const fileName = parts[parts.length - 1];
    const displayName = fileName.toLowerCase().endsWith(".md")
      ? fileName.slice(0, -3)
      : fileName;
    parent.notes.push({
      kind: "note",
      name: displayName,
      relativePath: relPath,
    });
  }

  const toEntries = (node: FolderNode): TreeEntry[] => {
    const folders: TreeEntry[] = Array.from(node.folders.values())
      .sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()))
      .map((folder) => ({
        kind: "folder",
        name: folder.name,
        relativePath: folder.relativePath,
        children: toEntries(folder),
      }));

    const notes: TreeEntry[] = [...node.notes].sort((a, b) =>
      a.name.toLowerCase().localeCompare(b.name.toLowerCase()),
    );

    return [...folders, ...notes];
  };

  return toEntries(root);
}

export class FakeVaultClient implements VaultClient {
  private vaults = new Map<string, FakeVaultData>();
  private recentOrder: string[] = [];
  private activePath: string | null = null;
  private pickQueue: Array<string | null> = [];
  private filePickQueue: Array<string[]> = [];
  public failNextWriteError: Error | null = null;
  public trashUnavailable = false;
  public writeCalls: Array<{ relativePath: string; content: string }> = [];
  public deleteCalls: Array<{ relativePath: string; permanent: boolean }> = [];

  constructor(options?: {
    vaults?: FakeVaultData[];
    recentOrder?: string[];
    activePath?: string | null;
  }) {
    for (const vault of options?.vaults ?? []) {
      const inferredFolders = new Set<string>(vault.folders ?? []);
      for (const notePath of Object.keys(vault.notes)) {
        const parts = notePath.split("/");
        for (let i = 1; i < parts.length; i++) {
          inferredFolders.add(parts.slice(0, i).join("/"));
        }
      }
      this.vaults.set(vault.path, {
        ...vault,
        exists: vault.exists ?? true,
        lastOpenedMs: vault.lastOpenedMs ?? Date.now(),
        attachmentsFolder: vault.attachmentsFolder ?? "attachments",
        attachments: { ...(vault.attachments ?? {}) },
        folders: Array.from(inferredFolders),
        notes: { ...vault.notes },
      });
    }
    this.recentOrder = options?.recentOrder
      ? [...options.recentOrder]
      : (options?.vaults ?? []).map((v) => v.path);
    this.activePath = options?.activePath ?? null;
  }

  queueFolderPick(path: string | null) {
    this.pickQueue.push(path);
  }

  queueFilePick(paths: string[]) {
    this.filePickQueue.push(paths);
  }

  getNoteContent(vaultPath: string, relativePath: string): string | undefined {
    return this.vaults.get(vaultPath)?.notes[relativePath];
  }

  getAttachments(vaultPath: string): string[] {
    return Object.keys(this.vaults.get(vaultPath)?.attachments ?? {});
  }

  private getRecentVaults(): RecentVault[] {
    return this.recentOrder
      .map((path) => this.vaults.get(path))
      .filter((v): v is FakeVaultData => v !== undefined)
      .map((v) => ({
        path: v.path,
        name: v.name,
        lastOpenedMs: v.lastOpenedMs ?? 1,
        exists: v.exists ?? true,
      }));
  }

  private buildSession(vault: FakeVaultData): VaultSession {
    return {
      info: { name: vault.name, path: vault.path },
      config: {
        schemaVersion: 1,
        attachmentsFolder: vault.attachmentsFolder ?? "attachments",
      },
      tree: buildTreeFromVault(vault),
    };
  }

  private requireActive(): FakeVaultData {
    if (!this.activePath) {
      throw { code: "NO_ACTIVE_VAULT", message: "no vault is currently open" };
    }
    const vault = this.vaults.get(this.activePath);
    if (!vault) {
      throw {
        code: "VAULT_NOT_FOUND",
        message: `vault not found: ${this.activePath}`,
      };
    }
    return vault;
  }

  async getStartupState(): Promise<StartupState> {
    const active =
      this.activePath && this.vaults.get(this.activePath)?.exists !== false
        ? this.buildSession(this.vaults.get(this.activePath)!)
        : null;
    return {
      activeVault: active,
      recentVaults: this.getRecentVaults(),
    };
  }

  async openVault(path: string): Promise<VaultSwitchResult> {
    const vault = this.vaults.get(path);
    if (!vault || vault.exists === false) {
      throw { code: "VAULT_NOT_FOUND", message: `vault not found: ${path}` };
    }
    this.activePath = path;
    this.recentOrder = [path, ...this.recentOrder.filter((p) => p !== path)];
    return {
      vault: this.buildSession(vault),
      recentVaults: this.getRecentVaults(),
    };
  }

  async createVault(path: string): Promise<VaultSwitchResult> {
    let vault = this.vaults.get(path);
    if (!vault) {
      const name = path.split("/").filter(Boolean).pop() ?? "Vault";
      vault = {
        path,
        name,
        notes: {},
        folders: [],
        attachmentsFolder: "attachments",
        attachments: {},
        exists: true,
        lastOpenedMs: Date.now(),
      };
      this.vaults.set(path, vault);
    } else {
      vault.exists = true;
    }
    this.activePath = path;
    this.recentOrder = [path, ...this.recentOrder.filter((p) => p !== path)];
    return {
      vault: this.buildSession(vault),
      recentVaults: this.getRecentVaults(),
    };
  }

  async removeRecentVault(path: string): Promise<RecentVault[]> {
    this.recentOrder = this.recentOrder.filter((p) => p !== path);
    return this.getRecentVaults();
  }

  async listVaultTree(): Promise<TreeEntry[]> {
    const vault = this.requireActive();
    return buildTreeFromVault(vault);
  }

  async readNote(relativePath: string): Promise<NoteDocument> {
    const vault = this.requireActive();
    if (!(relativePath in vault.notes)) {
      throw {
        code: "NOTE_NOT_FOUND",
        message: `note not found: ${relativePath}`,
      };
    }
    const fileName = relativePath.split("/").pop() ?? relativePath;
    const name = fileName.toLowerCase().endsWith(".md")
      ? fileName.slice(0, -3)
      : fileName;
    return {
      relativePath,
      name,
      content: vault.notes[relativePath],
    };
  }

  async writeNote(relativePath: string, content: string): Promise<void> {
    const vault = this.requireActive();
    this.writeCalls.push({ relativePath, content });
    if (this.failNextWriteError) {
      const err = this.failNextWriteError;
      this.failNextWriteError = null;
      throw err;
    }
    vault.notes[relativePath] = content;
  }

  async createNote(
    rawName: string,
    parentRelativePath?: string | null,
  ): Promise<CreateNoteResult> {
    const vault = this.requireActive();
    const trimmed = rawName.trim();
    if (
      !trimmed ||
      trimmed.startsWith(".") ||
      trimmed.includes("/") ||
      trimmed.includes("\\")
    ) {
      throw {
        code: "INVALID_NOTE_NAME",
        message: `invalid note name: ${rawName}`,
      };
    }
    const fileName = trimmed.toLowerCase().endsWith(".md")
      ? trimmed
      : `${trimmed}.md`;
    const relativePath = parentRelativePath
      ? `${parentRelativePath}/${fileName}`
      : fileName;
    if (relativePath in vault.notes) {
      throw {
        code: "NOTE_ALREADY_EXISTS",
        message: `note already exists: ${relativePath}`,
      };
    }
    vault.notes[relativePath] = "";
    const name = fileName.slice(0, -3);
    return {
      note: { relativePath, name, content: "" },
      tree: buildTreeFromVault(vault),
    };
  }

  async createFolder(
    rawName: string,
    parentRelativePath?: string | null,
  ): Promise<EntryMutationResult> {
    const vault = this.requireActive();
    const trimmed = rawName.trim();
    if (
      !trimmed ||
      trimmed.startsWith(".") ||
      trimmed.includes("/") ||
      trimmed.includes("\\")
    ) {
      throw {
        code: "INVALID_FOLDER_NAME",
        message: `invalid folder name: ${rawName}`,
      };
    }
    const relativePath = parentRelativePath
      ? `${parentRelativePath}/${trimmed}`
      : trimmed;
    const folders = vault.folders ?? [];
    if (folders.includes(relativePath)) {
      throw {
        code: "ENTRY_ALREADY_EXISTS",
        message: `entry already exists: ${relativePath}`,
      };
    }
    vault.folders = [...folders, relativePath];
    return {
      entry: { kind: "folder", relativePath, name: trimmed },
      tree: buildTreeFromVault(vault),
    };
  }

  async renameEntry(
    relativePath: string,
    newName: string,
  ): Promise<EntryMutationResult> {
    const vault = this.requireActive();
    const trimmed = newName.trim();
    if (
      !trimmed ||
      trimmed.startsWith(".") ||
      trimmed.includes("/") ||
      trimmed.includes("\\")
    ) {
      throw {
        code: "INVALID_NOTE_NAME",
        message: `invalid name: ${newName}`,
      };
    }

    const parent = relativePath.includes("/")
      ? relativePath.slice(0, relativePath.lastIndexOf("/"))
      : "";

    if (relativePath in vault.notes) {
      const fileName = trimmed.toLowerCase().endsWith(".md")
        ? trimmed
        : `${trimmed}.md`;
      const nextPath = parent ? `${parent}/${fileName}` : fileName;
      if (nextPath !== relativePath && nextPath in vault.notes) {
        throw {
          code: "ENTRY_ALREADY_EXISTS",
          message: `entry already exists: ${nextPath}`,
        };
      }
      const content = vault.notes[relativePath];
      delete vault.notes[relativePath];
      vault.notes[nextPath] = content;
      return {
        entry: {
          kind: "note",
          relativePath: nextPath,
          name: fileName.slice(0, -3),
        },
        tree: buildTreeFromVault(vault),
      };
    }

    const folders = vault.folders ?? [];
    if (folders.includes(relativePath)) {
      const nextPath = parent ? `${parent}/${trimmed}` : trimmed;
      if (nextPath !== relativePath && folders.includes(nextPath)) {
        throw {
          code: "ENTRY_ALREADY_EXISTS",
          message: `entry already exists: ${nextPath}`,
        };
      }
      const prefix = `${relativePath}/`;
      vault.folders = folders.map((f) =>
        f === relativePath
          ? nextPath
          : f.startsWith(prefix)
            ? `${nextPath}/${f.slice(prefix.length)}`
            : f,
      );
      const nextNotes: Record<string, string> = {};
      for (const [key, val] of Object.entries(vault.notes)) {
        nextNotes[
          key.startsWith(prefix)
            ? `${nextPath}/${key.slice(prefix.length)}`
            : key
        ] = val;
      }
      vault.notes = nextNotes;
      return {
        entry: { kind: "folder", relativePath: nextPath, name: trimmed },
        tree: buildTreeFromVault(vault),
      };
    }

    throw {
      code: "NOTE_NOT_FOUND",
      message: `entry not found: ${relativePath}`,
    };
  }

  async moveEntry(
    relativePath: string,
    destinationFolder: string | null,
  ): Promise<EntryMutationResult> {
    const vault = this.requireActive();
    const baseName = relativePath.split("/").pop() ?? relativePath;
    const nextPath = destinationFolder
      ? `${destinationFolder}/${baseName}`
      : baseName;

    if (relativePath in vault.notes) {
      if (nextPath !== relativePath && nextPath in vault.notes) {
        throw {
          code: "ENTRY_ALREADY_EXISTS",
          message: `entry already exists: ${nextPath}`,
        };
      }
      const content = vault.notes[relativePath];
      delete vault.notes[relativePath];
      vault.notes[nextPath] = content;
      const name = baseName.toLowerCase().endsWith(".md")
        ? baseName.slice(0, -3)
        : baseName;
      return {
        entry: { kind: "note", relativePath: nextPath, name },
        tree: buildTreeFromVault(vault),
      };
    }

    const folders = vault.folders ?? [];
    if (folders.includes(relativePath)) {
      if (
        destinationFolder &&
        (destinationFolder === relativePath ||
          destinationFolder.startsWith(`${relativePath}/`))
      ) {
        throw {
          code: "INVALID_MOVE_DESTINATION",
          message: `cannot move folder into itself`,
        };
      }
      if (nextPath !== relativePath && folders.includes(nextPath)) {
        throw {
          code: "ENTRY_ALREADY_EXISTS",
          message: `entry already exists: ${nextPath}`,
        };
      }
      const prefix = `${relativePath}/`;
      vault.folders = folders.map((f) =>
        f === relativePath
          ? nextPath
          : f.startsWith(prefix)
            ? `${nextPath}/${f.slice(prefix.length)}`
            : f,
      );
      const nextNotes: Record<string, string> = {};
      for (const [key, val] of Object.entries(vault.notes)) {
        nextNotes[
          key.startsWith(prefix)
            ? `${nextPath}/${key.slice(prefix.length)}`
            : key
        ] = val;
      }
      vault.notes = nextNotes;
      return {
        entry: { kind: "folder", relativePath: nextPath, name: baseName },
        tree: buildTreeFromVault(vault),
      };
    }

    throw {
      code: "FOLDER_NOT_FOUND",
      message: `entry not found: ${relativePath}`,
    };
  }

  async deleteEntry(
    relativePath: string,
    permanent = false,
  ): Promise<TreeEntry[]> {
    const vault = this.requireActive();
    this.deleteCalls.push({ relativePath, permanent });
    if (!permanent && this.trashUnavailable) {
      throw {
        code: "TRASH_UNAVAILABLE",
        message: "operating system trash is unavailable: no trash service",
      };
    }
    if (relativePath in vault.notes) {
      delete vault.notes[relativePath];
      return buildTreeFromVault(vault);
    }
    const prefix = `${relativePath}/`;
    vault.folders = (vault.folders ?? []).filter(
      (f) => f !== relativePath && !f.startsWith(prefix),
    );
    for (const key of Object.keys(vault.notes)) {
      if (key.startsWith(prefix)) {
        delete vault.notes[key];
      }
    }
    return buildTreeFromVault(vault);
  }

  async updateVaultConfig(
    attachmentsFolder: string,
  ): Promise<VaultConfigResult> {
    const vault = this.requireActive();
    const normalized = validateAttachmentsFolder(attachmentsFolder);
    vault.attachmentsFolder = normalized;
    return {
      config: { schemaVersion: 1, attachmentsFolder: normalized },
      tree: buildTreeFromVault(vault),
    };
  }

  async saveAttachmentBytes(
    noteRelativePath: string,
    bytes: Uint8Array,
    suggestedName?: string | null,
    mimeType?: string | null,
  ): Promise<SavedAttachment> {
    const vault = this.requireActive();
    const folder = vault.attachmentsFolder ?? "attachments";
    const attachments = vault.attachments ?? (vault.attachments = {});

    let baseName = suggestedName?.trim() || "";
    if (!baseName) {
      const ext = extensionFromMime(mimeType);
      baseName = `pasted-image-20261206-120000.${ext}`;
    }

    const dotIdx = baseName.lastIndexOf(".");
    const stem = dotIdx > 0 ? baseName.slice(0, dotIdx) : baseName;
    const ext = dotIdx > 0 ? baseName.slice(dotIdx + 1) : "";

    let attempt = 1;
    let fileName = baseName;
    while (`${folder}/${fileName}` in attachments) {
      attempt += 1;
      fileName = ext ? `${stem}-${attempt}.${ext}` : `${stem}-${attempt}`;
    }

    const relativePath = `${folder}/${fileName}`;
    attachments[relativePath] = bytes;
    const isImage = isImageFile(fileName);
    const url = computeRelativeUrl(noteRelativePath, relativePath);
    const alt = ext ? fileName.slice(0, -(ext.length + 1)) : fileName;
    const markdown = isImage ? `![${alt}](${url})` : `[${fileName}](${url})`;
    return { relativePath, fileName, isImage, markdown };
  }

  async saveAttachmentFromPath(
    noteRelativePath: string,
    sourcePath: string,
  ): Promise<SavedAttachment> {
    const fileName = sourcePath.split(/[\\/]/).pop() ?? "attachment";
    return this.saveAttachmentBytes(
      noteRelativePath,
      new Uint8Array([1, 2, 3]),
      fileName,
      null,
    );
  }

  async pickFolder(): Promise<string | null> {
    return this.pickQueue.shift() ?? null;
  }

  async pickFiles(): Promise<string[]> {
    return this.filePickQueue.shift() ?? [];
  }

  resolveAssetUrl(vaultPath: string, relativePath: string): string {
    return `asset://fake${vaultPath}/${relativePath}`;
  }
}
