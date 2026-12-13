import { useCallback, useEffect, useRef, useState } from "react";
import {
  formatIpcError,
  type NoteDocument,
  type RecentVault,
  type SavedAttachment,
  type VaultClient,
  type VaultSession,
} from "../ipc";

export type SaveStatus = "saved" | "unsaved" | "saving" | "error";

export interface SessionError {
  message: string;
  canRetrySave: boolean;
}

const AUTOSAVE_DEBOUNCE_MS = 500;

function isAffectedPath(activePath: string, targetPath: string): boolean {
  return activePath === targetPath || activePath.startsWith(`${targetPath}/`);
}

function remapPath(
  activePath: string,
  oldTargetPath: string,
  newTargetPath: string,
): string {
  if (activePath === oldTargetPath) {
    return newTargetPath;
  }
  return `${newTargetPath}${activePath.slice(oldTargetPath.length)}`;
}

function stemFromPath(relativePath: string): string {
  const fileName = relativePath.split("/").pop() ?? relativePath;
  return fileName.toLowerCase().endsWith(".md")
    ? fileName.slice(0, -3)
    : fileName;
}

export function useVaultSession(client: VaultClient) {
  const [isLoadingStartup, setIsLoadingStartup] = useState(true);
  const [vault, setVault] = useState<VaultSession | null>(null);
  const [recentVaults, setRecentVaults] = useState<RecentVault[]>([]);
  const [activeNote, setActiveNote] = useState<NoteDocument | null>(null);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("saved");
  const [error, setError] = useState<SessionError | null>(null);

  const pendingEditRef = useRef<{
    relativePath: string;
    content: string;
  } | null>(null);
  const saveTimerRef = useRef<number | null>(null);
  const inFlightSaveRef = useRef<Promise<boolean> | null>(null);
  const saveStatusRef = useRef<SaveStatus>("saved");
  const activeNoteRef = useRef<NoteDocument | null>(null);
  const selectRequestIdRef = useRef(0);

  activeNoteRef.current = activeNote;

  const updateSaveStatus = useCallback((next: SaveStatus) => {
    if (saveStatusRef.current !== next) {
      saveStatusRef.current = next;
      setSaveStatus(next);
    }
  }, []);

  const clearSaveTimer = useCallback(() => {
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
  }, []);

  const flushPendingSave = useCallback(async (): Promise<boolean> => {
    clearSaveTimer();

    if (inFlightSaveRef.current) {
      const priorOk = await inFlightSaveRef.current;
      if (!priorOk) {
        return false;
      }
    }

    if (!pendingEditRef.current) {
      return true;
    }

    const runSave = async (): Promise<boolean> => {
      updateSaveStatus("saving");
      try {
        while (pendingEditRef.current) {
          const snapshot = pendingEditRef.current;
          await client.writeNote(snapshot.relativePath, snapshot.content);
          const latestPending = pendingEditRef.current;
          if (
            !latestPending ||
            (latestPending.relativePath === snapshot.relativePath &&
              latestPending.content === snapshot.content)
          ) {
            pendingEditRef.current = null;
            setActiveNote((current) =>
              current && current.relativePath === snapshot.relativePath
                ? { ...current, content: snapshot.content }
                : current,
            );
            updateSaveStatus("saved");
            setError((current) => (current?.canRetrySave ? null : current));
            return true;
          }
          // Newer edits arrived while the write was in flight; loop and flush them next.
        }
        return true;
      } catch (err) {
        updateSaveStatus("error");
        setError({
          message: formatIpcError(err),
          canRetrySave: true,
        });
        return false;
      } finally {
        inFlightSaveRef.current = null;
      }
    };

    const promise = runSave();
    inFlightSaveRef.current = promise;
    return promise;
  }, [clearSaveTimer, client, updateSaveStatus]);

  useEffect(() => {
    let cancelled = false;
    setIsLoadingStartup(true);

    client
      .getStartupState()
      .then((startup) => {
        if (cancelled) {
          return;
        }
        setVault(startup.activeVault);
        setRecentVaults(startup.recentVaults);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) {
          return;
        }
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
      })
      .finally(() => {
        if (!cancelled) {
          setIsLoadingStartup(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [client]);

  useEffect(() => {
    const handleBeforeUnload = (event: BeforeUnloadEvent) => {
      if (pendingEditRef.current) {
        event.preventDefault();
        event.returnValue = "";
        void flushPendingSave();
      }
    };
    window.addEventListener("beforeunload", handleBeforeUnload);
    return () => {
      window.removeEventListener("beforeunload", handleBeforeUnload);
    };
  }, [flushPendingSave]);

  useEffect(() => {
    return () => {
      clearSaveTimer();
      const pending = pendingEditRef.current;
      if (pending) {
        void client
          .writeNote(pending.relativePath, pending.content)
          .catch(() => {});
      }
    };
  }, [clearSaveTimer, client]);

  const updateNoteContent = useCallback(
    (nextContent: string) => {
      const current = activeNoteRef.current;
      if (!current) {
        return;
      }
      pendingEditRef.current = {
        relativePath: current.relativePath,
        content: nextContent,
      };
      updateSaveStatus("unsaved");
      clearSaveTimer();
      saveTimerRef.current = window.setTimeout(() => {
        saveTimerRef.current = null;
        void flushPendingSave();
      }, AUTOSAVE_DEBOUNCE_MS);
    },
    [clearSaveTimer, flushPendingSave, updateSaveStatus],
  );

  const selectNote = useCallback(
    async (relativePath: string) => {
      if (activeNoteRef.current?.relativePath === relativePath) {
        return;
      }
      const requestId = ++selectRequestIdRef.current;
      const flushed = await flushPendingSave();
      if (!flushed || requestId !== selectRequestIdRef.current) {
        return;
      }
      try {
        const doc = await client.readNote(relativePath);
        if (requestId !== selectRequestIdRef.current) {
          return;
        }
        setActiveNote(doc);
        updateSaveStatus("saved");
        setError(null);
      } catch (err) {
        if (requestId !== selectRequestIdRef.current) {
          return;
        }
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
      }
    },
    [client, flushPendingSave, updateSaveStatus],
  );

  const openVault = useCallback(
    async (path: string) => {
      const flushed = await flushPendingSave();
      if (!flushed) {
        return;
      }
      try {
        const result = await client.openVault(path);
        setVault(result.vault);
        setRecentVaults(result.recentVaults);
        setActiveNote(null);
        updateSaveStatus("saved");
        setError(null);
      } catch (err) {
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
      }
    },
    [client, flushPendingSave, updateSaveStatus],
  );

  const createVault = useCallback(
    async (path: string) => {
      const flushed = await flushPendingSave();
      if (!flushed) {
        return;
      }
      try {
        const result = await client.createVault(path);
        setVault(result.vault);
        setRecentVaults(result.recentVaults);
        setActiveNote(null);
        updateSaveStatus("saved");
        setError(null);
      } catch (err) {
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
      }
    },
    [client, flushPendingSave, updateSaveStatus],
  );

  const openVaultWithPicker = useCallback(async () => {
    try {
      const picked = await client.pickFolder("Open Vault");
      if (picked) {
        await openVault(picked);
      }
    } catch (err) {
      setError({
        message: formatIpcError(err),
        canRetrySave: false,
      });
    }
  }, [client, openVault]);

  const createVaultWithPicker = useCallback(async () => {
    try {
      const picked = await client.pickFolder("Create Vault");
      if (picked) {
        await createVault(picked);
      }
    } catch (err) {
      setError({
        message: formatIpcError(err),
        canRetrySave: false,
      });
    }
  }, [client, createVault]);

  const removeRecentVault = useCallback(
    async (path: string) => {
      try {
        const updated = await client.removeRecentVault(path);
        setRecentVaults(updated);
      } catch (err) {
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
      }
    },
    [client],
  );

  const createNote = useCallback(
    async (
      name: string,
      parentRelativePath?: string | null,
    ): Promise<boolean> => {
      const flushed = await flushPendingSave();
      if (!flushed) {
        return false;
      }
      const result = await client.createNote(name, parentRelativePath);
      setVault((current) =>
        current ? { ...current, tree: result.tree } : current,
      );
      setActiveNote(result.note);
      updateSaveStatus("saved");
      setError(null);
      return true;
    },
    [client, flushPendingSave, updateSaveStatus],
  );

  const createFolder = useCallback(
    async (
      name: string,
      parentRelativePath?: string | null,
    ): Promise<string> => {
      const result = await client.createFolder(name, parentRelativePath);
      setVault((current) =>
        current ? { ...current, tree: result.tree } : current,
      );
      setError(null);
      return result.entry.relativePath;
    },
    [client],
  );

  const renameEntry = useCallback(
    async (relativePath: string, newName: string): Promise<string> => {
      const currentActive = activeNoteRef.current;
      const affectsActive =
        currentActive !== null &&
        isAffectedPath(currentActive.relativePath, relativePath);
      if (affectsActive) {
        const flushed = await flushPendingSave();
        if (!flushed) {
          throw new Error("Could not save pending changes before renaming.");
        }
      }

      const result = await client.renameEntry(relativePath, newName);
      setVault((current) =>
        current ? { ...current, tree: result.tree } : current,
      );
      if (affectsActive) {
        setActiveNote((current) => {
          if (!current || !isAffectedPath(current.relativePath, relativePath)) {
            return current;
          }
          const nextPath = remapPath(
            current.relativePath,
            relativePath,
            result.entry.relativePath,
          );
          return {
            ...current,
            relativePath: nextPath,
            name: stemFromPath(nextPath),
          };
        });
      }
      setError(null);
      return result.entry.relativePath;
    },
    [client, flushPendingSave],
  );

  const moveEntry = useCallback(
    async (
      relativePath: string,
      destinationFolder: string | null,
    ): Promise<string> => {
      const currentActive = activeNoteRef.current;
      const affectsActive =
        currentActive !== null &&
        isAffectedPath(currentActive.relativePath, relativePath);
      if (affectsActive) {
        const flushed = await flushPendingSave();
        if (!flushed) {
          throw new Error("Could not save pending changes before moving.");
        }
      }

      const result = await client.moveEntry(relativePath, destinationFolder);
      setVault((current) =>
        current ? { ...current, tree: result.tree } : current,
      );
      if (affectsActive) {
        setActiveNote((current) => {
          if (!current || !isAffectedPath(current.relativePath, relativePath)) {
            return current;
          }
          const nextPath = remapPath(
            current.relativePath,
            relativePath,
            result.entry.relativePath,
          );
          return {
            ...current,
            relativePath: nextPath,
            name: stemFromPath(nextPath),
          };
        });
      }
      setError(null);
      return result.entry.relativePath;
    },
    [client, flushPendingSave],
  );

  const deleteEntry = useCallback(
    async (relativePath: string, permanent = false): Promise<void> => {
      const currentActive = activeNoteRef.current;
      const affectsActive =
        currentActive !== null &&
        isAffectedPath(currentActive.relativePath, relativePath);

      if (affectsActive) {
        clearSaveTimer();
        pendingEditRef.current = null;
      }

      const updatedTree = await client.deleteEntry(relativePath, permanent);
      setVault((current) =>
        current ? { ...current, tree: updatedTree } : current,
      );
      if (affectsActive) {
        setActiveNote(null);
        updateSaveStatus("saved");
      }
      setError(null);
    },
    [clearSaveTimer, client, updateSaveStatus],
  );

  const updateAttachmentsFolder = useCallback(
    async (attachmentsFolder: string): Promise<void> => {
      const result = await client.updateVaultConfig(attachmentsFolder);
      setVault((current) =>
        current
          ? { ...current, config: result.config, tree: result.tree }
          : current,
      );
      setError(null);
    },
    [client],
  );

  const saveAttachmentBytes = useCallback(
    async (
      bytes: Uint8Array,
      suggestedName?: string | null,
      mimeType?: string | null,
    ): Promise<SavedAttachment | null> => {
      const current = activeNoteRef.current;
      if (!current) {
        return null;
      }
      try {
        const saved = await client.saveAttachmentBytes(
          current.relativePath,
          bytes,
          suggestedName,
          mimeType,
        );
        setError(null);
        return saved;
      } catch (err) {
        setError({
          message: formatIpcError(err),
          canRetrySave: false,
        });
        return null;
      }
    },
    [client],
  );

  const attachFilesWithPicker = useCallback(async (): Promise<
    SavedAttachment[]
  > => {
    const current = activeNoteRef.current;
    if (!current) {
      return [];
    }
    try {
      const paths = await client.pickFiles("Attach file");
      const results: SavedAttachment[] = [];
      for (const sourcePath of paths) {
        const saved = await client.saveAttachmentFromPath(
          current.relativePath,
          sourcePath,
        );
        results.push(saved);
      }
      setError(null);
      return results;
    } catch (err) {
      setError({
        message: formatIpcError(err),
        canRetrySave: false,
      });
      return [];
    }
  }, [client]);

  const resolveAssetUrl = useCallback(
    (vaultPath: string, relativePath: string) =>
      client.resolveAssetUrl(vaultPath, relativePath),
    [client],
  );

  const dismissError = useCallback(() => {
    setError(null);
  }, []);

  return {
    isLoadingStartup,
    vault,
    recentVaults,
    activeNote,
    saveStatus,
    error,
    saveNow: flushPendingSave,
    updateNoteContent,
    selectNote,
    openVault,
    createVault,
    openVaultWithPicker,
    createVaultWithPicker,
    removeRecentVault,
    createNote,
    createFolder,
    renameEntry,
    moveEntry,
    deleteEntry,
    updateAttachmentsFolder,
    saveAttachmentBytes,
    attachFilesWithPicker,
    resolveAssetUrl,
    dismissError,
  };
}
