/**
 * Pure helper utilities shared by the AQK Playwright scenario runner.
 */

export const IMPACT_TO_SEVERITY = {
  critical: "critical",
  serious: "major",
  moderate: "minor",
  minor: "improvement",
};

export const MOTION_ASSERTIONS = [
  "rendering_budget",
  "idle_budget",
  "reduced_motion_safe",
  "css_compositor_audit",
];

export const TYPED_ACTIONS = ["fill", "select", "upload"];

/** Replaces `{{fixture.<key>}}` in every string of steps and assertions. */
export function resolveFixtures(node, fixtures) {
  if (typeof node === "string") {
    return node.replace(/\{\{fixture\.([^}]+)\}\}/g, (m, k) =>
      k in fixtures ? String(fixtures[k]) : m,
    );
  }
  if (Array.isArray(node)) return node.map((n) => resolveFixtures(n, fixtures));
  if (node && typeof node === "object") {
    return Object.fromEntries(
      Object.entries(node).map(([k, v]) => [k, resolveFixtures(v, fixtures)]),
    );
  }
  return node;
}

export const stepId = (i) => `step-${String(i + 1).padStart(2, "0")}`;
export const assertId = (a, i) => `assert-${typeof a === "string" ? a : a.id || i + 1}`;

export function firstLine(e) {
  return String(e && e.message ? e.message : e).split("\n")[0];
}

/** The action of a step for `aqk scenario extract`; typed values are never copied, only the fixture name. */
export function stepRecord(s) {
  const rec = { action: s.action };
  if (s.target != null) rec.target = s.target;
  if (s.dialog != null) rec.dialog = s.dialog;
  if (s.value != null) {
    const m = typeof s.value === "string" ? /^\{\{fixture\.([^{}]+)\}\}$/.exec(s.value) : null;
    if (m) rec.fixture = m[1];
    else if (!TYPED_ACTIONS.includes(s.action) && typeof s.value !== "object") rec.value = s.value;
  }
  return rec;
}

const PAGE_CONTENT = ["visible", "text_contains", "text_equals", "attribute_equals", "enabled", "disabled", "custom"];

/** Whether an `expect` says what a page shows: a URL, an absent element or a count also fits a broken page. */
export function describesErrorPage(expect) {
  const e = normalizeExpect(expect);
  return e != null && PAGE_CONTENT.includes(e.type);
}

export function normalizeExpect(e) {
  if (e == null) return null;
  if (typeof e === "string") return { type: "custom", description: e };
  return e;
}

// Same matching as aqk-core `host_allowed`: `host`, `host:port`, `*.host` (subdomains only).
export function hostAllowed(href, allowedHosts) {
  const u = new URL(href);
  if (u.protocol === "file:") return true; // a local file is not a network target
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
