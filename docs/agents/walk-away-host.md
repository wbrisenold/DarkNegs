# Running walk-away on a host

A chat turn ends when the model answers, so a loop that lives inside a chat stops. The loop only
continues while some process outside the conversation keeps it alive. These are the hosts, and what
each one can actually do here.

## What the loop needs

- The official Freebuff binary, logged in. Free mode only admits the official CLI on the device it
  was signed in on; a third-party harness is refused (CodebuffAI/freebuff#947, still open, and
  CodebuffAI/freebuff#1322, closed as a duplicate).
- No supported headless transport yet: `freebuff` accepts only `login`, `--continue`, `--cwd` and
  `--trust-agents`, and the `--acp` pull request (CodebuffAI/freebuff#1611) is unmerged. The PTY
  driver in `tools/freebuff-headless/` is the workaround, and it runs the official binary, so the
  allowlist still sees an official CLI.
- This checkout: an Intel macOS tree with the warm Cargo/SwiftPM tree in `target/macos-app`.

## GitHub-hosted runners: cannot work

A GitHub-hosted runner cannot run this loop. It has no device login for Freebuff free mode, its
backend refuses a non-official harness, and it is Linux, so it cannot build or show the macOS app.
GitHub Copilot's coding agent runs on the same hosted infrastructure, so the same two limits apply.

## GitHub Actions with a self-hosted macOS runner: possible, with real caveats

The only GitHub-side machine that can run the loop is the workstation itself, registered as a
self-hosted runner. `.github/workflows/walk-away.yml` is written for that and is manual on purpose.

- A job only starts while the runner is online and idle; otherwise it queues, and a queued job fails
  after 24 hours.
- GitHub disables scheduled workflows in public repositories after 60 days without repository
  activity, so a schedule is not a guarantee.
- GitHub's own security guidance says self-hosted runners should almost never be used on public
  repositories, because anyone who can open a pull request can compromise the machine. This fork is
  public; treat the runner as a trusted-laptop-only arrangement, and never add repository secrets to
  it.
- To use it: Settings > Actions > Runners > add a macOS x64 runner on this machine, then run the
  workflow with `workflow_dispatch`. Uncomment the schedule only after the runner appears and this
  page has been read.

## A launchd user agent: works now

The loop as a per-user LaunchAgent is independent of chats, terminals and logout, and restarts after
a reboot. This is the recommended host for walk-away:

```sh
bash scripts/install-walk-away-agent.sh            # print the plist
bash scripts/install-walk-away-agent.sh --install  # write ~/Library/LaunchAgents and load it
bash scripts/install-walk-away-agent.sh --status
bash scripts/install-walk-away-agent.sh --uninstall
```

It runs `scripts/launch-agent.sh` in `logs/walk-away-agent.log`. The prompt, timeouts and push rules
stay those of `agent.config`, `AGENTS.md` and the walk-away skill.

### When the agent exits 126

A launchd agent on macOS is refused `~/Downloads`, `~/Desktop` or `~/Documents` unless the
process that starts it has Full Disk Access. `--status` reports the 126 and the remedy:

```sh
bash scripts/install-walk-away-agent.sh --status
```

- Grant it: System Settings > Privacy & Security > Full Disk Access > + > `/bin/bash`, then
  `--install` again. This is the owner's decision; the agent cannot grant it.
- Or move the checkout out of a protected folder and update `scripts/ensure_canonical_checkout.py`
  with the new path. That changes the canonical checkout for every tool here, so it is the
  owner's decision too.
- Until one of those happens, the fallback host is a terminal session:
  `nohup bash scripts/launch-agent.sh >> logs/walk-away-agent.log 2>&1 &`. It survives closing
  the terminal, not logging out.

## A terminal tab: not a host

A loop in an Orca or tmux terminal ends with the tab, the app or the login session. It is fine for
watching one cycle, not for walking away.

## This campaign's host

The owner chose the terminal fallback for this campaign (`nohup` from a terminal session),
because `launchd` exits 126 on this protected checkout and neither granting Full Disk
Access nor moving the checkout was chosen. The drain runs there; the host is not
guaranteed across logout or reboot until that decision changes.

## Choosing

Watch a cycle in a terminal tab; walk away on the launchd agent; use the self-hosted Actions workflow
only when GitHub must own the schedule and the laptop is on and trusted.
