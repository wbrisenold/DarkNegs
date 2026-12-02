# GitHub issue completion

- Use `gh` with `--repo wbrisenold/DarkNegs` for this fork's issues and pull requests; `GH_REPO=wbrisenold/DarkNegs` works too. This checkout has an `upstream` remote, so bare `gh` commands resolve to `noahhaasis/negs`. GitHub MCP may read issues, but cannot write to this repository; use `gh` for every issue or PR mutation.
- Fetch known issues directly (`gh issue view NUMBER --repo wbrisenold/DarkNegs --json number,title,state,labels,body`). For discovery, use a narrow `gh issue list --search ... --limit N --json number,title,state,labels`; fetch the full body only for selected candidates. Avoid broad searches that return full issue text.
- For updates, prepare exact Markdown in a temporary body file and use `gh issue edit NUMBER --repo wbrisenold/DarkNegs --body-file PATH`; verify the resulting issue fields with `gh issue view`.
- When reporting issue status, inspect linked pull requests and their merge commit in addition to the issue's open/closed state.
- A PR merged into `main` may leave `Closes #N` issues open when that branch is not GitHub's default branch. After checking that the merge commit contains the ticket work and its acceptance evidence is complete, close the linked issue explicitly and reference the PR and commit.
- Keep an issue open when the code merged but its stated acceptance checks are incomplete. Report implementation, merge, and runtime/UI verification as separate facts.
