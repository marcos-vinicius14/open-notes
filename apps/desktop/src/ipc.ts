import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

/** Mirrors `open_notes_core::vault::VaultInfo` (serde camelCase). */
export interface VaultInfo {
  name: string;
  path: string;
}

/** Mirrors `open_notes_core::vault::VaultConfig` (serde camelCase). */
export interface VaultConfig {
  schemaVersion: number;
  attachmentsFolder: string;
}

/** Mirrors `open_notes_core::vault::EntryKind` (serde camelCase). */
export type EntryKind = "folder" | "note";

/** Mirrors `open_notes_core::vault::EntryLocation` (serde camelCase). */
export interface EntryLocation {
  kind: EntryKind;
  relativePath: string;
  name: string;
}

/** Mirrors `open_notes_core::vault::TreeEntry` (serde tagged camelCase). */
export type TreeEntry =
  | {
      kind: "folder";
      name: string;
      relativePath: string;
      children: TreeEntry[];
    }
  | {
      kind: "note";
      name: string;
      relativePath: string;
    };

/** Mirrors `open_notes_core::vault::NoteDocument` (serde camelCase). */
export interface NoteDocument {
  relativePath: string;
  name: string;
  content: string;
}

/** Mirrors `open_notes_core::attachment::SavedAttachment` (serde camelCase). */
export interface SavedAttachment {
  relativePath: string;
  fileName: string;
  isImage: boolean;
  markdown: string;
}

/** Mirrors `open_notes_core::recent::RecentVault` (serde camelCase). */
export interface RecentVault {
  path: string;
  name: string;
  lastOpenedMs: number;
  exists: boolean;
}

/** Mirrors `open_notes_desktop_lib::VaultSession` (serde camelCase). */
export interface VaultSession {
  info: VaultInfo;
  config: VaultConfig;
  tree: TreeEntry[];
}

/** Mirrors `open_notes_desktop_lib::StartupState` (serde camelCase). */
export interface StartupState {
  activeVault: VaultSession | null;
  recentVaults: RecentVault[];
}

/** Mirrors `open_notes_desktop_lib::VaultSwitchResult` (serde camelCase). */
export interface VaultSwitchResult {
  vault: VaultSession;
  recentVaults: RecentVault[];
}

/** Mirrors `open_notes_desktop_lib::CreateNoteResult` (serde camelCase). */
export interface CreateNoteResult {
  note: NoteDocument;
  tree: TreeEntry[];
}

/** Mirrors `open_notes_desktop_lib::EntryMutationResult` (serde camelCase). */
export interface EntryMutationResult {
  entry: EntryLocation;
  tree: TreeEntry[];
}

/** Mirrors `open_notes_desktop_lib::VaultConfigResult` (serde camelCase). */
export interface VaultConfigResult {
  config: VaultConfig;
  tree: TreeEntry[];
}

/** Mirrors `open_notes_core::error::ErrorPayload` (serde camelCase). */
export interface IpcError {
  code: string;
  message: string;
}

export function isIpcError(err: unknown): err is IpcError {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    typeof (err as { code: unknown }).code === "string" &&
    typeof (err as { message: unknown }).message === "string"
  );
}

export function formatIpcError(err: unknown): string {
  if (isIpcError(err)) {
    return err.message;
  }
  if (err instanceof Error) {
    return err.message;
  }
  if (typeof err === "string") {
    return err;
  }
  return "An unexpected error occurred.";
}

export interface VaultClient {
  getStartupState(): Promise<StartupState>;
  openVault(path: string): Promise<VaultSwitchResult>;
  createVault(path: string): Promise<VaultSwitchResult>;
  removeRecentVault(path: string): Promise<RecentVault[]>;
  listVaultTree(): Promise<TreeEntry[]>;
  readNote(relativePath: string): Promise<NoteDocument>;
  writeNote(relativePath: string, content: string): Promise<void>;
  createNote(
    name: string,
    parentRelativePath?: string | null,
  ): Promise<CreateNoteResult>;
  createFolder(
    name: string,
    parentRelativePath?: string | null,
  ): Promise<EntryMutationResult>;
  renameEntry(
    relativePath: string,
    newName: string,
  ): Promise<EntryMutationResult>;
  moveEntry(
    relativePath: string,
    destinationFolder: string | null,
  ): Promise<EntryMutationResult>;
  deleteEntry(relativePath: string, permanent?: boolean): Promise<TreeEntry[]>;
  updateVaultConfig(attachmentsFolder: string): Promise<VaultConfigResult>;
  saveAttachmentBytes(
    noteRelativePath: string,
    bytes: Uint8Array,
    suggestedName?: string | null,
    mimeType?: string | null,
  ): Promise<SavedAttachment>;
  saveAttachmentFromPath(
    noteRelativePath: string,
    sourcePath: string,
  ): Promise<SavedAttachment>;
  pickFolder(title: string): Promise<string | null>;
  pickFiles(title: string): Promise<string[]>;
  resolveAssetUrl(vaultPath: string, relativePath: string): string;
}

