// SPDX-License-Identifier: GPL-3.0-only

use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use craft::egui::{Context, UserAttentionType, ViewportCommand};
use craft::ipc::server::{Activate, Activation, ControlSink, Frames, Server};
use craft::ipc::{Discovery, Endpoint, InstanceRecord, LinkError, RuntimeDir};
use serde_json::Value;

use super::{
    FORWARD_RETRIES, FocusSignal, Gate, Launch, NoFrames, NoSink, Raise, acquire, activate_params,
    forward, launch_decision, live_record, log, raise_running, raise_with, server_config,
    should_forward, should_retry, wayland_session, write_log,
};

fn record(app: &str, pid: u32) -> InstanceRecord {
    InstanceRecord::new(app, "2.0.1", pid, Endpoint::Tcp { port: 4567 })
        .expect("a valid instance record")
}

#[test]
fn test_should_forward_matching_app_returns_its_record() {
    // Arrange
    let records = [record("rivercrossing", 42)];

    // Act
    let found = should_forward(&records, "rivercrossing");

    // Assert
    assert_eq!(found.map(|entry| entry.pid), Some(42));
}

#[test]
fn test_should_forward_other_apps_only_returns_none() {
    // Arrange
    let records = [record("effectcraft", 42)];

    // Act
    let found = should_forward(&records, "rivercrossing");

    // Assert
    assert_eq!(found.map(|entry| entry.pid), None);
}

#[test]
fn test_should_forward_empty_records_returns_none() {
    // Arrange
    let records: [InstanceRecord; 0] = [];

    // Act
    let found = should_forward(&records, "rivercrossing");

    // Assert
    assert_eq!(found.map(|entry| entry.pid), None);
}

#[test]
fn test_should_forward_several_records_returns_the_matching_one() {
    // Arrange
    let records = [
        record("effectcraft", 41),
        record("rivercrossing", 42),
        record("filmcraft", 43),
    ];

    // Act
    let found = should_forward(&records, "rivercrossing");

    // Assert
    assert_eq!(found.map(|entry| entry.pid), Some(42));
}

// ------------------------------------------------------------ launch decision

#[test]
fn test_launch_decision_given_the_lock_and_no_record_claims() {
    // Arrange: this launch took the lock and no window has published a record.
    let locked = true;
    let live = false;

    // Act
    let launch = launch_decision(locked, live);

    // Assert
    assert_eq!(launch, Launch::Claim);
}

#[test]
fn test_launch_decision_given_the_lock_and_a_live_record_forwards() {
    // Arrange: an older build publishes a record but holds no fixed-name lock.
    let locked = true;
    let live = true;

    // Act
    let launch = launch_decision(locked, live);

    // Assert
    assert_eq!(launch, Launch::Forward);
}

#[test]
fn test_launch_decision_given_no_lock_and_a_live_record_forwards() {
    // Arrange: a normal second launch lost the lock to the running window.
    let locked = false;
    let live = true;

    // Act
    let launch = launch_decision(locked, live);

    // Assert
    assert_eq!(launch, Launch::Forward);
}

#[test]
fn test_launch_decision_given_no_lock_and_no_record_forwards() {
    // Arrange: a fast second launch reached the lock before the first published its record.
    let locked = false;
    let live = false;

    // Act
    let launch = launch_decision(locked, live);

    // Assert
    assert_eq!(launch, Launch::Forward);
}

// ------------------------------------------------------------------ the retry

#[test]
fn test_should_retry_below_the_budget_is_true() {
    // Arrange
    let tries = 1;

    // Act
    let again = should_retry(tries);

    // Assert
    assert!(again);
}

#[test]
fn test_should_retry_at_the_budget_is_true() {
    // Arrange
    let tries = FORWARD_RETRIES;

    // Act
    let again = should_retry(tries);

    // Assert
    assert!(again);
}

#[test]
fn test_should_retry_over_the_budget_is_false() {
    // Arrange
    let tries = FORWARD_RETRIES + 1;

    // Act
    let again = should_retry(tries);

    // Assert
    assert!(!again);
}

#[test]
fn test_raise_with_given_a_first_success_returns_ok_after_one_attempt() {
    // Arrange
    let calls = Cell::new(0_u32);
    let pauses = Cell::new(0_u32);

    // Act
    let outcome = raise_with(
        || {
            calls.set(calls.get() + 1);
            Ok(())
        },
        || pauses.set(pauses.get() + 1),
    );

    // Assert
    assert_eq!(outcome, Ok(()));
    assert_eq!((calls.get(), pauses.get()), (1, 0));
}

