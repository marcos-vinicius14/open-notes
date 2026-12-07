import * as stylex from "@stylexjs/stylex";
import { Check, ChevronDown, FolderOpen, FolderPlus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { RecentVault, VaultInfo } from "../ipc";
import { tokens } from "../styles/tokens.stylex";
import { OpenNotesMark } from "./OpenNotesMark";

interface VaultSwitcherProps {
  activeVault: VaultInfo;
  recentVaults: RecentVault[];
  onSelectVault: (path: string) => void;
  onOpenVault: () => void;
  onCreateVault: () => void;
}

const styles = stylex.create({
  wrapper: {
    position: "relative",
    padding: tokens.space2,
    borderBottomWidth: "1px",
    borderBottomStyle: "solid",
    borderBottomColor: tokens.borderSubtle,
  },
  trigger: {
    width: "100%",
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space2,
    paddingBlock: "6px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "14px",
    fontWeight: 600,
    cursor: "pointer",
    textAlign: "left",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  triggerName: {
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    flex: 1,
  },
  popover: {
    position: "absolute",
    top: "calc(100% + 4px)",
    left: tokens.space2,
    right: tokens.space2,
    zIndex: 30,
    backgroundColor: tokens.bgSurface,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    borderRadius: tokens.radiusMd,
    padding: tokens.space1,
    boxShadow: "0 8px 24px rgba(0, 0, 0, 0.12)",
  },
  sectionLabel: {
    paddingBlock: "4px",
    paddingInline: tokens.space2,
    fontSize: "11px",
    fontWeight: 600,
    letterSpacing: "0.04em",
    textTransform: "uppercase",
    color: tokens.textMuted,
  },
  menuItem: {
    width: "100%",
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: tokens.space2,
    paddingBlock: "6px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "13px",
    cursor: "pointer",
    textAlign: "left",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  menuItemDisabled: {
    color: tokens.textMuted,
    cursor: "not-allowed",
  },
  itemText: {
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    flex: 1,
  },
  actionItem: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space2,
  },
  divider: {
    height: "1px",
    backgroundColor: tokens.borderSubtle,
    marginBlock: tokens.space1,
  },
  missingTag: {
    fontSize: "11px",
    color: tokens.textError,
    flexShrink: 0,
  },
  activeCheck: {
    color: tokens.leaf,
    flexShrink: 0,
  },
});

export function VaultSwitcher({
  activeVault,
  recentVaults,
  onSelectVault,
  onOpenVault,
  onCreateVault,
}: VaultSwitcherProps) {
  const [open, setOpen] = useState(false);
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    const handlePointerDown = (event: MouseEvent) => {
      if (
        wrapperRef.current &&
        !wrapperRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  return (
    <div ref={wrapperRef} {...stylex.props(styles.wrapper)}>
      <button
        ref={triggerRef}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
        {...stylex.props(styles.trigger)}
      >
        <OpenNotesMark size={18} />
        <span {...stylex.props(styles.triggerName)}>{activeVault.name}</span>
        <ChevronDown size={14} aria-hidden="true" />
      </button>

      {open && (
        <div
          role="menu"
          aria-label="Vault switcher"
          {...stylex.props(styles.popover)}
        >
          {recentVaults.length > 0 && (
            <>
              <div {...stylex.props(styles.sectionLabel)}>Recent Vaults</div>
              {recentVaults.map((entry) => {
                const isActive = entry.path === activeVault.path;
                return (
                  <button
                    key={entry.path}
                    type="button"
                    role="menuitem"
                    disabled={!entry.exists}
                    onClick={() => {
                      setOpen(false);
                      if (!isActive) {
                        onSelectVault(entry.path);
                      }
                    }}
                    {...stylex.props(
                      styles.menuItem,
                      !entry.exists && styles.menuItemDisabled,
                    )}
                  >
                    <span {...stylex.props(styles.itemText)}>{entry.name}</span>
                    {!entry.exists && (
                      <span {...stylex.props(styles.missingTag)}>Missing</span>
                    )}
                    {isActive && (
                      <Check
                        size={14}
                        aria-hidden="true"
                        {...stylex.props(styles.activeCheck)}
                      />
                    )}
                  </button>
                );
              })}
              <div {...stylex.props(styles.divider)} />
            </>
          )}

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onOpenVault();
            }}
            {...stylex.props(styles.menuItem, styles.actionItem)}
          >
            <FolderOpen size={14} aria-hidden="true" />
            <span>Open Vault…</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onCreateVault();
            }}
            {...stylex.props(styles.menuItem, styles.actionItem)}
          >
            <FolderPlus size={14} aria-hidden="true" />
            <span>Create Vault…</span>
          </button>
        </div>
      )}
    </div>
  );
}
