# Codebuff SDK adapter

The Codebuff SDK (`@codebuff/sdk`) is an optional harness, not a dependency of
this layer. Use it when a project wants a TypeScript runner, streaming events,
custom tools or SDK-managed sessions. This layer stays Markdown and shell; this
document maps the SDK to the role and security contracts.

- SDK: <https://github.com/CodebuffAI/freebuff/tree/main/sdk>
- Package: <https://www.npmjs.com/package/@codebuff/sdk>
- Pinned package: `0.10.7`
- Licence: Apache-2.0
- Pinned commit inspected: `5a66e51fde20223f0e9192326a0711ac7d1688e0`

## Mapping

| Template contract | SDK hook | Rule |
| --- | --- | --- |
| `.agents/roles/*.md` | `agentDefinitions` | Read the Markdown body into `instructionsPrompt`; the harness injects the model, never the role file. |
| `AGENTS.md` | `knowledgeFiles` | Pass the canonical file as project knowledge. |
| `.agents/skills/*/SKILL.md` | `skillsDir` / `loadSkills` | Load project skills only. Leave `includeHomeSkills` false unless the process belongs to that user. |
| Native, Portable, Minimum | `spawnableAgents`, `rootOnlySpawning` | Use subagents only when the harness declares them; otherwise run role passes in order. |
| Checkpoint and handoff | `previousRun`, `onCompaction` | Keep the SDK state and the on-disk checkpoint. A summary never replaces the request. |
| Eval trace | `traceSessionId`, `handleEvent` | Record the trace with the eval result; a passing check still needs a readable trace. |
| Command budget | `maxAgentSteps` | Set a ceiling (about 20 for a bounded task); stop and checkpoint when it is reached. |
| Secret and file policy | `fileFilter`, built-in `.env` block | Do not override the SDK `.env` block; add exclusions, never broaden them. The block covers SDK-mediated file reads, not terminal commands. |

The SDK `AgentDefinition` also accepts `toolNames`. Set it from the role, not
from the prompt: a read-only role must not receive `write_file`,
`str_replace` or `apply_patch`. The minimum map is:

| Role | `toolNames` |
| --- | --- |
| auditor | `read_files`, `code_search`, `glob`, `list_directory`, `read_tool_output`, `read_subtree`, `run_terminal_command` |
| context-manager | `read_files`, `read_tool_output`, `run_terminal_command` |
| executor | `read_files`, `read_tool_output`, `run_terminal_command` |
| explorer | `read_files`, `code_search`, `glob`, `list_directory`, `read_tool_output`, `read_subtree` |
| librarian | `read_files`, `read_url`, `read_docs`, `read_tool_output` |
| orchestrator | `read_files`, `code_search`, `glob`, `list_directory`, `read_tool_output`, `run_terminal_command`, `spawn_agents`, `write_todos` |
| researcher | `read_files`, `read_url`, `read_docs`, `web_search`, `read_tool_output` |
| reviewer | `read_files`, `code_search`, `glob`, `list_directory`, `read_tool_output`, `read_subtree` |
| thinker | none |

`run_terminal_command` is a shell capability, not a read-only guarantee. The
auditor gets it only to run checks; the executor owns mutations. The role prompt
still states the policy, and a harness must not claim enforcement it did not
apply.

The SDK `AgentDefinition` requires a `model` field. That is the one place a
model enters the system. Inject it from the environment:

```ts
model: process.env.CODEBUFF_MODEL as AgentDefinition['model']
```

Fail when the variable is empty. Never write the value into `.agents/roles/` or
commit it.

## Adapter sketch

This is an example, not an installed dependency. Install `@codebuff/sdk` and
Node 22 or later in the project that wants it.

