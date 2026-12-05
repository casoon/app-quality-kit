// Run with: node --test motion-audit.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  PAUSE_PATTERN,
  classifyProperty,
  cssPath,
  elementLabel,
  evaluateCompositor,
  evaluateReducedMotion,
  toKebab,
} from "./motion-audit.mjs";

test("property classification: layout and paint count, transform/opacity/clip-path do not", () => {
  for (const p of ["top", "left", "width", "height", "marginLeft", "padding-top", "inset", "maxHeight", "borderTopWidth"]) {
    assert.equal(classifyProperty(p), "layout", p);
  }
  for (const p of ["boxShadow", "filter", "backdrop-filter"]) assert.equal(classifyProperty(p), "paint", p);
  for (const p of ["transform", "opacity", "clipPath", "translate"]) assert.equal(classifyProperty(p), "compositor", p);
  for (const p of ["color", "background-color", "cssFloat"]) assert.equal(classifyProperty(p), "other", p);
  assert.equal(toKebab("marginInlineStart"), "margin-inline-start");
});

// Minimal DOM: just what cssPath and elementLabel read.
function tree() {
  const doc = { getElementById: (id) => (id === "hero" ? hero : null) };
  const mk = (tag, parent, extra = {}) => {
    const n = { nodeType: 1, tagName: tag.toUpperCase(), id: "", className: "", parentElement: parent, firstElementChild: null, nextElementSibling: null, ownerDocument: doc, ...extra };
    if (parent) {
      const sibs = (parent.__kids ??= []);
      if (sibs.length) sibs[sibs.length - 1].nextElementSibling = n;
      else parent.firstElementChild = n;
      sibs.push(n);
    }
    return n;
  };
  const html = mk("html", null);
  const body = mk("body", html);
  const s1 = mk("section", body);
  const s2 = mk("section", body);
  const p1 = mk("p", s2, { className: "reveal in extra" });
  const p2 = mk("p", s2);
  const only = mk("div", s1);
  const hero = mk("div", s1, { id: "hero" });
  const inner = mk("span", hero);
  return { body, s2, p1, p2, only, hero, inner };
}

test("cssPath is structural, stops at body or a unique id, indexes repeated tags", () => {
  const t = tree();
  assert.equal(cssPath(t.p1), "body > section:nth-of-type(2) > p:nth-of-type(1)");
  assert.equal(cssPath(t.p2), "body > section:nth-of-type(2) > p:nth-of-type(2)");
  assert.equal(cssPath(t.inner), "div#hero > span");
  assert.equal(cssPath(t.only), "body > section:nth-of-type(1) > div:nth-of-type(1)");
  assert.equal(elementLabel(t.p1), "p.reveal.in");
  assert.equal(elementLabel(t.hero), "div#hero");
});

const anim = (over = {}) => ({ kind: "css_animation", name: "a", selector: "body > div", label: "div", pseudo: null, properties: ["transform"], play_state: "running", infinite: true, ...over });
const compositorData = (over = {}) => ({
  viewport: { width: 1280, height: 720 },
  elements_scanned: 10,
  truncated: false,
  animations_inspected: 1,
  animations: [anim()],
  declared_transitions: [],
  will_change: [],
  backdrop: [],
  content_visibility: [],
  listeners: [],
  instrumented: true,
  ...over,
});
const ev = (data, budgets = {}) => evaluateCompositor({ url: "http://x/", emulation: {}, budgets, data });

test("compositor: transform/opacity/clip-path animations are fine", () => {
  const r = ev(compositorData({ animations: [anim({ properties: ["transform", "opacity", "clipPath"] })] }));
  assert.equal(r.outcome, "passed");
  assert.equal(r.report.layout_animations.length, 0);
  assert.equal(r.report.animations_inspected, 1);
});

test("compositor: layout/paint animations and declared transitions fail with selectors and properties", () => {
  const r = ev(
    compositorData({
      animations: [anim({ properties: ["left", "marginLeft", "transform"], selector: "body > div.a", label: "div.a" })],
      declared_transitions: [
        { selector: "body > div.b", label: "div.b", property: "height", duration_ms: 400 },
        { selector: "body > div.b", label: "div.b", property: "box-shadow", duration_ms: 400 },
        { selector: "body > div.c", label: "div.c", property: "opacity", duration_ms: 400 },
        { selector: "body > div.d", label: "div.d", property: "all", duration_ms: 400 },
      ],
    }),
  );
  assert.equal(r.outcome, "failed");
  const [a, b] = r.report.layout_animations;
  assert.deepEqual(a.properties, ["left", "margin-left"]);
  assert.equal(a.selector, "body > div.a");
  assert.equal(b.kind, "declared_transition");
  assert.deepEqual(b.properties, ["box-shadow", "height"]);
  assert.equal(r.report.informational.transition_all.count, 1);
  assert.match(r.note, /div\.a \(left, margin-left\)/);
});

