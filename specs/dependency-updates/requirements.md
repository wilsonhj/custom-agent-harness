# Requirements: dependency-updates — Dependabot for the Cargo workspace and pinned actions

## User-visible behavior

- Each week, Dependabot opens at most one grouped pull request for minor and patch updates to
  the Cargo workspace (`Cargo.toml`, committed `Cargo.lock`), and at most one for the actions in
  `.github/workflows`. Nothing merges without human review.
- A new crate or action release is not proposed as a version update until it is at least 7 days
  old (30 for a crate's major version). This gives a hijacked or yanked release time to be caught
  upstream.
- Security updates are unaffected by that delay: Dependabot's cooldown applies only to version
  updates (GitHub docs, "Dependabot options reference", `cooldown`).
- Updates to the SHA-pinned actions keep the SHA pin and change the SHA and its `# vN` comment
  together.

## Non-goals

- Major-version crate updates. They are ignored here and stay explicit work in their own packet.
- The Rust toolchain. `rust-toolchain.toml` pins `1.99.1` deliberately; Dependabot does not touch it.
- npm. `package.json` declares no dependencies.
- Running `cargo audit` or `cargo deny` in CI. Recommended, but a separate change to the workflow.
- Auto-merge of any update.

## Invariants

- The workflow files, their permissions and their jobs are unchanged.
- Every action stays pinned to a full commit SHA.
- Crates come only from crates.io, as `deny.toml` requires. Dependabot proposes registry versions only.
- No content leaves the machine: this is repository configuration that GitHub reads. It adds no
  data flow covered by `docs/security/data-egress.md`.

## Cited company decisions

| Constraint | Source (ADR / policy / brain doc ID @ revision) |
|---|---|
| Dependency versions are fixed by a committed `Cargo.lock` | `docs/superpowers/plans/2026-11-09-rust-spine.md`, "Tech Stack" |
| Crates only from crates.io; unknown registries and git sources denied | `deny.toml`, `[sources]` |
| Actions pinned to commit SHAs | `.github/workflows/local-workflow.yml` (existing practice at `c663e6e`) |
| Toolchain pinned | `rust-toolchain.toml` (`channel = "1.99.1"`) |
| `cooldown` (1–90 days, version updates only); `groups` with `patterns` and `update-types` | GitHub docs, "Dependabot options reference", as read through Context7 on 2026-12-11 |

## Unresolved questions

- [ ] Should a CI step run `cargo deny check sources advisories` so advisories fail the build
  between Dependabot runs? — owner: human, blocks: none
