import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

/** Mirrors `open_notes_core::vault::VaultInfo` (serde camelCase). */
export interface VaultInfo {
  name: string;
  path: string;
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
  createNote(name: string): Promise<CreateNoteResult>;
  pickFolder(title: string): Promise<string | null>;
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
  createNote: (name: string) =>
    invoke<CreateNoteResult>("create_note", { name }),
  pickFolder: async (title: string) => {
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },
};
