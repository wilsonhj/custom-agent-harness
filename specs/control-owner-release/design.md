# Design: control-owner-release

## API and schema changes

- No API, schema or wire change. `status()` and `cancel_task()` in
  `crates/engine/src/control.rs` keep their signatures and replies.
- Behavior: after the live owner's endpoint fails (refused, missing, or timed out), they call
  `open_after_owner_left`, which retries `Engine::open` while it returns
  `StoreError::Locked`, for up to `OWNER_RELEASE_TIMEOUT` (2 s), sleeping
  `OWNER_RELEASE_POLL` (25 ms) between attempts. Before, they retried exactly once with no
  wait. The wait also ends at the caller's overall `CLIENT_TIMEOUT` (5 s), counted from just
  before the request, so a request that already used the whole timeout (an endpoint that
  accepts but never replies) still gets its one open attempt and no more: the total stays
  within `CLIENT_TIMEOUT`, as before (Codex review on #34).
- Why the window exists: `Engine::run_with_control` binds `Control`, and `Control` is dropped
  when the run returns (removing the endpoint and closing the listener). The `Engine`, which
  owns the `Store` and its `flock`, is dropped later, when the CLI finishes. A client arriving
  in between saw a refused connection, then `Locked` again on its single immediate retry.
  An `flock` also stays held while any other copy of the lock's file description is open.

## Dependencies

- None added. Uses `tokio::time`, already a dependency of `harness-engine`.

## Migration plan

No migration. No schema or persisted data changes.

## Rollout and rollback

- **Rollout:** ships with the next build of `eng`. No flag; the wait applies only in the
  window that used to fail.
- **Rollback:** revert the commit. Clients go back to one immediate retry.