#[test]
fn test_raise_with_given_a_late_success_returns_ok_after_the_retries() {
    // Arrange: the first two attempts find no record, the third raises the window.
    let outcomes = RefCell::new(vec![
        Err(LinkError::NotReady("no record yet".to_owned())),
        Err(LinkError::NotReady("no record yet".to_owned())),
        Ok(()),
    ]);
    let pauses = Cell::new(0_u32);

    // Act
    let outcome = raise_with(
        || outcomes.borrow_mut().remove(0),
        || pauses.set(pauses.get() + 1),
    );

    // Assert
    assert_eq!(outcome, Ok(()));
    assert_eq!(pauses.get(), 2);
}

#[test]
fn test_raise_with_given_no_record_ever_gives_up_on_the_error() {
    // Arrange
    let calls = Cell::new(0_u32);
    let pauses = Cell::new(0_u32);

    // Act
    let outcome = raise_with(
        || {
            calls.set(calls.get() + 1);
            Err(LinkError::NotReady("no window".to_owned()))
        },
        || pauses.set(pauses.get() + 1),
    );

    // Assert
    assert_eq!(outcome, Err(LinkError::NotReady("no window".to_owned())));
    assert_eq!(
        (calls.get(), pauses.get()),
        (FORWARD_RETRIES + 1, FORWARD_RETRIES)
    );
}

#[test]
fn test_forward_given_no_record_returns_not_ready() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::tempdir()?;
    let dir = RuntimeDir::at(directory.path().join("runtime"))?;

    // Act
    let outcome = forward(&dir);

    // Assert
    assert_eq!(
        outcome,
        Err(LinkError::NotReady(
            "no running window answers app.activate".to_owned()
        ))
    );
    Ok(())
}

#[test]
fn test_raise_running_given_no_record_returns_not_ready() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let directory = tempfile::tempdir()?;
    let dir = RuntimeDir::at(directory.path().join("runtime"))?;

    // Act
    let outcome = raise_running(&dir);

    // Assert
    assert_eq!(
        outcome,
        Err(LinkError::NotReady(
            "no running window answers app.activate".to_owned()
        ))
    );
    Ok(())
}

#[test]
fn test_live_record_given_an_empty_directory_is_false() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::tempdir()?;
    let dir = RuntimeDir::at(directory.path().join("runtime"))?;

    // Act
    let live = live_record(&dir);

    // Assert
    assert!(!live);
    Ok(())
}

#[test]
fn test_live_record_given_a_published_record_is_true() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a legacy instance holds its record and no fixed-name lock.
    let directory = tempfile::tempdir()?;
    let dir = RuntimeDir::at(directory.path().join("runtime"))?;
    let published = Discovery::publish(&dir, record("rivercrossing", 42))?;

    // Act
    let live = live_record(&dir);

    // Assert
    assert!(live);
    published.remove()?;
    Ok(())
}

// ------------------------------------------------------------------- the log

#[test]
fn test_write_log_given_a_known_directory_appends_to_the_log() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let mut fallback = Vec::new();

    // Act
    write_log(Some(directory.path()), &mut fallback, "warning: boom");

    // Assert
    let written =
        std::fs::read_to_string(directory.path().join("rivercrossing.log")).expect("the log");
    assert_eq!(written, "warning: boom\n");
    assert_eq!(fallback, Vec::<u8>::new());
}

#[test]
fn test_write_log_given_a_second_line_appends_it() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let mut fallback = Vec::new();

    // Act
    write_log(Some(directory.path()), &mut fallback, "warning: one");
    write_log(Some(directory.path()), &mut fallback, "error: two");

    // Assert
    let written =
        std::fs::read_to_string(directory.path().join("rivercrossing.log")).expect("the log");
    assert_eq!(written, "warning: one\nerror: two\n");
}

#[test]
fn test_write_log_given_no_directory_writes_the_fallback() {
    // Arrange
    let mut fallback = Vec::new();

    // Act
    write_log(None, &mut fallback, "warning: boom");

    // Assert
    assert_eq!(fallback, b"warning: boom\n");
}

#[test]
fn test_write_log_given_an_unwritable_directory_writes_the_fallback() {
    // Arrange: the runtime directory the caller named does not exist.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let missing = directory.path().join("missing");
    let mut fallback = Vec::new();

    // Act
    write_log(Some(&missing), &mut fallback, "warning: boom");

    // Assert
    assert_eq!(fallback, b"warning: boom\n");
    let written = missing.join("rivercrossing.log").exists();
    assert!(!written);
}

