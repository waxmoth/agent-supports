# Code quality gates

All checks must pass locally before a commit is proposed. CI mirrors
these exact gates.

## Backend (Rust, `backend/`)

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --all-targets
cargo test --locked
```

`--locked` pins the commands to the committed `Cargo.lock`, exactly as
CI runs them; a stale lockfile must fail locally, not on the PR.

## Frontend (`frontend/`)

```sh
npm ci          # or npm install when dependencies change
npm run lint    # ESLint flat config (eslint.config.js)
npm run build   # vite build
npm test        # node --test tests/*.test.js
```

## General

- Every text file ends with a trailing newline (POSIX convention).
- Keep CI workflow steps and local gates in sync; if one changes,
  update the other in the same PR.
- New behavior needs tests; bug fixes need a regression test where
  practical (see `backend/tests/`).
