// SPDX-License-Identifier: GPL-3.0-only

//! One app instance per user session.
//!
//! A fixed-name advisory lock decides the launch. The holder publishes a craft link server whose
//! only job is `app.activate`: it sets the focus signal, so the running window comes forward. A
//! second launch finds the lock held, forwards `app.activate` to the live record, and exits
//! without opening a window. The lock closes the scan-then-start race that craft's per-pid
//! discovery locks leave open.

use std::ffi::OsStr;
use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use craft::egui::{Context, UserAttentionType, ViewportCommand};
use craft::ipc::client::Client;
use craft::ipc::error::LinkError;
use craft::ipc::server::{
    Activate, Activation, ControlSink, FrameOpen, Frames, Server, ServerConfig,
};
use craft::ipc::{Discovery, InstanceRecord, RuntimeDir};
use serde_json::{Map, Value, json};

use super::window::APP_ID;

/// The lock file under the runtime directory. The name carries no pid, so every launch of this
/// app contends for the same lock.
const LOCK_NAME: &str = "rivercrossing.lock";

/// The method a second launch sends to raise the running window.
const ACTIVATE: &str = "app.activate";

/// The wake path from `app.activate` to the UI thread.
///
/// The server answers `app.activate` on a helper thread. That thread sets `pending`, then asks the
/// registered context for a repaint, so the UI thread runs a pass even when `tick` scheduled the
/// next frame an hour away.
#[derive(Debug, Default)]
pub(crate) struct FocusSignal {
    pending: AtomicBool,
    ctx: Mutex<Option<Context>>,
}

impl FocusSignal {
    /// Create a signal with no registered context and no pending raise.
    pub(crate) fn new() -> Self {
        Self {
            pending: AtomicBool::new(false),
            ctx: Mutex::new(None),
        }
    }

    /// Register the root context that `activate` wakes.
    ///
    /// # Panics
    ///
    /// Panics when another thread poisoned the signal lock, because that means a thread panicked
    /// while it held the context slot.
    #[expect(
        clippy::expect_used,
        reason = "a poisoned focus-signal lock means another thread panicked, which is a bug"
    )]
    pub(crate) fn register(&self, ctx: Context) {
        *self
            .ctx
            .lock()
            .expect("the focus signal lock is not poisoned") = Some(ctx);
    }

    /// Return whether a raise is pending and clear it.
    pub(crate) fn take(&self) -> bool {
        self.pending.swap(false, Ordering::SeqCst)
    }
}

impl Activate for FocusSignal {
    fn activate(
        &self,
        _token: Option<String>,
        _from_pid: Option<u32>,
        _open: Option<Value>,
    ) -> Activation {
        self.pending.store(true, Ordering::SeqCst);
        if let Ok(slot) = self.ctx.lock()
            && let Some(ctx) = slot.as_ref()
        {
            ctx.request_repaint();
        }
        Activation::Requested
    }
}

/// One step of the raise sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Raise {
    /// Restore the window, because a focus command does nothing while the window is minimized.
    Unminimize,
    /// Ask the window to take focus.
    Focus,
    /// Flash the taskbar or dock entry, because a Wayland compositor ignores focus requests.
    Attention,
}

const MINIMIZED_THEN_FOCUS: &[Raise] = &[Raise::Unminimize, Raise::Focus];
const MINIMIZED_THEN_ATTENTION: &[Raise] = &[Raise::Unminimize, Raise::Attention];
const FOCUS: &[Raise] = &[Raise::Focus];
const ATTENTION: &[Raise] = &[Raise::Attention];

impl Raise {
    /// Return the ordered steps that raise a window.
    pub(crate) fn plan(was_minimized: bool, wayland: bool) -> &'static [Raise] {
        match (was_minimized, wayland) {
            (true, false) => MINIMIZED_THEN_FOCUS,
            (true, true) => MINIMIZED_THEN_ATTENTION,
            (false, false) => FOCUS,
            (false, true) => ATTENTION,
        }
    }

    /// Return the viewport command for this step.
    pub(crate) fn command(self) -> ViewportCommand {
        match self {
            Self::Unminimize => ViewportCommand::Minimized(false),
            Self::Focus => ViewportCommand::Focus,
            Self::Attention => {
                ViewportCommand::RequestUserAttention(UserAttentionType::Informational)
            }
        }
    }
}

/// The control sink of the gate server: it answers no method, so the connection closes.
#[derive(Debug)]
struct NoSink;

impl ControlSink for NoSink {
    fn submit(&self, _method: String, _params: Value) -> Option<std::sync::mpsc::Receiver<Value>> {
        None
    }
}

/// The frame provider of the gate server: it serves no frame and returns in bounded time.
#[derive(Debug)]
struct NoFrames;

impl Frames for NoFrames {
    fn open(&self, _params: &Map<String, Value>) -> Result<FrameOpen, LinkError> {
        Err(LinkError::NotReady(
            "the single-instance server serves no frames".to_owned(),
        ))
    }

