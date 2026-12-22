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
- Comparison behavior differs by credential type, by design:
  - the admin password is checked with constant-time equality
    (`subtle`, `password_matches` in `backend/src/auth.rs`);
  - admin session tokens are matched with `HashSet::contains`;
  - agent bearer tokens are hashed with SHA-256 and matched by hash
    lookup in SQLite (`agent_id_for_token` in `backend/src/db.rs`).
  Only the first is a constant-time comparison. That is acceptable
  because session and agent tokens each carry 256 bits of random
  entropy, so neither lookup leaks anything exploitable. Do not
  replace them with lower-entropy or guessable identifiers without
  revisiting this trade-off.
- Do not weaken these invariants (no ECB, no reused nonces, no
  timing-leaky comparisons) without an explicit design discussion.

## Access

- Each agent may only read/write its own secrets. Admin endpoints are
  a separate trust domain. Preserve per-agent isolation when changing
  `db.rs`, `rest.rs`, or `mcp.rs`.
