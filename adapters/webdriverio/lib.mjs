/**
 * Pure helpers of the AQK WebdriverIO adapter (no WebdriverIO import, unit-testable with
 * `node --test`). Semantics mirror adapters/playwright/run-scenario.mjs.
 */

export const IMPACT_TO_SEVERITY = {
  critical: "critical",
  serious: "major",
  moderate: "minor",
  minor: "improvement",
};

/** Replaces `{{fixture.<key>}}` in every string of a steps/assertions tree. */
export function resolveFixtures(node, fixtures) {
  if (typeof node === "string") {
    return node.replace(/\{\{fixture\.([^}]+)\}\}/g, (m, k) => (k in fixtures ? String(fixtures[k]) : m));
  }
  if (Array.isArray(node)) return node.map((n) => resolveFixtures(n, fixtures));
  if (node && typeof node === "object") {
    return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, resolveFixtures(v, fixtures)]));
  }
  return node;
}

export function prepareScenario(raw) {
  const parsed = JSON.parse(raw);
  const fixtures = parsed.fixtures ?? {};
  return {
    ...parsed,
    steps: resolveFixtures(parsed.steps ?? [], fixtures),
    assertions: resolveFixtures(parsed.assertions ?? [], fixtures),
  };
}

export const stepId = (i) => `step-${String(i + 1).padStart(2, "0")}`;
export const assertId = (a, i) => `assert-${typeof a === "string" ? a : a.id || i + 1}`;

export function firstLine(e) {
  return String(e && e.message ? e.message : e).split("\n")[0];
}

export function stepResult(scenario, i, outcome, note, evidence = [], extra = {}) {
  return {
    id: stepId(i),
    category: scenario.category || "functional",
    title: `Step ${i + 1}: ${scenario.steps[i].action}`,
    outcome,
    note,
    evidence,
    ...extra,
  };
}

export function assertionResult(scenario, a, i, outcome, note, evidence = []) {
  const id = typeof a === "string" ? a : a.id || `assertion-${i + 1}`;
  const isA11y = typeof a === "object" && a.type === "a11y_no_violations";
  return {
    id: assertId(a, i),
    category: isA11y ? "accessibility" : scenario.category || "functional",
    title: isA11y ? `axe-core accessibility check: ${id}` : `Assertion: ${id}`,
    outcome,
    note,
    evidence,
  };
}

export function allNotChecked(scenario, reason) {
  return [
    ...(scenario.steps || []).map((_, i) => stepResult(scenario, i, "not_checked", reason)),
    ...(scenario.assertions || []).map((a, i) => assertionResult(scenario, a, i, "not_checked", reason)),
  ];
}

export function normalizeExpect(e) {
  if (e == null) return null;
  if (typeof e === "string") return { type: "custom", description: e };
  return e;
}

export const NOT_FEASIBLE = {
  command_exit_zero: "Shell commands are not executed by the WebdriverIO adapter.",
  custom: "Custom expectations have no machine-evaluable definition.",
};

export const UNSUPPORTED_ACTION = {
  upload: "File upload is not supported by the WebdriverIO adapter; do it manually.",
};

/**
 * Desktop `restart_app`: `relaunch()` (see restart.mjs) terminates the app process and starts it
 * again, then `browser.reloadSession()` opens a new WebDriver session on it. Without `relaunch`
 * only the session is reloaded, which keeps the app process. Nothing touches the app data
 * directory, so persistent storage (files, localStorage, IndexedDB, databases) stays. The restart
 * is only confirmed when an in-memory marker set in the page before it is gone afterwards;
 * otherwise it is reported as not performed, never assumed.
 * Returns `{ ok: true }` or `{ ok: false, note }` (the step becomes `not_checked` with that note).
 */
export async function restartApp(browser, token = `aqk-${Date.now()}-${Math.random().toString(36).slice(2)}`, { relaunch } = {}) {
  try {
    await browser.execute((t) => {
      window.__aqkRestartMarker = t;
    }, token);
  } catch (e) {
    return { ok: false, note: `restart_app not performed: the app page is not reachable (${firstLine(e)}).` };
  }
  if (relaunch) {
    const r = await relaunch();
    if (!r.ok) return { ok: false, note: `restart_app not performed: ${r.note}` };
  }
  try {
    await browser.reloadSession();
  } catch (e) {
    return { ok: false, note: `restart_app not performed: the WebDriver session could not be restarted (${firstLine(e)}).` };
  }
  let marker;
  try {
    marker = await browser.execute(() => window.__aqkRestartMarker ?? null);
  } catch (e) {
    return { ok: false, note: `restart_app not confirmed: the restarted app did not answer (${firstLine(e)}).` };
  }
  if (marker === token) {
    return {
      ok: false,
      note: "restart_app not confirmed: the app kept its in-memory state, so the application was not restarted.",
    };
  }
  return { ok: true };
}

