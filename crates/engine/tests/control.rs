//! Live control uses the existing engine writer, never a second Store or worker.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use harness_core::decide::Command;
use harness_core::ids::{IdempotencyKey, TaskId};
use harness_engine::{Engine, EngineError, cancel_task, status};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::UnixStream;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn status_snapshot_sequence_matches_tasks_during_concurrent_submissions() {
    use std::sync::{Arc, Barrier};
    let f = fixture();
    let engine = Arc::new(Engine::open(config(&f, "clean", "clean")).await.unwrap());
    let id = start_task(&engine, &f, &default_pipeline()).await;
    let template = engine.task(&id).unwrap().unwrap();
    let barrier = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let writer = Arc::clone(&engine);
        let writer_barrier = Arc::clone(&barrier);
        scope.spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            writer_barrier.wait();
            for i in 0..100 {
                let task = TaskId::new(format!("snapshot-{i}"));
                let command = envelope(
                    &task,
                    human(),
                    Command::CreateTask {
                        repo: template.repo.clone(),
                        base_commit: template.base_commit.clone(),
                        packet: template.packet.clone(),
                        pipeline: template.pipeline.clone(),
                        key: IdempotencyKey::new(format!("snapshot-{i}")),
                    },
                );
                assert!(runtime.block_on(writer.submit(command)).unwrap().accepted);
            }
        });
        barrier.wait();
        for _ in 0..100 {
            let snapshot = engine.status_snapshot().unwrap();
            assert_eq!(
                snapshot.tasks.iter().map(|t| t.version).sum::<u64>(),
                snapshot.seq.0,
                "task projections and the event sequence must describe the same instant"
            );
        }
    });
}

#[tokio::test]
async fn cancellation_api_refuses_other_commands_before_writing() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let policy = f.state.join("egress-policy.json");
    let policy_before = std::fs::read(&policy).unwrap();
    let command = envelope(
        &TaskId::new("missing"),
        human(),
        Command::Run {
            key: IdempotencyKey::new("no-run"),
        },
    );
    assert!(matches!(
        cancel_task(&cfg, command).await,
        Err(EngineError::Control(_))
    ));
    assert_eq!(std::fs::read(&policy).unwrap(), policy_before);
    let entries: Vec<_> = std::fs::read_dir(&f.state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, [std::ffi::OsString::from("egress-policy.json")]);
    for name in [
        "state.db",
        "engine.lock",
        "run-control",
        "run-control.pending",
    ] {
        assert!(
            std::fs::symlink_metadata(f.state.join(name)).is_err(),
            "a rejected non-cancel command must not create {name}"
        );
    }
}

#[tokio::test]
async fn stale_control_endpoint_is_removed_after_reacquiring_writer_lock() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let engine = Engine::open(cfg.clone()).await.unwrap();
    let dir = std::fs::canonicalize("/tmp")
        .unwrap()
        .join(format!("eng-control-{}", harness_engine::new_id()));
    std::fs::create_dir(&dir).unwrap();
    let socket = dir.join("socket");
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    drop(listener);
    std::fs::write(f.state.join("run-control"), socket.to_str().unwrap()).unwrap();
    drop(engine); // Simulates the writer's lifetime ending with a stale endpoint.
    let snapshot = status(&cfg).await.unwrap();
    assert!(snapshot.tasks.is_empty());
    assert!(!f.state.join("run-control").exists());
    assert!(!dir.exists());
}

/// Leaves a control endpoint pointer to a socket nobody listens on, the way a run's endpoint
/// looks once its listener has gone. Returns the endpoint's private directory.
fn refusing_endpoint(f: &Fixture) -> std::path::PathBuf {
    let dir = std::fs::canonicalize("/tmp")
        .unwrap()
        .join(format!("eng-control-{}", harness_engine::new_id()));
    std::fs::create_dir(&dir).unwrap();
    let socket = dir.join("socket");
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    std::fs::write(f.state.join("run-control"), socket.to_str().unwrap()).unwrap();
    dir
}

/// `run_with_control` drops its endpoint before the engine (and its store's writer lock) is
/// dropped, so for a moment the endpoint refuses connections while the lock is still held.
/// Here the owner releases its lock 300 ms after its endpoint went dead. A client in that
/// window must wait for the departing owner, not fail on its first retry.
const OWNER_LINGERS: std::time::Duration = std::time::Duration::from_millis(300);

#[tokio::test]
async fn status_waits_for_an_owner_that_releases_its_lock_after_its_endpoint() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let engine = Engine::open(cfg.clone()).await.unwrap();
    let dir = refusing_endpoint(&f);
    let owner = std::thread::spawn(move || {
        std::thread::sleep(OWNER_LINGERS);
        drop(engine);
    });
    let snapshot = status(&cfg).await.unwrap();
    owner.join().unwrap();
    assert!(snapshot.tasks.is_empty());
    assert!(!f.state.join("run-control").exists());
    assert!(!dir.exists());
}