#[test]
fn test_log_writes_the_level_before_the_message() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");

    // Act
    log(
        Some(directory.path()),
        "error",
        "cannot raise the running window",
    );

    // Assert
    let written =
        std::fs::read_to_string(directory.path().join("rivercrossing.log")).expect("the log");
    assert_eq!(written, "error: cannot raise the running window\n");
}

// ------------------------------------------------------------- the focus signal

#[test]
fn test_focus_signal_take_pending_before_activate_returns_false() {
    // Arrange
    let signal = FocusSignal::new();

    // Act
    let taken = signal.take_pending();

    // Assert
    assert!(!taken);
}

#[test]
fn test_focus_signal_take_pending_after_activate_returns_true_once() {
    // Arrange
    let signal = FocusSignal::new();
    let _ = signal.activate(None, None, None);

    // Act
    let first = signal.take_pending();

    // Assert
    assert!(first);
}

#[test]
fn test_focus_signal_take_pending_after_one_take_returns_false_again() {
    // Arrange
    let signal = FocusSignal::new();
    let _ = signal.activate(None, None, None);
    let _ = signal.take_pending();

    // Act
    let second = signal.take_pending();

    // Assert
    assert!(!second);
}

#[test]
fn test_focus_signal_activate_without_context_reports_requested() {
    // Arrange
    let signal = FocusSignal::new();

    // Act
    let answer = signal.activate(None, None, None);

    // Assert
    assert_eq!(answer, Activation::Requested);
    assert!(signal.take_pending(), "activate leaves the raise pending");
}

#[test]
fn test_focus_signal_activate_with_registered_context_requests_a_repaint() {
    // Arrange
    let signal = FocusSignal::new();
    let ctx = Context::default();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&asked);
    ctx.set_repaint_observer(move |info| {
        record.lock().expect("the repaint log").push(info.delay);
    });
    signal.register(ctx);

    // Act
    let _ = signal.activate(None, None, None);

    // Assert
    assert_eq!(
        *asked.lock().expect("the repaint log"),
        vec![Duration::ZERO]
    );
    assert!(signal.take_pending(), "activate leaves the raise pending");
}

// ----------------------------------------------------------------- the raise

#[test]
fn test_raise_plan_visible_window_focuses() {
    // Arrange
    let wayland = false;

    // Act
    let plan = Raise::plan(wayland);

    // Assert
    assert_eq!(plan, [Raise::Focus]);
}

#[test]
fn test_raise_plan_wayland_window_requests_attention() {
    // Arrange
    let wayland = true;

    // Act
    let plan = Raise::plan(wayland);

    // Assert
    assert_eq!(plan, [Raise::Attention]);
}

#[test]
fn test_raise_unminimize_command_restores_the_window() {
    // Arrange
    let step = Raise::Unminimize;

    // Act
    let command = step.command();

    // Assert
    assert_eq!(command, ViewportCommand::Minimized(false));
}

#[test]
fn test_raise_focus_command_focuses_the_window() {
    // Arrange
    let step = Raise::Focus;

    // Act
    let command = step.command();

    // Assert
    assert_eq!(command, ViewportCommand::Focus);
}

#[test]
fn test_raise_attention_command_requests_informational_attention() {
    // Arrange
    let step = Raise::Attention;

    // Act
    let command = step.command();

    // Assert
    assert_eq!(
        command,
        ViewportCommand::RequestUserAttention(UserAttentionType::Informational)
    );
}

// ------------------------------------------------------------------ the server

#[test]
fn test_no_sink_submit_returns_none() {
    // Arrange
    let sink = NoSink;

    // Act
    let reply = sink.submit("app.activate".to_owned(), Value::Null);

    // Assert
    assert_eq!(reply.map(|_| ()), None);
}

#[test]
fn test_no_frames_open_returns_not_ready() {
    // Arrange
    let frames = NoFrames;

    // Act
    let opened = frames.open(&serde_json::Map::new());

    // Assert
    assert_eq!(
        opened,
        Err(craft::ipc::LinkError::NotReady(
            "the single-instance server serves no frames".to_owned()
        ))
    );
}

#[test]
fn test_no_frames_render_returns_not_ready() {
    // Arrange
    let frames = NoFrames;

    // Act
    let rendered = frames.render("ticket", &Value::Null);

    // Assert
    assert_eq!(
        rendered,
        Err(craft::ipc::LinkError::NotReady(
            "the single-instance server serves no frames".to_owned()
        ))
    );
}

