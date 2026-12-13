import * as stylex from "@stylexjs/stylex";
import { X } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import { tokens } from "../styles/tokens.stylex";

interface ModalDialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  lightDismiss?: boolean;
  children: React.ReactNode;
}

const styles = stylex.create({
  dialog: {
    padding: 0,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    borderRadius: tokens.radiusMd,
    backgroundColor: tokens.bgSurface,
    color: tokens.textPrimary,
    fontFamily: tokens.fontSans,
    maxWidth: "460px",
    width: "calc(100vw - 32px)",
    maxHeight: "calc(100vh - 48px)",
    boxShadow: "0 16px 40px rgba(24, 18, 14, 0.22)",
    margin: "auto",
  },
  header: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space2,
    paddingBlock: tokens.space3,
    paddingInline: tokens.space4,
    borderBottomWidth: "1px",
    borderBottomStyle: "solid",
    borderBottomColor: tokens.borderSubtle,
  },
  title: {
    margin: 0,
    fontSize: "15px",
    fontWeight: 600,
    color: tokens.textPrimary,
  },
  closeButton: {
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
  body: {
    padding: tokens.space4,
    overflowY: "auto",
  },
});

function isPointerOutsideDialog(
  event: PointerEvent,
  dialog: HTMLDialogElement,
): boolean {
  const rect = dialog.getBoundingClientRect();
  if (rect.width === 0 && rect.height === 0) {
    return false;
  }
  return (
    event.clientX < rect.left ||
    event.clientX > rect.right ||
    event.clientY < rect.top ||
    event.clientY > rect.bottom
  );
}

export function ModalDialog({
  open,
  title,
  onClose,
  lightDismiss = false,
  children,
}: ModalDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) {
      return;
    }

    if (open) {
      if (!dialog.open) {
        if (typeof dialog.showModal === "function") {
          dialog.showModal();
        } else {
          dialog.setAttribute("open", "");
        }
      }
    } else if (dialog.open) {
      if (typeof dialog.close === "function") {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    }
  }, [open]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) {
      return;
    }

    const handleClose = () => {
      dialog.returnValue = "";
      onCloseRef.current();
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && open) {
        event.preventDefault();
        if (typeof dialog.close === "function" && dialog.open) {
          dialog.close();
        } else {
          onCloseRef.current();
        }
      }
    };

    dialog.addEventListener("close", handleClose);
    dialog.addEventListener("keydown", handleKeyDown);
    return () => {
      dialog.removeEventListener("close", handleClose);
      dialog.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  // Light-dismiss fallback for engines without native `<dialog closedby="any">` (e.g. WebKitGTK).
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog || !open || !lightDismiss) {
      return;
    }
    if ("closedBy" in HTMLDialogElement.prototype) {
      return;
    }

    let pressedOutside = false;
    const onPointerDown = (event: PointerEvent) => {
      pressedOutside = isPointerOutsideDialog(event, dialog);
    };
    const onPointerUp = (event: PointerEvent) => {
      if (pressedOutside && isPointerOutsideDialog(event, dialog)) {
        if (typeof dialog.close === "function" && dialog.open) {
          dialog.close();
        } else {
          onCloseRef.current();
        }
      }
      pressedOutside = false;
    };

    dialog.addEventListener("pointerdown", onPointerDown);
    dialog.addEventListener("pointerup", onPointerUp);
    return () => {
      dialog.removeEventListener("pointerdown", onPointerDown);
      dialog.removeEventListener("pointerup", onPointerUp);
    };
  }, [open, lightDismiss]);

  if (!open) {
    return null;
  }

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      {...({ closedby: lightDismiss ? "any" : "closerequest" } as Record<
        string,
        string
      >)}
      {...stylex.props(styles.dialog)}
    >
      <div {...stylex.props(styles.header)}>
        <h1 id={titleId} {...stylex.props(styles.title)}>
          {title}
        </h1>
        <button
          type="button"
          onClick={onClose}
          aria-label="Close dialog"
          {...stylex.props(styles.closeButton)}
        >
          <X size={16} aria-hidden="true" />
        </button>
      </div>
      <div {...stylex.props(styles.body)}>{children}</div>
    </dialog>
  );
}
