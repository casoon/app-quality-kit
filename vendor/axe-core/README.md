# axe-core (vendored)

`axe.min.js` is axe-core 4.14.1 by Deque Systems, unmodified, licensed under the Mozilla Public
License 2.0 (see `LICENSE`). Source code: <https://github.com/dequelabs/axe-core>.

`aqk` embeds this file and serves it with `aqk axe serve` so an agent can scan a page in its own
browser or webview session. It is the same version the Playwright adapter pins
(`@axe-core/playwright` 4.14.1).

SHA-256 of `axe.min.js`:
`29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c`

To update: take `axe.min.js` and `LICENSE` from the `axe-core` npm package of the new version,
update the version here, in `adapters/playwright/package.json` and in
`crates/aqk-core/src/axe.rs` (`AXE_VERSION`), and the checksum above.
