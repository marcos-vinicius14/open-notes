import * as stylex from "@stylexjs/stylex";
import { CircleHelp, Monitor, Moon, Settings, Sun } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  type EditorMode,
  MarkdownEditor,
  type MarkdownEditorHandle,
} from "../editor/MarkdownEditor";
import type {
  NoteDocument,
  RecentVault,
  SavedAttachment,
  TreeEntry,
  VaultSession,
} from "../ipc";
import type { ThemePreference } from "../state/useThemePreference";
import type { SaveStatus, SessionError } from "../state/useVaultSession";
import { tokens } from "../styles/tokens.stylex";
import { DeleteConfirmDialog } from "./DeleteConfirmDialog";
import { EditorHeader } from "./EditorHeader";
import { EmptyEditorState } from "./EmptyEditorState";
import { ErrorBanner } from "./ErrorBanner";
import { FileTree } from "./FileTree";
import { MoveEntryDialog } from "./MoveEntryDialog";
import { ShortcutsHelpDialog } from "./ShortcutsHelpDialog";
import { VaultSettingsDialog } from "./VaultSettingsDialog";
import { VaultSwitcher } from "./VaultSwitcher";

interface AppShellProps {
  vault: VaultSession;
  recentVaults: RecentVault[];
  activeNote: NoteDocument | null;
  saveStatus: SaveStatus;
  error: SessionError | null;
  themePreference: ThemePreference;
  onCycleTheme: () => void;
  onSelectNote: (relativePath: string) => void;
  onCreateNote: (
    name: string,
    parentRelativePath?: string | null,
  ) => Promise<boolean>;
  onCreateFolder: (
    name: string,
    parentRelativePath?: string | null,
  ) => Promise<string>;
  onRenameEntry: (relativePath: string, newName: string) => Promise<string>;
  onMoveEntry: (
    relativePath: string,
    destinationFolder: string | null,
  ) => Promise<string>;
  onDeleteEntry: (relativePath: string, permanent: boolean) => Promise<void>;
  onUpdateAttachmentsFolder: (folder: string) => Promise<void>;
  onSaveAttachmentBytes: (
    bytes: Uint8Array,
    suggestedName?: string | null,
    mimeType?: string | null,
  ) => Promise<SavedAttachment | null>;
  onAttachFilesWithPicker: () => Promise<SavedAttachment[]>;
  resolveAssetUrl: (vaultPath: string, relativePath: string) => string;
  onUpdateNoteContent: (content: string) => void;
  onSaveNow: () => Promise<boolean>;
  onSelectVault: (path: string) => void;
  onOpenVault: () => void;
  onCreateVault: () => void;
  onDismissError: () => void;
}

