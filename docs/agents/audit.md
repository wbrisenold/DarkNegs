# Audit every request

Audit is a quality gate, not a report. Every prompt, every Ralph iteration and
every delegated task gets one, scaled to risk. The procedure is the
`audit` skill at `.agents/custom-skills/audit/SKILL.md`.

## Why

Agents fail in predictable ways: they solve a nearby problem, add a dependency
the task did not need, skip a requirement, or call a change done because a
build passed. A short audit before, during and after the work catches those
failures while they are cheap to fix.

## Tiers

| Tier | When | Depth |
| --- | --- | --- |
| Light | One file, reversible, no security, data, release or cross-repo effect | Request, relevant file, gate |
| Standard | Several files, public interface, tests or docs | Full pre- and post-execution checklists |
| Deep | Data loss, secrets, security, migration, release, destructive command or another repository | Standard plus rollback, threat and independent-review checks |

Tier selection takes seconds. It is not a reason to skip the gate.

## Pre-execution

Record the answers in the task or checkpoint; do not interrogate the user for
facts you can find.

- **Objective**: what outcome the user wants, in their words.
- **Requirements**: explicit and implicit; list each one so the final check can
  map to it.
- **Instructions**: `AGENTS.md`, the active spec or ticket, repository rules and
  the skills that apply (`docs/agents/routing.md`).
- **Reuse**: existing code, scripts, docs or decisions that already solve it.
- **Conflicts**: architecture, naming or policy that the change would break.
- **Surface**: files, symbols, callers, tests and dependencies it touches.
- **Capabilities**: shell, network, subagents, hooks and context management the
  harness actually has; never assume them.
- **Validation**: the smallest check that can fail for the right reason, plus
  the full gate.
- **Security**: secrets, untrusted input, destructive commands, permissions and
  external services.
- **Resources**: disk, warm caches and build time, when relevant.
- **Other repositories**: confirm the user asked before touching another one.
- **Assumptions**: only ask when an answer blocks safe work.
- **Simpler option**: could a smaller change meet the same requirement?

## Continuous execution

Watch for and fix recoverable cases of:

- scope drift and edits unrelated to the request;
- new dependencies, abstractions or files the task did not need;
- duplicate implementations of existing code;
- violations of `AGENTS.md` or the active spec;
- needless clean builds or duplicate checkouts;
- context waste and repeated reads of unchanged files;
- missing tests for changed behaviour;
- unresolved errors, warnings and failing checks;
- unsafe operations, including deletes, resets and pushes;
- conflicting architectural decisions;
- work that would collide with another writer.

Unrecoverable or destructive ambiguity stops the work and goes to the user.

## Post-execution

Before saying the work is complete:

- every explicit requirement is implemented or explicitly excluded;
- the implementation is complete, not a placeholder;
- the focused test and `./bin/tpl check` ran on the final tree;
- errors and actionable warnings are fixed or disclosed;
- existing behaviour and interfaces are preserved, or the change is stated;
- changed files match the intended scope;
- docs, `docs/engineering/validation.md` and the ticket are accurate;
- no secrets, credentials, user assets or build artifacts were added;
- warm caches and canonical checkout are intact;
- git and GitHub state match what was claimed;
- remaining limits are in the report.

## Independence

A reviewer that shares the worker's context can repeat its mistakes. Use a
native subagent reviewer when the harness supports one, with no write access.
Otherwise run a distinct read-only pass over the diff and requirements and
label it `self-review`. Never call self-review independent.

## Output

Routine audits need no report. Surface material findings only: a missed
requirement, a security issue, a scope change, a failed check, a decision the
user must make. The final message says what changed, what was checked, what
was not checked and what the user must verify.

## Integration

| Workflow point | Audit action |
| --- | --- |
| Prompt arrives | Classify tier; read instructions; list requirements |
| Discovery | Check reuse and conflicts; stop scope growth |
| Implementation | Continuous checks; keep the diff inside scope |
| Review | Independent or self-review against requirements |
| Before push | Gate, changed files, docs, secrets and git state |
| Ralph iteration | Same audit inside the loop prompt; self-review named |
| Retrospective | Turn repeated findings into a check, doc or ticket |

`code-review` owns the detailed review of a diff. Audit owns the requirement
and evidence check around it; the two do not replace each other.

## Review pass

When the route reaches review, the reviewer is read-only and checks:

- the original request and every requirement, including missing ones;
- dead code, unused imports and sections deleted without reason;
- reuse of existing functions instead of a duplicate;
- the smallest change that satisfies the request;
- style that matches the surrounding code;
- unnecessary `try`/`catch` or error handling that hides a failure.

Findings need a path, a line, severity and a required fix. A review that cannot
run says so; it never invents findings or an independent reviewer.

## Command execution

For terminal work, pass a working directory and an explicit timeout for long
or network commands. Keep the exit status. Extract only the lines that answer
the question, but preserve the raw text of a failure, warning or stack trace.
Short output stays raw; do not spend a model call to summarise it. Use
`rtk bypass <command>` when compression hides the cause. A command that fails
is evidence, not a reason to rewrite the check.

## Tests and limits

`scripts/validate.sh` checks the contract: the docs and skill exist, `AGENTS.md`
names them, and a captured Ralph prompt loads them. Those checks prove the
instructions are wired, not that a model followed them. Model behaviour is
verified by review of real work.

## This checkout

The structural gate covers the template layer only. It does not build or package
the Negs app, and it does not prove UI behaviour. GitHub CI builds and tests the
app but does not run UI checks. Always test app changes locally in an isolated
headless Sway session with `tidynest/headless-wayland-harness` virtual pointer
and keyboard input; see `AGENTS.md`. An audit of app code still needs the normal
focused test or CI result, and it must say when that proof is missing.
