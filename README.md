# Keep Tabs on Me

## Capture Claude Code’s first prompt

Build the CLI with `cargo install --path .` and make sure `keeptabs` is on Claude Code’s `PATH`. Merge this into the project’s `.claude/settings.local.json` (keep any existing hooks):

```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "cd \"${CLAUDE_PROJECT_DIR}\" && keeptabs capture"
          }
        ]
      }
    ]
  }
}
```

`keeptabs capture` reads the hook JSON from stdin and saves the full payload as one line in `.tabs/captures/<session-id>.jsonl` relative to its working directory. It saves the first prompt it sees for each session ID and leaves the file unchanged on later prompts. Enable the hook before starting the session to capture its first prompt.

Captures contain prompt text and hook metadata. They stay local; `capture` does not call OpenRouter. Keep `.tabs/` out of version control.
