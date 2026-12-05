/**
 * Static motion audits for the `reduced_motion_safe` and `css_compositor_audit` assertions.
 *
 * `run-scenario.mjs` drives the page and collects raw data with the in-page functions below
 * (`collect*`, `markSeen`; they run inside the page and must stay self-contained). The `evaluate*`
 * functions are pure: they turn the raw data into budget verdicts and the evidence report. A budget
 * that could not be measured is `not_checked` with a reason, never `passed` (AGENTS.md).
 */
import { budget, stripNull, verdict } from "./motion-metrics.mjs";

export const REDUCED_DEFAULTS = {
  max_infinite_animations: 0,
  max_hidden_elements: 0,
  max_raf_per_second: 2,
  settle_ms: 500,
  selector: "main, section, article, h1, h2, h3, h4, h5, h6, p, li, img, figure, blockquote",
};
export const COMPOSITOR_DEFAULTS = {
  max_layout_animations: 0,
  max_will_change: 10,
  max_backdrop_filter_area_ratio: 0.25,
};
/** Opacity at or below this counts as invisible (stuck) content. */
export const HIDDEN_OPACITY = 0.05;
/** Length of the requestAnimationFrame observation after the sweep settled. */
export const RAF_WINDOW_MS = 1000;
export const SCROLL_LISTENER_TYPES = ["wheel", "mousewheel", "touchstart", "touchmove"];

const round = (n, d = 2) => (typeof n === "number" && Number.isFinite(n) ? Math.round(n * 10 ** d) / 10 ** d : n);

// ---- property classification --------------------------------------------------------------

const LAYOUT_RE =
  /^(top|left|right|bottom|inset(-(block|inline)(-(start|end))?)?|(min-|max-)?(width|height|inline-size|block-size)|margin(-[a-z]+)*|padding(-[a-z]+)*|flex-basis|gap|row-gap|column-gap|border(-[a-z]+)*-width)$/;
const PAINT = ["box-shadow", "filter", "backdrop-filter"];
const COMPOSITOR = ["transform", "opacity", "translate", "rotate", "scale", "clip-path"];

export function toKebab(prop) {
  return String(prop).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

/** `layout` and `paint` properties are what the audit counts; transform, opacity and clip-path are allowed. */
export function classifyProperty(prop) {
  const p = toKebab(prop);
  if (LAYOUT_RE.test(p)) return "layout";
  if (PAINT.includes(p)) return "paint";
  if (COMPOSITOR.includes(p)) return "compositor";
  return "other";
}

// ---- helpers that also run inside the page (serialized into the init script) --------------

/** Structural CSS path from the element up to `body` or the nearest unique id. Stable across class changes. */
export function cssPath(el) {
  const parts = [];
  for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
    const tag = n.tagName.toLowerCase();
    if (n.id && /^[A-Za-z_][\w-]*$/.test(n.id) && n.ownerDocument.getElementById(n.id) === n) {
      parts.unshift(`${tag}#${n.id}`);
      break;
    }
    if (tag === "html" || tag === "body") {
      parts.unshift(tag);
      break;
    }
    let same = 0;
    let index = 0;
    for (let s = n.parentElement && n.parentElement.firstElementChild; s; s = s.nextElementSibling) {
      if (s.tagName === n.tagName) {
        same++;
        if (s === n) index = same;
      }
    }
    parts.unshift(same > 1 ? `${tag}:nth-of-type(${index})` : tag);
  }
  return parts.join(" > ");
}

/** Short human label: tag, id and up to two classes. */
export function elementLabel(el) {
  if (!el || !el.tagName) return null;
  let s = el.tagName.toLowerCase();
  if (el.id) s += `#${el.id}`;
  const cls = typeof el.className === "string" ? el.className.trim().split(/\s+/).filter(Boolean).slice(0, 2) : [];
  if (cls.length) s += `.${cls.join(".")}`;
  return s;
}

/**
 * Init script body: exposes `window.__aqkAudit` (path helpers) and records scroll/touch listeners
 * registered through addEventListener, with their explicit `passive` option.
 */
