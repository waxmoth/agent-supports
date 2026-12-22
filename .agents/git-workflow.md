# Git workflow and release process

## Branches

- `master` — release branch. Merges into it happen **only by a human**
  (`develop` → `master`); agents never merge or push to `master`.
- `develop` — integration branch. Never commit or push to it directly;
  all changes arrive via pull request.
- Feature branches — cut from `develop`, named
  `agent-supports-<issue-number>-<short-description>`
  (e.g. `agent-supports-12-github-actions`).

## Pull requests

- Every PR targets `develop` and must link exactly one issue
  (`Closes #N` in the body). Do not open multiple issues for a single
  PR.
- PR title and description in English; describe what changed, why, and
  how it was verified.
- CI (backend + frontend workflows) must be green on the PR before
  merging.

## Review gates (mandatory)

1. A human reviews the change **before** any commit is created.
2. A human confirms **before** the branch is pushed / a PR is opened.
3. Merging a PR into `develop` is done by a human after review.
4. Releasing (`develop` → `master`) is a human-only action.
