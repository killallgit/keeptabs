# Installing Keeptabs capture hooks

## Host behavior

| Host | Global destination | Project destination | Refresh |
| --- | --- | --- | --- |
| Claude Code | `$CLAUDE_CONFIG_DIR/settings.json`, default `~/.claude/settings.json` | `.claude/settings.local.json` for a personal project install | Normally picked up by the settings watcher; check `/hooks` or restart if needed. |
| Pi | `$PI_CODING_AGENT_DIR/extensions/keeptabs-capture.ts`, default `~/.pi/agent/extensions/keeptabs-capture.ts` | `.pi/extensions/keeptabs-capture.ts`; the project must be trusted for Pi to load it | Use `/reload` or restart. |

Claude sources: [hook locations and command hook input](https://code.claude.com/docs/en/hooks), [config directory override](https://code.claude.com/docs/en/permissions), [settings reload](https://code.claude.com/docs/en/settings). Pi 1.12.0 sources: `docs/extensions.md` (Extension Locations, Input Events, ExtensionContext, `pi.exec`), `docs/environment-variables.md`, `examples/extensions/input-transform.ts` in the installed `@earendil-works/pi-coding-agent` package. Pi's `--agent-dir` overrides the environment for that invocation; a separate installer cannot infer an invocation-only flag.

- Claude's `UserPromptSubmit` already sends JSON on stdin. Hook lists merge across settings files. Current Claude supports shell-free command hooks with `command` and `args`, including path placeholders such as `${CLAUDE_PROJECT_DIR}`. [Claude hooks reference](https://code.claude.com/docs/en/hooks)
- Pi extensions can observe `input` without changing or handling it. `event.text` is the raw input, `event.source` can distinguish extension-generated input, and `ctx.sessionManager.getSessionId()` supplies the session ID. The documented `pi.exec` options have no stdin parameter, so use a shell-free child process with a stdin pipe for the JSON. *(Pi 1.12.0 extension docs and `dist/core/exec.d.ts`)*

## First implementation

- `keeptabs hooks install <claude|pi> [--global]` and `keeptabs hooks uninstall <claude|pi> [--global]`. Default to the project in the current directory. Print the target path and whether anything changed. Global means the host loads the hook in all projects. Both scopes use the same shared Keeptabs capture directory.
- Claude: insert one managed `UserPromptSubmit` command with only `capture` as its argument. Match the exact invocation and Keeptabs status message, not any command containing `keeptabs`. Preserve unrelated settings and sibling hooks, refuse malformed settings, and write changes atomically. Don't claim an existing hand-installed hook.
- Pi: ship one dependency-free TypeScript adapter and use the exact destination file above, with a generated ownership marker. Refuse an occupied or modified destination rather than overwriting or deleting it. Don't change Pi settings or trust.
- Both adapters invoke `keeptabs capture` by name, with no additional arguments or absolute executable path. Install checks the caller's `PATH` before making changes; uninstall does not require a `PATH` lookup. The host needs `keeptabs` on its own `PATH` at runtime. The recorder uses `KEEPTABS_CONFIG_DIR`, `$XDG_CONFIG_HOME/.tabs`, or `~/.config/.tabs` in that order, not the host project directory. One-file-per-session deduplication stays in Rust. Let Pi send a small native payload (`session_id`, `prompt`, and host/event metadata) and validate it as Pi input in Rust rather than pretending to be Claude. Skip extension-generated Pi input. Neither hook invokes `summarize`, blocks prompt submission, or deletes retained captures on uninstall.
- `tests/hooks.rs` covers temporary home and project directories, repeated install/uninstall, unrelated and hand-installed hooks, malformed settings, conflicting and edited Pi files, and both global overrides. It exercises the generated Claude command with synthetic hook JSON. Pi was smoke-tested in offline print mode with a temporary config and synthetic input.
