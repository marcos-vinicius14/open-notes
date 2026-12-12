import * as stylex from "@stylexjs/stylex";
import { PanelLeft, Paperclip } from "lucide-react";
import type { EditorMode } from "../editor/MarkdownEditor";
import type { NoteDocument } from "../ipc";
import type { SaveStatus } from "../state/useVaultSession";
import { tokens } from "../styles/tokens.stylex";

interface EditorHeaderProps {
  activeNote: NoteDocument | null;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  saveStatus: SaveStatus;
  editorMode: EditorMode;
  onChangeMode: (mode: EditorMode) => void;
  onAttachFile?: () => void;
}

const styles = stylex.create({
  header: {
    height: tokens.headerHeight,
    flexShrink: 0,
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space3,
    paddingInline: tokens.space3,
    borderBottomWidth: "1px",
    borderBottomStyle: "solid",
    borderBottomColor: tokens.borderSubtle,
    backgroundColor: tokens.bgApp,
  },
  left: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space2,
    minWidth: 0,
    flex: 1,
  },
  iconButton: {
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
    flexShrink: 0,
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  breadcrumb: {
    fontSize: "13px",
    fontWeight: 500,
    color: tokens.textPrimary,
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
  },
  right: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space3,
    flexShrink: 0,
  },
  status: {
    display: "inline-flex",
    alignItems: "center",
    gap: "6px",
    fontSize: "12px",
    color: tokens.textMuted,
  },
  statusDot: {
    width: "6px",
    height: "6px",
    borderRadius: "50%",
    backgroundColor: tokens.sun,
    flexShrink: 0,
  },
  statusDotSaved: {
    backgroundColor: tokens.leaf,
  },
  statusDotError: {
    backgroundColor: tokens.textError,
  },
  statusError: {
    color: tokens.textError,
    fontWeight: 500,
  },
  segmented: {
    display: "inline-flex",
    alignItems: "center",
    padding: "2px",
    borderRadius: tokens.radiusSm,
    backgroundColor: tokens.bgSidebar,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderSubtle,
  },
  segmentButton: {
    paddingBlock: "3px",
    paddingInline: tokens.space2,
    borderRadius: "3px",
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textSecondary,
    fontSize: "12px",
    fontWeight: 500,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  segmentButtonActive: {
    backgroundColor: tokens.bgSurface,
    color: tokens.textPrimary,
  },
});

const STATUS_LABELS: Record<SaveStatus, string> = {
  saved: "Saved",
  unsaved: "Unsaved",
  saving: "Saving…",
  error: "Save failed",
};

function formatBreadcrumb(note: NoteDocument): string {
  const withoutExt = note.relativePath.toLowerCase().endsWith(".md")
    ? note.relativePath.slice(0, -3)
    : note.relativePath;
  return withoutExt.split("/").join(" / ");
}

export function EditorHeader({
  activeNote,
  sidebarOpen,
  onToggleSidebar,
  saveStatus,
  editorMode,
  onChangeMode,
  onAttachFile,
}: EditorHeaderProps) {
  return (
    <header {...stylex.props(styles.header)}>
      <div {...stylex.props(styles.left)}>
        <button
          type="button"
          onClick={onToggleSidebar}
          aria-label={sidebarOpen ? "Collapse sidebar" : "Expand sidebar"}
          aria-expanded={sidebarOpen}
          title={
            sidebarOpen
              ? "Collapse sidebar (Ctrl+\\)"
              : "Expand sidebar (Ctrl+\\)"
          }
          {...stylex.props(styles.iconButton)}
        >
          <PanelLeft size={16} aria-hidden="true" />
        </button>
        {activeNote && (
          <span {...stylex.props(styles.breadcrumb)}>
            {formatBreadcrumb(activeNote)}
          </span>
        )}
      </div>

      {activeNote && (
        <div {...stylex.props(styles.right)}>
          {onAttachFile && (
            <button
              type="button"
              onClick={onAttachFile}
              aria-label="Attach file"
              title="Attach file"
              {...stylex.props(styles.iconButton)}
            >
              <Paperclip size={15} aria-hidden="true" />
            </button>
          )}
          <span
            aria-live="polite"
            {...stylex.props(
              styles.status,
              saveStatus === "error" && styles.statusError,
            )}
          >
            <span
              aria-hidden="true"
              {...stylex.props(
                styles.statusDot,
                saveStatus === "saved" && styles.statusDotSaved,
                saveStatus === "error" && styles.statusDotError,
              )}
            />
            {STATUS_LABELS[saveStatus]}
          </span>

          <div
            role="group"
            aria-label="Editor mode"
            {...stylex.props(styles.segmented)}
          >
            <button
              type="button"
              aria-pressed={editorMode === "livePreview"}
              onClick={() => onChangeMode("livePreview")}
              {...stylex.props(
                styles.segmentButton,
                editorMode === "livePreview" && styles.segmentButtonActive,
              )}
            >
              Live Preview
            </button>
            <button
              type="button"
              aria-pressed={editorMode === "source"}
              onClick={() => onChangeMode("source")}
              {...stylex.props(
                styles.segmentButton,
                editorMode === "source" && styles.segmentButtonActive,
              )}
            >
              Source
            </button>
          </div>
        </div>
      )}
    </header>
  );
}
