import assert from "node:assert/strict";
import { test } from "node:test";
import { guardNavigation, isBlockedNavigation } from "./navigation-guard.mjs";

const hostAllowed = (url) => new URL(url).hostname === "localhost";

test("only http(s) addresses outside the allowed hosts are blocked", () => {
  assert.equal(isBlockedNavigation("https://example.com/", hostAllowed), true);
  assert.equal(isBlockedNavigation("http://localhost:1420/", hostAllowed), false);
  for (const url of ["about:blank", "data:text/html,x", "blob:http://localhost/1"]) {
    assert.equal(isBlockedNavigation(url, () => false), false, url);
  }
});

test("main frame requests to other hosts are cancelled, everything else continues", async () => {
  const sent = [];
  let paused;
  const cdp = {
    on: (_, handler) => (paused = handler),
    send: async (method, params) => {
      sent.push([method, params?.requestId, params?.errorReason]);
      return { frameTree: { frame: { id: "main" } } };
    },
  };
  const blocked = [];
  await guardNavigation({ newCDPSession: async () => cdp }, {}, { hostAllowed, onBlocked: (u) => blocked.push(u) });
  sent.length = 0;
  paused({ requestId: "1", frameId: "main", request: { url: "http://localhost/next" } });
  paused({ requestId: "2", frameId: "main", request: { url: "https://example.com/" } });
  paused({ requestId: "3", frameId: "iframe", request: { url: "https://example.com/embed" } });
  assert.deepEqual(sent, [
    ["Fetch.continueRequest", "1", undefined],
    ["Fetch.failRequest", "2", "Aborted"],
    ["Fetch.continueRequest", "3", undefined],
  ]);
  assert.deepEqual(blocked, ["https://example.com/"]);
});
