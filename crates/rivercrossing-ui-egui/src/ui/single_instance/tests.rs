// SPDX-License-Identifier: GPL-3.0-only

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use craft::egui::{Context, UserAttentionType, ViewportCommand};
use craft::ipc::server::{Activate, Activation, ControlSink, Frames};
use craft::ipc::{Endpoint, InstanceRecord};
use serde_json::Value;

use super::{
    FocusSignal, NoFrames, NoSink, Raise, acquire, activate_params, server_config, should_forward,
    wayland_session,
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

#[test]
fn test_focus_signal_take_before_activate_returns_false() {
    // Arrange
    let signal = FocusSignal::new();

    // Act
    let taken = signal.take();

    // Assert
    assert!(!taken);
}

#[test]
fn test_focus_signal_take_after_activate_returns_true_once() {
    // Arrange
    let signal = FocusSignal::new();
    let _ = signal.activate(None, None, None);

    // Act
    let first = signal.take();

    // Assert
    assert!(first);
}

#[test]
fn test_focus_signal_take_after_one_take_returns_false_again() {
    // Arrange
    let signal = FocusSignal::new();
    let _ = signal.activate(None, None, None);
    let _ = signal.take();

    // Act
    let second = signal.take();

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
}

#[test]
fn test_raise_plan_minimized_window_unminimizes_then_focuses() {
    // Arrange
    let minimized = true;
    let wayland = false;

    // Act
    let plan = Raise::plan(minimized, wayland);

    // Assert
    assert_eq!(plan, [Raise::Unminimize, Raise::Focus]);
}

#[test]
fn test_raise_plan_minimized_wayland_window_unminimizes_then_requests_attention() {
    // Arrange
    let minimized = true;
    let wayland = true;

    // Act
    let plan = Raise::plan(minimized, wayland);

    // Assert
    assert_eq!(plan, [Raise::Unminimize, Raise::Attention]);
}

#[test]
fn test_raise_plan_visible_window_focuses() {
    // Arrange
    let minimized = false;
    let wayland = false;

    // Act
    let plan = Raise::plan(minimized, wayland);

    // Assert
    assert_eq!(plan, [Raise::Focus]);
}

#[test]
fn test_raise_plan_visible_wayland_window_requests_attention() {
    // Arrange
    let minimized = false;
    let wayland = true;

    // Act
    let plan = Raise::plan(minimized, wayland);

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