/**
 * `persisted_after_restart`: after a confirmed `restart_app`, the `target` must be visible (or,
 * with a `value`, contain it). `passed` needs evidence: if `capture()` cannot save it the result
 * is `not_checked`. `evaluate(cond)` evaluates a plain condition; `capture()` returns an evidence path.
 */
export async function evaluatePersisted(cond, { restarted, evaluate, capture }) {
  if (!restarted) {
    return { outcome: "not_checked", note: "No restart_app step ran before this check, so persistence was not exercised." };
  }
  if (cond.target == null) return { outcome: "not_checked", note: "No `target` given to look for after the restart." };
  const r = await evaluate({ ...cond, type: cond.value != null ? "text_contains" : "visible" });
  const note = `After restart: ${r.note}`;
  if (r.outcome !== "passed") return { ...r, note };
  let evidence;
  try {
    evidence = await capture();
  } catch (e) {
    return { outcome: "not_checked", note: `${note} Evidence could not be saved (${firstLine(e)}), so it is not reported as passed.` };
  }
  return { outcome: "passed", note, evidence: [evidence] };
}

/** Same matching as aqk-core `host_allowed`: `host`, `host:port`, `*.host` (subdomains only). */
export function hostAllowed(href, allowedHosts) {
  const u = new URL(href);
  // The app's own pages are no network target: file:// and Tauri's tauri: scheme.
  if (u.protocol === "file:" || u.protocol === "tauri:") return true;
  if (u.protocol !== "http:" && u.protocol !== "https:") return false;
  const host = u.hostname.replace(/^\[|\]$/g, "").toLowerCase();
  const port = Number(u.port || (u.protocol === "https:" ? 443 : 80));
  return allowedHosts.some((entry) => {
    let pattern = entry;
    let entryPort = null;
    const v6 = entry.match(/^\[(.+)\](?::(\d+))?$/);
    if (v6) {
      pattern = v6[1];
      entryPort = v6[2] ? Number(v6[2]) : null;
    } else if (entry.split(":").length === 2) {
      const [h, p] = entry.split(":");
      if (/^\d+$/.test(p)) {
        pattern = h;
        entryPort = Number(p);
      }
    }
    if (entryPort !== null && entryPort !== port) return false;
    if (pattern.startsWith("*.")) {
      const suffix = pattern.slice(1);
      return host.length > suffix.length && host.endsWith(suffix);
    }
    return pattern === host;
  });
}

export function parseAllowedHosts(env) {
  return (env ?? "localhost,127.0.0.1,::1,*.localhost,*.test")
    .split(",")
    .map((h) => h.trim().toLowerCase())
    .filter(Boolean);
}

/** Text comparison of `text_contains` / `text_equals`. */
export function textMatches(type, got, want) {
  return type === "text_equals" ? got === want : got.includes(want);
}

export function countMatches(type, n, want) {
  return type === "count_equals" ? n === want : n >= want;
}

/** "800x600", "800,600" or [800, 600] -> [w, h] or null. */
export function parseSize(v) {
  const [w, h] = (Array.isArray(v) ? v : String(v).split(/[x,]/)).map(Number);
  return w && h ? [w, h] : null;
}

export function visualEvidenceName(id) {
  return `visual-${String(id).replace(/[^A-Za-z0-9._-]/g, "_")}.png`;
}

/**
 * Page-side target resolver, executed in the webview via `browser.execute(findAllInPage, target)`;
 * returns one unique CSS path per match.
 * Self-contained (it is serialized). Mirrors the Playwright locators: string = label, button,
 * link or exact text; object = test_id | selector | role(+label/text) | label | text.
 */
