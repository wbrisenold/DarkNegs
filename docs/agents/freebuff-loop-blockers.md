# Freebuff loop blockers

The unattended loop is Freebuff-only by choice. Freebuff's CLI has no
non-interactive mode, so `make agent-start` refuses instead of faking a cycle.
This file records exactly what upstream must ship to unlock it, in priority
order, with the evidence from this checkout.

Upstream thread: <https://github.com/CodebuffAI/freebuff/issues/947>.
An initial-prompt argument exists as a PR (freebuff#1477) but is still the
TUI, so it does not unlock scripted cycles on its own.

## Required

### 1. One-shot prompt mode with a real exit code

A flag that runs one turn and exits, with `0` on success and non-zero on
failure. Either form is enough:

```sh
freebuff -p "prompt"          # or
freebuff --print "prompt"     # or a positional prompt with --print
```

Acceptance: `freebuff -p "Reply OK" < /dev/null; echo $?` prints `OK` and exits
without a TTY, within a bounded time.

### 2. Machine-readable result

The final assistant message on stdout, or a line-delimited event stream
(`--output-format stream-json`), so a caller never parses the rendered TUI or
the persisted `chat-messages.json`.

Acceptance: the final text can be captured with `freebuff -p … --output-format
json | jq -r '.result'`, and tool events are distinguishable from text.

### 3. New-chat control per invocation

The TUI resumes the newest chat for a working directory. That is wrong for
automation: a cycle launched in a human's checkout appends to their live
session (observed here — a cycle landed in the open chat for this repository).

Needed: `--new` (always start a fresh chat) or a session-isolation flag. A
`sessions` subcommand that accepts an explicit id also works.

Acceptance: two consecutive `-p` runs in the same directory produce two
distinct chats, and neither touches an existing conversation.

### 4. Auth that survives a clean HOME

Automation should be able to run as a dedicated configuration. Today the login
does not travel with `~/.config/manicode/{credentials,device-key}.json`; with
`HOME` pointed at a copied directory the CLI never reaches its prompt.

Needed: one of
- credentials fully described by files or a `FREEBUFF_CONFIG_DIR` variable;
- a headless login (`freebuff login --device`, or a token env var);
- documented support for a separate account for automation.

Acceptance: with `HOME=$(mktemp -d)` and the documented credential input,
`freebuff -p "Reply OK"` succeeds.

### 5. Model selection in the command line

`agent.config` carries `AGENT_MODEL`, but the CLI only changes model through
the TUI `/model` picker. A `--model <key>` flag (or an env override) would let
one config drive the cycle.

Acceptance: `freebuff -p "…" --model <key>` runs with that model, visible in
the output header or the event stream.

## Optional but useful

- A cycle-level timeout flag, so a hung run ends without an external killer.
- `--cwd` already exists and works.
- `--trust-agents` already exists and works.
- An event for rate limiting or Freebucks exhaustion, so a loop can back off
  instead of failing blind.

## What already works here

- `tools/freebuff-headless/freebuff_headless.py` drives the TUI over a PTY and
  completes one round trip in a scratch directory (verified: prompt in, `PONG`
  out, exit 0). It exists so the transport is ready, not because it is safe to
  loop.
- `agents/freebuff.sh` sets `AGENT_HEADLESS=0`; `scripts/launch-agent.sh` exits
  with code 2 and points at `make agent-cycle`, the supervised path.

## When upstream ships item 1

Change `AGENT_HEADLESS=1` in `agents/freebuff.sh` and replace the PTY call with
the new flag. Items 3 and 4 are still required before a loop may run in a
human's checkout; without them, cycles either collide with the live session or
cannot authenticate.
