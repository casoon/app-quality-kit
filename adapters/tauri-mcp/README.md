# Tauri MCP Adapter (`tauri-mcp`)

Connects AI agents (Codex, Claude Code) to a running **Tauri v2** application in development/test mode using [`mcp-server-tauri`](https://github.com/hypothesi/mcp-server-tauri).

## Security Requirement

**Never ship the Tauri MCP bridge in production builds.**

Always gate the Tauri MCP plugin behind an optional feature flag in `src-tauri/Cargo.toml`:

```toml
[dependencies]
tauri-plugin-mcp = { version = "0.1", optional = true }

[features]
default = []
aqk-test = ["dep:tauri-plugin-mcp"]
```

`aqk doctor` verifies `src-tauri/Cargo.toml` and fails if an unguarded MCP bridge is detected.

## Capabilities

- DOM snapshots & accessibility tree inspection
- Screenshots at configured window sizes and themes
- Clicking, typing, keyboard navigation
- Console log and IPC traffic monitoring

## MCP Server Configuration

See [`mcp-config.json`](mcp-config.json) for a drop-in MCP client entry.
