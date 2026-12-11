# Requirements: control-owner-release — status and cancel wait for a departing writer

## User-visible behavior

- `eng status` and `eng cancel` succeed when they run just as a live `eng run` is ending:
  the run's control endpoint already refuses connections, but its engine has not yet
  released the store's writer lock. Today they fail with `Control("Connection refused")`.
- They wait at most 2 seconds for the writer lock in that case, polling every 25 ms, and then
  return the original connection error, as today. The wait never takes the whole call past
  the 5 s client timeout: a hung endpoint still fails within it.
- Nothing changes when the owner answers on its endpoint, or when no owner holds the lock.

## Non-goals

- A daemon, a second store writer, or any new command transport (design §5.5; packet
  `rust-spine` non-goals).
- Changing the store's locking (`flock` on `<state_dir>/engine.lock`) or the endpoint format.
- Finding every possible short-lived holder of the lock's file description. The wait covers
  any holder that releases within the bound.

## Invariants

- The runner stays the sole store writer. Status and cancellation reach the store either
  through the live owner's endpoint or by opening the engine once the owner has left
  (`specs/rust-spine/handoff.md`, "`eng status [task]` and `eng cancel <task>` route to a
  live run through engine-owned control APIs").
- Only human cancellation is accepted; other commands are refused before anything is written
  (`cancellation_api_refuses_other_commands_before_writing`).
- A stale endpoint is removed only after the writer lock is acquired (`clear_stale_endpoint`).

## Cited company decisions

| Constraint | Source (ADR / policy / brain doc ID @ revision) |
|---|---|
| Client path over a Unix socket; no daemon built now | `docs/superpowers/specs/2026-11-09-unified-harness-design.md` §5.5 |
| `eng status` / `eng cancel` route to a live run through engine-owned control APIs; runner is the sole writer | `specs/rust-spine/handoff.md` (control section) |
| `eng cancel` works while `eng run` is active | `README.md`, "Run a task" |
| One exclusive `flock` per state directory, released when the store drops | `crates/store/src/lib.rs` module docs and `Store::drop` |

## Unresolved questions

- [ ] On macOS CI, what held `engine.lock` when `stale_control_endpoint_is_removed_after_reacquiring_writer_lock`
  failed on PR #33 (2 of 2 runs) while passing on `main`? The test drops its only engine before
  calling `status()`. The bounded wait tolerates a short holder; it does not identify one. —
  owner: human, blocks: none
