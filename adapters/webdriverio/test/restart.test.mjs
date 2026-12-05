import assert from "node:assert/strict";
import test from "node:test";
import { restartApp } from "../lib.mjs";
import { buildLaunch, cleanupRespawned, createRelaunch, isAppProcess } from "../restart.mjs";

const BIN = "/apps/fixture/aqk-tauri-fixture";
const FAST = { term: 30, kill: 30, portFree: 60, ready: 80 };

/** Fake process world: a clock advanced by sleep, a set of live PIDs, a port that can be busy. */
function world(opts = {}) {
  const w = {
    t: 0,
    alive: new Set(opts.alive ?? [100]),
    portBusy: opts.portBusy ?? true,
    ready: opts.ready ?? true,
    signals: [],
    spawned: [],
    spawnImpl: opts.spawnImpl,
    ignoreTerm: opts.ignoreTerm ?? false,
    ignoreKill: opts.ignoreKill ?? false,
    portNeverFree: opts.portNeverFree ?? false,
    command: opts.command ?? `${BIN} --flag`,
  };
  w.deps = {
    platform: opts.platform ?? "darwin",
    now: () => w.t,
    sleep: async (ms) => {
      w.t += Math.max(ms, 1);
    },
    findListeningPid: async () => (opts.noListener ? null : 100),
    processCommand: async () => {
      if (opts.psError) throw new Error("ps failed");
      return w.command;
    },
    isAlive: (pid) => w.alive.has(pid),
    kill: (pid, sig) => {
      w.signals.push([pid, sig]);
      if (opts.killError) throw Object.assign(new Error("EPERM"), { code: "EPERM" });
      if (sig === "SIGTERM" && !w.ignoreTerm) w.alive.delete(pid);
      if (sig === "SIGKILL" && !w.ignoreKill) w.alive.delete(pid);
    },
    portBusy: async () => (w.portNeverFree ? true : w.alive.has(100)),
    statusReady: async () => w.ready,
    spawn: (command, args, options) => {
      w.spawned.push({ command, args, options });
      if (w.spawnImpl) return w.spawnImpl(w);
      w.alive.add(200);
      const child = { pid: 200, once() {}, unref() {} };
      return child;
    },
  };
  return w;
}

const run = (w, state = { child: null }, extra = {}) =>
  createRelaunch({ binary: BIN, port: 4445, state, deps: w.deps, timeouts: FAST, ...extra })();

test("buildLaunch mirrors the service env", () => {
  const l = buildLaunch({ binary: BIN, port: 4445, appArgs: ["--x"], env: { A: "1" } });
  assert.deepEqual(l, { command: BIN, args: ["--x"], env: { A: "1", TAURI_WEBDRIVER_PORT: "4445", WDIO_EMBEDDED_SERVER: "true" } });
});

test("relaunch: terminates with SIGTERM, respawns detached with the service env and waits for readiness", async () => {
  const w = world();
  const state = { child: null };
  assert.deepEqual(await run(w, state), { ok: true });
  assert.deepEqual(w.signals, [[100, "SIGTERM"]]);
  assert.equal(w.spawned.length, 1);
  assert.equal(w.spawned[0].command, BIN);
  assert.equal(w.spawned[0].options.detached, true);
  assert.equal(w.spawned[0].options.env.TAURI_WEBDRIVER_PORT, "4445");
  assert.equal(w.spawned[0].options.env.WDIO_EMBEDDED_SERVER, "true");
  assert.equal(state.child.pid, 200);
});

test("relaunch: SIGKILL after the SIGTERM timeout", async () => {
  const w = world({ ignoreTerm: true });
  assert.deepEqual(await run(w), { ok: true });
  assert.deepEqual(w.signals, [[100, "SIGTERM"], [100, "SIGKILL"]]);
});

