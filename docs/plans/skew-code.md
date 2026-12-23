# Skew Code: native AI coding agent harness (v2.0 proposal)

Status: **Planned, deferred until after v1.0.** Nothing here is implemented and no
scaffolding exists. Everything below is preliminary guidance, not a fixed decision
(see D-016).

## Distribution

- Lives in its **own repository, `skew-code`**, so it is useful outside Skew too.
- Command: `skew-code` everywhere; on Skew Linux it is also reachable as
  `skew code` (the Skew CLI forwards the subcommand).
- Packaged in Skew's own APT mirror (same Vercel-hosted repo as the other Skew
  packages), and installable on other distributions from that mirror.

## Objective

A provider-independent coding agent harness with a keyboard-first TUI and
automatic, persistent, per-project memory that survives context compaction,
session restarts and model switches.

## Core requirements

- Language: Go was proposed. Open question: the rest of Skew is Rust (compositor,
  planned shell). Go stays reasonable because the harness is a separate repo with
  its own release cycle. Decide at kickoff.
- Providers: OpenAI, Anthropic, Google, OpenAI-compatible endpoints and local
  models, each through its officially supported authentication.
- Streaming, tool calling, reasoning-effort settings, model switching, session
  resumption.
- Tools: filesystem, terminal, Git, code search, diagnostics, tests.
- Permission levels, sandboxing, execution approval, reversible file changes.
- Subagents with configurable models, delegation limits and usage budgets.
- MCP servers, reusable skills, custom agent instructions.

## Project memory

- Local store (SQLite or similar). Records architecture, decisions with their
  rationale, conventions, completed/active/pending work, known bugs, failed and
  successful approaches, per-project preferences, checkpoints.
- Relevant memories are retrieved on demand; the whole store is never injected.
- Automatic checkpoint before compaction; continuity across providers and models.
- Asynchronous consolidation: merge duplicates, flag stale entries, keep decisions.
  Each memory links to its source and Git revision.
- Inspectable, editable, exportable, deletable. A secret filter blocks credentials
  and sensitive environment variables. Projects are isolated by default.

## Context management

- Budget per model context window; configurable compaction thresholds.
- Compaction keeps active tasks, decisions and unfinished changes.
- Retrieve code and memories on demand; skip re-reading unchanged files.
- Use provider prompt caching where available.

## Commands (proposed)

`skew code` (interactive), `--resume`, `--model <model>`, and the subcommands
`memory`, `compact`, `review`, `undo` (reverts only tracked agent changes),
`usage`, `config`, `agents`.

## Skew integration

Forma design and the active system palette (D-015), developer workspaces, sessions
tied to projects and workspaces, optional desktop notifications, background
sessions that outlive the terminal, optional GUI over the same harness.

## Security

Repository contents, tool output and retrieved memories are untrusted data.
Prevent unauthorized execution, secret disclosure, privilege escalation and
destructive filesystem operations. Provider credentials go in the system secret
store (Secret Service / libsecret), never in plaintext config. Sensitive operations
need explicit approval; network and filesystem isolation is configurable.

## Acceptance criteria

1. `skew code` starts a session in an existing repository.
2. The agent inspects, modifies, builds and tests the project within granted permissions.
3. Project memory is generated automatically and persists across restarts.
4. Switching providers keeps essential project context.
5. Compaction preserves unfinished work and decisions.
6. Users can inspect and control memories, permissions and usage.
7. Clean integration with the Skew CLI, desktop and developer workspaces.
8. Automated tests cover provider adapters, memory isolation, compaction,
   permissions and recovery.