interface E2EDialogQueue {
  folders?: Array<string | null>;
  files?: Array<string[]>;
}

function getE2EDialogQueue(): E2EDialogQueue | undefined {
  return (window as Window & { __OPEN_NOTES_E2E_DIALOG__?: E2EDialogQueue })
    .__OPEN_NOTES_E2E_DIALOG__;
}

function joinAssetPath(vaultPath: string, relativePath: string): string {
  const base = vaultPath.replace(/[\\/]+$/, "");
  const cleanRel = relativePath.replace(/^\/+/, "");
  return `${base}/${cleanRel}`;
}

export const tauriVaultClient: VaultClient = {
  getStartupState: () => invoke<StartupState>("get_startup_state"),
  openVault: (path: string) =>
    invoke<VaultSwitchResult>("open_vault", { path }),
  createVault: (path: string) =>
    invoke<VaultSwitchResult>("create_vault", { path }),
  removeRecentVault: (path: string) =>
    invoke<RecentVault[]>("remove_recent_vault", { path }),
  listVaultTree: () => invoke<TreeEntry[]>("list_vault_tree"),
  readNote: (relativePath: string) =>
    invoke<NoteDocument>("read_note", { relativePath }),
  writeNote: (relativePath: string, content: string) =>
    invoke<void>("write_note", { relativePath, content }),
  createNote: (name: string, parentRelativePath?: string | null) =>
    invoke<CreateNoteResult>("create_note", {
      name,
      parentRelativePath: parentRelativePath ?? null,
    }),
  createFolder: (name: string, parentRelativePath?: string | null) =>
    invoke<EntryMutationResult>("create_folder", {
      name,
      parentRelativePath: parentRelativePath ?? null,
    }),
  renameEntry: (relativePath: string, newName: string) =>
    invoke<EntryMutationResult>("rename_entry", { relativePath, newName }),
  moveEntry: (relativePath: string, destinationFolder: string | null) =>
    invoke<EntryMutationResult>("move_entry", {
      relativePath,
      destinationFolder,
    }),
  deleteEntry: (relativePath: string, permanent?: boolean) =>
    invoke<TreeEntry[]>("delete_entry", {
      relativePath,
      permanent: permanent ?? false,
    }),
  updateVaultConfig: (attachmentsFolder: string) =>
    invoke<VaultConfigResult>("update_vault_config", { attachmentsFolder }),
  saveAttachmentBytes: (
    noteRelativePath: string,
    bytes: Uint8Array,
    suggestedName?: string | null,
    mimeType?: string | null,
  ) =>
    invoke<SavedAttachment>("save_attachment_bytes", {
      noteRelativePath,
      bytes: Array.from(bytes),
      suggestedName: suggestedName ?? null,
      mimeType: mimeType ?? null,
    }),
  saveAttachmentFromPath: (noteRelativePath: string, sourcePath: string) =>
    invoke<SavedAttachment>("save_attachment_from_path", {
      noteRelativePath,
      sourcePath,
    }),
  pickFolder: async (title: string) => {
    if (import.meta.env.VITE_E2E_MODE === "1") {
      const folders = getE2EDialogQueue()?.folders;
      if (folders && folders.length > 0) {
        return folders.shift() ?? null;
      }
    }
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },
  pickFiles: async (title: string) => {
    if (import.meta.env.VITE_E2E_MODE === "1") {
      const files = getE2EDialogQueue()?.files;
      if (files && files.length > 0) {
        return files.shift() ?? [];
      }
    }
    const selected = await open({
      directory: false,
      multiple: true,
      title,
    });
    if (Array.isArray(selected)) {
      return selected.filter(
        (item): item is string => typeof item === "string",
      );
    }
    return typeof selected === "string" ? [selected] : [];
  },
  resolveAssetUrl: (vaultPath: string, relativePath: string) =>
    convertFileSrc(joinAssetPath(vaultPath, relativePath)),
};
