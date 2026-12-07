import * as stylex from "@stylexjs/stylex";
import { FilePlus2 } from "lucide-react";
import { tokens } from "../styles/tokens.stylex";
import { OpenNotesMark } from "./OpenNotesMark";

interface EmptyEditorStateProps {
  vaultName: string;
  onNewNote: () => void;
}

const styles = stylex.create({
  container: {
    flex: 1,
    display: "flex",
    flexDirection: "column",
    alignItems: "center",
    justifyContent: "center",
    padding: tokens.space6,
    textAlign: "center",
    backgroundColor: tokens.bgApp,
    color: tokens.textPrimary,
  },
  markWrap: {
    marginBottom: tokens.space3,
    opacity: 0.9,
  },
  vaultLabel: {
    margin: 0,
    fontSize: "20px",
    fontWeight: 600,
    letterSpacing: "-0.015em",
    color: tokens.textPrimary,
  },
  subtitle: {
    marginTop: tokens.space2,
    marginBottom: tokens.space5,
    fontSize: "14px",
    color: tokens.textMuted,
    maxWidth: "360px",
    lineHeight: 1.5,
  },
  button: {
    display: "inline-flex",
    alignItems: "center",
    gap: tokens.space2,
    paddingBlock: tokens.space2,
    paddingInline: tokens.space4,
    borderRadius: tokens.radiusMd,
    borderWidth: 0,
    backgroundColor: {
      default: tokens.accent,
      ":hover": tokens.accentHover,
    },
    color: tokens.textOnAccent,
    fontSize: "14px",
    fontWeight: 500,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
});

export function EmptyEditorState({
  vaultName,
  onNewNote,
}: EmptyEditorStateProps) {
  return (
    <div {...stylex.props(styles.container)}>
      <div {...stylex.props(styles.markWrap)}>
        <OpenNotesMark size={36} />
      </div>
      <h2 {...stylex.props(styles.vaultLabel)}>{vaultName}</h2>
      <p {...stylex.props(styles.subtitle)}>
        Select a Note from the sidebar or create a new one to start writing.
      </p>
      <button
        type="button"
        onClick={onNewNote}
        {...stylex.props(styles.button)}
      >
        <FilePlus2 size={16} aria-hidden="true" />
        New Note
      </button>
    </div>
  );
}
