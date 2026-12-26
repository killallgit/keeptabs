# Keep Tabs on Me

Install with `cargo install --path .`. Make sure `keeptabs` is on Claude Code’s or Pi’s `PATH`.

```sh
keeptabs hooks install claude
keeptabs hooks install pi
keeptabs hooks uninstall pi
```

Run from the project root or add `--global` for all projects. For Pi project hooks, trust the project and use `/reload` or restart Pi.

Keeptabs saves the first captured prompt per session in `~/.config/keeptabs/captures/`. Capture is local; uninstall leaves existing captures alone.

From this checkout, run `keeptabs summarize <session-id>` with `OPENROUTER_API_KEY` set in the environment or `.env`. It sends the prompt and `config/prompts/summarize.txt` to OpenRouter and appends the result to `~/.config/keeptabs/stdout.log`. Set `TABS_OPENROUTER__SUMMARY_MODEL` to change the default (`openai/gpt-4.1-mini`).