function installAuditProbe(cssPathFn, labelFn, types) {
  if (window.__aqkAudit) return;
  const state = { cssPath: cssPathFn, label: labelFn, listeners: [], instrumented: true };
  Object.defineProperty(window, "__aqkAudit", { value: state, enumerable: false });
  const orig = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function (type, listener, options) {
    try {
      if (listener && types.includes(type)) {
        const passive = options && typeof options === "object" && typeof options.passive === "boolean" ? options.passive : null;
        state.listeners.push({ type, node: this, passive });
      }
    } catch {
      /* never break the page */
    }
    return orig.call(this, type, listener, options);
  };
}

/** Source for `context.addInitScript({ content })`. */
export function auditInitScript() {
  return `(${installAuditProbe.toString()})(${cssPath.toString()}, ${elementLabel.toString()}, ${JSON.stringify(SCROLL_LISTENER_TYPES)});`;
}

// ---- in-page collectors (self-contained: run via page.evaluate) ---------------------------


/** Raw data for `css_compositor_audit`. */
export function collectCompositor() {
  const A = window.__aqkAudit;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const all = [...document.querySelectorAll("*")];
  const els = all.slice(0, 5000).filter((el) => el.getClientRects().length > 0);
  const toMs = (s) => {
    const m = /^(-?\d*\.?\d+)(ms|s)$/.exec(String(s).trim());
    return m ? parseFloat(m[1]) * (m[2] === "s" ? 1000 : 1) : 0;
  };
  const animations = [];
  const animatedEls = new Set();
  const all_anims = document.getAnimations();
  for (const a of all_anims) {
    const eff = a.effect;
    const target = eff && eff.target;
    if (!target) continue;
    animatedEls.add(target);
    const type = a.constructor.name;
    const kind = type === "CSSTransition" ? "css_transition" : type === "CSSAnimation" ? "css_animation" : "web_animation";
    let properties = [];
    try {
      properties = [
        ...new Set(
          eff
            .getKeyframes()
            .flatMap((k) => Object.keys(k))
            .filter((k) => !["offset", "computedOffset", "easing", "composite"].includes(k)),
        ),
      ];
    } catch {
      /* no keyframes */
    }
    if (kind === "css_transition" && a.transitionProperty) properties = [a.transitionProperty];
    const t = eff.getComputedTiming ? eff.getComputedTiming() : null;
    animations.push({
      kind,
      name: a.animationName || a.transitionProperty || a.id || "",
      selector: A.cssPath(target),
      label: A.label(target),
      pseudo: eff.pseudoElement || null,
      properties,
      play_state: a.playState,
      infinite: t ? t.iterations === Infinity : false,
    });
  }
  const declared = [];
  const will_change = [];
  const backdrop = [];
  for (const el of els) {
    const cs = getComputedStyle(el);
    const props = cs.transitionProperty.split(",").map((s) => s.trim());
    const durs = cs.transitionDuration.split(",").map(toMs);
    props.forEach((p, i) => {
      const d = durs[i % durs.length];
      if (d > 0) declared.push({ selector: A.cssPath(el), label: A.label(el), property: p, duration_ms: d });
    });
    if (cs.willChange && cs.willChange !== "auto") {
      will_change.push({ selector: A.cssPath(el), label: A.label(el), value: cs.willChange });
    }
    const bf = cs.backdropFilter || cs.webkitBackdropFilter || "none";
    if (bf !== "none") {
      const r = el.getBoundingClientRect();
      const w = Math.min(r.width, vw);
      const h = Math.min(r.height, vh);
      backdrop.push({
        selector: A.cssPath(el),
        label: A.label(el),
        value: bf,
        position: cs.position,
        width: Math.round(r.width),
        height: Math.round(r.height),
        area_ratio: Math.round(((w * h) / (vw * vh)) * 1000) / 1000,
        animated: animatedEls.has(el),
      });
    }
  }
  const content_visibility = [];
  [...document.querySelectorAll("section, article")]
    .filter((el) => el.getClientRects().length > 0)
    .forEach((el, i) => {
      const r = el.getBoundingClientRect();
      if (i > 0 && r.height >= vh && getComputedStyle(el).contentVisibility === "visible") {
        content_visibility.push({ selector: A.cssPath(el), label: A.label(el), height: Math.round(r.height) });
      }
    });
  const rootish = (n) => n === window || n === document || n === document.documentElement || n === document.body;
  const seen = new Set();
  const listeners = [];
  for (const l of A.listeners) {
    const effective = l.passive ?? (["wheel", "mousewheel", "touchstart", "touchmove"].includes(l.type) && rootish(l.node));
    if (effective) continue;
    const target = l.node === window ? "window" : l.node === document ? "document" : l.node && l.node.tagName ? A.cssPath(l.node) : String(l.node);
    const key = `${l.type}|${target}|${l.passive}`;
    if (seen.has(key)) continue;
    seen.add(key);
    listeners.push({ type: l.type, target, explicit_passive: l.passive });
  }
  return {
    viewport: { width: vw, height: vh },
    elements_scanned: els.length,
    truncated: all.length > 5000,
    animations_inspected: all_anims.length,
    animations,
    declared_transitions: declared,
    will_change,
    backdrop,
    content_visibility,
    listeners,
    instrumented: Boolean(A.instrumented),
  };
}