```ts
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

import { CodebuffClient } from '@codebuff/sdk'
import type { AgentDefinition } from '@codebuff/sdk'

const root = process.cwd()
const model = process.env.CODEBUFF_MODEL
if (!model) throw new Error('CODEBUFF_MODEL is required')

const tools: Record<string, string[]> = {
  auditor: ['read_files', 'code_search', 'glob', 'list_directory', 'read_tool_output', 'read_subtree', 'run_terminal_command'],
  'context-manager': ['read_files', 'read_tool_output', 'run_terminal_command'],
  executor: ['read_files', 'read_tool_output', 'run_terminal_command'],
  explorer: ['read_files', 'code_search', 'glob', 'list_directory', 'read_tool_output', 'read_subtree'],
  librarian: ['read_files', 'read_url', 'read_docs', 'read_tool_output'],
  orchestrator: ['read_files', 'code_search', 'glob', 'list_directory', 'read_tool_output', 'run_terminal_command', 'spawn_agents', 'write_todos'],
  researcher: ['read_files', 'read_url', 'read_docs', 'web_search', 'read_tool_output'],
  reviewer: ['read_files', 'code_search', 'glob', 'list_directory', 'read_tool_output', 'read_subtree'],
  thinker: [],
}

function readRoles(): AgentDefinition[] {
  return readdirSync(join(root, '.agents/roles'))
    .filter((file) => file.endsWith('.md'))
    .map((file) => {
      const id = file.replace(/\.md$/, '')
      const text = readFileSync(join(root, '.agents/roles', file), 'utf8')
      return {
        id,
        displayName: id,
        model: model as AgentDefinition['model'],
        toolNames: tools[id] as AgentDefinition['toolNames'],
        instructionsPrompt: text.replace(/^---\n[\s\S]*?\n---\n/, ''),
      }
    })
}

const client = new CodebuffClient({
  apiKey: process.env.CODEBUFF_API_KEY,
  cwd: root,
  disableAgentRegistry: true,
  includeHomeSkills: false,
  skillsDir: join(root, '.agents/skills'),
})

const result = await client.run({
  agent: 'orchestrator',
  agentDefinitions: readRoles(),
  prompt: process.argv.slice(2).join(' '),
  knowledgeFiles: { 'AGENTS.md': readFileSync(join(root, 'AGENTS.md'), 'utf8') },
  maxAgentSteps: Number(process.env.AGENT_MAX_STEPS ?? 20),
  handleEvent: (event) => {
    if (event.type === 'error') console.error(event)
  },
})

if (result.output.type === 'error') process.exitCode = 1
console.error(`trace: ${result.traceSessionId}`)
```

The next run can pass `result` as `previousRun`. Write a checkpoint before that
handoff; the SDK state is not a substitute for the request or the diff.

## Trust rules

The SDK confirms the template's boundary:

- `loadLocalAgents` imports `.ts`, `.tsx`, `.js`, `.mjs` and `.cjs` files as
  modules. Importing runs top-level code. Its default directories are
  `{cwd}/.agents`, `{cwd}/../.agents` and `~/.agents`; `run()` does not import a
  repository `.agents` directory unless the host passes `agentDirs`.
- Pass `agentDefinitions` made from Markdown instead of loading repository
  code. If you pass `agentDirs`, include only a directory the user trusts.
- Registry templates can execute `handleSteps`. Pin trusted publishers with
  `trustedAgentPublishers`, or set `disableAgentRegistry: true` when all agents
  are local.
- `loadMCPConfig` reads `.agents/mcp.json`; the runtime can then start the named
  servers. Do not enable it from a clone without reading the command, URL and
  environment.
- `loadSkills` searches project `.agents/skills` and `.claude/skills`; home
  skills are opt-in. Keep the default for server-side processes.
- The SDK blocks `.env` and `.env.*` except `.env.example`, `.env.sample` and
  `.env.template` for SDK-mediated file reads. Keep that policy; a custom
  filter must not weaken it. It does not restrict terminal commands, so pass a
  clean environment and do not expose production secrets to an eval.

## Verification

An SDK adapter is not verified by this layer. To verify one:

1. Run `./bin/tpl role check` and `./bin/tpl capabilities` against the same
   checkout.
2. Run `./bin/tpl eval --scenario bug-fix --agent "node adapter.mjs"`.
3. Record the SDK version, model name, `maxAgentSteps`, trace id and check
   result. A model run is a sample, not a general quality proof.