test("relaunch: process that survives SIGKILL is a failure and nothing is spawned", async () => {
  const w = world({ ignoreTerm: true, ignoreKill: true });
  const r = await run(w);
  assert.equal(r.ok, false);
  assert.match(r.note, /did not exit after SIGKILL/);
  assert.equal(w.spawned.length, 0);
});

test("relaunch: kill error is reported", async () => {
  const r = await run(world({ killError: true }));
  assert.equal(r.ok, false);
  assert.match(r.note, /could not be terminated \(EPERM\)/);
});

test("relaunch: port that never frees is a failure and nothing is spawned", async () => {
  const w = world({ portNeverFree: true });
  const r = await run(w);
  assert.equal(r.ok, false);
  assert.match(r.note, /port 4445 was not released/);
  assert.equal(w.spawned.length, 0);
});

test("relaunch: spawn throwing is a failure", async () => {
  const w = world({ spawnImpl: () => { throw new Error("EACCES"); } });
  const r = await run(w);
  assert.equal(r.ok, false);
  assert.match(r.note, /could not be started again \(EACCES\)/);
});

test("relaunch: spawn without a PID is a failure", async () => {
  const w = world({ spawnImpl: () => ({ once() {}, unref() {} }) });
  const r = await run(w);
  assert.equal(r.ok, false);
  assert.match(r.note, /could not be started again/);
});