/** Records the elements matching `selector` that are currently inside the viewport. */
export function markSeen(selector) {
  window.__aqkSeen ??= new Set();
  const vh = window.innerHeight;
  const vw = window.innerWidth;
  for (const el of document.querySelectorAll(selector)) {
    const r = el.getBoundingClientRect();
    if (r.width > 2 && r.height > 2 && r.bottom > 0 && r.top < vh && r.right > 0 && r.left < vw) window.__aqkSeen.add(el);
  }
}

/** Raw data for `reduced_motion_safe`, after the sweep: stuck content, infinite animations, pause controls. */
export function collectReducedMotion(opts) {
  const A = window.__aqkAudit;
  const seen = [...(window.__aqkSeen ?? [])];
  const groups = new Map();
  let checked = 0;
  for (const el of seen) {
    if (!el.isConnected || el.getClientRects().length === 0) continue;
    if (el.closest('[hidden], [aria-hidden="true"], [inert]')) continue;
    checked++;
    const cs = getComputedStyle(el);
    let effective = 1;
    let culprit = null;
    for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
      const o = parseFloat(getComputedStyle(n).opacity);
      effective *= o;
      if (!culprit && o <= opts.hidden_opacity) culprit = n;
    }
    const invisible = cs.visibility === "hidden" || cs.visibility === "collapse";
    if (effective > opts.hidden_opacity && !invisible) continue;
    const owner = culprit ?? el;
    const key = A.cssPath(owner);
    const g = groups.get(key) ?? {
      selector: key,
      label: A.label(owner),
      reason: invisible && !culprit ? "visibility" : "opacity",
      opacity: parseFloat(getComputedStyle(owner).opacity),
      effective_opacity: Math.round(effective * 1000) / 1000,
      visibility: getComputedStyle(owner).visibility,
      affected: 0,
      examples: [],
    };
    g.affected++;
    if (g.examples.length < 5) g.examples.push(A.cssPath(el));
    groups.set(key, g);
  }
  const infinite = [];
  for (const a of document.getAnimations()) {
    const t = a.effect && a.effect.getComputedTiming ? a.effect.getComputedTiming() : null;
    const target = a.effect && a.effect.target;
    if (a.playState !== "running" || !t || t.iterations !== Infinity || !target) continue;
    infinite.push({
      type: a.constructor.name,
      name: a.animationName || a.id || "",
      selector: A.cssPath(target),
      label: A.label(target),
      pseudo: (a.effect && a.effect.pseudoElement) || null,
    });
  }
  const re = new RegExp(opts.pause_pattern, "i");
  const controls = [];
  const visible = (el) => {
    if (el.getClientRects().length === 0 || el.closest('[hidden], [aria-hidden="true"], [inert]')) return false;
    return getComputedStyle(el).visibility === "visible";
  };
  const labelOf = (el) => {
    const by = (el.getAttribute("aria-labelledby") || "")
      .split(/\s+/)
      .map((id) => (document.getElementById(id) || {}).textContent || "")
      .join(" ");
    return (el.getAttribute("aria-label") || by || el.getAttribute("title") || el.textContent || el.value || "").trim().replace(/\s+/g, " ");
  };
  const q = '[data-aqk-pause-control], button, [role="button"], [role="switch"], a[href], input[type="button"], input[type="checkbox"]';
  for (const el of document.querySelectorAll(q)) {
    if (!visible(el)) continue;
    const label = labelOf(el);
    const marked = el.hasAttribute("data-aqk-pause-control");
    if (marked || re.test(label)) controls.push({ selector: A.cssPath(el), label: label.slice(0, 80), marked });
  }
  return {
    elements_checked: checked,
    hidden: [...groups.values()],
    infinite,
    pause_controls: controls,
    smooth_scroll: getComputedStyle(document.documentElement).scrollBehavior === "smooth",
  };
}

