---
name: Audit finding
about: One finding from the whole-app audit, with evidence and a check that proves it fixed
title: ""
labels: agent-proposed
assignees: ""
---

<!--
One finding per ticket. File it during audit phase: the audit changes no code.
`gh issue create --template audit-ticket.md --repo wbrisenold/DarkNegs`
Parent campaign: #81. See docs/agent-rules for the label flow.
-->

## Evidence

<!-- File and line, plus the observation that shows the problem. A claim without evidence is dropped. -->

## Why it matters

<!-- What a person using the app loses or notices. If nobody notices, say so. -->

## Smallest change

<!-- The one concern that closes it. If it needs more, split it before filing. -->

## Acceptance check

<!-- The exact check that fails now and passes after: a named test, a gate, a build, or a human look.
     "None" means this cannot be ready-for-agent. -->

## Behaviour change

- [ ] Changes behaviour
- [ ] Mechanical only (no behaviour change)

## Priority

<!-- user-visible > correctness > performance > docs -->
