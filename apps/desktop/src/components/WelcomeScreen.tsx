import * as stylex from "@stylexjs/stylex";
import { FolderOpen, FolderPlus, Trash2 } from "lucide-react";
import type { RecentVault } from "../ipc";
import type { SessionError } from "../state/useVaultSession";
import { tokens } from "../styles/tokens.stylex";
import { OpenNotesMark } from "./OpenNotesMark";
import { ErrorBanner } from "./ErrorBanner";

interface WelcomeScreenProps {
  recentVaults: RecentVault[];
  error: SessionError | null;
  onOpenVault: () => void;
  onCreateVault: () => void;
  onSelectRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
  onDismissError: () => void;
}

const styles = stylex.create({
  page: {
    height: "100%",
    display: "flex",
    flexDirection: "column",
    backgroundColor: tokens.bgApp,
    color: tokens.textPrimary,
    fontFamily: tokens.fontSans,
  },
  center: {
    flex: 1,
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    padding: tokens.space6,
  },
  card: {
    width: "100%",
    maxWidth: "460px",
    display: "flex",
    flexDirection: "column",
    gap: tokens.space5,
  },
  header: {
    textAlign: "center",
    display: "flex",
    flexDirection: "column",
    alignItems: "center",
    gap: tokens.space2,
  },
  title: {
    margin: 0,
    fontSize: "28px",
    fontWeight: 700,
    letterSpacing: "-0.025em",
    color: tokens.textPrimary,
  },
  subtitle: {
    marginTop: tokens.space2,
    marginBottom: 0,
    fontSize: "14.5px",
    color: tokens.textSecondary,
    lineHeight: 1.5,
  },
  actions: {
    display: "flex",
    gap: tokens.space3,
  },
  primaryButton: {
    flex: 1,
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    gap: tokens.space2,
    paddingBlock: "10px",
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
  secondaryButton: {
    flex: 1,
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    gap: tokens.space2,
    paddingBlock: "10px",
    paddingInline: tokens.space4,
    borderRadius: tokens.radiusMd,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: {
      default: tokens.bgSurface,
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "14px",
    fontWeight: 500,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  recentSection: {
    display: "flex",
    flexDirection: "column",
    gap: tokens.space2,
  },
  recentHeading: {
    margin: 0,
    fontSize: "12px",
    fontWeight: 600,
    letterSpacing: "0.05em",
    textTransform: "uppercase",
    color: tokens.textMuted,
  },
  recentList: {
    listStyle: "none",
    margin: 0,
    padding: 0,
    display: "flex",
    flexDirection: "column",
    gap: tokens.space1,
    backgroundColor: tokens.bgSidebar,
    borderRadius: tokens.radiusMd,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderSubtle,
    paddingBlock: tokens.space1,
    paddingInline: tokens.space1,
  },
  recentItem: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space2,
  },
  recentButton: {
    flex: 1,
    minWidth: 0,
    display: "flex",
    flexDirection: "column",
    alignItems: "flex-start",
    gap: "2px",
    paddingBlock: tokens.space2,
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    cursor: "pointer",
    textAlign: "left",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  recentButtonDisabled: {
    opacity: 0.65,
    cursor: "not-allowed",
  },
  recentNameRow: {
    display: "flex",
    alignItems: "center",
    gap: tokens.space2,
    width: "100%",
  },
  recentName: {
    fontSize: "14px",
    fontWeight: 500,
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
  },
  missingBadge: {
    fontSize: "11px",
    fontWeight: 500,
    color: tokens.textError,
    backgroundColor: tokens.bgError,
    paddingBlock: "1px",
    paddingInline: "6px",
    borderRadius: tokens.radiusSm,
    flexShrink: 0,
  },
  recentPath: {
    fontSize: "12px",
    color: tokens.textMuted,
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    width: "100%",
  },
  removeButton: {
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
    color: tokens.textMuted,
    cursor: "pointer",
    flexShrink: 0,
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
});

export function WelcomeScreen({
  recentVaults,
  error,
  onOpenVault,
  onCreateVault,
  onSelectRecent,
  onRemoveRecent,
  onDismissError,
}: WelcomeScreenProps) {
  return (
    <div {...stylex.props(styles.page)}>
      {error && (
        <ErrorBanner message={error.message} onDismiss={onDismissError} />
      )}
      <main {...stylex.props(styles.center)}>
        <div {...stylex.props(styles.card)}>
          <div {...stylex.props(styles.header)}>
            <OpenNotesMark size={40} />
            <h1 {...stylex.props(styles.title)}>Open Notes</h1>
            <p {...stylex.props(styles.subtitle)}>
              Local-first Markdown Notes stored as plain files on your disk.
            </p>
          </div>

          <div {...stylex.props(styles.actions)}>
            <button
              type="button"
              onClick={onOpenVault}
              {...stylex.props(styles.primaryButton)}
            >
              <FolderOpen size={16} aria-hidden="true" />
              Open Vault
            </button>
            <button
              type="button"
              onClick={onCreateVault}
              {...stylex.props(styles.secondaryButton)}
            >
              <FolderPlus size={16} aria-hidden="true" />
              Create Vault
            </button>
          </div>

          {recentVaults.length > 0 && (
            <section
              aria-label="Recent Vaults"
              {...stylex.props(styles.recentSection)}
            >
              <h2 {...stylex.props(styles.recentHeading)}>Recent Vaults</h2>
              <ul {...stylex.props(styles.recentList)}>
                {recentVaults.map((entry) => (
                  <li key={entry.path} {...stylex.props(styles.recentItem)}>
                    <button
                      type="button"
                      disabled={!entry.exists}
                      onClick={() => onSelectRecent(entry.path)}
                      {...stylex.props(
                        styles.recentButton,
                        !entry.exists && styles.recentButtonDisabled,
                      )}
                    >
                      <span {...stylex.props(styles.recentNameRow)}>
                        <span {...stylex.props(styles.recentName)}>
                          {entry.name}
                        </span>
                        {!entry.exists && (
                          <span {...stylex.props(styles.missingBadge)}>
                            Missing folder
                          </span>
                        )}
                      </span>
                      <span {...stylex.props(styles.recentPath)}>
                        {entry.path}
                      </span>
                    </button>
                    <button
                      type="button"
                      onClick={() => onRemoveRecent(entry.path)}
                      aria-label={`Remove ${entry.name} from recent Vaults`}
                      title="Remove from recent Vaults"
                      {...stylex.props(styles.removeButton)}
                    >
                      <Trash2 size={14} aria-hidden="true" />
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </div>
      </main>
    </div>
  );
}
