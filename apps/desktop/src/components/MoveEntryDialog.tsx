import * as stylex from "@stylexjs/stylex";
import { Folder } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatIpcError, type TreeEntry } from "../ipc";
import { tokens } from "../styles/tokens.stylex";
import { ModalDialog } from "./ModalDialog";

interface MoveEntryDialogProps {
  entry: TreeEntry | null;
  tree: TreeEntry[];
  onClose: () => void;
  onConfirmMove: (
    relativePath: string,
    destinationFolder: string | null,
  ) => Promise<void>;
}

interface DestinationOption {
  label: string;
  path: string | null;
}

const styles = stylex.create({
  subtitle: {
    margin: 0,
    marginBottom: tokens.space3,
    fontSize: "13px",
    color: tokens.textSecondary,
  },
  list: {
    display: "flex",
    flexDirection: "column",
    gap: "4px",
    maxHeight: "260px",
    overflowY: "auto",
  },
  option: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space2,
    width: "100%",
    paddingBlock: "7px",
    paddingInline: tokens.space3,
    borderRadius: tokens.radiusSm,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderSubtle,
    backgroundColor: {
      default: tokens.bgSurface,
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "13px",
    textAlign: "left",
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  optionSelected: {
    borderColor: tokens.accent,
    backgroundColor: tokens.accentSubtle,
    fontWeight: 500,
  },
  empty: {
    margin: 0,
    fontSize: "13px",
    color: tokens.textMuted,
  },
  error: {
    marginTop: tokens.space3,
    fontSize: "12.5px",
    color: tokens.textError,
  },
  actions: {
    marginTop: tokens.space4,
    display: "flex",
    justifyContent: "flex-end",
    gap: tokens.space2,
  },
  button: {
    paddingBlock: "6px",
    paddingInline: tokens.space3,
    borderRadius: tokens.radiusSm,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: {
      default: tokens.bgSurface,
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "13px",
    fontWeight: 500,
    cursor: "pointer",
  },
  primaryButton: {
    borderColor: tokens.accent,
    backgroundColor: {
      default: tokens.accent,
      ":hover": tokens.accentHover,
    },
    color: tokens.textOnAccent,
  },
});

function collectFolderPaths(entries: TreeEntry[]): string[] {
  const paths: string[] = [];
  for (const item of entries) {
    if (item.kind === "folder") {
      paths.push(item.relativePath);
      paths.push(...collectFolderPaths(item.children));
    }
  }
  return paths;
}

function parentFolderOf(relativePath: string): string | null {
  const idx = relativePath.lastIndexOf("/");
  return idx === -1 ? null : relativePath.slice(0, idx);
}

export function MoveEntryDialog({
  entry,
  tree,
  onClose,
  onConfirmMove,
}: MoveEntryDialogProps) {
  const [selectedDest, setSelectedDest] = useState<string | null>(null);
  const [isMoving, setIsMoving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const options = useMemo<DestinationOption[]>(() => {
    if (!entry) {
      return [];
    }
    const currentParent = parentFolderOf(entry.relativePath);
    const allFolders = collectFolderPaths(tree);
    const valid: DestinationOption[] = [];

    if (currentParent !== null) {
      valid.push({ label: "Vault root (/)", path: null });
    }

    for (const folderPath of allFolders) {
      if (folderPath === currentParent) {
        continue;
      }
      if (
        entry.kind === "folder" &&
        (folderPath === entry.relativePath ||
          folderPath.startsWith(`${entry.relativePath}/`))
      ) {
        continue;
      }
      valid.push({ label: folderPath, path: folderPath });
    }

    return valid;
  }, [entry, tree]);

  useEffect(() => {
    if (entry) {
      setSelectedDest(options[0]?.path ?? null);
      setIsMoving(false);
      setError(null);
    }
  }, [entry, options]);

  if (!entry) {
    return null;
  }

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isMoving || options.length === 0) {
      return;
    }
    setIsMoving(true);
    setError(null);
    try {
      await onConfirmMove(entry.relativePath, selectedDest);
      onClose();
    } catch (err) {
      setError(formatIpcError(err));
    } finally {
      setIsMoving(false);
    }
  };

  return (
    <ModalDialog
      open={true}
      title={`Move "${entry.name}"`}
      onClose={onClose}
      lightDismiss
    >
      <form onSubmit={(e) => void handleSubmit(e)}>
        <p {...stylex.props(styles.subtitle)}>Choose a destination folder:</p>

        {options.length === 0 ? (
          <p {...stylex.props(styles.empty)}>
            No other folders available in this Vault.
          </p>
        ) : (
          <div
            role="radiogroup"
            aria-label="Destination folder"
            {...stylex.props(styles.list)}
          >
            {options.map((opt, index) => {
              const isSelected = selectedDest === opt.path;
              return (
                <button
                  key={opt.path ?? "__root__"}
                  type="button"
                  role="radio"
                  aria-checked={isSelected}
                  autoFocus={index === 0}
                  onClick={() => setSelectedDest(opt.path)}
                  {...stylex.props(
                    styles.option,
                    isSelected && styles.optionSelected,
                  )}
                >
                  <Folder size={14} aria-hidden="true" />
                  <span>{opt.label}</span>
                </button>
              );
            })}
          </div>
        )}

        {error && (
          <div role="alert" {...stylex.props(styles.error)}>
            {error}
          </div>
        )}

        <div {...stylex.props(styles.actions)}>
          <button
            type="button"
            disabled={isMoving}
            onClick={onClose}
            {...stylex.props(styles.button)}
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={isMoving || options.length === 0}
            {...stylex.props(styles.button, styles.primaryButton)}
          >
            {isMoving ? "Moving…" : "Move here"}
          </button>
        </div>
      </form>
    </ModalDialog>
  );
}
