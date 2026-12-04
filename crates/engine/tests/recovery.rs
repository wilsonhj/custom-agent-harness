//! Restart recovery: a child engine process is SIGKILLed at a named failpoint
//! (`ENG_FAILPOINT`, `failpoints` feature), then the engine is reopened and the restart table
//! of design §5.4 is checked.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};

use common::*;
use harness_core::decide::{EffectSpec, Event};
use harness_core::ids::{EffectId, TaskId};
use harness_core::lifecycle::TaskState;
use harness_core::stage::{HumanGate, StageRunState};
use harness_core::types::Role;
use harness_engine::{Engine, EngineConfig};
use harness_store::{OutboxRow, OutboxState, Store};
use tokio_util::sync::CancellationToken;

const CHILD_STATE: &str = "ENG_TEST_CHILD_STATE";

/// Not a test of its own: the body of the child engine process the tests below start. Without
/// the environment it does nothing.
#[tokio::test]
async fn engine_child() {
    let Ok(state) = std::env::var(CHILD_STATE) else {
        return;
    };
    let var = |k: &str| std::env::var(k).unwrap();
    let cfg = EngineConfig {
        state_dir: PathBuf::from(state),
        claude_bin: PathBuf::from(var("ENG_TEST_CHILD_CLAUDE")),
        codex_bin: PathBuf::from(var("ENG_TEST_CHILD_CODEX")),
        node_bin: None,
        codex_uses_node: false,
        shim_bin: shim(),
        extra_read_dirs: std::env::split_paths(&var("ENG_TEST_CHILD_EXTRA")).collect(),
    };
    let engine = Engine::open(cfg).await.unwrap();
    let task = TaskId::new(var("ENG_TEST_CHILD_TASK"));
    let _ = engine.run_until_idle(&task, CancellationToken::new()).await;
    // The failpoint should have killed this process before it gets here.
    std::process::exit(3);
}

/// Runs the task in a child engine that SIGKILLs itself at `point`.
fn crash_child(cfg: &EngineConfig, task: &TaskId, point: &str) {
    let exe = std::env::current_exe().unwrap();
    let status = Process::new(exe)
        .args([
            "engine_child",
            "--exact",
            "--nocapture",
            "--test-threads",
            "1",
        ])
        .env(CHILD_STATE, &cfg.state_dir)
        .env("ENG_TEST_CHILD_CLAUDE", &cfg.claude_bin)
        .env("ENG_TEST_CHILD_CODEX", &cfg.codex_bin)
        .env(
            "ENG_TEST_CHILD_EXTRA",
            std::env::join_paths(&cfg.extra_read_dirs).unwrap(),
        )
        .env("ENG_TEST_CHILD_TASK", task.as_str())
        .env("ENG_FAILPOINT", point)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(9), "child was not killed at {point}");
}

/// A created, approved and started task whose engine has been closed again.
async fn prepared(cfg: &EngineConfig, f: &Fixture, pipeline_toml: &str) -> TaskId {
    let engine = reopen_engine(cfg).await;
    start_task(&engine, f, pipeline_toml).await
}

/// Opens the store through `reopen_store`: another test's child may hold the engine lock
/// descriptor between its fork and exec (see `common::reopen_store`).
fn with_store<T>(f: &Fixture, read: impl FnOnce(&Store) -> T) -> T {
    let store = reopen_store(&f.state);
    read(&store)
}

/// `Engine::open`, retrying the same fork-to-exec `Locked` window as `reopen_store`.
async fn reopen_engine(cfg: &EngineConfig) -> Engine {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        match Engine::open(cfg.clone()).await {
            Err(harness_engine::EngineError::Store(harness_store::StoreError::Locked))
                if std::time::Instant::now() < deadline =>
            {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            other => return other.unwrap(),
        }
    }
}

fn outbox(f: &Fixture, effect: &EffectId) -> OutboxRow {
    with_store(f, |s| s.effect(effect).unwrap().unwrap())
}

/// Ids of intended effects matching `pick`, in intent order.
fn intended(engine: &Engine, pick: impl Fn(&EffectSpec) -> bool) -> Vec<EffectId> {
    events(engine)
        .into_iter()
        .filter_map(|e| match e {
            Event::EffectIntended { spec } if pick(&spec) => Some(spec.effect().clone()),
            _ => None,
        })
        .collect()
}

fn is_implementer(s: &EffectSpec) -> bool {
    matches!(
        s,
        EffectSpec::AgentRun {
            role: Role::Implementer,
            ..
        }
    )
}

