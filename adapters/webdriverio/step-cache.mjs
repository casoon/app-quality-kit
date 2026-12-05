/**
 * Cache-first resolution of scenario steps (pure logic, no WebdriverIO import; see test/step-cache.test.mjs).
 * Same contract as adapters/playwright/step-cache.mjs; each adapter directory ships on its own.
 *
 * `aqk` validates the step cache (scenario step hash, app state) and hands the valid entries over as
 * AQK_STEP_CACHE_JSON: `{"<step number>": <concrete target>}`.
 */

/** A cached target gets a short try: when it is stale the step falls back to its own target. */
export const CACHED_TRY_TIMEOUT_MS = 2000;

/** Thrown when the cached target and the step's own target both failed: an agent has to resolve the step again. */
export class StaleCacheError extends Error {
  constructor(cachedMessage, ownMessage) {
    super(`cached target failed (${cachedMessage}) and the scenario's own target failed (${ownMessage})`);
    this.name = "StaleCacheError";
  }
}

/** Parses AQK_STEP_CACHE_JSON into a Map of 0-based step index to target; invalid input is an empty cache. */
export function parseStepCache(raw) {
  const out = new Map();
  if (!raw) return out;
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return out;
  }
  for (const [n, target] of Object.entries(parsed ?? {})) {
    const i = Number(n) - 1;
    if (Number.isInteger(i) && i >= 0 && target && typeof target === "object") out.set(i, target);
  }
  return out;
}

/**
 * Performs `step` with `perform(step, {timeout?})`, trying the cached target first.
 * Returns `{ value, resolution, target, note? }`; `resolution` is "cache" when the cached target
 * worked and "scenario" otherwise. Throws the step's own error when there is no cache entry, and
 * a StaleCacheError when the cached target and the step's own target both fail.
 */
export async function performCacheFirst(step, cachedTarget, perform) {
  if (cachedTarget == null || step.target == null) {
    return { value: await perform(step), resolution: "scenario", target: step.target };
  }
  let cachedError;
  try {
    const value = await perform({ ...step, target: cachedTarget }, { timeout: CACHED_TRY_TIMEOUT_MS });
    return { value, resolution: "cache", target: cachedTarget };
  } catch (e) {
    cachedError = e;
  }
  try {
    const value = await perform(step);
    return {
      value,
      resolution: "scenario",
      target: step.target,
      note: "The cached target no longer worked; the scenario's own target was used. Re-resolve the step with an agent to refresh the cache.",
    };
  } catch (e) {
    throw new StaleCacheError(firstLine(cachedError), firstLine(e));
  }
}

function firstLine(e) {
  return String(e && e.message ? e.message : e).split("\n")[0];
}
