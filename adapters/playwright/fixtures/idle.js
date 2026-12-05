// ?mode=loop: a perpetual requestAnimationFrame loop with a little work per frame and an infinite
// CSS animation. ?mode=clean (default): nothing runs while the user does nothing.
if (new URLSearchParams(location.search).get("mode") === "loop") {
  const ticker = document.getElementById("ticker");
  let n = 0;
  (function tick() {
    n++;
    const end = performance.now() + 2; // ~2 ms of script per frame
    while (performance.now() < end) {
      /* burn CPU */
    }
    ticker.textContent = `frame ${n}`;
    requestAnimationFrame(tick);
  })();
  document.getElementById("spinner").classList.add("spin");
}