fn kill_pid(pid: i32) {
    let _ = Process::new("/bin/kill")
        .args(["-KILL", &pid.to_string()])
        .status();
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; production execution is disabled; recovery requires backend evidence"]
async fn crash_in_starting_reruns_effect_and_nothing_ran_twice() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    crash_child(&cfg, &id, "spawn:before_started");

    let pending = with_store(&f, |s| s.pending_effects().unwrap());
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].state, OutboxState::Starting);
    assert!(pending[0].process.is_none());
    // The shim saw end of file and ran nothing.
    assert!(!worktree(&f, &id).join("ran.txt").exists());

    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::ReviewClean
        }
    );
    let implementer = intended(&engine, is_implementer);
    assert_eq!(
        implementer.len(),
        1,
        "the same effect was re-run, not re-intended"
    );
    drop(engine);
    assert_eq!(
        outbox(&f, &implementer[0]).attempt,
        1,
        "the crashed start is not counted"
    );
    let cp = &t.checkpoints[0].commit;
    assert_eq!(tgit(&f.repo, &["show", &format!("{cp}:ran.txt")]), "run");
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; production execution is disabled; recovery requires backend evidence"]
async fn crash_during_agent_run_gives_lost_on_restart_and_reset_worktree() {
    let f = fixture();
    let cfg = config(&f, "hang", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    crash_child(&cfg, &id, "agent:first_line");

    let wt = worktree(&f, &id);
    assert!(
        wt.join("feature.txt").exists(),
        "the agent had written before the crash"
    );
    let pending = with_store(&f, |s| s.pending_effects().unwrap());
    assert_eq!(pending[0].state, OutboxState::Started);
    let orphan = pending[0].process.clone().unwrap();
    assert!(pid_alive(orphan.pid), "the agent outlived its engine");

    let engine = reopen_engine(&cfg).await;
    let t = task(&engine, &id);
    assert_eq!(t.state, TaskState::Implementing);
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::LostOnRestart
        }
    );
    assert_eq!(t.round, 0);
    assert!(!pid_alive(orphan.pid), "recovery killed the orphan");
    assert!(!wt.join("feature.txt").exists());
    assert!(!wt.join("ran.txt").exists());
    assert_eq!(tgit(&wt, &["status", "--porcelain"]), "");
    let ws = with_engine_store_closed(engine, &f, |s| s.workspace(&id).unwrap().unwrap());
    assert_eq!(ws.holder, None);
}

