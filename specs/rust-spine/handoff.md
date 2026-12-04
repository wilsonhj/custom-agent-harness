# Handoff: rust-spine / PR13 functional review fixes

| Field | Value |
|---|---|
| Base SHA | b56ae9d (origin/main) |
| Head SHA (after Codex fixes) | 3f8c20b |
| Head SHA (Task 10) | tip of `feat/rust-spine` after the `feat(cli): eng commands, doctor, conformance flow; docs` commit (parent a7f4bf1; Tasks 1-10) |
| Author (runtime / session ID) | Claude Code / lead architect session, 2026-11-09 |
| Date | 2026-11-09 |

## Changed files

- `docs/superpowers/plans/2026-11-10-pr12-review-fixes.md` — scoped correction plan
- `docs/superpowers/specs/2026-11-09-unified-harness-design.md` — corrected safety contracts
- `docs/superpowers/plans/2026-11-09-rust-spine.md` — matching implementation instructions
- `specs/rust-spine/{requirements,acceptance-tests,handoff}.md` — traceability and review handoff

## Implemented requirements

- None. This session corrects documentation only; it does not implement or validate the
  Rust runtime, change task status or approve any phase.

## Review findings and resolutions

| Verified finding | Correction | Source |
|---|---|---|
| Privacy defaults allowed subscription runtimes despite unknown classification. | Restore `local-only` for missing/unknown classes and require explicit content/provider authorization before hosted spawn; add R-17 and planned checks. | `docs/security/data-egress.md` — Egress classes, BAA configuration allowlist, Enforcement |
| The supervisor became the task, was reaped before the sweep, and `run` always returned `TreeGone`. | Separate the live supervisor and task child; use fallible cleanup, retain the lock on failure, and refuse task spawn unless actual containment covers detachment and responsibility disclaim. A live anchor alone is insufficient. | R-11; design §6.2; research `1a-macos-sandbox.md` §6 |
| Canonicalisation required every optional deny target to exist. | Resolve missing deny targets through their nearest existing ancestor, preserving the deny; keep required-root and other resolution failures fatal. | R-9; design §6.1; research `1a-macos-sandbox.md` §1 |
| A live probe requested real login/Keychain values and then saved transcripts as fixtures. | Use synthetic non-secret canaries with readability status only, retain real credential accessibility as UNVERIFIED, and reconstruct screened synthetic fixtures. | Design §4 decision 6, §§6.3, 11; `docs/security/data-egress.md` |

Independent review follow-up: design §10's parser proof now requires the same screened
synthetic fixtures reconstructed from reviewed event shapes, including truncated-line
cases, as design §11 and plan Task 11.

## 2026-11-10 — corrections after external review of PR 17

Three corrections were made after external review of PR 17; none changes R-11's strength or
any other requirement:

- Plan Tasks 5, 9, 10 and 11: tests that need a running task process are execution-dependent,
  written and compiled but ignored/skipped with "R-11: needs a containment backend"; "Expected:
  PASS" now applies only to the tests that run now. Task 11's live steps are blocked until the
  backend exists. A supervisor-loss test was added to Task 5.
- `tasks.json`: added T13 (containment backend, needs its own packet and an owner decision on
  the mechanism); T11 depends on it, and T12 through T11; T11 has its own worktree name.
- R-5, design §4 row 12 and the plan's crash-recovery test: the worktree resets only once R-11's proof the old
  process tree is gone exists; otherwise the worktree and its lock are retained and the task
  stops for the human.

## Tests run and results

| Command | Result | Evidence |
|---|---|---|
| Original planning sandbox, proxy and process-kill probes | Historical probes only; not rerun and not proof of complete containment | `research-2026-11-09/1a-macos-sandbox.md` |
| `npm run check` | PASS, exit 0 | `JavaScript syntax checks passed` on 2026-11-10 |
| `git diff --check` | PASS, exit 0 | No whitespace errors on 2026-11-10 |
| `npm test` | FAIL, exit 1: 90 tests, 86 pass, 2 fail, 2 skipped | macOS run; exact failures below; full local output `/private/tmp/pr12-review-fixes-npm-test.log` |
| Rust acceptance commands in `acceptance-tests.md` | Not run; this branch contains specifications, not the Rust implementation | Future acceptance criteria only |

The two Node failures are the existing Linux-pilot platform limitation documented in
README "Run the Linux pilot checks", not Rust verification:

- `tests/local-workflow.test.mjs:239` — `sandbox argv is offline, minimally mounted, and
  does not expose controller state`: `Linux bubblewrap is required; no unsandboxed fallback`.
- `tests/local-workflow.test.mjs:273` — `default CLI execution fails closed when isolation
  is unavailable`: expected `/worker failed/`, received
  `Linux bubblewrap is required; no unsandboxed fallback`.

No runtime code or tests were changed. The six-file document review maps each finding to
the design, plan and future acceptance criteria above; it does not establish runtime safety.

## Contract changes during implementation

Later tasks build against these, not the plan text, where they differ.

- T2 (a5d313c): modules are `pub mod` with no root re-exports (`harness_core::finding::Severity`).
  `Capabilities` is Serialize only. `RawFinding`/`RawReview` are not `Eq`/`Hash` (f32).
  `ReviewRejected { PathOutsideRepo{finding,path}, PassWithBlocking{finding}, BadLineRange{finding},
  ConfidenceOutOfRange{finding} }` (finding is 1-based). String ids: `new(impl Into<String>)`,
  `as_str`; hex ids: `parse(&str) -> Result<_, IdError>`, `as_str`, `LEN`. `MAX_CLAIM_CHARS = 2000`
  characters. `ModelFamily::OpenAi` is `"openai"` on the wire. A finding with a file and no lines is
  `Location` 0..0 (whole file); start without end is start..start.
- Integration commit after T2: `harness_exec::plan::{LaunchPlan, TreeGone}` are shared by T5, T6
  and T7 (re-exported at the crate root). `TreeGone::confirmed()` is crate-private (supervisor only);
  `TreeGone::for_tests()` exists under the `test-support` feature, enabled for this crate's own
  tests. The exec crate's dependencies are pre-declared (tokio, tokio-util, libc, thiserror; dev:
  tempfile) so parallel tasks do not edit `Cargo.toml`.

- T3 (95bbb8c, plus architect fix): `HumanDecision::principal() -> &str`, `seq() -> Seq` added;
  `HumanDecision` has no Deserialize; `Subject` serialises as `{"type", "value"}`.
  `Draft -> Planned` is ungated (architect's fix: it records the packet digest; the gate is
  `Planned -> Approved`). These listed edges always deny in this slice because no decision kind
  authorises them: `Planned -> Draft`, `Failed -> Repair`, `Verified -> Repair`, any
  `-> Superseded`, and every resume out of `Blocked`. The TS check that a resume happens at the
  blocked-at commit has no Rust counterpart yet; `Blocked` is not used by this slice.
- T8 (5e6979f): `ParseState::new(role: Role, argv: &[String])`. `AdapterPlan.argv[0]` is the bare
  name `claude`/`codex`; the engine substitutes the resolved binary. Claude's reviewer schema is
  passed inline to `--json-schema` (`review_schema` is used only by Codex; missing => PolicyDenied).
  Codex reads the prompt from stdin (argv ends with `-`). Claude's `own_sandbox_confirmed_off` is
  true only if an `init.sandbox` field shows it off; no such field is documented, so it is false
  until Task 11 records a real `init` event — the engine must therefore treat Claude runs as
  blocked on this until Task 11 decides the check.

- T7 (6f7dab9): `WorkspaceError { Git(GitError), Io(io::Error), InvalidTaskId(String),
  RootInsideRepo(PathBuf), BadPacketPath(String), PacketNotFound(String), PacketNotText(String),
  GitMetadataTouched }`; `GitError { Spawn(io::Error), Failed { args, code, stderr } }`;
  `SecretHit { file: String, line: u32 /* new-file line */, rule: &'static str }`;
  added `workspace::encode_packet(&[(String, String)]) -> Vec<u8>` (bytes `packet_digest` hashes,
  for the store). Any Git failure in `commit_candidate` maps to `SpawnError`; a checkpoint ref
  already pointing elsewhere is `CandidateChanged`. Engine order: `commit_candidate` only after
  `TreeGone` (scan-to-add gap); `reset_to` the new checkpoint before verification so tested bytes
  equal committed bytes. Secret scan also checks a `--text` diff (binary files); prefixes need 20+
  token chars; PEM rule also matches `BEGIN PRIVATE KEY`. Pilot regressions bug5, bug6a, bug6b,
  bug6c, bug7 are `#[ignore]` with reasons (pilot-only config/argv/store, or replaced by
  `ignored_worker_artifact_is_excluded_from_the_candidate_and_removed_by_reset`).
- T6 (ed647fe): added `resolve(&SandboxProfile) -> Result<ResolvedProfile, ProfileError>`;
  `ResolvedProfile { worktree, worktree_writable, task_home, read_deny, read_allow_extra: Vec<String>,
  network }` with `params()` and `render()`; `ProfileError::Unresolvable { path, reason }`;
  consts `SANDBOX_EXEC`, `MACH_LOOKUP_ALLOW`; test-only `EgressProxy::start_allowing_local_ports_for_tests`.
  Missing `read_deny` paths resolve through their nearest real ancestor and stay denied; most specific
  path rule wins, deny wins ties; `read_deny` paths are also write-denied; `<wt>/.git` always
  write-denied; `wrap` puts `--` before the argv. Requests that never reach a host decision are
  logged with port 0. `wrap` does NOT set `HOME`/`TMPDIR`: the engine must set both to the task home.
  Not done: refusing allowed hosts that resolve to private/loopback addresses.
