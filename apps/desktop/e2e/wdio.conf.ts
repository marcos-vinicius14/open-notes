import { spawn, type ChildProcess } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import { createConnection } from "node:net";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const DRIVER_HOST = "127.0.0.1";
const DRIVER_PORT = 4444;

let tauriDriver: ChildProcess | null = null;

function resolveBinaryPath(): string {
  if (process.env.OPEN_NOTES_E2E_BINARY) {
    return process.env.OPEN_NOTES_E2E_BINARY;
  }
  const binaryName =
    process.platform === "win32"
      ? "open-notes-desktop.exe"
      : "open-notes-desktop";
  return resolve(import.meta.dirname, "../../../target/debug", binaryName);
}

function waitForPort(host: string, port: number, timeoutMs = 15_000) {
  const startedAt = Date.now();
  return new Promise<void>((resolveReady, rejectReady) => {
    const attempt = () => {
      const socket = createConnection({ host, port });
      socket.once("connect", () => {
        socket.end();
        resolveReady();
      });
      socket.once("error", () => {
        socket.destroy();
        if (Date.now() - startedAt > timeoutMs) {
          rejectReady(
            new Error(
              `Timed out waiting for tauri-driver on ${host}:${port} after ${timeoutMs}ms`,
            ),
          );
          return;
        }
        setTimeout(attempt, 150);
      });
    };
    attempt();
  });
}

function resetDir(dirPath: string | undefined) {
  if (!dirPath) {
    return;
  }
  rmSync(dirPath, { recursive: true, force: true });
  mkdirSync(dirPath, { recursive: true });
}

export const config = {
  runner: "local",
  hostname: DRIVER_HOST,
  port: DRIVER_PORT,
  specs: ["./specs/**/*.e2e.ts"],
  maxInstances: 1,
  capabilities: [
    {
      maxInstances: 1,
      "tauri:options": {
        application: resolveBinaryPath(),
      },
    },
  ],
  logLevel: "warn",
  bail: 0,
  waitforTimeout: 10_000,
  connectionRetryTimeout: 60_000,
  connectionRetryCount: 2,
  framework: "mocha",
  reporters: ["spec"],
  mochaOpts: {
    ui: "bdd",
    timeout: 60_000,
  },

  async onPrepare() {
    const cargoBin = join(homedir(), ".cargo", "bin");
    const env = {
      ...process.env,
      PATH: [cargoBin, process.env.PATH ?? ""].filter(Boolean).join(":"),
    };

    tauriDriver = spawn(
      "tauri-driver",
      ["--port", String(DRIVER_PORT), "--native-port", "4445"],
      {
        env,
        stdio: ["ignore", "pipe", "pipe"],
      },
    );

    tauriDriver.stderr?.on("data", (chunk: Buffer) => {
      const text = chunk.toString().trim();
      if (text) {
        console.error(`[tauri-driver] ${text}`);
      }
    });

    await waitForPort(DRIVER_HOST, DRIVER_PORT);
  },

  beforeSession() {
    resetDir(process.env.XDG_CONFIG_HOME);
    resetDir(process.env.XDG_DATA_HOME);
  },

  onComplete() {
    if (tauriDriver && !tauriDriver.killed) {
      tauriDriver.kill("SIGTERM");
      tauriDriver = null;
    }
  },
};
