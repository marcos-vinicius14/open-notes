import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const e2eDir = dirname(fileURLToPath(import.meta.url));
const desktopDir = resolve(e2eDir, "..");
const repoRoot = resolve(desktopDir, "../..");
const cargoBin = join(homedir(), ".cargo", "bin");
const pathWithCargo = [cargoBin, process.env.PATH ?? ""]
  .filter(Boolean)
  .join(":");

const e2eRoot = mkdtempSync(join(tmpdir(), "open-notes-e2e-"));
const xdgConfigHome = join(e2eRoot, "xdg-config");
const xdgDataHome = join(e2eRoot, "xdg-data");
const vaultsDir = join(e2eRoot, "vaults");
mkdirSync(xdgConfigHome, { recursive: true });
mkdirSync(xdgDataHome, { recursive: true });
mkdirSync(vaultsDir, { recursive: true });

const binaryName =
  process.platform === "win32"
    ? "open-notes-desktop.exe"
    : "open-notes-desktop";
const binaryPath = join(repoRoot, "target", "debug", binaryName);

const baseEnv = {
  ...process.env,
  PATH: pathWithCargo,
  VITE_E2E_MODE: "1",
  XDG_CONFIG_HOME: xdgConfigHome,
  XDG_DATA_HOME: xdgDataHome,
  OPEN_NOTES_E2E_ROOT: e2eRoot,
  OPEN_NOTES_E2E_VAULTS_DIR: vaultsDir,
  OPEN_NOTES_E2E_BINARY: binaryPath,
  // Avoid GPU/DMABUF crashes under virtual framebuffers (xvfb) on Linux WebKitGTK.
  WEBKIT_DISABLE_DMABUF_RENDERER:
    process.env.WEBKIT_DISABLE_DMABUF_RENDERER ?? "1",
};

function runOrExit(command, args, cwd, env) {
  const result = spawnSync(command, args, {
    cwd,
    env,
    stdio: "inherit",
  });
  if (result.error) {
    console.error(`Failed to spawn ${command}:`, result.error);
    return 1;
  }
  return result.status ?? 1;
}

let exitCode = 0;

try {
  if (process.env.OPEN_NOTES_E2E_SKIP_BUILD !== "1") {
    exitCode = runOrExit("pnpm", ["build"], desktopDir, baseEnv);
    if (exitCode !== 0) {
      process.exitCode = exitCode;
      process.exit(exitCode);
    }
    exitCode = runOrExit(
      "cargo",
      [
        "build",
        "-p",
        "open-notes-desktop",
        "--features",
        "tauri/custom-protocol",
      ],
      repoRoot,
      baseEnv,
    );
    if (exitCode !== 0) {
      process.exitCode = exitCode;
      process.exit(exitCode);
    }
  }

  const wdioArgs = [
    "exec",
    "wdio",
    "run",
    "e2e/wdio.conf.ts",
    ...process.argv.slice(2),
  ];

  const useXvfb =
    process.platform === "linux" &&
    (!process.env.DISPLAY || process.env.OPEN_NOTES_E2E_HEADLESS === "1");

  if (useXvfb) {
    exitCode = runOrExit(
      "xvfb-run",
      ["-a", "pnpm", ...wdioArgs],
      desktopDir,
      baseEnv,
    );
  } else {
    exitCode = runOrExit("pnpm", wdioArgs, desktopDir, baseEnv);
  }
} finally {
  rmSync(e2eRoot, { recursive: true, force: true });
}

process.exit(exitCode);