/// Drops the engine (releasing the state lock) and reads the store.
fn with_engine_store_closed<T>(engine: Engine, f: &Fixture, read: impl FnOnce(&Store) -> T) -> T {
    drop(engine);
    with_store(f, read)
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; production execution is disabled; recovery requires backend evidence"]
async fn crash_during_verify_retries_once() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let verify = pipeline(&["sh", "-c", "echo checking; sleep 2; test -f feature.txt"]);
    let id = prepared(&cfg, &f, &verify).await;
    crash_child(&cfg, &id, "verify:first_line");

    let pending = with_store(&f, |s| s.pending_effects().unwrap());
    assert_eq!(pending.len(), 1);
    assert!(matches!(pending[0].spec, EffectSpec::Verify { .. }));
    assert_eq!(
        (pending[0].state, pending[0].attempt),
        (OutboxState::Started, 1)
    );
    let verify_effect = pending[0].effect.clone();
    // The crashed verification's scratch checkout is still there.
    let scratch = f
        .state
        .join("tasks")
        .join(id.as_str())
        .join("verify")
        .join(verify_effect.as_str());
    assert!(scratch.join("checkout").join("feature.txt").exists());

    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::ReviewClean
        }
    );
    let passed: Vec<bool> = events(&engine)
        .into_iter()
        .filter_map(|e| match e {
            Event::VerificationFinished { passed, .. } => Some(passed),
            _ => None,
        })
        .collect();
    assert_eq!(passed, [true], "one verification result, from the retry");
    drop(engine);
    let row = outbox(&f, &verify_effect);
    assert_eq!((row.state, row.attempt), (OutboxState::Done, 2));
    // Recovery and the retry removed the scratch area and its worktree registration.
    assert!(!scratch.exists());
    let listed = tgit(&f.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(listed.matches("worktree ").count(), 2, "{listed}");
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; production execution is disabled; recovery requires backend evidence"]
async fn crash_during_checkpoint_yields_same_commit_sha() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    crash_child(&cfg, &id, "checkpoint:after_commit");

    let before = tgit(&f.repo, &["rev-parse", &cp_ref(&id, 1)]);
    let pending = with_store(&f, |s| s.pending_effects().unwrap());
    assert!(matches!(pending[0].spec, EffectSpec::Checkpoint { .. }));
    assert_eq!(pending[0].state, OutboxState::Started);

    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::ReviewClean
        }
    );
    assert_eq!(t.checkpoints.len(), 1);
    assert_eq!(t.checkpoints[0].commit.as_str(), before);
    assert_eq!(tgit(&f.repo, &["rev-parse", &cp_ref(&id, 1)]), before);
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; production execution is disabled; recovery requires backend evidence"]
async fn lock_is_not_released_while_orphan_is_alive() {
    let f = fixture();
    let cfg = config(&f, "hang", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    crash_child(&cfg, &id, "agent:first_line");
    let (effect, orphan) = with_store(&f, |s| {
        let row = s.pending_effects().unwrap().remove(0);
        (row.effect, row.process.unwrap())
    });

    // Recovery itself is killed before it has killed the orphan.
    crash_child(&cfg, &id, "recovery:before_kill");
    let (ws, row) = with_store(&f, |s| {
        (
            s.workspace(&id).unwrap().unwrap(),
            s.effect(&effect).unwrap().unwrap(),
        )
    });
    assert!(pid_alive(orphan.pid));
    assert_eq!(
        ws.holder.as_ref(),
        Some(&effect),
        "lock held while the orphan lives"
    );
    assert_eq!(row.state, OutboxState::Started);

    let engine = reopen_engine(&cfg).await;
    let alive_after = pid_alive(orphan.pid);
    if alive_after {
        kill_pid(orphan.pid);
    }
    assert!(!alive_after);
    let ws = with_engine_store_closed(engine, &f, |s| s.workspace(&id).unwrap().unwrap());
    assert_eq!(ws.holder, None, "released only once the tree is gone");
}

#[tokio::test]
async fn same_boot_legacy_run_remains_quarantined_even_without_a_live_leader() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    let ws = harness_exec::workspace::create(&f.repo, &id, &f.base, &f.state.join("worktrees"))
        .await
        .unwrap();
    let marker = ws.path.join("unverified.txt");
    std::fs::write(&marker, b"must not reset or adopt").unwrap();
    let effect = with_store(&f, |s| {
        let effect = s.pending_effects().unwrap()[0].effect.clone();
        s.record_workspace(&id, &ws.path).unwrap();
        s.mark_effect(&effect, OutboxState::Starting, None).unwrap();
        s.mark_effect(
            &effect,
            OutboxState::Started,
            Some(&harness_store::ProcessRecord {
                pgid: i32::MAX,
                pid: i32::MAX,
                start_us: 1,
                boot_id: harness_exec::supervisor::boot_id(),
            }),
        )
        .unwrap();
        effect
    });
    let engine = reopen_engine(&cfg).await;
    assert!(matches!(
        engine.run_until_idle(&id, CancellationToken::new()).await,
        Err(harness_engine::EngineError::WorkspaceLocked { .. })
    ));
    drop(engine);
    with_store(&f, |s| {
        assert_eq!(
            s.effect(&effect).unwrap().unwrap().state,
            OutboxState::Started
        );
        assert_eq!(s.workspace(&id).unwrap().unwrap().holder, Some(effect));
    });
    assert_eq!(std::fs::read(&marker).unwrap(), b"must not reset or adopt");
}

#[tokio::test]
async fn fresh_starting_effect_without_a_process_is_recoverable() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    let effect = with_store(&f, |s| {
        let effect = s.pending_effects().unwrap()[0].effect.clone();
        s.mark_effect(&effect, OutboxState::Starting, None).unwrap();
        effect
    });
    let engine = reopen_engine(&cfg).await;
    drop(engine);
    with_store(&f, |s| {
        let row = s.effect(&effect).unwrap().unwrap();
        assert_eq!(row.state, OutboxState::Intended);
        assert_eq!(row.attempt, 0);
        assert!(row.process.is_none());
        assert!(s.workspace(&id).unwrap().is_none());
    });
}

/// A same-boot process identity no live process has.
fn dead_same_boot_process() -> harness_store::ProcessRecord {
    harness_store::ProcessRecord {
        pgid: i32::MAX,
        pid: i32::MAX,
        start_us: 1,
        boot_id: harness_exec::supervisor::boot_id(),
    }
}

