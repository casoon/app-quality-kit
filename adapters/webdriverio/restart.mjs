/**
 * Adapter-managed app restart for the embedded WebDriver provider of @wdio/tauri-service.
 *
 * Why: the service spawns the app once (launcher process) and `browser.reloadSession()` only opens
 * a new WebDriver session on the same process, so the service has no restart API. This module
 * terminates the app process that listens on the embedded WebDriver port and starts the same
 * binary again, mirroring the service's launch.
 *
 * MIRRORS @wdio/tauri-service 1.5.1 (`startEmbeddedDriver` / `spawnTauriApp` / `pollWebDriverStatus`
 * in dist/esm/index.js): the env `TAURI_WEBDRIVER_PORT=<port>` + `WDIO_EMBEDDED_SERVER=true` on top
 * of the parent env, `appArgs` from the service options, readiness = GET /status -> value.ready.
 * Re-check these when the service version changes. All launch details live in `buildLaunch`.
 *
 * The PID is not known to the worker (the launcher process owns the original child), so it is looked
 * up from the listening WebDriver port (`lsof` on macOS/Linux, `Get-NetTCPConnection` on Windows) and
 * checked against the binary path before any signal is sent. On Windows every signal terminates the
 * process at once (Node maps SIGTERM and SIGKILL to TerminateProcess). The app data directory is never touched. Every failure returns `{ ok: false, note }`.
 */
import { execFile, spawn } from "node:child_process";
import { promisify } from "node:util";

export const MIRRORED_SERVICE = "@wdio/tauri-service 1.5.1";
export const SUPPORTED_PLATFORMS = ["darwin", "linux", "win32"];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const firstLine = (e) => String(e && e.message ? e.message : e).split("\n")[0];
const execFileP = promisify(execFile);
const isWindows = process.platform === "win32";
const powershell = (script) => execFileP("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { windowsHide: true });

/**
 * true when the process belongs to the app binary. POSIX: `cmd` is the command line (binary plus args).
 * Windows: `cmd` is the executable path; paths compare case-insensitively, with or without `.exe`.
 */
export function isAppProcess(cmd, binary, platform) {
  if (platform === "win32") {
    const norm = (p) => p.replace(/\//g, "\\").toLowerCase().replace(/\.exe$/, "");
    return norm(cmd) === norm(binary);
  }
  return cmd === binary || cmd.startsWith(`${binary} `);
}

/** Launch command, args and env of the service for the embedded provider (see header). */
export function buildLaunch({ binary, port, appArgs = [], env = process.env }) {
  return {
    command: binary,
    args: appArgs,
    env: { ...env, TAURI_WEBDRIVER_PORT: String(port), WDIO_EMBEDDED_SERVER: "true" },
  };
}

export const defaultDeps = {
  platform: process.platform,
  sleep,
  now: () => Date.now(),
  spawn,
  /** PID listening on the TCP port, or null. */
  async findListeningPid(port) {
    try {
      const { stdout } = isWindows
        ? await powershell(`Get-NetTCPConnection -LocalPort ${Number(port)} -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess`)
        : await execFileP("lsof", ["-nP", `-iTCP:${port}`, "-sTCP:LISTEN", "-t"]);
      const pid = Number(stdout.split("\n").find(Boolean));
      return Number.isInteger(pid) && pid > 0 ? pid : null;
    } catch {
      return null; // lsof exits 1 when nothing listens (or is missing); PowerShell prints nothing
    }
  },
  /** POSIX: the command line; Windows: the executable path. */
  async processCommand(pid) {
    const { stdout } = isWindows
      ? await powershell(`(Get-Process -Id ${Number(pid)} -ErrorAction Stop).Path`)
      : await execFileP("ps", ["-p", String(pid), "-o", "command="]);
    return stdout.trim();
  },
  kill: (pid, signal) => process.kill(pid, signal),
  isAlive(pid) {
    try {
      process.kill(pid, 0);
      return true;
    } catch (e) {
      return e.code === "EPERM";
    }
  },
  /** true when the embedded WebDriver server answers ready on /status. */
  async statusReady(port) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/status`, { signal: AbortSignal.timeout(2000) });
      if (!r.ok) return false;
      return (await r.json())?.value?.ready === true;
    } catch {
      return false;
    }
  },
  /** true when something still accepts connections on /status. */
  async portBusy(port) {
    try {
      await fetch(`http://127.0.0.1:${port}/status`, { signal: AbortSignal.timeout(1000) });
      return true;
    } catch {
      return false;
    }
  },
};

const DEFAULT_TIMEOUTS = { term: 5000, kill: 2000, portFree: 10000, ready: 60000 };

async function waitFor(deps, timeoutMs, check) {
  const end = deps.now() + timeoutMs;
  for (;;) {
    if (await check()) return true;
    if (deps.now() >= end) return false;
    await deps.sleep(100);
  }
}

