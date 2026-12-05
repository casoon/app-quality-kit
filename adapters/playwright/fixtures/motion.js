// Scroll behaviour of motion.html. ?mode=jank: a long synchronous scroll handler with layout
// thrashing (long animation frames) and a late banner that shifts the content (layout shift).
// ?mode=clean: a passive, cheap handler.
const mode = new URLSearchParams(location.search).get("mode") === "jank" ? "jank" : "clean";

function busy(ms) {
  const end = performance.now() + ms;
  while (performance.now() < end) {
    /* burn CPU */
  }
}

// A grid of small cells: every read after a write forces a synchronous layout of all of them.
const grid = document.getElementById("grid");
for (let i = 0; i < 400; i++) {
  const cell = document.createElement("span");
  cell.className = "cell";
  cell.textContent = String(i);
  grid.append(cell);
}
const cells = grid.children;
let flip = false;
function onScrollJank() {
  flip = !flip;
  for (const cell of cells) {
    cell.style.width = `${(flip ? 40 : 44) + (cell.offsetWidth % 2)}px`; // read, then write: layout thrashing
  }
  busy(300);
}

function onScrollClean() {
  document.getElementById("pos").textContent = `scrollY ${Math.round(scrollY)}`;
}

if (mode === "jank") {
  window.addEventListener("scroll", onScrollJank);
  setTimeout(() => {
    const banner = document.createElement("div");
    banner.id = "late-banner";
    banner.textContent = "Late banner (shifts the content below)";
    banner.style.cssText = "height:240px;background:#fde68a";
    document.body.prepend(banner);
  }, 300);
} else {
  window.addEventListener("scroll", onScrollClean, { passive: true });
}

// Environment readout for the `emulate` action.
const env = document.getElementById("env");
function showEnv() {
  env.textContent = `reduced-motion:${matchMedia("(prefers-reduced-motion: reduce)").matches} width:${innerWidth}`;
}
matchMedia("(prefers-reduced-motion: reduce)").addEventListener("change", showEnv);
addEventListener("resize", showEnv);
showEnv();