#[tokio::test]
async fn cancellation_waits_for_an_owner_that_releases_its_lock_after_its_endpoint() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let engine = Engine::open(cfg.clone()).await.unwrap();
    let dir = refusing_endpoint(&f);
    let owner = std::thread::spawn(move || {
        std::thread::sleep(OWNER_LINGERS);
        drop(engine);
    });
    let command = envelope(
        &TaskId::new("missing"),
        human(),
        Command::Cancel {
            key: IdempotencyKey::new("cancel-after-owner"),
        },
    );
    // Reaching the store at all is the point; the unknown task is then rejected normally.
    let reply = cancel_task(&cfg, command).await.unwrap();
    owner.join().unwrap();
    assert!(!reply.accepted);
    assert!(reply.task.is_none());
    assert!(!f.state.join("run-control").exists());
    assert!(!dir.exists());
}

/// An owner that keeps its lock while its endpoint accepts a connection and never replies:
/// the request alone uses the whole client timeout, so waiting for the lock afterwards must
/// not add to it. Errors within the 5 s client timeout plus a margin, not 5 s + the 2 s wait.
#[tokio::test]
async fn a_hung_owner_still_fails_within_the_client_timeout() {
    let f = fixture();
    let cfg = config(&f, "clean", "clean");
    let engine = Engine::open(cfg.clone()).await.unwrap();
    let dir = std::fs::canonicalize("/tmp")
        .unwrap()
        .join(format!("eng-control-{}", harness_engine::new_id()));
    std::fs::create_dir(&dir).unwrap();
    let socket = dir.join("socket");
    // Connections queue in the backlog and are never accepted or answered.
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    std::fs::write(f.state.join("run-control"), socket.to_str().unwrap()).unwrap();
    let started = std::time::Instant::now();
    let result = status(&cfg).await;
    let elapsed = started.elapsed();
    drop(listener);
    drop(engine);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(matches!(result, Err(EngineError::Control(_))), "{result:?}");
    assert!(
        elapsed < std::time::Duration::from_millis(6_000),
        "status took {elapsed:?}; the lock wait must not extend the client timeout"
    );
}

#[tokio::test]
#[ignore = "R-11: strong descendant containment backend unavailable; active process control requires a real backend"]
async fn malformed_and_partial_clients_do_not_block_running_task_control() {
    use std::os::unix::fs::PermissionsExt as _;
    let f = fixture();
    let mut cfg = config(&f, "hang", "clean");
    // Longer than macOS's sockaddr_un limit; the private endpoint pointer must still work.
    cfg.state_dir = f
        .tmp
        .path()
        .join("long-state-path-".repeat(8))
        .join("state");
    authorize_fake_agents(&f.repo, &cfg.state_dir);
    let engine = Engine::open(cfg.clone()).await.unwrap();
    let id = start_task(&engine, &f, &default_pipeline()).await;
    let cancel = CancellationToken::new();
    let exercise = async {
        let endpoint = cfg.state_dir.join("run-control");
        while !endpoint.exists() {
            tokio::task::yield_now().await;
        }
        let socket = std::fs::read_to_string(&endpoint).unwrap();
        let private_dir = std::path::Path::new(&socket).parent().unwrap();
        assert_eq!(
            std::fs::metadata(private_dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&endpoint).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let mut bad = UnixStream::connect(&socket).await.unwrap();
        bad.write_all(br#"{"type":"approve"}"#).await.unwrap();
        bad.shutdown().await.unwrap();
        let mut response = Vec::new();
        bad.read_to_end(&mut response).await.unwrap();
        assert!(
            serde_json::from_slice::<serde_json::Value>(&response)
                .unwrap()
                .get("Error")
                .is_some()
        );
        let mut partial = UnixStream::connect(&socket).await.unwrap();
        partial.write_all(b"{").await.unwrap(); // Never half-close this client's request.
        let snapshot = status(&cfg).await.unwrap();
        assert_eq!(snapshot.tasks[0].id, id);
        drop(partial);
        let reply = cancel_task(
            &cfg,
            envelope(
                &id,
                human(),
                Command::Cancel {
                    key: IdempotencyKey::new("cancel-control"),
                },
            ),
        )
        .await
        .unwrap();
        assert!(reply.accepted);
        socket
    };
    let (result, socket) = tokio::time::timeout(std::time::Duration::from_secs(20), async {
        tokio::join!(engine.run_with_control(&id, cancel.clone()), exercise)
    })
    .await
    .unwrap();
    assert_eq!(
        result.unwrap().state,
        harness_core::lifecycle::TaskState::Cancelled
    );
    assert!(!cfg.state_dir.join("run-control").exists());
    assert!(!std::path::Path::new(&socket).exists());
    drop(engine);
    assert!(status(&cfg).await.is_ok());
}
