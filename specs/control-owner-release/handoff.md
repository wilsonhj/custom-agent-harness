# Handoff: control-owner-release / T1

| Field | Value |
|---|---|
| Base SHA | c663e6ef60596c979387d24abaaaaef3eb9c81b2 |
| Head SHA | (see the pull request) |
| Author (runtime / session ID) | Claude Code / session_01AaDiMLcdeB1n8Z6TZNQThT |
| Date | 2026-12-11 |

## Changed files

- `crates/engine/tests/control.rs` — two tests reproducing the departing-owner race
- `specs/control-owner-release/*` — this packet

## Implemented requirements

- T1: tests only. T2 (the fix) follows in the next commit.

## Tests run and results

| Command | Result | Evidence |
|---|---|---|
| CI `rust` job on the T1 commit | pending | the pull request's checks |

## Known limitations

- `harness-exec` does not compile on Linux, so nothing here was run locally; macOS CI is the
  only runner.

## Unresolved decisions

- See `requirements.md`, "Unresolved questions".

## Assumptions made

- The bounded wait is 2 s, under the client's 5 s `CLIENT_TIMEOUT`, so a client never waits
  longer than before in total for a dead owner.

## Exact next action

Confirm both new tests fail in CI on the T1 commit, then commit T2.
