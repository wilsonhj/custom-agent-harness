# Handoff: dependency-updates / T1

| Field | Value |
|---|---|
| Base SHA | c663e6ef60596c979387d24abaaaaef3eb9c81b2 |
| Head SHA | (the commit that adds this packet; see the pull request) |
| Author (runtime / session ID) | Claude Code / session_01AaDiMLcdeB1n8Z6TZNQThT |
| Date | 2026-12-11 |

## Changed files

- `.github/dependabot.yml` — new; Cargo and GitHub Actions version updates with a release cooldown
- `specs/dependency-updates/{requirements.md,design.md,tasks.json,acceptance-tests.md,handoff.md}` — this packet, copied from `specs/_template/`

## Implemented requirements

- Weekly grouped minor/patch Cargo updates, majors ignored, cooldown 7/30 days — T1
- Weekly grouped action updates keeping SHA pins, cooldown 7 days — T1

## Tests run and results

| Command | Result | Evidence |
|---|---|---|
| YAML parse and ecosystem/cooldown check (acceptance item 1) | pass: `cargo` 7/30, `github-actions` 7 | terminal output, 2026-12-11 |
| `git diff --exit-code origin/main -- .github/workflows` | pass | terminal output, 2026-12-11 |
| SHA-pin grep (acceptance invariant 2) | pass: no unpinned `uses:` | terminal output, 2026-12-11 |
| `npm run check` | pass ("JavaScript syntax checks passed"), run on Node 22.23.5; `engines` asks for Node 24, which this session did not have | terminal output, 2026-12-11 |
| GitHub accepts the configuration | not run: only possible after merge | — |
| `/codex:review` (T2) | not run: the codex plugin is not installed in this session | — |

## Known limitations

- GitHub validates `dependabot.yml` only once it is on the default branch.
- Advisories are not checked in CI between Dependabot runs (see the unresolved question in
  `requirements.md`).

## Unresolved decisions

- Whether to add `cargo deny check sources advisories` to CI — owner: human

## Assumptions made

- Majors are ignored to match the "explicit work" practice in the other repositories' Dependabot
  configurations and this repository's pinned-version approach; a human can remove the `ignore`
  block.
- Context for this change: a security scan on 2026-11-23 found no advisories in the 120 locked
  crates (`cargo audit`, OSV) but noted there was no automated update mechanism.

## Exact next action

Run T2 (`/codex:review` on this branch's diff) and record its findings here.