/// What the worker leaves behind when the engine dies after `release` and before
/// `record_outcome` (issue #24): the effect `started` with its process, the worktree released
/// with its tree recorded as reaped.
fn started_then_released(s: &Store, id: &TaskId, effect: &EffectId) {
    s.mark_effect(effect, OutboxState::Starting, None).unwrap();
    s.mark_effect(
        effect,
        OutboxState::Started,
        Some(&dead_same_boot_process()),
    )
    .unwrap();
    s.release_workspace(id).unwrap();
}

/// Records `outcome` for `effect` through the store, as an earlier engine would have.
fn record_in_store(
    s: &Store,
    id: &TaskId,
    effect: &EffectId,
    outcome: harness_core::decide::EffectOutcome,
    pipeline_toml: &str,
) {
    use harness_core::decide::{Command, Facts, decide};
    use harness_core::policy::Pipeline;
    use harness_core::types::Actor;

    let pipeline = Pipeline::parse_toml(pipeline_toml).unwrap();
    let ids: Vec<EffectId> = (0..8)
        .map(|i| EffectId::new(format!("{effect}-next-{i}")))
        .collect();
    let cmd = envelope(
        id,
        Actor::Effect {
            effect: effect.clone(),
        },
        Command::RecordEffectOutcome {
            effect: effect.clone(),
            outcome,
        },
    );
    let receipt = s
        .submit(cmd, &|t, c| {
            decide(
                t,
                c,
                &Facts {
                    pipeline: &pipeline,
                    review: None,
                    diff_chunks: None,
                    new_effect_ids: &ids,
                },
            )
        })
        .unwrap();
    assert!(receipt.accepted, "{:?}", receipt.rejection);
}

/// The implementer run finished (outcome recorded) after writing `feature.txt`; the next
/// pending effect is its checkpoint.
fn implementer_finished(s: &Store, id: &TaskId, ws: &Path, pipeline_toml: &str) {
    use harness_core::artifact::{MediaType, Provenance};
    use harness_core::decide::EffectOutcome;
    use harness_core::outcome::RunOutcome;

    std::fs::write(ws.join("feature.txt"), b"the run's work\n").unwrap();
    let effect = s.pending_effects().unwrap()[0].effect.clone();
    s.record_workspace(id, ws).unwrap();
    started_then_released(s, id, &effect);
    let transcript = s
        .put_artifact(
            b"{}\n",
            MediaType::Jsonl,
            Provenance::RuntimeClaim,
            Some(&effect),
        )
        .unwrap();
    record_in_store(
        s,
        id,
        &effect,
        EffectOutcome::AgentRun {
            outcome: RunOutcome::Succeeded,
            transcript,
            review: None,
        },
        pipeline_toml,
    );
}

/// Issue #24: the engine died after the run's tree was proven gone and the worktree released,
/// but before its outcome was recorded. The store holds the reap, so recovery settles the run
/// as `LostOnRestart` (resetting the worktree) instead of quarantining the task. Driven through
/// the store, so it needs no containment backend.
#[tokio::test]
async fn crash_between_release_and_outcome_recovers_a_runnable_task() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let id = prepared(&cfg, &f, &default_pipeline()).await;
    let ws = harness_exec::workspace::create(&f.repo, &id, &f.base, &f.state.join("worktrees"))
        .await
        .unwrap();
    let marker = ws.path.join("feature.txt");
    std::fs::write(&marker, b"written by the lost run").unwrap();
    let effect = with_store(&f, |s| {
        let effect = s.pending_effects().unwrap()[0].effect.clone();
        s.record_workspace(&id, &ws.path).unwrap();
        started_then_released(s, &id, &effect);
        effect
    });

    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .expect("the task is not WorkspaceLocked");
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::LostOnRestart
        }
    );
    assert!(events(&engine).iter().any(|e| matches!(
        e,
        Event::EffectFinished { effect: e2, .. } if *e2 == effect
    )));
    assert!(!marker.exists(), "the worktree was reset to the run's base");
    assert_eq!(tgit(&ws.path, &["status", "--porcelain"]), "");
    drop(engine);

    with_store(&f, |s| {
        assert_eq!(s.effect(&effect).unwrap().unwrap().state, OutboxState::Done);
        let w = s.workspace(&id).unwrap().unwrap();
        assert_eq!(w.holder, None);
        assert!(w.reaped, "still provably quiet for the next run");
    });
    // A second restart finds nothing in flight.
    let engine = reopen_engine(&cfg).await;
    assert!(
        engine
            .run_until_idle(&id, CancellationToken::new())
            .await
            .is_ok()
    );
}