test("compositor: a running transition is not counted twice with its declaration", () => {
  const r = ev(
    compositorData({
      animations: [anim({ kind: "css_transition", properties: ["height"], selector: "body > div.b" })],
      declared_transitions: [{ selector: "body > div.b", label: "div.b", property: "height", duration_ms: 400 }],
    }),
  );
  assert.equal(r.report.layout_animations.length, 1);
});

test("compositor: will-change and backdrop-filter budgets, informational signals never decide", () => {
  const wc = Array.from({ length: 11 }, (_, i) => ({ selector: `e${i}`, label: `e${i}`, value: "transform" }));
  assert.equal(ev(compositorData({ will_change: wc })).outcome, "failed");
  assert.equal(ev(compositorData({ will_change: wc }), { max_will_change: 11 }).outcome, "passed");
  const big = { selector: "g", label: "g", value: "blur(8px)", position: "sticky", width: 1280, height: 400, area_ratio: 0.43, animated: false };
  const r = ev(compositorData({ backdrop: [big] }));
  assert.equal(r.outcome, "failed");
  assert.equal(r.report.backdrop_filter.max_area_ratio, 0.43);
  const info = ev(compositorData({ listeners: [{ type: "wheel", target: "window", explicit_passive: false }], content_visibility: [{ selector: "s", label: "section", height: 900 }] }));
  assert.equal(info.outcome, "passed");
  assert.equal(info.report.informational.non_passive_scroll_listeners.count, 1);
  assert.equal(info.report.informational.content_visibility_candidates.count, 1);
});

const reducedData = (over = {}) => ({ elements_checked: 4, hidden: [], infinite: [], pause_controls: [], smooth_scroll: false, ...over });
const rv = (data, extra = {}) =>
  evaluateReducedMotion({
    url: "http://x/",
    emulation: {},
    budgets: extra.budgets ?? {},
    options: { selector: "p", settle_ms: 500 },
    reduced: { applied_by_assertion: false, reloaded: false, media_matches: true },
    sweep: { positions: 3, scroll_height: 1500, viewport_height: 700 },
    data,
    raf: "raf" in extra ? extra.raf : { window_ms: 1000, callbacks: 0 },
  });
const hidden = { selector: "body > p", label: "p.reveal", reason: "opacity", opacity: 0, effective_opacity: 0, visibility: "visible", affected: 1, examples: ["body > p"] };
const inf = { type: "CSSAnimation", name: "spin", selector: "body > div", label: "div.spin", pseudo: null };

test("reduced motion: clean page passes", () => {
  const r = rv(reducedData());
  assert.equal(r.outcome, "passed");
  assert.equal(r.report.type, "reduced_motion_safe");
});

test("reduced motion: stuck hidden content and uncontrolled infinite animation fail", () => {
  const r = rv(reducedData({ hidden: [hidden], infinite: [inf] }));
  assert.equal(r.outcome, "failed");
  assert.equal(r.report.hidden_elements[0].selector, "body > p");
  assert.equal(r.report.infinite_animations[0].controlled, false);
  assert.match(r.note, /p\.reveal/);
  assert.match(r.note, /div\.spin/);
});

test("reduced motion: a visible pause control exempts infinite animations", () => {
  const r = rv(reducedData({ infinite: [inf], pause_controls: [{ selector: "button", label: "Pause", marked: false }] }));
  assert.equal(r.outcome, "passed");
  assert.equal(r.report.infinite_animations[0].controlled, true);
  assert.equal(r.report.pause_control.found, true);
});

test("reduced motion: rAF loop fails unless controlled; missing collector is not_checked", () => {
  const loop = { window_ms: 1000, callbacks: 60 };
  assert.equal(rv(reducedData(), { raf: loop }).outcome, "failed");
  const ok = rv(reducedData({ pause_controls: [{ selector: "b", label: "Stop", marked: true }] }), { raf: loop });
  assert.equal(ok.outcome, "passed");
  assert.equal(ok.report.budgets.find((b) => b.name === "max_raf_per_second").exempt, "a visible pause/stop control exists");
  assert.equal(rv(reducedData(), { raf: null }).outcome, "not_checked");
});

test("reduced motion: no element in the scroll path is not_checked, a failure still wins", () => {
  assert.equal(rv(reducedData({ elements_checked: 0 })).outcome, "not_checked");
  assert.equal(rv(reducedData({ elements_checked: 0, infinite: [inf] })).outcome, "failed");
});

test("pause pattern recognizes pause/stop wording and ignores unrelated labels", () => {
  const re = new RegExp(PAUSE_PATTERN, "i");
  for (const s of ["Pause", "Pause background animation", "Stop animation", "Turn off animations", "Disable motion"]) assert.ok(re.test(s), s);
  for (const s of ["Subscribe", "Start", "Stopwatch", "Pausenbrot"]) assert.ok(!re.test(s), s);
});
