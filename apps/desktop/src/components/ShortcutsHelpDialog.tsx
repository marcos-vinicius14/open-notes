import * as stylex from "@stylexjs/stylex";
import { tokens } from "../styles/tokens.stylex";
import { ModalDialog } from "./ModalDialog";

interface ShortcutsHelpDialogProps {
  open: boolean;
  onClose: () => void;
}

interface ShortcutRow {
  keys: string[];
  description: string;
}

const FILE_TREE_SHORTCUTS: ShortcutRow[] = [
  { keys: ["j", "↓"], description: "Move focus down" },
  { keys: ["k", "↑"], description: "Move focus up" },
  { keys: ["h", "←"], description: "Collapse folder or jump to parent" },
  { keys: ["l", "→"], description: "Expand folder or move to first child" },
  { keys: ["o", "Enter"], description: "Open Note or toggle folder" },
  { keys: ["a"], description: "New Note in focused folder" },
  { keys: ["A"], description: "New folder in focused folder" },
  { keys: ["r"], description: "Rename focused item" },
  { keys: ["m"], description: "Move focused item" },
  { keys: ["d"], description: "Delete focused item" },
];

const GLOBAL_SHORTCUTS: ShortcutRow[] = [
  { keys: ["Ctrl/Cmd + N"], description: "New Note at Vault root" },
  { keys: ["Ctrl/Cmd + S"], description: "Save Note now" },
  { keys: ["Ctrl/Cmd + E"], description: "Toggle Live Preview / Source mode" },
  { keys: ["Ctrl/Cmd + \\"], description: "Toggle sidebar" },
  { keys: ["?"], description: "Show Keyboard Shortcuts" },
  { keys: ["Esc"], description: "Cancel inline edit or close modal" },
];

const styles = stylex.create({
  section: {
    marginBottom: tokens.space4,
  },
  sectionLast: {
    marginBottom: 0,
  },
  heading: {
    margin: 0,
    marginBottom: tokens.space2,
    fontSize: "11.5px",
    fontWeight: 600,
    textTransform: "uppercase",
    letterSpacing: "0.05em",
    color: tokens.textMuted,
  },
  list: {
    margin: 0,
    padding: 0,
    listStyle: "none",
    display: "flex",
    flexDirection: "column",
    gap: "6px",
  },
  row: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space3,
    fontSize: "13px",
    color: tokens.textSecondary,
  },
  keys: {
    display: "inline-flex",
    alignItems: "center",
    gap: "4px",
    flexShrink: 0,
  },
  kbd: {
    display: "inline-block",
    paddingBlock: "2px",
    paddingInline: "6px",
    borderRadius: "4px",
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: tokens.bgSidebar,
    color: tokens.textPrimary,
    fontFamily: tokens.fontMono,
    fontSize: "11.5px",
    lineHeight: 1.3,
  },
});

function ShortcutList({ rows }: { rows: ShortcutRow[] }) {
  return (
    <ul {...stylex.props(styles.list)}>
      {rows.map((row) => (
        <li key={row.description} {...stylex.props(styles.row)}>
          <span>{row.description}</span>
          <span {...stylex.props(styles.keys)}>
            {row.keys.map((key) => (
              <kbd key={key} {...stylex.props(styles.kbd)}>
                {key}
              </kbd>
            ))}
          </span>
        </li>
      ))}
    </ul>
  );
}

export function ShortcutsHelpDialog({
  open,
  onClose,
}: ShortcutsHelpDialogProps) {
  return (
    <ModalDialog
      open={open}
      title="Keyboard Shortcuts"
      onClose={onClose}
      lightDismiss
    >
      <section {...stylex.props(styles.section)}>
        <h2 {...stylex.props(styles.heading)}>File Tree (Vim & Arrows)</h2>
        <ShortcutList rows={FILE_TREE_SHORTCUTS} />
      </section>

      <section {...stylex.props(styles.section, styles.sectionLast)}>
        <h2 {...stylex.props(styles.heading)}>Global & Editor</h2>
        <ShortcutList rows={GLOBAL_SHORTCUTS} />
      </section>
    </ModalDialog>
  );
}
