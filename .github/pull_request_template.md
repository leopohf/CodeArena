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
  The main session assigns the reviewers this solution needs
  (`node .claude/hooks/review-gate/assign.mjs <agents>`). For each assigned one,
  copy its last line and say why it was assigned; mark the others
  "N/A — not assigned". A line may name an earlier SHA when the gate kept that
  approval because later changes are outside the reviewer's scope.
-->

- QA verdict: <!-- APPROVED @ sha — why assigned, or N/A — not assigned -->
- Security verdict: <!-- APPROVED @ sha — why assigned, or N/A — not assigned -->
- Reviewer verdict: <!-- MEETS @ sha — why assigned, or N/A — not assigned -->
- Performance verdict: <!-- APPROVED @ sha — why assigned, or N/A — not assigned -->

PR head SHA: <!-- sha -->

## Testing Performed

<!-- Describe manual tests or specific automated checks executed to verify this change. -->