/// Issue #24, `quiesce`: a run finished, released its worktree and recorded its outcome, and
/// the engine restarted before the checkpoint ran. The new engine has no in-memory proof, so
/// the checkpoint must take the store's reap record rather than fail `KillFailed` on a
/// same-boot identity. Checkpoints spawn nothing, so this needs no containment backend.
#[tokio::test]
async fn checkpoint_after_restart_quiesces_on_the_recorded_reap() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let pipeline_toml = default_pipeline();
    let id = prepared(&cfg, &f, &pipeline_toml).await;
    let ws = harness_exec::workspace::create(&f.repo, &id, &f.base, &f.state.join("worktrees"))
        .await
        .unwrap();
    with_store(&f, |s| {
        implementer_finished(s, &id, &ws.path, &pipeline_toml);
        let pending = s.pending_effects().unwrap();
        assert!(matches!(pending[0].spec, EffectSpec::Checkpoint { .. }));
    });

    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .expect("the checkpoint is not KillFailed");
    assert_eq!(t.checkpoints.len(), 1, "the run's work was committed");
}

/// Issue #24, verification path (`worker.rs` releases before storing evidence too): a verify
/// run was reaped and released, then the engine died before its outcome. Recovery takes the
/// recorded reap and re-runs the verification (attempts remain) instead of quarantining.
#[tokio::test]
async fn crash_between_verify_release_and_outcome_retries_the_verification() {
    use harness_core::decide::EffectOutcome;
    use harness_core::outcome::RunOutcome;

    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let pipeline_toml = default_pipeline();
    let id = prepared(&cfg, &f, &pipeline_toml).await;
    let ws = harness_exec::workspace::create(&f.repo, &id, &f.base, &f.state.join("worktrees"))
        .await
        .unwrap();
    let verify = with_store(&f, |s| {
        implementer_finished(s, &id, &ws.path, &pipeline_toml);
        let checkpoint = s.pending_effects().unwrap()[0].effect.clone();
        s.mark_effect(&checkpoint, OutboxState::Starting, None)
            .unwrap();
        s.mark_effect(&checkpoint, OutboxState::Started, None)
            .unwrap();
        record_in_store(
            s,
            &id,
            &checkpoint,
            EffectOutcome::Checkpoint {
                outcome: RunOutcome::Succeeded,
                commit: Some(f.base.clone()),
                diff: None,
            },
            &pipeline_toml,
        );
        let row = s.pending_effects().unwrap()[0].clone();
        assert!(matches!(row.spec, EffectSpec::Verify { .. }));
        assert!(row.max_attempts > 1, "the default pipeline retries once");
        started_then_released(s, &id, &row.effect);
        row.effect
    });

    let engine = reopen_engine(&cfg).await;
    drop(engine);
    with_store(&f, |s| {
        let row = s.effect(&verify).unwrap().unwrap();
        assert_eq!(row.state, OutboxState::Intended, "re-run, not quarantined");
        assert_eq!(row.attempt, 1);
    });
}

// ---------------- PROPOSED TESTS (scratch copy) ----------------

/// The implementer finished (store-seeded) and its checkpoint is `started` after `runs` runs.
async fn checkpoint_started(
    cfg: &EngineConfig,
    f: &Fixture,
    runs: u32,
) -> (TaskId, PathBuf, EffectId) {
    let pipeline_toml = default_pipeline();
    let id = prepared(cfg, f, &pipeline_toml).await;
    let ws = harness_exec::workspace::create(&f.repo, &id, &f.base, &f.state.join("worktrees"))
        .await
        .unwrap();
    let cp = with_store(f, |s| {
        implementer_finished(s, &id, &ws.path, &pipeline_toml);
        let cp = s.pending_effects().unwrap()[0].clone();
        assert!(matches!(cp.spec, EffectSpec::Checkpoint { .. }));
        for i in 0..runs {
            if i > 0 {
                s.mark_effect(&cp.effect, OutboxState::Intended, None)
                    .unwrap();
            }
            s.mark_effect(&cp.effect, OutboxState::Starting, None)
                .unwrap();
            s.mark_effect(&cp.effect, OutboxState::Started, None)
                .unwrap();
        }
        cp.effect
    });
    (id, ws.path, cp)
}