#[test]
fn test_server_config_names_the_app_and_uses_the_runtime_dir() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    // `RuntimeDir::at` creates a new directory 0700; the tempdir itself is 0755 on macOS.
    let dir = craft::ipc::RuntimeDir::at(directory.path().join("runtime"))
        .expect("a private runtime directory");
    let signal = Arc::new(FocusSignal::new());

    // Act
    let config = server_config(&dir, &signal);

    // Assert
    assert_eq!(config.app, "rivercrossing");
    assert_eq!(config.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(
        config.runtime.as_ref().map(craft::ipc::RuntimeDir::path),
        Some(dir.path())
    );
    assert_eq!(config.tcp_port, None);
}

// -------------------------------------------------------------------- the gate

#[test]
fn test_gate_without_a_server_holds_its_lock() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a failed server start keeps the lock for the process lifetime.
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("rivercrossing.lock");
    let gate = Gate {
        _lock: acquire(&path)?,
        server: None,
    };

    // Act
    let second = acquire(&path);

    // Assert
    assert_eq!(
        second.expect_err("the gate holds the lock").kind(),
        ErrorKind::WouldBlock
    );
    drop(gate);
    Ok(())
}

#[test]
fn test_gate_shutdown_without_a_server_is_a_no_op() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("rivercrossing.lock");
    let gate = Gate {
        _lock: acquire(&path)?,
        server: None,
    };

    // Act
    let stopped = gate.shutdown();

    // Assert
    assert_eq!(stopped, Ok(()));
    let reopened = acquire(&path).expect("shutdown releases the lock");
    assert!(reopened.metadata()?.is_file());
    Ok(())
}

#[test]
fn test_gate_shutdown_with_a_server_removes_the_record_and_socket()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real activate server publishes a record and binds a socket.
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("rivercrossing.lock");
    let dir = RuntimeDir::at(directory.path().join("runtime"))?;
    let signal = Arc::new(FocusSignal::new());
    let server = Server::start(server_config(&dir, &signal))?;
    let gate = Gate {
        _lock: acquire(&path)?,
        server: Some(server),
    };

    // Act
    let stopped = gate.shutdown();

    // Assert: list the directory directly, so a scan cannot reap the leftovers.
    assert_eq!(stopped, Ok(()));
    let mut records: Vec<String> = std::fs::read_dir(dir.path())?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    records.retain(|name| {
        std::path::Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("sock"))
    });
    assert_eq!(records, Vec::<String>::new());
    Ok(())
}

// ------------------------------------------------------------------ the lock

#[test]
fn test_acquire_second_open_returns_would_block() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("rivercrossing.lock");
    let _held = acquire(&path).expect("the first holder");

    // Act
    let second = acquire(&path);

    // Assert
    assert_eq!(
        second.expect_err("the lock is held").kind(),
        ErrorKind::WouldBlock
    );
}

#[test]
fn test_acquire_after_release_succeeds() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("rivercrossing.lock");
    let held = acquire(&path).expect("the first holder");
    drop(held);

    // Act
    let next = acquire(&path);

    // Assert
    let opened = next.expect("the released lock is free again");
    assert!(
        opened
            .metadata()
            .expect("the lock file's metadata")
            .is_file()
    );
}

// ---------------------------------------------------------------- the platform

#[test]
fn test_wayland_session_type_wayland_is_wayland() {
    // Arrange
    let session = Some(OsStr::new("wayland"));

    // Act
    let wayland = wayland_session(session, None);

    // Assert
    assert!(wayland);
}

#[test]
fn test_wayland_display_set_is_wayland() {
    // Arrange
    let display = Some(OsStr::new("wayland-0"));

    // Act
    let wayland = wayland_session(None, display);

    // Assert
    assert!(wayland);
}

#[test]
fn test_wayland_session_type_x11_without_display_is_not_wayland() {
    // Arrange
    let session = Some(OsStr::new("x11"));

    // Act
    let wayland = wayland_session(session, None);

    // Assert
    assert!(!wayland);
}

#[test]
fn test_wayland_empty_display_without_session_is_not_wayland() {
    // Arrange
    let display = Some(OsStr::new(""));

    // Act
    let wayland = wayland_session(None, display);

    // Assert
    assert!(!wayland);
}

#[test]
fn test_activate_params_omit_open_and_name_the_sender() {
    // Arrange
    let pid = u64::from(std::process::id());

    // Act
    let params = activate_params();

    // Assert
    assert!(
        params.get("open").is_none(),
        "craft rejects a null `open` as bad parameters"
    );
    assert_eq!(params.get("token"), Some(&Value::Null));
    assert_eq!(params.get("from_pid").and_then(Value::as_u64), Some(pid));
}