- T5 (514fe7c): `spawn_gated(shim: &Path, plan, limits, on_identity) -> Result<Supervised, FailureCode>`
  (failed callback => `SpawnError`); `Supervised::run(self, sink, cancel) -> (ExitInfo, Result<TreeGone,
  KillFailed>)`; `ExitInfo.cancelled: bool`; `Stream { Stdout, Stderr }`, `SpawnAbort(pub String)`,
  `KillFailed { survivors: Vec<i32> }`, `Supervised::identity()`; consts `KILL_GRACE`, `SWEEP_BOUND`,
  `POLL_INTERVAL` (5 ms), `SECOND_PASS_DELAY`; shim `GATE_FD`, `RAN_NOTHING = 125`, `EXEC_FAILED = 127`;
  binary `eng-shim` in harness-exec (the engine locates it next to `eng`). Oversized line =>
  `OutputLimitExceeded`. Descendants: 5 ms process-table scan + process group + parent chain +
  Apple-private "responsible process" link (isolated in `responsibility_spi()`). Known gap: a process
  that escapes in the same 5 ms window as its leader exiting; `kill_identity` after an engine restart
  has no recorded set. Follow-up: test whether the sandbox profile can deny `setsid`.
- T6 fix (f4fc34b, security review): reads of the whole real `$HOME` are denied by default
  (`default_read_deny` now includes `home`); ancestors of allowed trees inside `$HOME` can be stat'ed
  but not listed. No terminal access: `/dev/tty*` read/write/ioctl denied, no `file-ioctl`, no
  `pseudo-tty`. Case-insensitive denies for `WORKTREE_DENY_NAMES` directly under the worktree.
  Engine/adapters MUST launch runtimes by their real paths and pass those dirs in `read_allow_extra`:
  Claude `~/.local/share/claude/versions/<ver>` (the binary); Codex the
  `.../node_modules/@openai/codex` dir, launched as `node .../codex/bin/codex.js` with node's `bin`
  dir on PATH. Symlinks under `~/.local/bin` and nvm `bin` fail because they sit in denied `$HOME`.
- T4 (5a24630): `Facts.diff_lines` is now `Facts.diff_chunks: Option<u32>` (chunk count from
  `chunk_diff(base..candidate)`; `Some(0)` skips review as clean). `Rejection` adds
  `NeedEffectIds { needed }`, `InvalidOutcome`, `MissingFact { fact }`. `Task` adds
  `progress: Progress` and a public `Stop` enum. Events: `FindingsRecorded` gains `review: ArtifactId`;
  new `StageFailed { code }`; `TaskCreated { repo, base_commit, packet, pipeline }`;
  `HumanDecisionRecorded { kind, subject }` (principal from the envelope actor, which must be
  `Human`). `apply` returns `Corrupt` and refuses unknown event types. `Run` re-issues effects
  stopped at `LimitExhausted`/`LostOnRestart` with new ids. A failed verify still moves the task to
  `Reviewing` before the repair decision (no `Implementing -> Repair` edge). Reject and send-back
  must name the current candidate (or the packet digest before any checkpoint). Any other effect
  failure fails the task.

- T7 security fixes (47c22a7, 08562a4, 7726e70): `commit_candidate(ws, parent, n, author_time,
  _proof: &TreeGone)` and `reset_to(ws, commit, _proof: &TreeGone)` take the proof by reference;
  `commit_candidate` re-scans after `write-tree`. `Workspace` gains `pub base: CommitSha`.
  `hostgit::HARDENING` (one documented constant) and `hostgit::EMPTY_TREE`: every host Git call uses
  `--attr-source=<empty tree>`, ignores `core.attributesFile`/system attributes, blanks every
  `filter.*`/`diff.*`/`merge.*` driver found in repo config (via `GIT_CONFIG_KEY_n`), and fails closed
  with `GitError::NonUtf8DriverName` if any such name is not UTF-8. Every harness diff uses
  `--no-ext-diff --no-textconv`. `scan` rejects root entries that fold (ASCII + a documented Unicode
  table, dropping HFS+-ignorable code points) to `PROTECTED_ROOT_NAMES`, unless the entry exists with
  the exact same name in the base commit's root and is unchanged (regular files only; symlinks and
  gitlinks fail closed; ignored files count).