#[tokio::test]
async fn started_checkpoint_with_a_run_left_is_rerun_within_its_attempts() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let (id, _ws, cp) = checkpoint_started(&cfg, &f, 1).await;
    drop(reopen_engine(&cfg).await);
    let row = outbox(&f, &cp);
    assert_eq!(
        (row.state, row.attempt, row.max_attempts),
        (OutboxState::Intended, 1, 2)
    );
    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(t.checkpoints.len(), 1);
    drop(engine);
    let row = outbox(&f, &cp);
    assert_eq!((row.state, row.attempt), (OutboxState::Done, 2));
    assert!(row.attempt <= row.max_attempts);
}

#[tokio::test]
async fn started_checkpoint_on_its_last_attempt_stops_for_the_human_and_keeps_the_work() {
    use harness_core::decide::Command;
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let (id, ws, cp) = checkpoint_started(&cfg, &f, 2).await;
    let engine = reopen_engine(&cfg).await;
    let t = engine.task(&id).unwrap().unwrap();
    assert_eq!(
        t.run,
        StageRunState::AwaitingHuman {
            gate: HumanGate::LostOnRestart
        }
    );
    assert!(t.checkpoints.is_empty());
    assert!(
        ws.join("feature.txt").exists(),
        "the implementer's work is not reset"
    );
    drop(engine);
    let row = outbox(&f, &cp);
    assert_eq!(
        (row.state, row.attempt, row.max_attempts),
        (OutboxState::Done, 2, 2)
    );
    // A second restart re-runs nothing.
    let engine = reopen_engine(&cfg).await;
    // `run` re-issues the checkpoint (not the implementer), which commits the kept work.
    let receipt = engine
        .submit(envelope(
            &id,
            human(),
            Command::Run {
                key: harness_core::ids::IdempotencyKey::new("rerun-cp"),
            },
        ))
        .await
        .unwrap();
    assert!(receipt.accepted, "{:?}", receipt.rejection);
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(t.checkpoints.len(), 1);
    let files = tgit(
        &ws,
        &[
            "show",
            "--name-only",
            "--format=",
            t.checkpoints[0].commit.as_str(),
        ],
    );
    assert_eq!(files.trim(), "feature.txt");
    assert!(
        intended(&engine, is_implementer).len() == 1,
        "the implementer was not replayed"
    );
}

#[tokio::test]
async fn crash_after_checkpoint_commit_reruns_to_the_same_sha() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let (id, _ws, _cp) = checkpoint_started(&cfg, &f, 0).await;
    crash_child(&cfg, &id, "checkpoint:after_commit");
    let before = tgit(&f.repo, &["rev-parse", &cp_ref(&id, 1)]);
    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(t.checkpoints.len(), 1);
    assert_eq!(t.checkpoints[0].commit.as_str(), before);
    assert_eq!(tgit(&f.repo, &["rev-parse", &cp_ref(&id, 1)]), before);
}

fn plant_secret(ws: &Path) {
    let secret = format!("token = ghp_{}\n", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    std::fs::write(ws.join("feature.txt"), secret).unwrap();
}

#[tokio::test]
async fn crash_before_a_failed_checkpoint_is_recorded_fails_it_again() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let (id, ws, _cp) = checkpoint_started(&cfg, &f, 0).await;
    plant_secret(&ws);
    crash_child(&cfg, &id, "checkpoint:failed_before_record");
    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        t.run,
        StageRunState::Failed {
            code: harness_core::outcome::FailureCode::SecretInDiff
        }
    );
    assert!(
        t.checkpoints.is_empty(),
        "no empty checkpoint stands in for the refused one"
    );
    assert!(
        !ws.join("feature.txt").exists(),
        "the candidate is discarded once recorded"
    );
}

#[tokio::test]
async fn crash_after_a_failed_checkpoint_is_recorded_leaves_the_task_failed() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let (id, ws, _cp) = checkpoint_started(&cfg, &f, 0).await;
    plant_secret(&ws);
    crash_child(&cfg, &id, "checkpoint:failed_after_record");
    let engine = reopen_engine(&cfg).await;
    let t = engine
        .run_until_idle(&id, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        t.run,
        StageRunState::Failed {
            code: harness_core::outcome::FailureCode::SecretInDiff
        }
    );
    assert!(t.checkpoints.is_empty());
}
