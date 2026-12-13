import * as stylex from "@stylexjs/stylex";
import { useEffect, useId, useState } from "react";
import { formatIpcError } from "../ipc";
import { tokens } from "../styles/tokens.stylex";
import { ModalDialog } from "./ModalDialog";

interface VaultSettingsDialogProps {
  open: boolean;
  attachmentsFolder: string;
  onClose: () => void;
  onSaveAttachmentsFolder: (folder: string) => Promise<void>;
}

const styles = stylex.create({
  field: {
    display: "flex",
    flexDirection: "column",
    gap: "6px",
  },
  label: {
    fontSize: "13px",
    fontWeight: 600,
    color: tokens.textPrimary,
  },
  input: {
    width: "100%",
    paddingBlock: "7px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: tokens.bgSurface,
    color: tokens.textPrimary,
    fontSize: "13.5px",
    fontFamily: tokens.fontMono,
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  hint: {
    margin: 0,
    fontSize: "12px",
    lineHeight: 1.45,
    color: tokens.textMuted,
  },
  error: {
    marginTop: tokens.space2,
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

export function VaultSettingsDialog({
  open,
  attachmentsFolder,
  onClose,
  onSaveAttachmentsFolder,
}: VaultSettingsDialogProps) {
  const [value, setValue] = useState(attachmentsFolder);
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inputId = useId();
  const hintId = useId();

  useEffect(() => {
    if (open) {
      setValue(attachmentsFolder);
      setError(null);
      setIsSaving(false);
    }
  }, [open, attachmentsFolder]);

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isSaving) {
      return;
    }
    setIsSaving(true);
    setError(null);
    try {
      await onSaveAttachmentsFolder(value);
      onClose();
    } catch (err) {
      setError(formatIpcError(err));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <ModalDialog
      open={open}
      title="Vault Settings"
      onClose={onClose}
      lightDismiss
    >
      <form onSubmit={(e) => void handleSubmit(e)}>
        <div {...stylex.props(styles.field)}>
          <label htmlFor={inputId} {...stylex.props(styles.label)}>
            Attachments folder
          </label>
          <input
            id={inputId}
            type="text"
            autoFocus
            autoComplete="off"
            value={value}
            aria-describedby={hintId}
            disabled={isSaving}
            onChange={(e) => {
              setValue(e.target.value);
              if (error) {
                setError(null);
              }
            }}
            {...stylex.props(styles.input)}
          />
          <p id={hintId} {...stylex.props(styles.hint)}>
            Relative path inside the Vault (default: <code>attachments</code>).
            Changes apply only to newly saved Attachments; existing files and
            links are not moved.
          </p>
        </div>

        {error && (
          <div role="alert" {...stylex.props(styles.error)}>
            {error}
          </div>
        )}

        <div {...stylex.props(styles.actions)}>
          <button
            type="button"
            disabled={isSaving}
            onClick={onClose}
            {...stylex.props(styles.button)}
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={isSaving}
            {...stylex.props(styles.button, styles.primaryButton)}
          >
            {isSaving ? "Saving…" : "Save"}
          </button>
        </div>
      </form>
    </ModalDialog>
  );
}