export function findAllInPage(target) {
  const norm = (s) => (s || "").replace(/\s+/g, " ").trim();
  const all = (sel) => Array.from(document.querySelectorAll(sel));
  const IMPLICIT = {
    button: "button,input[type=button],input[type=submit],input[type=reset],[role=button]",
    link: "a[href],[role=link]",
    textbox:
      "input:not([type]),input[type=text],input[type=email],input[type=search],input[type=tel],input[type=url],input[type=password],textarea,[role=textbox]",
    checkbox: "input[type=checkbox],[role=checkbox]",
    radio: "input[type=radio],[role=radio]",
    combobox: "select,[role=combobox]",
    heading: "h1,h2,h3,h4,h5,h6,[role=heading]",
    listitem: "li,[role=listitem]",
    list: "ul,ol,[role=list]",
    img: "img,[role=img]",
    tab: "[role=tab]",
    dialog: "dialog,[role=dialog]",
    row: "tr,[role=row]",
    cell: "td,[role=cell]",
    switch: "[role=switch]",
    menuitem: "[role=menuitem]",
  };
  const nameOf = (el) => {
    const aria = el.getAttribute("aria-label");
    if (aria) return norm(aria);
    const by = el.getAttribute("aria-labelledby");
    if (by) {
      const t = by
        .split(/\s+/)
        .map((id) => (document.getElementById(id) || {}).textContent || "")
        .join(" ");
      if (norm(t)) return norm(t);
    }
    if (el.labels && el.labels.length) return norm(Array.from(el.labels).map((l) => l.textContent).join(" "));
    if (el.tagName === "INPUT" && /^(button|submit|reset)$/.test(el.type)) return norm(el.value);
    if (el.tagName === "IMG") return norm(el.getAttribute("alt"));
    return norm(el.textContent) || norm(el.getAttribute("title")) || norm(el.getAttribute("placeholder"));
  };
  const matches = (have, want) => have.toLowerCase().includes(norm(want).toLowerCase());
  const byLabel = (s) =>
    all("input,textarea,select,[aria-label],[aria-labelledby]").filter((el) => matches(nameOf(el), s));
  const byRole = (role, name) =>
    all(IMPLICIT[role] || `[role="${role}"]`).filter((el) => !name || matches(nameOf(el), name));
  const byText = (s, exact) =>
    all("body *").filter((el) => {
      if (/^(SCRIPT|STYLE|NOSCRIPT)$/.test(el.tagName)) return false;
      const own = norm(
        Array.from(el.childNodes)
          .filter((n) => n.nodeType === 3)
          .map((n) => n.textContent)
          .join(" "),
      );
      return exact ? own === norm(s) : own.includes(norm(s));
    });
  const byLabelOrText = (s) => {
    const l = byLabel(s);
    if (l.length) return l;
    const r = [...byRole("button", s), ...byRole("link", s)];
    if (r.length) return r;
    return byText(s, true);
  };
  // The embedded WebDriver provider returns null for DOM elements handed back from a script, so the
  // matches leave the page as unique CSS paths that the runner resolves with `$(path)`.
  const cssPath = (el) => {
    const parts = [];
    for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
      if (n === document.documentElement) {
        parts.unshift("html");
        break;
      }
      const same = Array.from(n.parentElement.children).filter((c) => c.tagName === n.tagName);
      parts.unshift(`${n.tagName.toLowerCase()}:nth-of-type(${same.indexOf(n) + 1})`);
    }
    return parts.join(" > ");
  };
  const find = () => {
    if (target == null) return [];
    if (typeof target === "string") return byLabelOrText(target);
    if (target.test_id) return all(`[data-testid="${String(target.test_id).replace(/"/g, '\\"')}"]`);
    if (target.selector) return all(target.selector);
    if (target.role) return byRole(target.role, target.label || target.text);
    if (target.label) return byLabelOrText(target.label);
    if (target.text) return byText(target.text, false);
    return [];
  };
  return find().map(cssPath);
}

/**
 * Page-side hook collecting console errors and uncaught exceptions. Self-contained (it is serialized).
 *
 * Windows (WebView2): tauri-plugin-wdio-webdriver returns async script results with
 * `chrome.webview.postMessage('{"handler":"webdriver_async",...,"error":null}')`. Tauri's own IPC
 * handler receives every web message too, fails to parse that one as an invoke request and evals
 * `console.error("JSON error: invalid type: ..., expected u32 at line 1 column N")`. Each such
 * driver message is counted here and cancels exactly one matching console error; anything else,
 * including the same text without a preceding driver message, is still recorded.
 */
