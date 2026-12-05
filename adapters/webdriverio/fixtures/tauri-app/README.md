# Tauri fixture app

Minimal Tauri v2 app (plain HTML, note saved to `localStorage`) for live runs of the WebdriverIO
adapter. Not part of the root Cargo workspace; build output stays out of git.

```sh
cd src-tauri
cargo tauri build --debug --features e2e --no-bundle --config tauri.e2e.conf.json
```

The `e2e` feature compiles `tauri-plugin-wdio` and `tauri-plugin-wdio-webdriver`; the permissions
for them are granted only through `tauri.e2e.conf.json`. Point `application.binary` of a project at
the built `aqk-tauri-fixture` (under `$CARGO_TARGET_DIR/debug/`) and run a scenario that fills the
`Note` field and clicks `Save`; the value shows up in `[data-testid=stored]`.

`Cargo.lock` is committed because `tauri-macros` must stay on 2.6.x for `tauri` 2.11.6.
