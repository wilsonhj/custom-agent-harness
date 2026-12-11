# Acceptance tests: control-owner-release

Each item names the command or procedure that proves it and the requirement it covers.
Check an item only when the result is recorded in `handoff.md`. The engine crate builds only
on macOS (`harness-exec`), so these run in the `rust` CI job (`.github/workflows/local-workflow.yml`).

## Behavior

- [ ] Status succeeds when the owner releases its lock 300 ms after its endpoint died —
  `cargo test -p harness-engine --test control status_waits_for_an_owner_that_releases_its_lock_after_its_endpoint` —
  covers: `eng status` at the end of a run
- [ ] Cancellation does the same —
  `cargo test -p harness-engine --test control cancellation_waits_for_an_owner_that_releases_its_lock_after_its_endpoint` —
  covers: `eng cancel` at the end of a run
- [ ] Both tests fail on the code before T2 (CI on the T1 commit) — covers: the tests reproduce the race
- [ ] A hung owner (endpoint accepts, never replies; lock held) still fails within the client
  timeout — `cargo test -p harness-engine --test control a_hung_owner_still_fails_within_the_client_timeout` —
  covers: the wait never extends the 5 s client timeout

## Invariants

- [ ] Existing control tests still pass, unchanged —
  `cargo test -p harness-engine --test control`
- [ ] Workspace gates — `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `node scripts/check-deps.mjs` (the `rust` CI job)
- [ ] Linux pilot checks unaffected — `npm run check` and `npm test` (the `verify` CI job)
