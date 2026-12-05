// Run with: node --test test/step-cache.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { CACHED_TRY_TIMEOUT_MS, StaleCacheError, parseStepCache, performCacheFirst } from "../step-cache.mjs";

const step = { action: "click", target: "Save" };
const cached = { role: "button", label: "Save" };

test("parseStepCache keeps object targets by 0-based index and ignores bad input", () => {
  assert.deepEqual([...parseStepCache('{"2":{"test_id":"x"},"3":"str","0":{"a":1}}')], [[1, { test_id: "x" }]]);
  assert.equal(parseStepCache("not json").size, 0);
  assert.equal(parseStepCache(undefined).size, 0);
});

test("without a cache entry the step's own target is used", async () => {
  const seen = [];
  const r = await performCacheFirst(step, undefined, async (s) => seen.push(s.target));
  assert.equal(r.resolution, "scenario");
  assert.deepEqual(seen, ["Save"]);
});

test("a working cached target is used and nothing else is tried", async () => {
  const seen = [];
  const r = await performCacheFirst(step, cached, async (s, o) => seen.push([s.target, o?.timeout]));
  assert.equal(r.resolution, "cache");
  assert.deepEqual(r.target, cached);
  assert.deepEqual(seen, [[cached, CACHED_TRY_TIMEOUT_MS]]);
});

test("a failing cached target falls back to the step's own target", async () => {
  const r = await performCacheFirst(step, cached, async (s) => {
    if (s.target === cached) throw new Error("no element");
  });
  assert.equal(r.resolution, "scenario");
  assert.equal(r.target, "Save");
  assert.match(r.note, /cached target no longer worked/);
});

test("both targets failing is a StaleCacheError, never a pass", async () => {
  await assert.rejects(
    performCacheFirst(step, cached, async () => {
      throw new Error("no element");
    }),
    StaleCacheError,
  );
});

test("without a cache entry a failure is the step's own error", async () => {
  await assert.rejects(
    performCacheFirst(step, undefined, async () => {
      throw new Error("boom");
    }),
    /boom/,
  );
});
