# freebuff-headless

Drives the installed Freebuff CLI through a pseudo-terminal so a script can run
one agent cycle and get the answer back. Same CLI, same account, same models —
it is a transport adapter, not a reimplementation of the client.

Why: Freebuff has no prompt flag, no `--print`, no JSON mode and no non-TTY
path (CodebuffAI/freebuff#947). It boots a full-screen TUI and waits for a
keyboard.

## Use

```sh
python3 tools/freebuff-headless/freebuff_headless.py \
  --cwd . --prompt-file .claude/cycle-prompt.md \
  --timeout 2700 --idle 120
```

- `--cwd` — working directory, which is also where the CLI files its chat.
- `--prompt` / `--prompt-file` — the text typed into the TUI.
- `--timeout` — wall-clock ceiling for the run.
- `--idle` — fallback: stop after this many seconds without transcript change.
- `--boot-timeout` — how long to wait for the TUI prompt.

Exit codes: `0` completed, `2` boot/transcript failure, `3` timed out with no
answer.

## How it decides the cycle ended

The CLI persists each chat under
`~/.config/manicode/projects/<dir>/chats/<timestamp>/`. The driver finds the
chat created after it started and stops when the newest AI message has
`isComplete: true`, or when the transcript has not changed for `--idle`
seconds. It prints the final text block.

## Limits

- One cycle per process; the TUI is restarted each time.
- Keystrokes go to the landing screen; if the first submit is swallowed the
  driver types once more.
- The TUI renders ads and model notices into the PTY; they are drained and
  ignored.
- Not a supported Freebuff API. It depends on the CLI's persisted transcript,
  so re-verify after a Freebuff upgrade.
