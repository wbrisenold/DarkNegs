# Evals

Portable agent eval scenarios. Read `docs/agents/evaluation.md` first.

```bash
./bin/tpl eval --list
./bin/tpl eval --scenario bug-fix --agent "codex exec"
```

A scenario is a directory with `task.md`, an optional `fixture/` and a
`check.sh`. The runner copies the fixture to a temporary Git repository, sends
the task to any agent command on stdin, runs the check and writes a result to
`evals/results/` (ignored).

The included `bug-fix` scenario has a real failing Python test. Add scenarios
only for failures that would be a real incident. Prefer a deterministic check
over an AI judge; if a judge is needed, use the rubric in the evaluation doc and
hide the harness identity.

`judge-prompt.md` is the optional model-neutral judge. Give it the task, diff,
check output and summary, not the harness name.

CI runs `tests/agent-eval.sh`, which proves the runner with a stub agent. CI
does not call a model.
