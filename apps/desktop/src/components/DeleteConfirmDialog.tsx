import * as stylex from "@stylexjs/stylex";
import { useEffect, useId, useRef, useState } from "react";
import { formatIpcError, isIpcError, type TreeEntry } from "../ipc";
import { tokens } from "../styles/tokens.stylex";
import { ModalDialog } from "./ModalDialog";

interface DeleteConfirmDialogProps {
  entry: TreeEntry | null;
  onClose: () => void;
  onConfirmDelete: (relativePath: string, permanent: boolean) => Promise<void>;
}

const styles = stylex.create({
  message: {
    margin: 0,
    fontSize: "13.5px",
    lineHeight: 1.5,
    color: tokens.textSecondary,
  },
  warning: {
    marginTop: tokens.space3,
    padding: tokens.space3,
    borderRadius: tokens.radiusSm,
    backgroundColor: tokens.bgError,
    color: tokens.textError,
    fontSize: "13px",
    lineHeight: 1.45,
  },
  actions: {
    marginTop: tokens.space4,
    display: "flex",
    alignItems: "center",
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
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  dangerButton: {
    borderColor: tokens.textError,
    backgroundColor: {
      default: tokens.textError,
      ":hover": "#912018",
    },
    color: tokens.textOnAccent,
  },
});

function countDescendants(entry: TreeEntry): number {
  if (entry.kind !== "folder") {
    return 0;
  }
  let total = entry.children.length;
  for (const child of entry.children) {
    total += countDescendants(child);
  }
  return total;
}

export function DeleteConfirmDialog({
  entry,
  onClose,
  onConfirmDelete,
}: DeleteConfirmDialogProps) {
  const [isDeleting, setIsDeleting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [trashUnavailable, setTrashUnavailable] = useState(false);
  const cancelRef = useRef<HTMLButtonElement | null>(null);
  const errorId = useId();

  useEffect(() => {
    if (entry) {
      setIsDeleting(false);
      setErrorMessage(null);
      setTrashUnavailable(false);
      cancelRef.current?.focus();
    }
  }, [entry]);

  if (!entry) {
    return null;
  }

  const isFolder = entry.kind === "folder";
  const descendantCount = countDescendants(entry);
  const title = isFolder
    ? `Delete folder "${entry.name}"?`
    : `Delete Note "${entry.name}"?`;

  const handleDelete = async (permanent: boolean) => {
    if (isDeleting) {
      return;
    }
    setIsDeleting(true);
    setErrorMessage(null);
    try {
      await onConfirmDelete(entry.relativePath, permanent);
      onClose();
    } catch (err) {
      if (!permanent && isIpcError(err) && err.code === "TRASH_UNAVAILABLE") {
        setTrashUnavailable(true);
        setErrorMessage(
          "Operating system Trash is unavailable. Nothing was deleted. You can permanently delete this item instead, which cannot be undone.",
        );
      } else {
        setErrorMessage(formatIpcError(err));
      }
    } finally {
      setIsDeleting(false);
    }
  };

  return (
    <ModalDialog open={true} title={title} onClose={onClose}>
      <p {...stylex.props(styles.message)}>
        {isFolder
          ? descendantCount > 0
            ? `This folder and all of its contents (${descendantCount} item${descendantCount === 1 ? "" : "s"}) will be moved to the operating system Trash.`
            : "This folder will be moved to the operating system Trash."
          : "This Note will be moved to the operating system Trash."}
      </p>

      {errorMessage && (
        <div id={errorId} role="alert" {...stylex.props(styles.warning)}>
          {errorMessage}
        </div>
      )}

      <div {...stylex.props(styles.actions)}>
        {trashUnavailable && (
          <button
            type="button"
            disabled={isDeleting}
            aria-describedby={errorId}
            onClick={() => void handleDelete(true)}
            {...stylex.props(styles.button, styles.dangerButton)}
          >
            {isDeleting ? "Deleting…" : "Delete permanently"}
          </button>
        )}
        <button
          ref={cancelRef}
          type="button"
          autoFocus
          disabled={isDeleting}
          onClick={onClose}
          {...stylex.props(styles.button)}
        >
          Cancel
        </button>
        {!trashUnavailable && (
          <button
            type="button"
            disabled={isDeleting}
            onClick={() => void handleDelete(false)}
            {...stylex.props(styles.button, styles.dangerButton)}
          >
            {isDeleting ? "Moving to Trash…" : "Move to Trash"}
          </button>
        )}
      </div>
    </ModalDialog>
  );
}
