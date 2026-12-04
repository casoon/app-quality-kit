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

export function stepResult(scenario, i, outcome, note, evidence = []) {
  return {
    id: stepId(i),
    category: scenario.category || "functional",
    title: `Step ${i + 1}: ${scenario.steps[i].action}`,
    outcome,
    note,
    evidence,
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

/** Page-side hook collecting console errors and uncaught exceptions. */
export function installErrorHook() {
  if (window.__aqkErrors) return;
  window.__aqkErrors = [];
  const orig = console.error;
  console.error = function (...args) {
    try {
      window.__aqkErrors.push(args.map((a) => (a && a.message) || String(a)).join(" "));
    } catch {
      // never break the app under test
    }
    return orig.apply(this, args);
  };
  window.addEventListener("error", (e) => window.__aqkErrors.push(`Uncaught: ${e.message}`));
  window.addEventListener("unhandledrejection", (e) =>
    window.__aqkErrors.push(`Uncaught: ${(e.reason && e.reason.message) || e.reason}`),
  );
}
