# Security rules

This repository stores other people's secrets. The rules below are
absolute.

## Secret handling

- Secret values (passwords, tokens, API keys) are **never committed**,
  logged, echoed, or pasted into issues, PRs, or chat output.
- `.env` is gitignored and must stay that way. Only `.env.example`
  with placeholder values is tracked. Never add real values to any
  tracked file.
- When demonstrating configuration, show key names or masked values
  only (length or `****`), never the value itself.

## Cryptography

- Secret values are encrypted at rest with **AES-256-GCM**; the
  `nonce‖ciphertext` blob is base64-encoded (`backend/src/crypto.rs`).
- Never store or log plaintext secret values. Plaintext must never
  reach SQLite — including the WAL file (regression tests in
  `backend/tests/crypto_and_storage.rs` enforce this).
- Agent tokens are stored as SHA-256 hashes plus encrypted copies;
  comparisons of tokens and passwords use constant-time equality
  (`subtle`).
- Do not weaken these invariants (no ECB, no reused nonces, no
  timing-leaky comparisons) without an explicit design discussion.

## Access

- Each agent may only read/write its own secrets. Admin endpoints are
  a separate trust domain. Preserve per-agent isolation when changing
  `db.rs`, `rest.rs`, or `mcp.rs`.