export function installErrorHook() {
  if (window.__aqkErrors) return;
  window.__aqkErrors = [];
  let driverMessages = 0;
  const wv = window.chrome && window.chrome.webview;
  if (wv && typeof wv.postMessage === "function") {
    const post = wv.postMessage;
    try {
      wv.postMessage = function (m) {
        if (typeof m === "string" && m.startsWith('{"handler":"webdriver_async",')) driverMessages++;
        return post.apply(this, arguments);
      };
    } catch {
      // not patchable: the driver's parse errors stay recorded
    }
  }
  const driverIpcNoise = (args) =>
    args.length === 1 && /^JSON error: invalid type: .+, expected u32 at line 1 column \d+$/.test(String(args[0]));
  const orig = console.error;
  console.error = function (...args) {
    try {
      if (driverMessages > 0 && driverIpcNoise(args)) driverMessages--;
      else window.__aqkErrors.push(args.map((a) => (a && a.message) || String(a)).join(" "));
    } catch {
      // never break the app under test
    }
    return orig.apply(this, args);
  };
  // The WebDriver's own helper scripts throw "stale element reference" when the adapter touches an
  // element the app just removed; that is no app error.
  const driverNoise = (m) => /^(Error: )?stale element reference$/.test(String(m));
  window.addEventListener("error", (e) => {
    if (!driverNoise(e.message)) window.__aqkErrors.push(`Uncaught: ${e.message}`);
  });
  window.addEventListener("unhandledrejection", (e) => {
    const msg = (e.reason && e.reason.message) || e.reason;
    if (!driverNoise(msg)) window.__aqkErrors.push(`Uncaught: ${msg}`);
  });
}

// ---- raw W3C element handling, session lifecycle -------------------------------------------

/** W3C web element identifier key (what `browser.execute` returns for DOM nodes). */
export const ELEMENT_KEY = "element-6066-11e4-a52e-4f735466cecf";

/** Element reference object (as returned by execute) -> W3C element id string, or null. */
export function elementId(ref) {
  if (typeof ref === "string") return ref;
  return (ref && (ref[ELEMENT_KEY] || ref.ELEMENT)) || null;
}

export const elementRef = (id) => ({ [ELEMENT_KEY]: id });

export const DEFAULT_SESSION_TIMEOUT_MS = 60 * 60 * 1000;

/** `AQK_SESSION_TIMEOUT_MS` (milliseconds, positive integer) or the 60 minute default. */
export function parseSessionTimeout(raw) {
  const n = Number(raw);
  return raw != null && raw !== "" && Number.isFinite(n) && n > 0 ? Math.round(n) : DEFAULT_SESSION_TIMEOUT_MS;
}

export function formatDuration(ms) {
  if (ms % 60000 === 0) return `${ms / 60000} min`;
  return ms >= 60000 ? `${(ms / 60000).toFixed(1)} min` : `${Math.round(ms / 1000)} s`;
}

/** Delay before poll attempt `n` (0-based): short at first, capped, so the driver is not hammered. */
export function pollDelay(n) {
  return Math.min(10 * 2 ** n, 100);
}

/** The embedded driver aborted a command (`This operation was aborted`): usually transient. */
export function isAbortError(e) {
  return /operation was aborted/i.test(String(e && e.message ? e.message : e));
}

/** The WebDriver session or the app behind it is gone; further commands cannot work. */
export function isSessionDead(e) {
  return /sessionId is required|invalid session id|no such window|session (?:not created|deleted)|ECONNREFUSED|ECONNRESET|socket hang up|operation was aborted/i.test(
    String(e && e.message ? e.message : e),
  );
}

/** Steps/assertions after the first `done` results, all `not_checked` with `reason`. */
export function remainingNotChecked(scenario, done, reason) {
  const steps = scenario.steps || [];
  const assertions = scenario.assertions || [];
  const out = [];
  for (let k = done; k < steps.length + assertions.length; k++) {
    out.push(
      k < steps.length
        ? stepResult(scenario, k, "not_checked", reason)
        : assertionResult(scenario, assertions[k - steps.length], k - steps.length, "not_checked", reason),
    );
  }
  return out;
}

/**
 * Page-side `<select>` helper, run via `browser.execute(selectInPage, ref, wanted, mutate)`.
 * Matches options by value or visible text. With `mutate` it selects them and dispatches bubbling
 * `input` and `change` events. Returns what is selected afterwards, so the caller can verify.
 * Self-contained (it is serialized).
 */
export function selectInPage(el, wanted, mutate) {
  const opts = Array.from(el.options || []);
  const hit = wanted.map((w) => opts.find((o) => o.value === w) || opts.find((o) => (o.textContent || "").trim() === w));
  const missing = wanted.filter((_, i) => !hit[i]);
  if (mutate && !missing.length) {
    if (el.multiple) opts.forEach((o) => (o.selected = hit.includes(o)));
    else hit[hit.length - 1].selected = true;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }
  const values = opts.filter((o) => o.selected).map((o) => o.value);
  const applied = !missing.length && (el.multiple ? hit.every((o) => o.selected) : hit[hit.length - 1].selected);
  return { missing, values, applied };
}

