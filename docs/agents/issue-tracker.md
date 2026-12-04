# GitHub issue completion

- Use `gh` with `--repo wbrisenold/DarkNegs` for this fork's issues and pull requests; `GH_REPO=wbrisenold/DarkNegs` works too. This checkout has an `upstream` remote, so bare `gh` commands resolve to `noahhaasis/negs`. GitHub MCP may read issues, but cannot write to this repository; use `gh` for every issue or PR mutation.
- Fetch known issues directly (`gh issue view NUMBER --repo wbrisenold/DarkNegs --json number,title,state,labels,body`). For discovery, use a narrow `gh issue list --search ... --limit N --json number,title,state,labels`; fetch the full body only for selected candidates. Avoid broad searches that return full issue text.
- For updates, prepare exact Markdown in a temporary body file and use `gh issue edit NUMBER --repo wbrisenold/DarkNegs --body-file PATH`; verify the resulting issue fields with `gh issue view`.
- When reporting issue status, inspect linked pull requests and their merge commit in addition to the issue's open/closed state.
- A PR merged into `main` may leave `Closes #N` issues open when that branch is not GitHub's default branch. After checking that the merge commit contains the ticket work and its acceptance evidence is complete, close the linked issue explicitly and reference the PR and commit.
- Keep an issue open when the code merged but its stated acceptance checks are incomplete. Report implementation, merge, and runtime/UI verification as separate facts.

## Audit campaign

The whole-app audit is #81; its areas are its sub-issues. Findings are filed from the
audit template (`.github/ISSUE_TEMPLATE/audit-ticket.md`), one finding per ticket.

- **Filing changes no code.** The audit pass writes tickets with evidence and a runnable
  acceptance check; it never fixes what it files. A finding without evidence is dropped, and
  one that matches an open or closed issue becomes a comment on that issue.
- **Labels.** `agent-proposed` when filed; `ready-for-agent` once the evidence is confirmed
  and the acceptance check can run; `needs-decision` when a person must decide scope, vendor,
  public API or release; `ready-for-human` when the acceptance is a screen, because the agent
  never drives or screenshots the app; `in-progress` while a cycle works it; `blocked` with the
  decision it needs, and the drain then takes the next ticket.
- **Closing.** A ticket closes only with its acceptance result in the closing comment, plus
  the branch and commit that carry the change. A check that no longer holds closes the ticket
  `not planned` as stale, with the reason; it is never worked against stale evidence.
- **Campaign state** lives in #81: which area is audited, the open and closed counts, and the
  decisions still waiting on the owner. A session resumes from that state and the walk-away
  ledger, not by re-auditing an area.
- **Drain order.** User-visible defects first, then correctness, then performance, then docs;
  lower ticket number breaks ties. An empty `ready-for-agent` queue ends the campaign.
