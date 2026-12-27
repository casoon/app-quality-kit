/**
 * Keeps the browser on allowed hosts. A `navigate` step is checked before it runs; links, form
 * submits, scripts and server redirects navigate on their own, so the main frame's document
 * requests are paused through CDP and a request to another host is cancelled before it is sent.
 * CDP is used because Playwright's `route` does not see redirects and disables the HTTP cache.
 * Sub-resources and iframes are not touched.
 */

/** True for an http(s) address outside the allowed hosts; other schemes are no network target. */
export function isBlockedNavigation(url, hostAllowed) {
  return /^https?:/i.test(url) && !hostAllowed(url);
}

/** Watches `page`; `onBlocked(url)` is called for every cancelled navigation. */
export async function guardNavigation(context, page, { hostAllowed, onBlocked }) {
  const cdp = await context.newCDPSession(page);
  const { frameTree } = await cdp.send("Page.getFrameTree");
  cdp.on("Fetch.requestPaused", ({ requestId, request, frameId }) => {
    const blocked = frameId === frameTree.frame.id && isBlockedNavigation(request.url, hostAllowed);
    if (blocked) onBlocked(request.url);
    const answer = blocked
      ? cdp.send("Fetch.failRequest", { requestId, errorReason: "Aborted" })
      : cdp.send("Fetch.continueRequest", { requestId });
    answer.catch(() => {}); // the page was closed or navigated on in the meantime
  });
  await cdp.send("Fetch.enable", { patterns: [{ urlPattern: "*", resourceType: "Document" }] });
}

/**
 * Reports and closes a new window that opens a blocked address. Its first request is sent before
 * a CDP session can be attached to the window, so it is noticed, not prevented.
 */
export function watchNewWindows(context, page, { hostAllowed, onBlocked }) {
  context.on("request", (request) => {
    if (!request.isNavigationRequest() || !isBlockedNavigation(request.url(), hostAllowed)) return;
    let frame = null;
    try {
      frame = request.frame();
    } catch {
      // the window is still being created: only a new window's own document has no frame yet
    }
    if (frame && (frame.parentFrame() || frame.page() === page)) return; // iframe, or guarded above
    onBlocked(request.url());
    const opened = frame ? Promise.resolve(frame.page()) : context.waitForEvent("page");
    opened.then((popup) => popup.close()).catch(() => {});
  });
}
