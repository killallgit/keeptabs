# Keep Tabs on Me

## Install or remove a capture hook

Install the CLI with `cargo install --path .` (or `task install`) and put `keeptabs` on your `PATH`. The hook installer checks for it before making changes. Both hosts run `keeptabs capture` by name, so make sure the host inherits that `PATH` and `keeptabs capture --help` works there. `task dev` builds a debug binary; it does not update the installed one. Run project installs from the project root:

```sh
keeptabs hooks install claude
keeptabs hooks uninstall claude
keeptabs hooks install pi --global
keeptabs hooks uninstall pi --global
```

Both hosts default to project scope; add `--global` to either command to use user scope instead.

| Host | Project | Global |
| --- | --- | --- |
| Claude Code | `.claude/settings.local.json` | `$CLAUDE_CONFIG_DIR/settings.json` or `~/.claude/settings.json` |
| Pi | `.pi/extensions/keeptabs-capture.ts` | `$PI_CODING_AGENT_DIR/extensions/keeptabs-capture.ts` or `~/.pi/agent/extensions/keeptabs-capture.ts` |

Export a custom config directory in the shell running the installer. Pi project extensions require project trust; use `/reload` or restart Pi after a change. Check Claude Code’s `/hooks` to confirm its settings reloaded. Keep the generated project hook out of version control if the setup is only for you.

Uninstall removes only the hook for the selected host and scope. It leaves hand-written hooks and existing captures alone, and will not remove a modified Pi extension. If you previously added a Keeptabs hook by hand, remove that old entry yourself to avoid running both.

`keeptabs capture` saves the first prompt it sees for each session in `captures/<session-id>.jsonl` under the shared Keeptabs directory, regardless of the project or where the hook was installed. Claude captures keep the full `UserPromptSubmit` payload; Pi captures include prompt text and session metadata. Enable the hook before starting the session to capture its first prompt. Capture runs in the background. If Claude delivers two hook invocations out of order, the first one to save wins; Pi queues capture attempts in input order.

### Storage location

Keeptabs uses `KEEPTABS_CONFIG_DIR` if set, otherwise `$XDG_CONFIG_HOME/.tabs`, or `~/.config/.tabs` if `XDG_CONFIG_HOME` is unset or not absolute. Set the override in the environment that launches your host. Use an absolute path for hooks so it doesn't change with the host's working directory. `task dev` and `task logs` default to `.tabs/` in the Keeptabs checkout.

Captures contain prompt text and hook metadata. They stay local; `capture` does not call OpenRouter. Keep `.tabs/` out of version control. Existing project-local captures are left in place; copy any you want to keep using into the shared `captures/` directory without overwriting existing files.

## Summarize a captured prompt

Run `keeptabs summarize <session-id>` from the directory containing `config/prompts/summarize.txt` (for example, the Keeptabs checkout). It finds the capture in the shared Keeptabs directory, then sends the local instructions and the selected capture’s `prompt` field to OpenRouter, not the rest of the hook payload.

Set `OPENROUTER_API_KEY` in `.env` or the environment. The default model is `openai/gpt-4.1-mini`; set `TABS_OPENROUTER__SUMMARY_MODEL` to override it. The command appends the summary to `stdout.log` in the shared Keeptabs directory without printing it to the terminal.