- T9 (0c39575): `EngineConfig { state_dir, claude_bin, codex_bin, node_bin: Option<PathBuf>,
  shim_bin, extra_read_dirs: Vec<PathBuf> }`. `Store::mark_effect(id, to, process:
  Option<&ProcessRecord>)` (`ProcessRecord` is the store's copy of `ProcessIdentity`).
  `ChainBroken::{At { seq, reason }, Unreadable(String)}`. A rejected command leaves no receipt
  (it can be retried with other facts). `StoreError::IdempotencyConflict { key }` for a reused key
  with another body. The per-task last `TreeGone` is kept in memory only; after a restart it is
  recovered by `kill_identity` on the workspace's last recorded process. Feature `failpoints`
  (store and engine; `ENG_FAILPOINT=<name>` SIGKILLs the process there) also builds the
  `eng-test-shim` binary for the engine's integration tests.
- T9 fixes (this commit):
  - exec: `kill_identity` and every scan/`killpg` apply the group-reuse rule documented in
    `supervisor.rs` ("Process group reuse"): if a process with pid == recorded pgid exists with
    another start time, the group is foreign and nothing is signalled; `kill_identity` then
    returns `TreeGone` unless a live process has the recorded leader pid and start time
    (`KillFailed { survivors: [pid] }`). With no process at pid == pgid, group members are taken
    as our orphans (residual ambiguity documented there).
  - exec: `workspace::validate_task_id(&TaskId) -> Result<(), WorkspaceError>` is public:
    1-64 of `[A-Za-z0-9_-]`, not starting with `-` (stricter than before: no `.`, max 64).
  - store: schema version 2; `artifacts` is keyed by `(id, label, produced_by)` (`''` = none),
    bytes stored once. `StoreError::LabelConflict` removed; added `StoreError::Unlabelled { id,
    label: Provenance, by: Option<EffectId> }`. `Store::artifact(id) -> Option<Artifact>` replaced
    by `Store::artifact_refs(id) -> Vec<Artifact>`; added `Store::has_label(id, label, by:
    Option<&EffectId>) -> bool` and `Store::labelled_in_task(id, label, &TaskId) -> bool`.
    `submit` refuses (`Unlabelled`, nothing written) an event citing an artifact without the
    right reference: transcript = that run's `RuntimeClaim`; review = its `ReviewFindings`;
    verify evidence and checkpoint diff = that effect's `HarnessEvidence`; `AwaitingHuman`
    evidence = an evidence label produced by an effect of the same task. Opening a version-1
    database fails with `StoreError::Corrupt`.
  - engine: `Engine::artifact` replaced by `Engine::artifact_refs(id) -> Vec<Artifact>`.
    `CreateTask` with an invalid task id gets a rejected receipt before anything is stored; the
    id is validated again before every path join. An existing `<state>/worktrees/<id>` is used
    only if it is a real directory (not a symlink) whose canonical parent is the canonical
    worktrees root and that has a `.git`. Per-task state moved to `<state>/tasks/<id>/`: agent
    homes `homes/implementer` and `homes/reviewer` (separate; each run's sandbox can read only
    its own). Each `Verify` runs in `tasks/<id>/verify/<effect>/`: `checkout` (hardened `git
    worktree add --detach <candidate>`, writable, the command's cwd) and `home` (fresh, empty,
    0700, `HOME` = `TMPDIR`), `Network::None`; the task worktree is not mounted (it lies in the
    denied state dir). The scratch is removed (then `git worktree prune`) after `TreeGone`, by
    recovery after killing a crashed verify, and before a retry; never after `KillFailed`.

- T10 (CLI; see the tip of `feat/rust-spine`):
  - `harness-cli` now depends on `harness-core`, `harness-exec` and `harness-adapters` besides the
    engine (it must name the core types `Engine` takes, and call the sandbox probe, the
    descendant-tracking check, `packet_digest` and the adapters' version check).
    `scripts/check-deps.mjs` `ALLOWED_EDGES['harness-cli']` was widened to match; not `store`.
  - Environment: `ENG_CLAUDE_BIN`, `ENG_CODEX_BIN`, `ENG_NODE_BIN`, `ENG_SHIM_BIN`,
    `ENG_EXTRA_READ_DIRS` (colon-separated, canonicalised, must exist). All runtime paths are
    canonicalised; `node_bin` is set whenever a node is found (Codex is then launched as
    `node <codex.js>`). Debug builds only: `ENG_FORCE_SANDBOX_UNAVAILABLE=1` re-executes `eng`
    under a trivial Seatbelt profile, so the engine's own probe fails for real (profiles do
    not nest); no engine change. No `ENG_DECIDE_ASSUME_TTY`: the conformance suite types `yes`
    on a real pty through `script(1)` (needs an anonymous pipe on stdin; see `engTty`).
  - Exit codes: `run` maps AwaitingHuman 4, Failed and Cancelled 5, a rejected command 3; a broken
    hash chain or a locked workspace is 5; `decide` without a terminal or without `yes` is 3.
    `eng run` first Ctrl-C trips the cancel token and submits `Cancel`; the second exits 130
    (recovery kills what was left on the next start).
  - `eng-shim` is a binary of `harness-exec`: `cargo build -p harness-cli` does NOT build it. Use
    `cargo build --workspace` (or add `-p harness-exec`) before `eng run` or the conformance suite.
  - `eng doctor` runs `<bin> --version` directly (unsandboxed, clean environment, 10 s limit),
    which is the only place `eng` spawns a runtime; it never makes a model call. `eng login`
    execs the official CLI with `CLAUDE_CONFIG_DIR` / `CODEX_HOME` set under `<state>/runtimes/`
    and `ANTHROPIC_API_KEY` / `ANTHROPIC_AUTH_TOKEN` removed. It was not run.
  - `package.json` `conformance` script is now `node --test conformance/cases/*.test.mjs`.

## Codex review of PR #13 (commit c37c3f4) — findings and resolutions

Reviewer: `chatgpt-codex-connector` on wilsonhj/custom-agent-harness#13. All merged at 3f8c20b.

| # | Finding (severity) | Resolution | Commit |
|---|---|---|---|
| 1 | Handoff stale: says start Task 1 (P1, on a7f4bf1) | Already fixed in a later commit; handoff kept current since | 79fa54f |
| 2 | Reviewer schema not valid for Structured Outputs: Option fields not `required` (P1) | Strict schema: every property required, nullable Options, `additionalProperties: false`, unsupported keywords removed | ddb687e |
| 3 | Claude implementer cannot edit or run commands: no pre-approved tools (P1) | Role-mapped `--allowedTools` plus `--permission-mode dontAsk --permission-prompts none`; never bypass | ddb687e |
| 4 | Codex auto-loads worktree `AGENTS.md`/`AGENTS.override.md`, so an implementer can instruct its reviewer (P1) | `-c project_doc_max_bytes=0` for both roles; architect added `-c skills.include_instructions=false` (undocumented in `--help`; verified offline; recheck in Task 11) | ddb687e, 45a5b82 |
| 5 | Detached process escapes the kill if its leader exits within one 5 ms scan; `TreeGone` issued anyway (P1) | Shim stays alive as the self-responsible anchor until the sweep ends; kills per pid; `KillFailed` if the anchor died early. Residual: a process spawned with the "disclaim responsibility" attribute whose parent exits within 5 ms is untraceable from user space — documented; the full fix is a separate OS user per run (design §14 Q7-style decision, open) | 6b8c4cd |
| 6 | Host Git follows a repo's `core.worktree`/`extensions.worktreeConfig` to another directory (P1) | Every workspace Git call passes `--git-dir` and `--work-tree`; test proves `--work-tree` wins | 6b8c4cd |
| 7 | Interrupted verification permanently counted as failed (P2) | Only a genuinely failed check sets `verify_failed`; property p5 | db33438 |
| 8 | Proxy allow/deny log discarded (P2) | Stored as a `HarnessEvidence` JSONL artifact per agent run; `Engine::egress_log(&EffectId)` | db33438 |
| 9 | Relative `--state-dir` breaks runs (P2) | `resolve_config` makes it absolute | db33438 |
| 10 | Native or shell-wrapper `codex` launched through `node` (P2) | `node_bin` only for a JS entry point | db33438 |
| 11 | Scripts break on paths with spaces (P2) | `fileURLToPath` | db33438 |

Contract changes from these fixes: `shim::STATUS_FD = 4`, `shim::ANCHOR_ARGV0`; `spawn_gated` also uses fd 4;
`Engine::egress_log(&EffectId) -> Result<Option<ArtifactId>, EngineError>`; `review_json_schema()` output is
strict (inlined, no `$defs`). Additional finding during the fixes: Seatbelt can deny `setsid(2)` but not
`posix_spawn` with `POSIX_SPAWN_SETSID`, so it is not containment.

## Known limitations

- Adapter fixtures remain provisional until Task 11 validates event shapes and reconstructs
  screened synthetic fixtures; raw authenticated transcripts are not fixture inputs.
- No backend is established here that proves descendant containment across responsibility
  disclaim. R-11 remains binding; all task execution must fail closed until that capability
  is established. The correction does not claim that a persistent anchor solves this case.
- Actual credential accessibility and the provider configuration/BAA allowlist remain
  unverified. Synthetic canaries do not establish real credential isolation.
- Two research reports contain a local home-directory path once each; scrub before the
  repository is made public.
- The human decision is protected by the sandbox and file permissions, not by a signature.
- The shared runtime login directory `<state>/runtimes/<runtime>` is read-only inside the
  sandbox. Whether real Claude Code and Codex need to write there (token refresh, session files)
  is decided in Task 11.
- `kill_identity` after a restart cannot tell our orphaned group members from members of an
  unrelated group that reused the group number and whose own leader has exited (see
  `supervisor.rs`, "Process group reuse").

## Unresolved decisions

- Open-source license — owner: repository owner
- Project/content/provider authorizations and any verified BAA configuration — owner:
  repository owner; missing/unknown inputs remain `local-only` and block hosted execution
- A containment backend meeting R-11 — owner: architect; blocks task execution until established

## Assumptions made

- The owner authorized these four verified documentation corrections and isolated branch
  execution. This does not authorize authenticated runs, credential inspection or approval
  transitions (`AGENTS.md`; design §14).
- The original design acceptance records design intent and the accepted exposure/terms
  ambiguity. Each authenticated step still needs explicit go-ahead and project/provider
  authorization; no blanket egress authorization is inferred from it.
- Research grades describe their original probes and sources. They do not establish a
  general descendant-containment capability or real credential isolation.
- Runtime implementation and any backend decision are separate work; this correction
  preserves the fail-closed contract instead of selecting an unverified backend.

## Architecture fix after Task 10

Only `harness-exec` spawns processes and the CLI holds no logic; `harness-cli` depends on
`harness-engine` and `harness-core` only (`scripts/check-deps.mjs` is back to that).

Contract changes (engine, additive):

- `pub async fn doctor(cfg: &EngineConfig) -> Vec<DoctorCheck>` and
  `pub struct DoctorCheck { pub name: &'static str, pub ok: bool, pub detail: String }`. Checks, in
  order: `sandbox`, `descendant_tracking`, `claude_version`, `codex_version`, `shim`, `state_dir`.
  A failing check's `detail` starts with a stable code (`<code>: <explanation>`), e.g.
  `version_mismatch`, `sandbox_unavailable`, `runtime_not_found`, `spawn_error`, `shim_missing`,
  `state_dir_permissions`. Each `--version` runs through the real launch path (resolved real path,
  read-only sandbox profile on a throwaway empty directory, `Network::None`, shim, supervisor), so
  a passing check also proves the runtime starts inside the sandbox. No model call.
- `pub fn resolve_config(state_dir: PathBuf) -> Result<EngineConfig, EngineError>` (`ENG_CLAUDE_BIN`,
  `ENG_CODEX_BIN`, `ENG_NODE_BIN`, `ENG_SHIM_BIN`, `ENG_EXTRA_READ_DIRS`, PATH lookup,
  canonicalisation). A runtime not found stays a bare name (so `status`/`audit`/`doctor` work);
  only an unusable `ENG_EXTRA_READ_DIRS` is an error, now for every command, not only `run`.
- `pub fn require_runtimes(cfg: &EngineConfig) -> Result<(), String>` (CLI's pre-flight for `run`).
- Re-exports for the CLI: `git`, `encode_packet`, `packet_digest`.
- `eng doctor --json`: each check is `{name, ok, detail}` (the separate `code` field is gone; the
  top-level `error` is the first failing check's code).
- Sanctioned exceptions in the CLI: `eng login` execs the official CLI unsandboxed (documented on
  `login::exec`); the debug-only `ENG_FORCE_SANDBOX_UNAVAILABLE` re-exec uses the literal
  `/usr/bin/sandbox-exec`.

## Task 10 verification

| Command | Result |
|---|---|
| `node scripts/check-deps.mjs` | `check-deps: ok` |
| `cargo fmt --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace` | all pass (CLI: 8 unit tests) |
| `cargo build --workspace && ENG_BIN=target/debug/eng npm run conformance` | 11 tests, 11 pass |
| `target/debug/eng doctor` on the development Mac | exit 0; sandbox, descendant tracking, claude 2.1.318, codex-cli 0.166.0, shim, state dir (absent) all ok |

## Previous next action (Task 10)

Owner runs Task 11 with the architect (eng login claude; eng login codex; eng doctor)


## PR13 functional review fixes (2026-11-10)

Base: `b900dfa` (PR13 `6ce3a56` plus current main). Assigned worktree: `harness-review-fixes-pr13`; branch: `codex/review-fixes-pr13`. These results precede the separately assigned security fixes. The final R-11 gate described below supersedes executable workflow availability; the 13 passing conformance cases here are historical pre-gate evidence.

### Changes and constraints

- `EngineConfig.node_bin` preserves a discovered Node for tool PATH and sandbox read access. New `codex_uses_node` independently selects a Node prefix for a JavaScript Codex entry point, including login. Native and shell-wrapper Codex launch directly. This preserves the canonical-runtime sandbox contract (R-9; design §6.1).
- Committed packet enumeration uses `git ls-tree --full-tree`; a nested repository directory now yields the same five fixture packet files and digest as the root. Packet bytes still come from the base commit (R-7).
- `eng status [task]` and `eng cancel <task>` route to a live run through engine-owned control APIs. The runner remains the sole Store writer (design §§5.1, 5.4); snapshots read events and task projections together in one writer job (design §5.5); no generic command transport, daemon, second database writer, or alternate process-kill path was added (design §5.5; packet non-goals).
- Control accepts status and human cancellation only. Cancellation commits through `Engine::submit` and trips the existing token. The supervisor still produces `TreeGone` before the worktree is released (R-11). An accepted cancellation reports lifecycle state before cleanup necessarily finishes.
- IPC uses a mode-0700 temporary directory, a mode-0600 state pointer, bounded request/response sizes and client/server timeouts. Normal exit removes the endpoint; the next writer removes a stale endpoint after acquiring the Store lock. The socket path stays short for macOS even with a long state path.

### Assumptions / rulings

- The user authorized these fixes, an isolated branch, test-first implementation and external review; no additional plan approval was requested. No credentials or live model/runtime calls were used.
- A transient endpoint serving only the running CLI is within the CLI slice, while a background service or general command protocol remains deferred (design §5.5). If this interpretation is rejected, IPC needs redesign.
- The local state owner is trusted; file permissions and the harness sandbox protect its endpoint from other users and sandboxed agents (design §6.1). These functional tests do not settle the separate reviewed containment/egress limitations.

### Red / green evidence

| Regression | Before implementation | After implementation |
|---|---|---|
| Native Codex with Node verification and no Node extra-read grant | conformance reached `repair_limit_reached` rather than `review_clean` | `review_clean`, round 0 |
| Native Codex login with Node available | program was `/real/node` | program is native Codex; argv is `login` |
| Packet from nested repository directory | 0 files rather than 5 | same nonempty files and digest as root |
| Concurrent status snapshot | task versions totaled 8 with snapshot sequence 6 | task projections and sequence read in one Store writer job |
| Status/cancel during a fake hanging agent | status exit 70: another engine holds lock | status/list/cancel succeed; competing run rejected; runner exits cancelled; agent PID gone; audit passes |

The initial sandboxed conformance attempt failed with `sandbox_unavailable` because Seatbelt profiles cannot nest; repeating fake-only tests outside the tool's outer sandbox exposed the intended failures and verified the fixes.

### Verification (Node 24.20.0, Rust 1.99.1, macOS)

| Command | Result |
|---|---|
| `cargo test -p harness-cli native_codex_login_runs_directly_with_node_available` | observed RED, then green in the workspace suite |
| `cargo test -p harness-exec --test workspace packet_digest_from_nested_repo_directory_keeps_all_committed_files` | observed RED, then GREEN |
| `cargo test -p harness-exec --test workspace packet_digest` | 2 passed |
| `cargo test -p harness-engine --test control` | 4 passed: atomic snapshot, command restriction, stale cleanup, malformed/partial clients and long/private paths |
| `node scripts/check-deps.mjs` | passed (initial invocation omitted Cargo from PATH; corrected invocation passed) |
| `cargo fmt --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| `cargo test --workspace` | 246 passed, 5 existing ignores |
| `cargo build --workspace` | passed |
| `ENG_BIN=target/debug/eng npm run conformance` | 13 passed |
| `npm run check` | JavaScript syntax checks passed |
| `npm test` | exit 1: 44 passed, 44 failed, 2 skipped; Linux pilot runtime-directory/Bubblewrap assumptions are unsupported on this macOS host. No pilot implementation/tests were changed. Full local output: `/private/tmp/pr13-functional-npm-test.log`; named failures are listed in the review brief. |

## Exact next action

Owner decision (open): choose the containment mechanism that satisfies R-11 (design §6.2) and
create its feature packet for T13 (`tasks.json`). Task execution and execution-dependent
tests stay blocked until the backend is implemented and verified.

Status 2026-11-20: the integration this paragraph used to describe is done. PR #25 (issues
#20-#24) was stacked on PR #18, and #18 merged into `main` at `483f630`; PR #13 was closed as
superseded. What remains, in order:

1. Owner: make the containment decision above and create the T13 feature packet.
   Restart recovery stays fail-closed unless a confirmed reboot or `reaped_on_record`
   establishes `TreeGone`.
2. A human reviews the three decisions listed under "Integration: issues #20-#24" below;
   this file does not record that review.
3. A human updates `tasks.json`: T1-T10 still read `Planned` although their code is on
   `main`. Agents do not change task status.
4. Implement the T13 containment backend and verify it against R-11 using the containment
   checks in [acceptance-tests.md](acceptance-tests.md).
5. Once T13 is complete, proceed with T11 (live runs, owner present), followed by T12
   (independent review).

No phase transition, live run, release or deployment is approved by this handoff.

## PR 13 review fix: operator egress authorization

Source: `docs/security/data-egress.md`, especially the default-local-only rule,
most-restrictive inheritance, and the requirement to check before content retrieval.
The operator is trusted under this local single-user design; a repository or candidate
pipeline cannot grant permission. A fixed `<state>/egress-policy.json` avoids adding
repository-controlled configuration or a runtime bypass. Only `any-provider` with an
explicit approved subscription runtime is supported; BAA-dependent work remains denied.
The grant covers all reachable repository, packet, tool and derived content, without
per-path widening. The policy must live outside the source and task-writable roots.

Plan:
1. Reproduce missing authorization reaching runtime preparation; verify a failing test.
2. Validate a strict operator grant before task/prompt/version preparation; re-read the
   identical grant immediately before each version or agent go byte, and preserve the
   snapshot and digest as per-effect harness evidence.
3. Exercise denial, path/permission binding, runtime restrictions and revocation with
   fake agents; run the packet's Rust and conformance checks and record exact results.

Revocation applies to future launches, including a grant changed during preparation.
It cannot retract content already sent by a running process. Metadata-only doctor probes
use synthetic empty directories and send no task content, so they do not need a grant.

Implemented the plan above in the engine, with fake fixtures using the same production
policy path. `Engine::egress_authorization(&EffectId)` returns the per-effect evidence
containing the exact policy snapshot and SHA-256. No `EngineConfig` field or CLI option
changed. [External review brief](egress-review-brief.md) records the trust boundary and
limitations. This fix does not claim to close the separately reviewed process-containment gap.

Historical pre-containment verification at `feceb481e647fb263a02248b5554226a73540f04`
(2026-11-10):

| Command | Result |
|---|---|
| `cargo test -p harness-engine --test egress_policy` before the fix | RED: missing grant reached `SandboxUnavailable` instead of `PolicyDenied` |
| Revocation regression with final agent recheck temporarily removed | RED: fake `agent-started` marker appeared after the grant was deleted |
| `cargo test -p harness-engine --test egress_policy` with the fix restored | 4/4 pass, fake executables only |
| `cargo test -p harness-engine egress_policy` | 4 policy unit tests pass |
| `node scripts/check-deps.mjs` | pass |
| `cargo fmt --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass; 5 pre-existing ignored workspace regressions |
| `cargo build --workspace && ENG_BIN=target/debug/eng npm run conformance` | pass; 11/11 fake-agent cases |
| `npm test` | 86 pass, 2 skip, 2 fail: existing `tests/local-workflow.test.mjs:239` and `:273` require Linux bubblewrap on this macOS host |

Sandbox-dependent checks ran outside the inherited outer sandbox so they could apply
their own profiles. No live runtime, credential or global account was used.

Exact next action: integrate this commit into the PR 13 review-fix branch, resolve the
independent containment decision, then have an external reviewer inspect the policy
trust boundary and launch callbacks. No approval-ledger or release transition was made.


## PR 13 R-11 containment decision (before implementation)

Source: R-11 and design §6.2 require every descendant confirmed gone before lock
release; the existing supervisor documents the responsibility-disclaim escape that
polling cannot detect. The coordinating agent selected the minimal fail-closed fix
under the user's authorization to fix verified issues: no privileged backend, new
OS accounts, VM, or weakened proof requirement is included in this change.

Plan:
1. Add launch-before-side-effects and same-boot recovery/quarantine regressions;
   verify they fail against the existing implementation.
2. Refuse production `spawn_gated` with `ContainmentUnavailable` before the shim,
   identity callback or plan can run; doctor reports unavailable and skips runtime
   execution. Same/unknown-boot recovery cannot issue `TreeGone`; a confirmed
   different boot remains sufficient. Fresh never-run workspaces remain usable.
3. Preserve independent policy/store/adapter coverage and private algorithm tests;
   explicitly mark execution-dependent cases unavailable, then run all packet
   checks and record exact passing/ignored/failing counts and limitations.

Impact: untrusted agents and verification cannot execute on the current macOS
backend, including fake-agent end-to-end flows. Existing same-boot legacy runs
remain quarantined and locked; empty process scans, missing/reused leaders and
responsibility SPI availability are not containment evidence. No environment,
feature, debug, or fake-runtime override will reopen the production launch path.

R-11 implementation complete on the containment-only branch, based on `feceb481e647fb263a02248b5554226a73540f04`.
The earlier supervisor/doctor/recovery guarantees and successful fake-flow results in
this historical handoff are superseded by this section. `ContainmentUnavailable`
is a typed infrastructure failure (wire code `containment_unavailable`). No strong
backend was added; the current production launch gate remains closed.

The [external containment review brief](containment-review-brief.md) lists all 30
new Rust ignores and 5 CLI skips by test name, their missing capabilities, the 5
unchanged pilot-specific Rust ignores, and review targets. README now states that
both real and fake-agent end-to-end execution are disabled. Private bounded-output
unit fixtures preserve framing/limit coverage without an executable bypass.
Same/unknown-boot recovery leaves the started row, workspace lock and dirty marker
intact. Confirmed reboot and fresh-never-started recovery cases remain covered.

Historical containment-branch verification (before final functional integration;
2026-11-10; fake/trusted local fixtures only):

| Command / check | Result |
|---|---|
| New `unavailable_containment_denies_before_shim_callback_or_plan` before fix | RED: identity callback ran without containment |
| New `same_or_unknown_boot_without_a_leader_cannot_prove_tree_gone` before fix | RED: empty scan issued a proof |
| New `same_boot_legacy_run_remains_quarantined_even_without_a_live_leader` before fix | RED: recovery did not retain workspace lock |
| New `doctor_reports_containment_unavailable_without_executing_runtimes` before fix | RED: containment check absent |
| All four regressions after fix | PASS |
| `node scripts/check-deps.mjs` | PASS |
| `cargo fmt --check`, `git diff --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` outside the inherited sandbox | PASS: 228 passed, 0 failed, 34 ignored (29 new backend-dependent, 5 unchanged pilot/design differences) |
| `cargo build --workspace` | PASS |
| `PATH="/usr/local/bin:$PATH" ENG_BIN=target/debug/eng npm run conformance` | PASS: 12 cases, 9 passed, 0 failed, 3 explicitly skipped |
| `PATH="/usr/local/bin:$PATH" npm test` | 90 tests: 86 passed, 2 failed, 2 skipped; Linux-only pilot limits below |

Those historical Node/conformance commands used `/usr/local/bin/node v24.0.2` (confirmed with
`process.execPath` and `process.version`). An initial `npm test` used the shell's
`/opt/homebrew/bin/node v26.12.1`; it had the same 86/2/2 result and was rerun on the
supported Node major. Initial sandboxed Rust execution failed 7 local proxy tests
with `Operation not permitted` when binding listeners; the documented full suite
was rerun outside the inherited sandbox and passed, including sandbox-live tests.

At that historical head, the two Node failures were `tests/local-workflow.test.mjs:239`
(`sandbox argv is offline, minimally mounted, and does not expose controller state`)
and `:273` (`default CLI execution fails closed when isolation is unavailable`):
Linux Bubblewrap is required, and the second test expects `worker failed` instead
of the actual platform refusal. Two unchanged Node skips are `bug1: nested-repo
clean filter cannot write to a host path (sandbox escape)` and `real bubblewrap
workflow and denied read/write/network paths`, both requiring Linux `/usr/bin/bwrap`.
No Linux pilot source was changed.

Exact next action: integrate this containment commit with the independent functional
fixes, adapt their execution fixtures to the closed gate, rerun combined verification,
and obtain external review of the launch boundary and legacy-run quarantine. A
future separately designed containment backend is required before live Task 11 or
successful end-to-end execution can resume. No approval-ledger or release transition
was made.


## Final functional/containment test integration (2026-11-10)

Base: `cb02dda1f2a38809092c9021cbd17814a614760f`. The coordinating session selected
the fail-closed R-11 gate; current untrusted agents and verification cannot run
until a real containment backend supplies descendant and durable recovery evidence.
No test/backend/environment override was introduced.

The merged suite correctly exposed `malformed_and_partial_clients_do_not_block_running_task_control`
as process-dependent: the worker was refused and its short-lived endpoint closed
with EOF before the test's active-run assertions. This test now retains its full
assertions with an explicit R-11 ignore reason. The other three control integration
tests remain active. A new private control-server unit test uses an empty Store
and direct `Control::bind`/`serve` with nonexistent runtime paths: it covers malformed
and partial clients, long state paths, 0700/0600 privacy, status metadata and cleanup
without spawning a worker or obtaining any process proof.

The two additional CLI skips are `native Codex keeps Node available to verification
without an extra read directory` and `status and cancel reach the active runner
while another writer stays excluded`. All five CLI skip names and all 30 new
Rust ignore names are listed in `containment-review-brief.md`, separately from the
five unchanged baseline Rust ignores. Negative containment denial, approval/status
metadata and audit-tamper tests remain enabled. Earlier 13/13 successful fake-flow
results precede this gate and do not describe current availability.

Final verification used `/usr/local/bin/node v24.0.2` first on PATH, retained
Cargo, and used `/private/tmp/harness-pr13-fixture-integration-target`. Socket,
proxy and sandbox fixture checks ran outside the inherited outer sandbox; no
untrusted agent or verifier was permitted through the closed production gate.

| Command / check | Final combined result |
|---|---|
| `cargo test -p harness-engine control` | private transport unit and stale endpoint tests pass; worker-backed control test explicitly ignored |
| `cargo test -p harness-engine --test control` | 3 passed, 0 failed, 1 R-11 ignore |
| `cargo test --workspace` | 234 passed, 0 failed, 35 ignored (30 R-11, 5 baseline) |
| `cargo build --workspace` | passed |
| `ENG_BIN=/private/tmp/harness-pr13-fixture-integration-target/debug/eng npm run conformance` | 14 cases: 9 passed, 0 failed, 5 explicitly skipped |
| `cargo fmt --check`, `git diff --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| `node scripts/check-deps.mjs` | passed |
| `npm run check`, `node --check conformance/cases/flow.test.mjs` | passed |
| Latest coordinating-session `npm test` on `/usr/local/bin/node v24.0.2` | 90 tests: 85 passed, 3 failed, 2 skipped; baseline reproduction and exact failures below |

Full local evidence: `/private/tmp/harness-pr13-final-combined-rust.log`,
`/private/tmp/harness-pr13-final-control-integration.log`,
`/private/tmp/harness-pr13-final-control-transport.log`, and
`/private/tmp/harness-pr13-final-combined-conformance.log`.

Exact next action: the parent session reviews the final combined evidence and
submits the combined change for external review. Keep production execution closed;
Task 11 and successful end-to-end flows require a separately designed R-11 backend.
No task approval, approval-ledger update, release, push or live runtime call occurred.


## Documentation review corrections and latest Node evidence (2026-11-10)

The independent combined review of `ebcb067` reported no code defects and identified
stale evidence wording. The egress brief now binds its original 4/4 integration,
five-ignore and 11/11 conformance results to pre-containment head
`feceb481e647fb263a02248b5554226a73540f04`; current results are 234 Rust passes,
35 ignores, 9 CLI passes and 5 skips. Launch-time revocation is explicitly ignored
and unavailable behind the R-11 gate. README records 30 new R-11 ignores plus 5
baseline ignores and 5 CLI skips, with a link to final evidence. Fixture READMEs
now require future synthetic reconstruction from documented shapes/status-only
observations, forbid raw authenticated captures/credential content, and distinguish
the adapter-local synthetic sandbox flag from the current all-runtime
`ContainmentUnavailable` refusal. Task 11 remains unavailable.

The coordinating session's latest fresh Node 24.0.2 run is **85 passed, 3 failed,
2 skipped** (90 tests). The exact failures are:

- `excessive output retains failure evidence and blocks decision`
  (`tests/local-workflow.test.mjs:136`): actual `worker failed: kill EPERM`, expected
  `output limit exceeded`.
- `sandbox argv is offline, minimally mounted, and does not expose controller state`
  (`tests/local-workflow.test.mjs:239`): Linux Bubblewrap is required on this macOS host.
- `default CLI execution fails closed when isolation is unavailable`
  (`tests/local-workflow.test.mjs:273`): expected `worker failed`, received the Linux
  Bubblewrap platform refusal.

The excessive-output case was reproduced narrowly on both this branch and the
unchanged Node pilot in the PR 12 docs branch. `git diff origin/main -- harness/local tests` is empty. Logs: `/private/tmp/harness-pr13-final-node24.log`,
`/private/tmp/harness-pr13-node-output-recheck.log`, and
`/private/tmp/harness-pr12-node-output-baseline.log`. Earlier **86/2/2** results remain
historical evidence, not the latest suite result. Linux CI remains pending.

Original PR 13 advanced externally to `6e79be2efbcb2249c2bafdcc6d48035d683b3d7d`:
main merge `e657fbeafa1048e25f0b5645eef5a8938c878271`, followed by a docs-only README/handoff
self-check against PR 17. It contains no additional Rust source change. This review-fix
branch stays anchored to PR 13 `6ce3a56` plus main and its reviewed fixes; no upstream
merge was needed or performed in this documentation round. The parent session owns
any publication/metadata integration decision.

Validation for this round: documentation-only diff inspected; `git diff --check`
passed. Rust, production code, tests and the containment gate were unchanged; no
Rust or Node suites were rerun for prose corrections.

The parent session created [draft PR 18](https://github.com/wilsonhj/custom-agent-harness/pull/18)
at `ebcb067` to start CI; this is not a completed external review of these docs.

Exact next action: the parent session pushes the final documentation commit, requests
scoped review of these five docs, and checks CI at that exact head. Keep R-11 execution closed and report the
latest Node failures and lost workflow availability; no phase or release approval
is implied.

## PR 18 review fixes: worktree checkout and early containment check (2026-11-10)

- Exec: `git worktree add` checked out under `<common>/worktrees/<name>` while
  `driver_overrides` read configuration under the common dir, so a filter defined only
  behind `[includeIf "gitdir:**/worktrees/**"]` and selected by `.git/info/attributes`
  ran on the host. New `workspace::add_detached` adds with `--no-checkout` and populates
  with `reset --hard` through the pinned `git_in`; `workspace::create` and the verifier
  checkout in `worker.rs` both use it. Regression test
  `smudge_filter_behind_a_worktree_only_include_does_not_run_on_create`
  (`crates/exec/tests/workspace.rs`) failed before the fix (marker created) and passes
  after. `hostgit.rs` HARDENING notes record the case.
- Engine: the agent-run path checks `containment_available()` right after the sandbox
  probe and before `check_version`, so a warm `versions_ok` cache cannot defer the first
  refusal past prompt construction and proxy start. The verifier path checks it before
  `verify_in_scratch` (checkout and sandbox wrap). `approved_policy_snapshot_...` now
  asserts `ContainmentUnavailable`. Containment stays disabled.

Verification (Rust 1.99.1, Git 2.50.1, macOS): `cargo fmt --check` pass;
`cargo clippy --workspace --all-targets -- -D warnings` pass;
`cargo test -p harness-exec --test workspace` 38 passed, 0 failed, 5 ignored;
`cargo test -p harness-engine` 29 passed, 0 failed, 18 ignored;
`cargo test --workspace` 235 passed, 0 failed, 35 ignored (baseline 234 plus the new
regression test). Node suites not rerun.

## Issue #22: the open question owns which answers are legal (2026-11-15)

- New pure module `crates/core/src/gate.rs` (`OpenQuestion`, `Answer`, `subject`, `check`).
  `decide` calls `gate::check` before any human decision and before `Run` at a human gate.
  `Accept` is legal only at `ReviewClean`. `RepairLimitReached` allows reject and send-back.
  `LimitExhausted` and `LostOnRestart` allow run and reject. An illegal decision returns
  `Denied::WrongKind`, and an illegal `Run` keeps `WrongState`. No question open returns
  `WrongState`. The wire format is unchanged: no new event, command or `Denied` variant.
  `lifecycle::can_transition` is untouched and stays the fail-closed backstop.
- Behaviour changes beyond #22. `ApproveSpec` with no open question now returns
  `WrongState` instead of the lifecycle's `NotInTable`. `Accept`, `Reject` and `SendBack`
  while `Planned` now return `WrongKind` instead of `WrongState`. `SendBack` at
  `LimitExhausted` or `LostOnRestart` is now denied; previously the lifecycle table allowed
  it in `Reviewing`.
- CLI `eng decide`: the subject now comes from `gate::subject`. An illegal answer is refused
  before the `yes` prompt and names the legal answers. The prompt shows the open question,
  blocking findings this round, verify status and unfinished effects. The CLI calls the core
  module directly on the `Task` it already reads. This deviates from grilling Q7, which
  planned a pass-through engine method that would add no behaviour.
- Tests: `crates/core/tests/gate.rs` covers the exhaustive question × answer table and
  subject binding. `crates/core/tests/decide.rs` adds #22 regressions: `Accept` at
  `LimitExhausted` with a blocking finding open, at `LostOnRestart` in review and at
  `RepairLimitReached`. These failed before the fix because `Accept` was honoured. It also
  covers ordering (kind is checked before subject) and `Run` at `ReviewClean`.
- `GLOSSARY.md` was created with: open question, human gate, subject, answer.
- Out of scope, unchanged: the Blocked-resume branch (`blocked_from: None`), the `Seq(0)`
  `HumanDecision` built for the lifecycle check, the engine's `ensure_branch` special case
  for `Accept`, and `eng cancel`.
## Codex adapter: retried `error` lines and tested versions (issues #20, #21; 2026-11-15)

Branch `fix/20-21-codex-adapter` (base 737301b). Scope: `crates/adapters/src/codex.rs`, its
tests and fixtures only.

- #21: an `error` line no longer fails a run. Codex prints one for errors it is about to
  retry, and the JSONL line drops `will_retry` (openai/codex b016cd1847
  `exec/src/event_processor_with_jsonl_output.rs:450-460`; the exit code ignores retried
  errors, `exec/src/lib.rs:1422-1427`).
  - What decides failure: `turn.failed`, a nonzero exit, or a missing `turn.completed`.
  - What decides the class (limit or other): the `turn.failed` message, else the last
    `error` line. Earlier retry lines are never consulted.
  - New fixtures `retry_then_ok.jsonl` and `limit_retry_then_unrelated_failure.jsonl`, with
    provenance in `crates/adapters/fixtures/README.md`. All Codex fixtures now use a
    UUID-format `thread_id`.
- #20: the exact pin is now `TESTED_VERSIONS = ["0.166.0", "0.169.0"]`.
  `Capabilities::pinned_version` lists both, so the doctor's `version_mismatch` message
  names the installed and the accepted versions. A unit test keeps the list and the display
  string in step. The argv adds `-c check_for_update_on_startup=false`, which is defence in
  depth only, because `codex exec` does not read it.
- Flag re-verification on codex-cli 0.169.0, offline and without starting a session:
  - The probe ran `codex exec --strict-config` with an empty `CODEX_HOME` and a missing
    `--output-schema` file.
  - Controls: the unknown keys `definitely_not_a_codex_key` and `skills.not_a_real_subkey`
    were rejected with "unknown configuration field … in -c/--config override".
  - `project_doc_max_bytes=0`, `skills.include_instructions=false` and
    `check_for_update_on_startup=false` passed config loading and reached "Failed to read
    output schema file" (exit 1, empty stdout).
  - Not verified on 0.169.0: that these keys actually change the prompt.

Red / green: 6 new tests failed before the fix; 2 more guard behaviour that was already
correct. Mutants killed:
- an `error` line fails the run;
- the last `error` is preferred over the `turn.failed` message;
- the old "any limit text ever seen" rule;
- 0.169.0 dropped from the list;
- the update-check argument dropped.

Verification (Rust 1.99.1, macOS):
- `cargo fmt --check`: pass.
- `cargo clippy -p harness-adapters --all-targets -- -D warnings`: pass.
- `cargo test -p harness-adapters`: 30 passed, 0 failed (unit 1, argv_safety 1, claude 12,
  codex 16).
- `cargo clippy --workspace --all-targets -- -D warnings`: pass.
- `cargo test --workspace`: 244 passed, 0 failed, 35 ignored (baseline 235 plus 9 new).
- Node suites not rerun.

Unresolved, so not done here:
- Auth failure (`turn.failed` "401 Unauthorized") is still `ExitNonzero`, because
  `FailureCode` has no auth variant and adding one changes `crates/core`.
- `specs/rust-spine/design.md:24` and `docs/superpowers/plans/2026-11-09-rust-spine.md:16`
  still describe a single exact codex pin. Updating them to a tested-version list is a
  contract change that needs review.
- The worker path still records only `VersionMismatch`, with no versions in it, because
  `RuntimeAdapter::check_version` returns a bare `FailureCode`.

Exact next action: review the commit on `fix/20-21-codex-adapter`, then decide on the auth
`FailureCode` and the design-doc wording for the version policy.
## Issue #24: persisted reap record (2026-11-15)

Source: issue #24; R-5 and R-11 (`requirements.md`); design §5.4 restart table.

- Root cause: `worker.rs` releases the worktree lock as soon as it holds `TreeGone`, then
  stores the transcript or evidence and records the outcome. This applies to both the agent
  run and verification. If the engine crashes in between, the row stays `started`, and on
  the same boot `kill_identity` can never issue a proof, so `run_until_idle` returns
  `WorkspaceLocked` permanently. The holder column plays no part. Even with recovery fixed,
  the next `quiesce` (checkpoint, or a reset before a run) in a fresh engine called
  `kill_identity` on the same-boot `last_process` and failed `KillFailed`.
- Store, schema v3: adds `workspaces.reaped`. `release_workspace` sets it in the same UPDATE
  that clears the holder. `mark_effect(.., Started, Some(process))` clears it in the same
  UPDATE that records the new process. `Store::open` migrates a v2 database in place
  (`ALTER TABLE ... ADD COLUMN reaped ... DEFAULT 0`, version set to 3). Every existing row
  starts unreaped, so legacy same-boot runs stay quarantined. Any other version is still
  refused. `WorkspaceRow` gains `reaped`.
- Exec: new `supervisor::reaped_on_record(recorded, run: &ProcessIdentity) -> Option<TreeGone>`
  restores the proof the supervisor already issued, from the engine's durable record. It
  refuses unless the recorded identity and the run's identity match in every field (pgid,
  leader pid, leader start time, boot id) and the boot id is known. A different boot is
  refused here; a real reboot is still handled by `kill_identity`.
  **R-11 boundary change, needs review:** besides the kill sequence, this is now the only
  way to obtain a `TreeGone`, and it trusts the engine's store as the record of an earlier
  proof. The engine calls it only through `recovery::recorded_proof`, which also requires
  `reaped` and no holder. The record exists only when a `TreeGone` was presented at release
  time, and the next recorded process clears it. Empty scans, missing leaders and a
  free-looking lock still issue nothing. The surface is this one function; `TreeGone`
  itself gains no constructor.
- Engine: `recover_started` and `quiesce` take the recorded proof before falling back to
  `kill_identity`. With a recorded proof, recovery then follows the existing design §5.4
  table unchanged: an agent run becomes `Failed{LostOnRestart}` with its worktree reset to
  the base; verify re-runs if attempts remain; a checkpoint re-runs.
- Tests:
  - `crash_between_release_and_outcome_recovers_a_runnable_task` (engine `recovery.rs`)
    simulates the crash window through the store. It failed before the fix with
    `WorkspaceLocked` and passes after; it does not depend on `containment_available()`.
  - `checkpoint_after_restart_quiesces_on_the_recorded_reap` covers `quiesce`. I wrote it
    after the fix, so it was never seen failing first; a mutant that removes the quiesce
    branch fails it.
  - `crash_between_verify_release_and_outcome_retries_the_verification` covers the verify
    path (`worker.rs` verify also releases before storing evidence): the reaped verify row
    goes back to `intended` with its attempt counted, instead of being quarantined.
  - Exec unit test `reaped_record_restores_proof_only_for_the_exact_identity`: one variant
    per differing field (including boot id), and an unknown boot id.
  - `recorded_proof` unit tests in `recovery.rs`.
  - Store tests `releasing_the_workspace_records_the_last_tree_as_reaped`,
    `schema_2_database_is_migrated_with_nothing_reaped` and
    `unknown_schema_version_is_refused`.
  - Mutation testing: removing the set, the clear, the migration, each guard condition, the
    identity comparison, the boot-id field of that comparison, the unknown-boot check, the
    recovery branch or the quiesce branch each fails a test.
  - Test flake (pre-existing race): with the new tests running in parallel, `recovery.rs`
    intermittently failed `Store(Locked)` on a reopen, in new and old tests alike (for
    example `fresh_starting_effect_without_a_process_is_recoverable`). A temporary `lsof`
    probe showed no other process holding `engine.lock` at refusal time, which matches the
    fork-to-exec window already documented on `common::reopen_store`. `recovery.rs` now opens
    through `reopen_store` and a matching `reopen_engine` (2 s retry on `Locked`). Before the
    change, 6 parallel runs gave 4 failures; with `--test-threads=1`, 6 of 6 passed; after the
    change, 15 of 15 parallel runs passed.
- Not done (follow-up): issue #24 item 2. The transcript is still held only in memory
  (`sink.stdout`) until the child exits. A crash mid-run, or in the window above, loses it,
  and recovery records a synthetic `lost_on_restart` note even when artifacts were already
  indexed for the effect. Next step: spool stdout per effect to `<task dir>/spool/<effect>`,
  fsync on a cadence, and ingest the spool as a `RuntimeClaim` in `recover_started` before
  writing the note.

Verification (Rust 1.99.1, macOS): `cargo fmt --check` pass;
`cargo clippy --workspace --all-targets -- -D warnings` pass;
`cargo test -p harness-store` 15 passed, 0 failed (baseline 12);
`cargo test -p harness-engine` 34 passed, 0 failed, 18 ignored (baseline 29/18);
`cargo test -p harness-exec --lib` 6 passed. The full workspace and Node suites were not
rerun.

Exact next action: external review of the `reaped_on_record` trust-boundary decision above,
then issue #24 item 2 (transcript spool).
## Issue 23: Codex login exposure and token scan (2026-11-15)

Source for the Codex facts below: openai/codex at `b016cd1847` (`codex-rs/config/src/types.rs`
`AuthCredentialsStoreMode`, default `File` = `CODEX_HOME/auth.json`;
`codex-rs/login/src/token_data.rs` `TokenData`; `codex-rs/login/src/auth/manager.rs:241`
refresh endpoint).

- Exec (`secretscan.rs`): `JSON_TOKEN_KEYS` adds Codex's snake_case `access_token` and
  `refresh_token`; a new `jwt` rule flags `eyJ<10+>.eyJ<10+>` (signature optional, not
  anchored to a word start, so a glued prefix does not hide it). Tests in
  `crates/exec/tests/workspace.rs`: a sanitized Codex `auth.json`, a bare and a prefixed
  JWT, and a negative case for ordinary text containing `eyJ`. Each new condition was
  mutation-checked (dropping it fails a test).
- Engine (`worker.rs`): `launch_for` no longer puts `<state>/runtimes/codex` in the Codex
  read set (Claude keeps `<state>/runtimes/claude`). Each Codex agent run gets
  `CODEX_HOME=<role task home>/requests/<effect>/codex-home` (`run_codex_home`): mode 0700,
  holding only a 0600 copy of the shared `auth.json`; a stale home or planted symlink at that
  path is removed first without following it; a drop guard deletes the home when the run
  function returns. The home is writable, so Codex can also write `sessions/` there.
  `copy_login` refuses a symlinked or non-regular `auth.json` source (`O_NOFOLLOW |
  O_NONBLOCK`, then `is_file`; a FIFO cannot block the open) and an existing destination
  (`O_CREAT | O_EXCL`, which already refuses a symlink, dangling included; `O_NOFOLLOW` there
  is a second layer, so dropping it alone fails no test). Any error after the home exists
  drops the guard and removes it; in the agent-run function the guard is a local, so every
  early return after it (plan, proxy, wrap, spawn failures) removes the home too.
  Tests: `worker::tests::codex_home::*` (8). Mutation-checked: no-op drop, 0644 copy, reused
  stale home, following a source symlink, no `is_file` check, and leaking the guard on a copy
  error each fail a test. No copy-back of refreshed tokens (parent session decision).

Trade-offs and limits (decisions for the parent session):

- **The run still sees its own token.** Codex reads its login in-process, and with
  `-s danger-full-access` its shell is in the same sandbox, so no per-run layout can hide
  this run's token from this run. What changed: one run no longer reads the login directory
  shared by every task and both roles, and the copy is gone after the run. Removing the token
  from the sandbox needs a credential broker in the egress proxy (not built here).
  **Follow-up:** credential broker in `egress.rs`: the proxy holds the login and attaches it
  to requests to the allowed hosts, so no token enters the sandbox. Until then, a run can
  read and misuse its own copy for the length of the run.
  `CODEX_ACCESS_TOKEN` exists in Codex but is used for agent-identity auth (exec-server,
  app-server); it is not verified for `codex exec` with a ChatGPT login, and an environment
  variable would be just as readable.
- **In-run token refresh is discarded.** Today refresh cannot happen anyway:
  `auth.openai.com` is not in the Codex egress allowlist (`adapters/src/codex.rs`). If it is
  added, a refresh rotates the refresh token inside the per-run copy and the shared
  `auth.json` goes stale (OpenAI may invalidate the old refresh token on rotation), so later
  runs fail to authenticate until `eng login codex` is rerun. Copy-back is deliberately not
  implemented: copying from an agent-writable home would let a run plant a different login.
  The broker above removes the problem (the proxy refreshes, outside the sandbox).
- **Crash leftovers:** a killed `eng` leaves `codex-home` behind in the role's task home until
  the next run of that effect path or task cleanup. Only the same role of the same task can
  read it.
- **Not exercised end to end:** `containment_available()` is still `false`, so no agent run
  reaches the new wiring; the helper and `launch_for` are unit-tested only.
- Claude's shared `CLAUDE_CONFIG_DIR` read is unchanged and has the same cross-task
  exposure; out of scope for #23.

Verification (Rust 1.99.1, macOS): `cargo fmt --check` pass;
`cargo clippy --workspace --all-targets -- -D warnings` pass;
`cargo test -p harness-exec -p harness-engine`: 117 passed, 0 failed, 35 ignored
(harness-engine 37 = baseline 29 + 8; harness-exec `--test workspace` 41 = baseline 38 + 3).
Node suites not rerun.

Exact next action: parent session reviews branch `fix/23-codex-auth` (three commits on
`737301b`), files the credential-broker and Claude follow-ups, then
merges alongside #24 (which edits `worker.rs` around the run tail; this diff stays clear of
it).

## Integration: issues #20-#24 on `fix/verified-issues-20-24` (2026-11-15)

This branch stacks the fixes for #22 (core gate), #20/#21 (Codex adapter), #24 (reap record)
and #23 (secretscan, per-run Codex home) on PR 18 head `737301b`.

Validation (Rust 1.99.1, macOS):
- `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `cargo test --workspace` was run three times in a row: 275 passed, 0 failed, 35 ignored
  each time. Baseline was 235/0/35.
- `node scripts/check-deps.mjs` is ok.
- `ENG_BIN=target/debug/eng node --test conformance/cases/*.test.mjs` gives 9 pass, 0 fail
  and 5 skipped under R-11.
- `npm test` gives 44 pass and 44 fail, identical to untouched `737301b` on this machine
  (Node 22.23.2; `package.json` requires 24). This is not a regression from this branch.
- `harness-engine --test recovery` flaked with `StoreError::Locked` under parallel load. It
  reproduces on untouched `737301b` (2 of 8 runs under CPU load). The cause is a sibling
  test's fork briefly holding `engine.lock`. #24's commits move that file onto
  `common::reopen_store`/`reopen_engine` (retry).

Decisions for review:
1. R-11: `supervisor::reaped_on_record` restores a `TreeGone` from the store's reap record,
   bound to the exact process identity (#24).
2. Per-run Codex home: the run still sees its own token, and an in-run refresh is dropped
   (#23). The credential broker is the follow-up.
3. `design.md:24` and the plan still describe one exact Codex pin; the code now uses a
   tested-version list (#20).

Exact next action (updated 2026-11-20): #25 and #18 are merged (`main` at `483f630`), so a
human reviews the three decisions above against `main`; the current overall next action is
under "Exact next action" earlier in this file. Containment stays disabled, and no phase or
release approval is implied.

## Issue 23 (rest): run login without a refresh token; scanner rules (2026-12-02)

Branch `fix/23-run-credential` (base `origin/main` `c663e6e`). Author: Claude Code subagent
session. Scope: the two items the owner left open on #23 after #25.

Codex facts relied on, read from openai/codex at `b016cd1847` (reference clone, not built or
run; whether that commit matches tested 0.166.0/0.169.0 is not established):

- `login/src/token_data.rs` `TokenData`: `refresh_token: String` (required, any string,
  `""` included); `decode_jwt_payload` needs three non-empty dot-separated parts and decodes
  the payload as unpadded base64url; `parse_jwt_expiration` reads `exp` as `Option<i64>`.
- `login/src/auth/manager.rs`: `auth()` (2703) refreshes proactively only when
  `proactive_refresh_reason` (3660) says so: access-token `exp <= now + 5 min`
  (`CHATGPT_ACCESS_TOKEN_REFRESH_WINDOW_MINUTES`, 233); only if `exp` cannot be read does it
  fall back to `last_refresh` older than 8 days. A failed refresh is logged and the cached
  login is returned (2711-2715), so startup does not abort. Refresh goes to
  `auth.openai.com/oauth/token` (241), which the Codex egress allowlist does not include.
- Consumers that need a non-empty refresh token: `codex doctor` (reports "missing a refresh
  token"), revoke on logout (falls back to the access token), and EMA/MCP account grants
  (`codex-mcp/src/ema_account.rs`, `manager.rs:2910`). None is used by `codex exec` with
  `{"mcpServers":{}}`, as far as the source shows.
- OpenAI/GitHub key prefixes: Codex's own credential broker
  (`network-proxy/src/credential_broker/providers/openai.rs`, `github.rs`).

Changes:

- Exec `secretscan.rs` (dc37cbb): rule `assigned-secret` for `KEY=value`, `key = "value"`,
  `key: value`, `key := "value"` where the key ends in `apikey`, `token`, `secret`,
  `secretkey`, `accesskey`, `privatekey`, `authkey`, `signingkey`, `password`, `passwd`
  (case/`_`/`-`/`.` ignored) and the value is 20+ token chars with a letter and a digit;
  `json-token` also covers quoted keys with those endings; `openai-key` (`sk-svcacct-`,
  `sk-admin-`, bare `sk-`), `github-token` adds `ghu_`, `ghs_`, `ghr_`. One hit per key.
- Exec `secretscan.rs` (662ed61), from a security review during this session: the scan is
  linear in the line length. The assignment scan skips separators inside an unquoted value
  it has read (except the last); the jwt rule (from #25) skips `eyJ` inside a header run it
  has read; the duplicate check looks only at the current line's hits. Before: 2 MiB of
  `token=` took over 30 s. The prefix, AKIA and JSON-key rules were already linear.
- Core: `FailureCode::LoginExpired` (`login_expired`), an infrastructure failure.
- Engine `codex_login.rs` + `worker.rs` (2757a7b): the run's `auth.json` copy has
  `tokens.refresh_token = ""`, everything else kept. A ChatGPT login of another shape is
  refused (never copied raw); an API-key login (no `tokens`) is copied unchanged. The run is
  refused with `login_expired` when the access token's `exp <= now + run deadline + 5 min +
  60 s`; the run note says to run `eng login codex` and carries `exp` only. A malformed login
  fails with `spawn_error` and a note. No run home is left behind on either refusal.

Assumptions (record, not verified):

- **Codex starts and runs with `"refresh_token": ""`. Not live-checked.** The source above
  says it deserialises, makes no refresh attempt while `exp` is more than 5 minutes away,
  and survives a failed refresh. Owner: confirm on a tested version with a throwaway
  login (`codex exec` on a trivial prompt with the blanked copy as `CODEX_HOME/auth.json`).
- How long a ChatGPT access token lives is unknown here (no real token was decoded). Today
  every run already depends on the access token from `eng login codex` (no run can refresh
  and the copy is discarded), so this check fails early what would have failed mid-run. If
  tokens are short-lived, `eng login codex` will be needed often; `eng doctor` could report
  the login's `exp` (follow-up).
- A login whose `exp` cannot be read the way Codex reads it is refused, though Codex itself
  would fall back to the 8-day `last_refresh` schedule.
- Design §4 row 6 and the anti-goal "The harness storing, copying or forwarding a
  subscription login token" were already in tension with #25's per-run copy. This change
  reads and rewrites the login in memory to copy less; it stores and forwards nothing new.
  Owner decision whether the per-run copy is acceptable until the credential broker exists.

Not done, follow-ups (out of scope for this change):

- Value-matching the run's exact token in the diff: the only secret left in the run copy is
  the access token, a JWT the `jwt` rule already catches when copied verbatim; matching
  transformed copies needs its own design, and checking at checkpoint time would need the
  harness to re-read the login. Transcripts are not scanned at all today.
- Other credential fields in `auth.json` (`OPENAI_API_KEY`, `agent_identity`,
  `personal_access_token`, Bedrock keys) are copied as they are.
- Credential broker in `egress.rs` (removes the access token from the sandbox too).
- Removing `com.apple.SecurityServer` from non-Claude sandbox profiles (needs a TLS probe).
- Claude's shared `runtimes/claude` read (cross-task exposure, unchanged).
- Typed environment refactor; symlink-following in `private_dir` and the `mcp.json` write.
- `agent_run`'s handling of the two refusals is not exercised by a test: `agent_run` returns
  `containment_unavailable` before it reaches them (R-11). `run_codex_home` is unit-tested.

Tests and mutation checks (each mutation applied alone, test run, reverted):

| Test | Mutations that fail it |
|---|---|
| `secret_scan_flags_env_toml_yaml_and_code_assignments` | no assigned-secret push; quoted-key JSON reported as assigned-secret; no Go `:=` key adjust; drop `signingkey`; skip the last separator of a value too |
| `secret_scan_ignores_assignments_that_are_not_credentials` | no comparison guard; no unquoted-value terminator; no digit requirement; bare `key` ending; quoted value need not close |
| `secret_scan_flags_openai_and_github_key_prefixes_once_each` | no specific-`sk-` exclusion; drop `ghs_` |
| `secret_scan_does_not_flag_words_ending_in_sk_dash` | bare `sk-` not anchored to a word start |
| `secret_scan_is_linear_on_pathological_lines` | per-separator rescan; jwt rescan; duplicate check over all hits |
| `classify_maps_outcomes_to_termination_reasons` (extended) | `login_expired` as a policy violation |
| `codex_login::tests::*` (6) | keep refresh token; `<` for `<=`; no refresh window; null `tokens` refused; empty signature, padding, `exp` past 9999, missing refresh token accepted; `exp` not checked |
| `worker::tests::codex_home::*` (10, 2 new) | keep refresh token; raw copy on a login error; leak the home on a login error |

Two mutations survived and were reverted as no-ops rather than kept untested: capping the
prefix/AKIA run reads and the JSON value read (a long run passes and stops the search).

Verification (Rust 1.99.1, macOS): `cargo fmt --check` pass; `cargo clippy --workspace
--all-targets -- -D warnings` pass; `node scripts/check-deps.mjs` ok; `cargo test
--workspace` 288 passed, 0 failed, 35 ignored (baseline on `c663e6e`: 275/0/35; exec
`--test workspace` 41 -> 46, engine lib 26 -> 34). New tests run 10 times in parallel
(`--test-threads=8`), all green. `npm test` not run: no JavaScript changed.
`cargo test -p harness-exec -p harness-engine` rerun twice more: 136 passed, 0 failed, 35
ignored each time. `ENG_BIN=target/debug/eng node --test conformance/cases/*.test.mjs`
(Node 22.23.2): 14 tests, 9 pass, 0 fail, 5 skipped under R-11 (same as recorded for #20-#24).

Exact next action: owner reviews `fix/23-run-credential` (3 commits on `c663e6e`), runs
the live check above (Codex with a blanked refresh token), and decides whether #23 closes
with the follow-ups filed separately or stays open for the credential broker.