/** Case-insensitive pattern for the visible-text/label heuristic of a pause or stop control. */
export const PAUSE_PATTERN =
  "\\b(pause|stop|halt|freeze)\\b|\\b(turn|switch)\\s+off\\b.*\\b(animations?|motion)\\b|\\bdisable\\b.*\\b(animations?|motion)\\b";

// ---- pure evaluation ----------------------------------------------------------------------

function sortedUnique(list) {
  return [...new Set(list)].sort();
}

function layoutAnimationItems(data) {
  const items = [];
  const running = new Set();
  for (const a of data.animations) {
    const props = sortedUnique(a.properties.map(toKebab));
    const categories = Object.fromEntries(props.map((p) => [p, classifyProperty(p)]));
    props.forEach((p) => running.add(`${a.selector}|${p}`));
    const offending = props.filter((p) => ["layout", "paint"].includes(categories[p]));
    if (offending.length) {
      items.push({
        kind: a.kind,
        name: a.name,
        selector: a.selector,
        label: a.label,
        pseudo: a.pseudo,
        properties: offending,
        categories: Object.fromEntries(offending.map((p) => [p, categories[p]])),
        infinite: a.infinite,
        play_state: a.play_state,
      });
    }
  }
  const bySelector = new Map();
  const transitionAll = [];
  for (const t of data.declared_transitions) {
    const prop = toKebab(t.property);
    if (prop === "all") {
      transitionAll.push({ selector: t.selector, label: t.label, duration_ms: t.duration_ms });
      continue;
    }
    const cat = classifyProperty(prop);
    if (!["layout", "paint"].includes(cat) || running.has(`${t.selector}|${prop}`)) continue;
    const e = bySelector.get(t.selector) ?? {
      kind: "declared_transition",
      name: "",
      selector: t.selector,
      label: t.label,
      pseudo: null,
      properties: [],
      categories: {},
      infinite: false,
      play_state: "declared",
      duration_ms: t.duration_ms,
    };
    e.properties.push(prop);
    e.categories[prop] = cat;
    bySelector.set(t.selector, e);
  }
  for (const e of bySelector.values()) items.push({ ...e, properties: sortedUnique(e.properties) });
  return { items, transitionAll };
}

/**
 * @param m { url, emulation, budgets, data } with `data` from collectCompositor()
 * @returns { outcome, note, report }
 */
export function evaluateCompositor(m) {
  const b = { ...COMPOSITOR_DEFAULTS, ...stripNull(m.budgets) };
  const d = m.data;
  const { items, transitionAll } = layoutAnimationItems(d);
  const byValue = {};
  for (const w of d.will_change) byValue[w.value] = (byValue[w.value] ?? 0) + 1;
  const maxRatio = d.backdrop.reduce((mx, s) => Math.max(mx, s.area_ratio), 0);
  const budgets = [
    budget("max_layout_animations", "", b.max_layout_animations, items.length),
    budget("max_will_change", "", b.max_will_change, d.will_change.length),
    budget("max_backdrop_filter_area_ratio", "", b.max_backdrop_filter_area_ratio, round(maxRatio, 3)),
  ].filter(Boolean);
  const v = verdict(budgets, "Compositor audit", []);
  const offenders = items.slice(0, 3).map((i) => `${i.label} (${i.properties.join(", ")})`);
  const lead = items.length ? ` Layout/paint animations: ${offenders.join("; ")}.` : "";
  const notes = [];
  if (d.truncated) notes.push(`Only the first ${5000} elements were scanned for will-change, transitions and backdrop-filter.`);
  if (!d.animations_inspected && !d.declared_transitions.length) notes.push("No running animations or declared transitions were present when the audit ran; trigger them (scroll_sweep, hover) before this assertion for a meaningful result.");
  return {
    outcome: v.outcome,
    note: v.note + (v.outcome === "failed" ? lead : ""),
    report: {
      version: 1,
      type: "css_compositor_audit",
      url: m.url,
      outcome: v.outcome,
      emulation: m.emulation,
      viewport: d.viewport,
      elements_scanned: d.elements_scanned,
      notes,
      budgets,
      animations_inspected: d.animations_inspected,
      layout_animations: items,
      will_change: {
        count: d.will_change.length,
        by_value: byValue,
        elements: d.will_change.slice(0, 25),
      },
      backdrop_filter: {
        count: d.backdrop.length,
        max_area_ratio: round(maxRatio, 3),
        surfaces: [...d.backdrop].sort((x, y) => y.area_ratio - x.area_ratio).slice(0, 10),
      },
      informational: {
        note: "Reported only; these signals never change the outcome.",
        non_passive_scroll_listeners: { instrumented: d.instrumented, count: d.listeners.length, items: d.listeners.slice(0, 20) },
        content_visibility_candidates: { count: d.content_visibility.length, items: d.content_visibility.slice(0, 20) },
        transition_all: { count: transitionAll.length, items: transitionAll.slice(0, 20) },
      },
    },
  };
}