    fn render(&self, _ticket: &str, _header: &Value) -> Result<(Value, Vec<u8>), LinkError> {
        Err(LinkError::NotReady(
            "the single-instance server serves no frames".to_owned(),
        ))
    }

    fn close_ticket(&self, _ticket: &str) {}
}

/// The process-lifetime claim: the advisory lock and the activate server.
pub(crate) struct Gate {
    _lock: File,
    server: Server,
}

impl Gate {
    /// Stop the server and release the lock.
    ///
    /// # Errors
    ///
    /// Return the link failure when the instance record cannot be removed.
    pub(crate) fn shutdown(self) -> Result<(), LinkError> {
        self.server.shutdown()
    }
}

/// Claim this user session for the app, or forward the launch to the running window.
///
/// Return the gate for the first launch. A launch that finds the claim held forwards
/// `app.activate` and exits. Return `None` when the runtime directory or the server fails, so the
/// app still opens a window.
pub(crate) fn gate(signal: &Arc<FocusSignal>) -> Option<Gate> {
    let dir = match RuntimeDir::resolve() {
        Ok(dir) => dir,
        Err(err) => {
            log(&format!("cannot find the runtime directory: {err}"));
            return None;
        }
    };
    match acquire(&dir.path().join(LOCK_NAME)) {
        Ok(lock) => claim(&dir, lock, signal),
        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => forward_and_exit(&dir),
        Err(err) => {
            log(&format!("cannot open the single-instance lock: {err}"));
            None
        }
    }
}

/// Start the activate server over a held lock.
fn claim(dir: &RuntimeDir, lock: File, signal: &Arc<FocusSignal>) -> Option<Gate> {
    match Discovery::scan(dir) {
        // An older build publishes a record but holds no fixed-name lock. Forward to it rather
        // than start a second window.
        Ok(records) if should_forward(&records, APP_ID).is_some() => forward_and_exit(dir),
        Ok(_) => {}
        Err(err) => log(&format!("cannot scan the running instances: {err}")),
    }
    match Server::start(server_config(dir, signal)) {
        Ok(server) => Some(Gate {
            _lock: lock,
            server,
        }),
        Err(err) => {
            log(&format!("cannot start the single-instance server: {err}"));
            None
        }
    }
}

/// Build the config for the activate-only server.
fn server_config(dir: &RuntimeDir, signal: &Arc<FocusSignal>) -> ServerConfig {
    let activate: Arc<dyn Activate> = signal.clone();
    ServerConfig {
        app: APP_ID.to_owned(),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        instance: None,
        runtime: Some(dir.clone()),
        tcp_port: None,
        sink: Arc::new(NoSink),
        activate,
        frames: Arc::new(NoFrames),
    }
}

/// Return the live record of `own_app`, if one exists.
pub(crate) fn should_forward<'a>(
    records: &'a [InstanceRecord],
    own_app: &str,
) -> Option<&'a InstanceRecord> {
    records.iter().find(|record| record.app == own_app)
}

/// Forward `app.activate` to the running window, then exit.
///
/// A failure is logged and the launch still exits: the goal is one window, never a second.
fn forward_and_exit(dir: &RuntimeDir) -> ! {
    if let Err(err) = forward(dir) {
        log(&format!("cannot raise the running window: {err}"));
    }
    std::process::exit(0)
}

/// Connect to the live record and ask it to raise its window.
fn forward(dir: &RuntimeDir) -> Result<(), LinkError> {
    let records = Discovery::scan(dir)?;
    let Some(record) = should_forward(&records, APP_ID) else {
        return Err(LinkError::NotReady(
            "no running window answers app.activate".to_owned(),
        ));
    };
    let mut client = Client::connect(record)?;
    let _reply = client.call(ACTIVATE, activate_params())?;
    Ok(())
}

/// The `app.activate` parameters: the sender's pid and no open request.
///
/// `open` is omitted, not null: craft rejects a null `open` as bad parameters (the field is an
/// optional object), and a rejected activate leaves the running window unraised.
fn activate_params() -> Value {
    json!({"token": null, "from_pid": std::process::id()})
}

/// Open `path` and take its exclusive advisory lock without waiting.
///
/// Return [`std::io::ErrorKind::WouldBlock`] when another holder, or another open in this process,
/// already holds it.
pub(crate) fn acquire(path: &Path) -> std::io::Result<File> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(std::io::Error::from(std::io::ErrorKind::WouldBlock)),
        Err(TryLockError::Error(err)) => Err(err),
    }
}

/// Return whether this session runs on a Wayland compositor.
pub(crate) fn on_wayland() -> bool {
    wayland_session(
        std::env::var_os("XDG_SESSION_TYPE").as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
    )
}

/// Return whether `session` names Wayland, or `display` names a live Wayland socket.
fn wayland_session(session: Option<&OsStr>, display: Option<&OsStr>) -> bool {
    let wayland = OsStr::new("wayland");
    session.is_some_and(|value| value == wayland) || display.is_some_and(|value| !value.is_empty())
}

/// Write one warning on stderr.
fn log(message: &str) {
    writeln!(std::io::stderr(), "warning: {message}").ok();
}

#[cfg(test)]
mod tests;