const styles = stylex.create({
  shell: {
    height: "100%",
    display: "flex",
    backgroundColor: tokens.bgApp,
    color: tokens.textPrimary,
    fontFamily: tokens.fontSans,
    overflow: "hidden",
  },
  sidebar: {
    width: tokens.sidebarWidth,
    flexShrink: 0,
    display: "flex",
    flexDirection: "column",
    backgroundColor: tokens.bgSidebar,
    borderRightWidth: "1px",
    borderRightStyle: "solid",
    borderRightColor: tokens.borderSubtle,
  },
  sidebarFooter: {
    padding: tokens.space2,
    borderTopWidth: "1px",
    borderTopStyle: "solid",
    borderTopColor: tokens.borderSubtle,
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space1,
  },
  footerActions: {
    display: "inline-flex",
    alignItems: "center",
    gap: "2px",
  },
  themeButton: {
    display: "inline-flex",
    alignItems: "center",
    gap: tokens.space2,
    paddingBlock: "5px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textSecondary,
    fontSize: "12.5px",
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  footerIconButton: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    width: "28px",
    height: "28px",
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textSecondary,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  main: {
    flex: 1,
    minWidth: 0,
    display: "flex",
    flexDirection: "column",
    overflow: "hidden",
  },
});

const THEME_LABELS: Record<ThemePreference, string> = {
  system: "System",
  light: "Light",
  dark: "Dark",
};

function isTypingContext(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  if (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    target.isContentEditable
  ) {
    return true;
  }
  return Boolean(target.closest(".cm-editor"));
}

export function AppShell({
  vault,
  recentVaults,
  activeNote,
  saveStatus,
  error,
  themePreference,
  onCycleTheme,
  onSelectNote,
  onCreateNote,
  onCreateFolder,
  onRenameEntry,
  onMoveEntry,
  onDeleteEntry,
  onUpdateAttachmentsFolder,
  onSaveAttachmentBytes,
  onAttachFilesWithPicker,
  resolveAssetUrl,
  onUpdateNoteContent,
  onSaveNow,
  onSelectVault,
  onOpenVault,
  onCreateVault,
  onDismissError,
}: AppShellProps) {
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [editorMode, setEditorMode] = useState<EditorMode>("livePreview");
  const [isCreatingNote, setIsCreatingNote] = useState(false);
  const [moveTarget, setMoveTarget] = useState<TreeEntry | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<TreeEntry | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);

  const editorRef = useRef<MarkdownEditorHandle | null>(null);

  useEffect(() => {
    setIsCreatingNote(false);
    setMoveTarget(null);
    setDeleteTarget(null);
    setSettingsOpen(false);
  }, [vault.info.path]);

  const startCreateNote = () => {
    setSidebarOpen(true);
    setIsCreatingNote(true);
  };

  const hasOpenModal =
    moveTarget !== null ||
    deleteTarget !== null ||
    settingsOpen ||
    shortcutsOpen;

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        event.key === "?" &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey &&
        !hasOpenModal &&
        !isTypingContext(event.target)
      ) {
        event.preventDefault();
        setShortcutsOpen(true);
        return;
      }

      if (!(event.ctrlKey || event.metaKey) || event.altKey) {
        return;
      }
      const key = event.key.toLowerCase();
      if (key === "s") {
        event.preventDefault();
        void onSaveNow();
      } else if (key === "\\") {
        event.preventDefault();
        setSidebarOpen((prev) => !prev);
      } else if (key === "e") {
        event.preventDefault();
        setEditorMode((prev) =>
          prev === "livePreview" ? "source" : "livePreview",
        );
      } else if (key === "n") {
        event.preventDefault();
        setSidebarOpen(true);
        setIsCreatingNote(true);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [hasOpenModal, onSaveNow]);

  const handleAttachFileClick = useCallback(async () => {
    const saved = await onAttachFilesWithPicker();
    if (saved.length > 0) {
      editorRef.current?.insertText(
        saved.map((item) => item.markdown).join("\n"),
      );
    }
  }, [onAttachFilesWithPicker]);

  const resolveVaultAssetUrl = useCallback(
    (relativePath: string) => resolveAssetUrl(vault.info.path, relativePath),
    [resolveAssetUrl, vault.info.path],
  );

  return (
    <div {...stylex.props(styles.shell)}>
      {sidebarOpen && (
        <aside aria-label="Vault sidebar" {...stylex.props(styles.sidebar)}>
          <VaultSwitcher
            activeVault={vault.info}
            recentVaults={recentVaults}
            onSelectVault={onSelectVault}
            onOpenVault={onOpenVault}
            onCreateVault={onCreateVault}
          />
          <FileTree
            key={vault.info.path}
            entries={vault.tree}
            activeNotePath={activeNote?.relativePath ?? null}
            onSelectNote={onSelectNote}
            isCreatingNote={isCreatingNote}
            onStartCreateNote={startCreateNote}
            onCancelCreateNote={() => setIsCreatingNote(false)}
            onCreateNote={onCreateNote}
            onCreateFolder={onCreateFolder}
            onRenameEntry={onRenameEntry}
            onRequestMoveEntry={setMoveTarget}
            onRequestDeleteEntry={setDeleteTarget}
          />
          <div {...stylex.props(styles.sidebarFooter)}>
            <button
              type="button"
              onClick={onCycleTheme}
              aria-label={`Theme: ${THEME_LABELS[themePreference]}`}
              {...stylex.props(styles.themeButton)}
            >
              {themePreference === "dark" ? (
                <Moon size={14} aria-hidden="true" />
              ) : themePreference === "light" ? (
                <Sun size={14} aria-hidden="true" />
              ) : (
                <Monitor size={14} aria-hidden="true" />
              )}
              <span>Theme: {THEME_LABELS[themePreference]}</span>
            </button>

            <div {...stylex.props(styles.footerActions)}>
              <button
                type="button"
                onClick={() => setSettingsOpen(true)}
                aria-label="Vault Settings"
                title="Vault Settings"
                {...stylex.props(styles.footerIconButton)}
              >
                <Settings size={15} aria-hidden="true" />
              </button>
              <button
                type="button"
                onClick={() => setShortcutsOpen(true)}
                aria-label="Keyboard Shortcuts"
                title="Keyboard Shortcuts (?)"
                {...stylex.props(styles.footerIconButton)}
              >
                <CircleHelp size={15} aria-hidden="true" />
              </button>
            </div>
          </div>
        </aside>
      )}

      <main {...stylex.props(styles.main)}>
        <EditorHeader
          activeNote={activeNote}
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => setSidebarOpen((prev) => !prev)}
          saveStatus={saveStatus}
          editorMode={editorMode}
          onChangeMode={setEditorMode}
          onAttachFile={() => void handleAttachFileClick()}
        />

        {error && (
          <ErrorBanner
            message={error.message}
            onRetry={error.canRetrySave ? () => void onSaveNow() : undefined}
            onDismiss={onDismissError}
          />
        )}

        {activeNote ? (
          <MarkdownEditor
            ref={editorRef}
            note={activeNote}
            mode={editorMode}
            onChange={onUpdateNoteContent}
            onAttachBytes={onSaveAttachmentBytes}
            resolveVaultAssetUrl={resolveVaultAssetUrl}
          />
        ) : (
          <EmptyEditorState
            vaultName={vault.info.name}
            onNewNote={startCreateNote}
          />
        )}
      </main>

      <MoveEntryDialog
        entry={moveTarget}
        tree={vault.tree}
        onClose={() => setMoveTarget(null)}
        onConfirmMove={async (relPath, dest) => {
          await onMoveEntry(relPath, dest);
        }}
      />

      <DeleteConfirmDialog
        entry={deleteTarget}
        onClose={() => setDeleteTarget(null)}
        onConfirmDelete={onDeleteEntry}
      />

      <VaultSettingsDialog
        open={settingsOpen}
        attachmentsFolder={vault.config.attachmentsFolder}
        onClose={() => setSettingsOpen(false)}
        onSaveAttachmentsFolder={onUpdateAttachmentsFolder}
      />

      <ShortcutsHelpDialog
        open={shortcutsOpen}
        onClose={() => setShortcutsOpen(false)}
      />

      {/* Architectural slot reserved for Ticket 05 collapsible right panel (Backlinks & tags). */}
    </div>
  );
}
