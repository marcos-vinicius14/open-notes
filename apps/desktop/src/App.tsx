import * as stylex from "@stylexjs/stylex";
import { AppShell } from "./components/AppShell";
import { WelcomeScreen } from "./components/WelcomeScreen";
import { tauriVaultClient, type VaultClient } from "./ipc";
import { useThemePreference } from "./state/useThemePreference";
import { useVaultSession } from "./state/useVaultSession";
import { darkTheme } from "./styles/themes.stylex";
import { tokens } from "./styles/tokens.stylex";

interface AppProps {
  client?: VaultClient;
}

const styles = stylex.create({
  root: {
    height: "100%",
    backgroundColor: tokens.bgApp,
    color: tokens.textPrimary,
    fontFamily: tokens.fontSans,
  },
  loading: {
    height: "100%",
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    color: tokens.textMuted,
    fontSize: "14px",
  },
});

export function App({ client = tauriVaultClient }: AppProps) {
  const { preference, resolvedTheme, cycleTheme } = useThemePreference();
  const session = useVaultSession(client);

  return (
    <div
      data-theme={resolvedTheme}
      {...stylex.props(resolvedTheme === "dark" && darkTheme, styles.root)}
    >
      {session.isLoadingStartup ? (
        <div {...stylex.props(styles.loading)}>Loading Open Notes…</div>
      ) : session.vault ? (
        <AppShell
          vault={session.vault}
          recentVaults={session.recentVaults}
          activeNote={session.activeNote}
          saveStatus={session.saveStatus}
          error={session.error}
          themePreference={preference}
          onCycleTheme={cycleTheme}
          onSelectNote={(path) => void session.selectNote(path)}
          onCreateNote={session.createNote}
          onCreateFolder={session.createFolder}
          onRenameEntry={session.renameEntry}
          onMoveEntry={session.moveEntry}
          onDeleteEntry={session.deleteEntry}
          onUpdateAttachmentsFolder={session.updateAttachmentsFolder}
          onSaveAttachmentBytes={session.saveAttachmentBytes}
          onAttachFilesWithPicker={session.attachFilesWithPicker}
          resolveAssetUrl={session.resolveAssetUrl}
          onUpdateNoteContent={session.updateNoteContent}
          onSaveNow={session.saveNow}
          onSelectVault={(path) => void session.openVault(path)}
          onOpenVault={() => void session.openVaultWithPicker()}
          onCreateVault={() => void session.createVaultWithPicker()}
          onDismissError={session.dismissError}
        />
      ) : (
        <WelcomeScreen
          recentVaults={session.recentVaults}
          error={session.error}
          onOpenVault={() => void session.openVaultWithPicker()}
          onCreateVault={() => void session.createVaultWithPicker()}
          onSelectRecent={(path) => void session.openVault(path)}
          onRemoveRecent={(path) => void session.removeRecentVault(path)}
          onDismissError={session.dismissError}
        />
      )}
    </div>
  );
}