/** The element was removed from the DOM after it was located. */
export function isStaleError(e) {
  return /no longer attached|stale element/i.test(String(e && e.message ? e.message : e));
}

/**
 * Page-side actionability probe, run via `browser.execute(actionabilityInPage, ref)`. Scrolls the
 * element into view if needed and reports its rect plus the first failing condition (`reason`):
 * detached, not visible, disabled, or another element on top at the click point. Self-contained.
 */
export function actionabilityInPage(el) {
  const describe = (n) =>
    n ? `<${n.tagName.toLowerCase()}${n.id ? `#${n.id}` : ""}${typeof n.className === "string" && n.className.trim() ? `.${n.className.trim().split(/\s+/).join(".")}` : ""}>` : "nothing";
  if (!el.isConnected) return { reason: "element is detached from the DOM" };
  let r = el.getBoundingClientRect();
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  if (r.width > 0 && r.height > 0 && (r.bottom < 0 || r.right < 0 || r.top > vh || r.left > vw)) {
    el.scrollIntoView({ block: "center", inline: "center" });
    r = el.getBoundingClientRect();
  }
  const cs = getComputedStyle(el);
  if (r.width === 0 || r.height === 0 || cs.visibility === "hidden" || cs.display === "none") {
    return { reason: "element is not visible" };
  }
  if (el.disabled || el.getAttribute("aria-disabled") === "true") return { reason: "element is disabled" };
  // Click point: center of the part of the element inside the viewport.
  const x = (Math.max(r.left, 0) + Math.min(r.right, vw)) / 2;
  const y = (Math.max(r.top, 0) + Math.min(r.bottom, vh)) / 2;
  const top = document.elementFromPoint(x, y);
  if (!top || !(top === el || el.contains(top))) {
    const tr = top ? top.getBoundingClientRect() : null;
    const box = (q) => `${Math.round(q.x)},${Math.round(q.y)} ${Math.round(q.width)}x${Math.round(q.height)}`;
    return { reason: `${describe(top)}${tr ? ` (${box(tr)})` : ""} covers the click point ${Math.round(x)},${Math.round(y)} of the element (${box(r)})`, rect: [r.x, r.y, r.width, r.height], blocked: true };
  }
  return { reason: null, rect: [r.x, r.y, r.width, r.height] };
}

/** Rects equal within sub-pixel noise. */
export function rectsEqual(a, b) {
  return !!a && !!b && a.every((v, i) => Math.abs(v - b[i]) < 0.5);
}

/** One actionability poll step: `ready` once two consecutive probes agree on a stable, clear rect. */
export function actionabilityStep(prev, cur) {
  if (cur.reason) return { ready: false, prev: null };
  return { ready: rectsEqual(prev, cur.rect), prev: cur.rect };
}

/**
 * Page-side visibility probe, run via `browser.execute(visibilityProbeInPage, ms)`: the page's
 * `visibilityState` and how many requestAnimationFrame callbacks ran within `ms`. Resolves through
 * `setTimeout`, which keeps running while the webview pauses rAF. Self-contained (it is serialized).
 */
export function visibilityProbeInPage(ms) {
  return new Promise((resolve) => {
    let frames = 0;
    const tick = () => {
      frames++;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    setTimeout(() => resolve({ visibility: document.visibilityState, focused: document.hasFocus(), frames }), ms);
  });
}

/**
 * Run warning for a probe result, or null when the window was visible and rAF ran. `when` says
 * where the probe ran ("at session start", "after step-03"). macOS WKWebView pauses rendering and
 * rAF while the app window is hidden or fully covered (#22).
 */
export function visibilityWarning(probe, when) {
  if (!probe || (probe.visibility !== "hidden" && probe.frames > 0)) return null;
  const state = probe.visibility === "hidden" ? "the page reported visibilityState \"hidden\"" : "the page was visible";
  return `App window not rendering ${when}: ${state} and no requestAnimationFrame callback ran, so work the app defers to the next frame did not happen. Keep the app window visible and uncovered during the run (see docs/guides/automated-runs.md).`;
}

/** In-page: the element's box ([x, y, w, h], CSS px in the viewport), or null when it has no size. */
export function rectInPage(el) {
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 ? [r.x, r.y, r.width, r.height] : null;
}

/** One-line description of a probe result for failure notes: "visibilityState=visible, hasFocus=false, 0 rAF callbacks". */
export function describeProbe(probe) {
  if (!probe) return "render probe unavailable";
  return `visibilityState=${probe.visibility}, hasFocus=${probe.focused}, ${probe.frames} rAF callbacks in the probe window`;
}
