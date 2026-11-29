## Summary

<!-- Provide a brief, one-line summary of what this change does and why. -->

## Type of Change

- [ ] `feat`: New feature or capability
- [ ] `fix`: Bug fix
- [ ] `chore`: Maintenance, dependency updates, configuration
- [ ] `docs`: Documentation updates only
- [ ] `refactor`: Code refactoring without behavioral changes
- [ ] `test`: Adding or updating test suites
- [ ] `ci`: CI/CD workflow or tooling updates

## Use Cases Implemented

<!--
  Required for `feat` and `fix` PRs. List the use cases covered by this change using the
  Given/When/Then format matching the test descriptions. Mark N/A for chore/docs/refactor/test/ci/style.

  Example:
  - [x] Given an authenticated user, When they submit a valid weight → Then the entry is persisted
  - [x] Given an authenticated user, When they submit a negative weight → Then a validation error is returned
  - [x] Given an unauthenticated request, When they attempt to record → Then 401 Unauthorized is returned
-->

## User Flow Impact

<!--
  Required for `feat` and `fix` PRs. Describe how this change affects the user's experience:
  what screens change, what new interactions are available, what existing behavior is altered,
  and what the user sees in error/empty states. Include before/after screenshots for visual changes.
  Mark N/A for chore/docs/refactor/test/ci/style PRs with no user-facing changes.
-->

## Quality & Verification Checklist

- [ ] **Frontend**: `pnpm check`, `pnpm test:coverage` and `pnpm test:e2e` pass.
- [ ] **Backend**: `cargo clippy --all-targets -- -D warnings` and `cargo llvm-cov --fail-under-lines 86` pass.
- [ ] **Coverage**: Coverage thresholds pass (ratchet: raise them when coverage grows, never lower them).
- [ ] **Branch Sync**: Branch is rebased onto the latest `main` with no merge conflicts.
- [ ] **Commit Convention**: Commit messages adhere to Conventional Commits.
- [ ] **Documentation**: Relevant `README.md` files updated if applicable.

## Agent approvals

<!--
  Required for every PR. Copy each agent's last line. All must name the same SHA:
  the PR head. qa-performance is required only when the branch touches
  dependencies, startup, the terminal or tauri.conf.json; otherwise write N/A.
-->

- QA verdict: <!-- APPROVED @ sha -->
- Security verdict: <!-- APPROVED @ sha -->
- Reviewer verdict: <!-- MEETS @ sha -->
- Performance verdict: <!-- APPROVED @ sha, or N/A — no performance paths changed -->

Approved SHA: <!-- sha -->

## Testing Performed

<!-- Describe manual tests or specific automated checks executed to verify this change. -->
