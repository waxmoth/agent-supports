# AGENTS.md

Guidance for AI agents (and humans) working on this repository.

`agent-supports` is a self-hosted secret store for AI agents: a Rust
(axum + rusqlite) backend with AES-256-GCM encrypted storage, an admin
REST API, and an MCP (JSON-RPC) server, plus a vanilla-JS admin frontend.

## Rule index

Detailed rules live in [`.agents/`](.agents/). Read the relevant file
before starting work:

| File | Scope |
| --- | --- |
| [`.agents/language.md`](.agents/language.md) | Language conventions for repo artifacts |
| [`.agents/git-workflow.md`](.agents/git-workflow.md) | Branches, PRs, releases, review gates |
| [`.agents/code-quality.md`](.agents/code-quality.md) | Lint, format, build, and test gates |
| [`.agents/security.md`](.agents/security.md) | Secret handling and data-protection rules |

## Hard invariants

1. **Never commit secrets.** `.env` is gitignored; only `.env.example`
   with placeholders is tracked.
2. **Never print secret values** in code, logs, issues, PRs, or chat.
3. **All checks must pass locally before a commit** (see
   `.agents/code-quality.md`).
4. **A human reviews and approves every commit and push.** Do not
   commit or push without explicit user confirmation in the session.
5. **All work goes through PRs into `develop`.** `master` is merged
   from `develop` by a human only. See `.agents/git-workflow.md`.
