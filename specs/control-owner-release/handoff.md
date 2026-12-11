# Handoff: control-owner-release / T1, T2

| Field | Value |
|---|---|
| Base SHA | c663e6ef60596c979387d24abaaaaef3eb9c81b2 |
| Head SHA | (see the pull request) |
| Author (runtime / session ID) | Claude Code / session_01AaDiMLcdeB1n8Z6TZNQThT |
| Date | 2026-12-11 |

## Changed files

- `crates/engine/tests/control.rs` — two tests reproducing the departing-owner race (T1)
- `crates/engine/src/control.rs` — `open_after_owner_left`: bounded wait for the writer lock after the owner's endpoint fails, used by `status()` and `cancel_task()`, capped by the caller's overall client deadline (T2, then the review fix)
- `crates/engine/tests/control.rs` — `a_hung_owner_still_fails_within_the_client_timeout` (review fix)
- `specs/control-owner-release/*` — this packet

## Implemented requirements

- `eng status` at the end of a run — T1 (test), T2 (fix)
- `eng cancel` at the end of a run — T1 (test), T2 (fix)
- Wait bounded at 2 s, then the original connection error — T2
- Total never past the 5 s client timeout — review fix

## Tests run and results

| Command | Result | Evidence |
|---|---|---|
| CI `rust` job on the T1 commit `77bfac7` (tests only) | **fail, as intended**: both new tests panic with `Control("Connection refused (os error 61)")`; 3 other control tests pass | job 149877021116 |
| CI `verify` job on `77bfac7` | pass | job 149877021394 |
| `cargo fmt --check` (T2) | pass | terminal output, 2026-12-11 |
| `cargo clippy --workspace --all-targets --target aarch64-apple-darwin -- -D warnings` (T2), on Linux with a stub C compiler for the `libsqlite3-sys` build script | pass | terminal output, 2026-12-11 |
| `cargo check -p harness-engine --tests --target aarch64-apple-darwin` (T2), same setup | pass | terminal output, 2026-12-11 |
| CI `rust` job on the T2 commit `95d664c` | pass: `control` binary 5 passed, 1 ignored (both new tests and `stale_control_endpoint_is_removed_after_reacquiring_writer_lock` pass); no test failed in any binary; fmt, clippy and `check-deps.mjs` pass | job 149878043604 |
| CI `verify` job on `95d664c` | pass | job 149878043997 |
| Codex GitHub review of `1f0efc2` (independent review, T3) | 1 finding, P2: after a request that used the full 5 s `CLIENT_TIMEOUT`, the release wait added up to 2 s (about 7 s total). Confirmed and fixed (see the next rows) | PR #34 review thread |
| CI `rust` job on `2e664d1` (timeout test only) | **fail, as intended**: `a_hung_owner_still_fails_within_the_client_timeout` reports `status took 7.015539584s`; the other 5 control tests pass | job 149882270265 |
| CI `rust` job on the review-fix commit `0c67de3` | pass: all six `control` tests pass, including `a_hung_owner_still_fails_within_the_client_timeout`, both race tests and `stale_control_endpoint_is_removed_after_reacquiring_writer_lock`; no test failed in any binary | job 149883466124 |
| CI `verify` job on `0c67de3` | pass | — |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --target aarch64-apple-darwin -- -D warnings` (review fix) | pass | terminal output, 2026-12-11 |

## Known limitations

- `harness-exec` does not compile on Linux, so no test ran locally; macOS CI is the only runner.
  Type-checking and clippy for the macOS target ran locally with a stub C compiler that lets the
  `libsqlite3-sys` build script finish without compiling SQLite (`cargo check` does not link).
- The wait tolerates a short lock holder; it does not identify one (see "Unresolved questions"
  in `requirements.md`).

## Unresolved decisions

- See `requirements.md`, "Unresolved questions".

## Assumptions made

- The release wait is 2 s and is also capped by the caller's 5 s `CLIENT_TIMEOUT`, counted from
  before the request. An earlier version of this assumption claimed the total never exceeded the
  old behavior without that cap; Codex's review showed it could reach about 7 s.

## Exact next action

Request human review of PR #34. After it merges, merge `main` into PR #33 (`claude/dependabot-updates`) so its `rust` job runs with this fix.