test("relaunch: app exiting before ready is a failure", async () => {
  const w = world({
    ready: false,
    spawnImpl: (world) => {
      world.alive.add(200);
      return { pid: 200, unref() {}, once(ev, cb) { if (ev === "exit") setImmediate(() => cb(1, null)); } };
    },
  });
  w.deps.sleep = async () => {
    w.t += 10;
    await new Promise((r) => setImmediate(r));
  };
  const r = await run(w);
  assert.equal(r.ok, false);
  assert.match(r.note, /exited before it became ready \(code=1/);
});

test("relaunch: readiness timeout is a failure and the respawned child stays tracked for cleanup", async () => {
  const w = world({ ready: false });
  const state = { child: null };
  const r = await run(w, state);
  assert.equal(r.ok, false);
  assert.match(r.note, /not ready within 80 ms/);
  assert.equal(state.child.pid, 200);
});

test("relaunch: unsupported platform or provider is not_checked material", async () => {
  const bsd = world({ platform: "freebsd" });
  assert.deepEqual(await run(bsd), { ok: false, note: "adapter-managed restart not supported on freebsd/embedded." });
  assert.equal(bsd.signals.length, 0);
  const ext = await run(world(), { child: null }, { provider: "external" });
  assert.equal(ext.note, "adapter-managed restart not supported on darwin/external.");
});

test("relaunch: no listener, foreign process or unidentifiable process is left untouched", async () => {
  const none = world({ noListener: true });
  assert.match((await run(none)).note, /no process listens/);
  const foreign = world({ command: "/usr/bin/other" });
  const f = await run(foreign);
  assert.match(f.note, /not the app binary/);
  assert.equal(foreign.signals.length, 0);
  const sibling = world({ command: `${BIN}-other --flag` });
  assert.match((await run(sibling)).note, /not the app binary/);
  assert.equal(sibling.signals.length, 0);
  const ps = world({ psError: true });
  assert.match((await run(ps)).note, /could not be identified \(ps failed\)/);
  assert.equal(ps.signals.length, 0);
});

test("isAppProcess: POSIX matches the command line, Windows the executable path", () => {
  assert.equal(isAppProcess(`${BIN} --flag`, BIN, "linux"), true);
  assert.equal(isAppProcess(`${BIN}-other`, BIN, "linux"), false);
  const winBin = "C:\\apps\\fixture\\aqk-tauri-fixture.exe";
  assert.equal(isAppProcess("C:\\Apps\\Fixture\\AQK-TAURI-FIXTURE.EXE", winBin, "win32"), true);
  assert.equal(isAppProcess(winBin, "C:/apps/fixture/aqk-tauri-fixture", "win32"), true);
  assert.equal(isAppProcess("C:\\apps\\fixture\\aqk-tauri-fixture-other.exe", winBin, "win32"), false);
  assert.equal(isAppProcess(`${winBin} --flag`, winBin, "win32"), false);
});

test("relaunch on win32: verifies the executable path, terminates and respawns", async () => {
  const winBin = "C:\\apps\\fixture\\aqk-tauri-fixture.exe";
  const w = world({ platform: "win32", command: "c:\\apps\\fixture\\aqk-tauri-fixture.exe" });
  const state = { child: null };
  assert.deepEqual(await createRelaunch({ binary: winBin, port: 4445, state, deps: w.deps, timeouts: FAST })(), { ok: true });
  assert.deepEqual(w.signals, [[100, "SIGTERM"]]);
  assert.equal(w.spawned[0].command, winBin);
  const foreign = world({ platform: "win32", command: "C:\\Windows\\System32\\svchost.exe" });
  assert.match((await createRelaunch({ binary: winBin, port: 4445, state: { child: null }, deps: foreign.deps, timeouts: FAST })()).note, /not the app binary/);
  assert.equal(foreign.signals.length, 0);
});

test("cleanup: stops the respawned process (SIGTERM, then SIGKILL) and clears the state", async () => {
  const w = world({ alive: [200] });
  const state = { child: { pid: 200 } };
  assert.deepEqual(await cleanupRespawned(state, w.deps, FAST), { ok: true });
  assert.deepEqual(w.signals, [[200, "SIGTERM"]]);
  assert.equal(state.child, null);
  const stubborn = world({ alive: [200], ignoreTerm: true });
  assert.deepEqual(await cleanupRespawned({ child: { pid: 200 } }, stubborn.deps, FAST), { ok: true });
  assert.deepEqual(stubborn.signals, [[200, "SIGTERM"], [200, "SIGKILL"]]);
  assert.deepEqual(await cleanupRespawned({ child: null }, w.deps), { ok: true });
});

test("cleanup: a respawned process that cannot be stopped is reported", async () => {
  const w = world({ alive: [200], ignoreTerm: true, ignoreKill: true });
  const r = await cleanupRespawned({ child: { pid: 200 } }, w.deps, FAST);
  assert.equal(r.ok, false);
  assert.match(r.note, /did not exit after SIGKILL/);
});

test("a second restart targets the respawned process", async () => {
  const w = world();
  const state = { child: null };
  await run(w, state);
  w.alive.delete(100);
  await run(w, state);
  assert.deepEqual(w.signals[1], [200, "SIGTERM"]);
});

/** Driver whose marker survives (or not) the reload. */
function driver({ keeps = false } = {}) {
  let page = {};
  return {
    async execute(fn, ...a) {
      globalThis.window = page;
      try { return fn(...a); } finally { delete globalThis.window; }
    },
    async reloadSession() { if (!keeps) page = {}; },
  };
}

test("restartApp with relaunch: success needs the marker gone", async () => {
  let called = 0;
  assert.deepEqual(await restartApp(driver(), "t", { relaunch: async () => (called++, { ok: true }) }), { ok: true });
  assert.equal(called, 1);
});

test("restartApp with relaunch: marker survives -> not confirmed", async () => {
  const r = await restartApp(driver({ keeps: true }), "t", { relaunch: async () => ({ ok: true }) });
  assert.equal(r.ok, false);
  assert.match(r.note, /not confirmed.*not restarted/);
});

test("restartApp with relaunch: relaunch failure -> not performed with the precise reason, no session reload", async () => {
  const d = driver();
  let reloaded = false;
  d.reloadSession = async () => { reloaded = true; };
  const r = await restartApp(d, "t", { relaunch: async () => ({ ok: false, note: "port 4445 was not released within 10000 ms after the app exited." }) });
  assert.equal(r.ok, false);
  assert.equal(r.note, "restart_app not performed: port 4445 was not released within 10000 ms after the app exited.");
  assert.equal(reloaded, false);
});