/**
 * @param m { url, emulation, budgets, options:{selector, settle_ms}, reduced:{applied_by_assertion, reloaded, media_matches},
 *            sweep:{positions, scroll_height, viewport_height}, data (collectReducedMotion), raf:{window_ms, callbacks}|null }
 * @returns { outcome, note, report }
 */
export function evaluateReducedMotion(m) {
  const b = { ...REDUCED_DEFAULTS, ...stripNull(m.budgets) };
  const d = m.data;
  const controlled = d.pause_controls.length > 0;
  const infinite = d.infinite.map((a) => ({ ...a, controlled }));
  const uncontrolled = infinite.filter((a) => !a.controlled);
  const rafPerSecond = m.raf && m.raf.window_ms > 0 ? round(m.raf.callbacks / (m.raf.window_ms / 1000)) : null;
  const budgets = [
    budget("max_infinite_animations", "", b.max_infinite_animations, uncontrolled.length),
    budget(
      "max_hidden_elements",
      "",
      b.max_hidden_elements,
      d.elements_checked > 0 ? d.hidden.length : null,
      `no element matching "${m.options.selector}" was in the viewport during the scroll sweep, so stuck content could not be checked`,
    ),
    budget("max_raf_per_second", "/s", b.max_raf_per_second, rafPerSecond, "the page collector is missing, so requestAnimationFrame callbacks were not counted"),
  ].filter(Boolean);
  const raf = budgets.find((x) => x.name === "max_raf_per_second");
  if (raf && raf.status === "failed" && controlled) {
    raf.status = "passed";
    raf.exempt = "a visible pause/stop control exists";
  }
  const v = verdict(budgets, "Reduced-motion check", []);
  const lead = [];
  if (d.hidden.length) lead.push(`stuck hidden: ${d.hidden.slice(0, 3).map((h) => `${h.label} (${h.reason} ${h.reason === "opacity" ? h.opacity : h.visibility})`).join("; ")}`);
  if (uncontrolled.length) lead.push(`infinite animation without pause control: ${uncontrolled.slice(0, 3).map((a) => `${a.label} (${a.name || a.type})`).join("; ")}`);
  if (raf && raf.status === "failed") lead.push(`requestAnimationFrame loop at ${rafPerSecond}/s`);
  return {
    outcome: v.outcome,
    note: v.note + (v.outcome === "failed" && lead.length ? ` ${lead.join(". ")}.` : ""),
    report: {
      version: 1,
      type: "reduced_motion_safe",
      url: m.url,
      outcome: v.outcome,
      emulation: { ...m.reduced, requested: "reduce", all: m.emulation },
      selector: m.options.selector,
      settle_ms: m.options.settle_ms,
      budgets,
      sweep: { ...m.sweep, elements_checked: d.elements_checked },
      hidden_elements: d.hidden,
      infinite_animations: infinite,
      pause_control: {
        found: controlled,
        heuristic: "visible element marked [data-aqk-pause-control], or a visible button/link/switch whose accessible name or text matches pause/stop/halt/freeze or 'turn off|disable animation/motion'",
        controls: d.pause_controls,
      },
      raf: m.raf ? { window_ms: m.raf.window_ms, callbacks: m.raf.callbacks, per_second: rafPerSecond } : null,
      informational: {
        note: "Reported only; these signals never change the outcome.",
        smooth_scroll_under_reduce: d.smooth_scroll,
      },
    },
  };
}