/** Terminates `pid`: SIGTERM, then SIGKILL after the timeout. Returns true when it is gone. */
export async function terminate(pid, deps, t = DEFAULT_TIMEOUTS) {
  try {
    deps.kill(pid, "SIGTERM");
  } catch (e) {
    if (e.code === "ESRCH") return true;
    throw e;
  }
  if (await waitFor(deps, t.term, () => !deps.isAlive(pid))) return true;
  try {
    deps.kill(pid, "SIGKILL");
  } catch (e) {
    if (e.code === "ESRCH") return true;
    throw e;
  }
  return waitFor(deps, t.kill, () => !deps.isAlive(pid));
}

/**
 * Builds the `relaunch` function for `restartApp`: terminates the running app and starts it again.
 * `state.child` holds the respawned process for `cleanupRespawned`.
 * Returns `async () => ({ ok: true } | { ok: false, note })`.
 */
export function createRelaunch({ binary, port, provider = "embedded", appArgs = [], state, deps = defaultDeps, timeouts = {} }) {
  const t = { ...DEFAULT_TIMEOUTS, ...timeouts };
  return async function relaunch() {
    if (!SUPPORTED_PLATFORMS.includes(deps.platform) || provider !== "embedded") {
      return { ok: false, note: `adapter-managed restart not supported on ${deps.platform}/${provider}.` };
    }
    if (!binary || !port) {
      return { ok: false, note: "app binary path or embedded WebDriver port unknown, so the app cannot be restarted." };
    }
    // Stage 1: find and verify the running app process.
    const pid = state.child?.pid && deps.isAlive(state.child.pid) ? state.child.pid : await deps.findListeningPid(port);
    if (!pid) return { ok: false, note: `no process listens on the embedded WebDriver port ${port}, so the app to restart was not found.` };
    try {
      const cmd = await deps.processCommand(pid);
      if (!isAppProcess(cmd, binary, deps.platform)) {
        return { ok: false, note: `the process on port ${port} (PID ${pid}) is not the app binary, so it was left untouched.` };
      }
    } catch (e) {
      return { ok: false, note: `the process on port ${port} (PID ${pid}) could not be identified (${firstLine(e)}).` };
    }
    // Stage 2: terminate it and wait for the port.
    try {
      if (!(await terminate(pid, deps, t))) return { ok: false, note: `the app process ${pid} did not exit after SIGKILL.` };
    } catch (e) {
      return { ok: false, note: `the app process ${pid} could not be terminated (${firstLine(e)}).` };
    }
    state.child = null;
    if (!(await waitFor(deps, t.portFree, async () => !(await deps.portBusy(port))))) {
      return { ok: false, note: `port ${port} was not released within ${t.portFree} ms after the app exited.` };
    }
    // Stage 3: respawn with the service's launch, detached so it does not depend on this worker's stdio.
    const launch = buildLaunch({ binary, port, appArgs });
    let child;
    let early = null;
    try {
      child = deps.spawn(launch.command, launch.args, { env: launch.env, cwd: process.cwd(), detached: true, stdio: "ignore" });
      child.once?.("error", (e) => (early = `failed to spawn (${firstLine(e)})`));
      child.once?.("exit", (code, sig) => (early = `exited before it became ready (code=${code}, signal=${sig})`));
      child.unref?.();
    } catch (e) {
      return { ok: false, note: `the app could not be started again (${firstLine(e)}).` };
    }
    if (!child || !child.pid) {
      await deps.sleep(0); // let a pending 'error' event land
      return { ok: false, note: `the app could not be started again (${early || "no process was created"}).` };
    }
    state.child = child;
    // Stage 4: wait until the embedded WebDriver server answers.
    const ready = await waitFor(deps, t.ready, async () => early !== null || (await deps.statusReady(port)));
    if (early !== null) return { ok: false, note: `the restarted app ${early}.` };
    if (!ready) return { ok: false, note: `the restarted app's WebDriver server on port ${port} was not ready within ${t.ready} ms.` };
    return { ok: true };
  };
}

/** Stops the app process started by `createRelaunch` (the service only knows the original PID). */
export async function cleanupRespawned(state, deps = defaultDeps, timeouts = {}) {
  const child = state.child;
  if (!child?.pid) return { ok: true };
  state.child = null;
  try {
    return (await terminate(child.pid, deps, { ...DEFAULT_TIMEOUTS, ...timeouts }))
      ? { ok: true }
      : { ok: false, note: `respawned app process ${child.pid} did not exit after SIGKILL.` };
  } catch (e) {
    return { ok: false, note: `respawned app process ${child.pid} could not be stopped (${firstLine(e)}).` };
  }
}
