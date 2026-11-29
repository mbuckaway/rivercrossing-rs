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
use std::time::Duration;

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

/// The module's log file under the runtime directory.
const LOG_NAME: &str = "rivercrossing.log";

/// The method a second launch sends to raise the running window.
const ACTIVATE: &str = "app.activate";

/// The retries a forward makes: eight 250 ms steps give a first launch up to two seconds to
/// publish its record before a fast second launch gives up.
const FORWARD_RETRIES: u32 = 8;

/// The pause between two forward attempts.
const FORWARD_PAUSE: Duration = Duration::from_millis(250);

/// The exit status of a launch that forwarded its raise.
const EXIT_FORWARDED: i32 = 0;

/// The exit status of a launch that found no window to raise.
const EXIT_UNRAISED: i32 = 2;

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
    /// Set the pending raise, then wake the registered context.
    ///
    /// The context is cloned out of the lock before the repaint, so the repaint handler never
    /// runs while the signal lock is held.
    ///
    /// # Panics
    ///
    /// Panics when another thread poisoned the signal lock, because that means a thread panicked
    /// while it held the context slot.
    #[expect(
        clippy::expect_used,
        reason = "a poisoned focus-signal lock means another thread panicked, which is a bug"
    )]
    fn activate(
        &self,
        _token: Option<String>,
        _from_pid: Option<u32>,
        _open: Option<Value>,
    ) -> Activation {
        self.pending.store(true, Ordering::SeqCst);
        let ctx = self
            .ctx
            .lock()
            .expect("the focus signal lock is not poisoned")
            .clone();
        if let Some(ctx) = ctx {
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

const FOCUS: &[Raise] = &[Raise::Focus];
const ATTENTION: &[Raise] = &[Raise::Attention];

impl Raise {
    /// Return the steps that raise a window.
    ///
    /// The restore step is sent separately, so the plan never names [`Raise::Unminimize`].
    pub(crate) fn plan(wayland: bool) -> &'static [Raise] {
        if wayland { ATTENTION } else { FOCUS }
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

/// What a launch does with the claim it tried to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Launch {
    /// Raise the running window and exit rather than open a second one.
    Forward,
    /// Claim the session and open the window.
    Claim,
}

/// Return what a launch does, from whether it took the lock and whether a live record exists.
///
/// A held lock with no record is this launch's own claim. A held lock beside a live record is a
/// legacy instance (an older build publishes a record but holds no fixed-name lock), and a lock
/// that another launch holds may have no record yet: both forward rather than open a second
/// window.
pub(crate) fn launch_decision(locked: bool, live: bool) -> Launch {
    if locked && !live {
        Launch::Claim
    } else {
        Launch::Forward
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

/// The process-lifetime claim: the advisory lock and the activate server, when it started.
pub(crate) struct Gate {
    _lock: File,
    server: Option<Server>,
}

impl Gate {
    /// Stop the server when one started, then release the lock.
    ///
    /// # Errors
    ///
    /// Return the link failure when the instance record cannot be removed.
    pub(crate) fn shutdown(self) -> Result<(), LinkError> {
        match self.server {
            Some(server) => server.shutdown(),
            None => Ok(()),
        }
    }
}

/// Claim this user session for the app, or forward the launch to the running window.
///
/// Return the gate for the first launch. A launch that finds the claim held forwards
/// `app.activate` and exits. Return `None` when the runtime directory or the lock fails, so the
/// app still opens a window without a claim.
pub(crate) fn gate(signal: &Arc<FocusSignal>) -> Option<Gate> {
    let dir = match RuntimeDir::resolve() {
        Ok(dir) => dir,
        Err(err) => {
            log(
                None,
                "warning",
                &format!("cannot find the runtime directory: {err}"),
            );
            return None;
        }
    };
    let lock = match acquire(&dir.path().join(LOCK_NAME)) {
        Ok(lock) => Some(lock),
        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => None,
        Err(err) => {
            log(
                Some(dir.path()),
                "warning",
                &format!("cannot open the single-instance lock: {err}"),
            );
            return None;
        }
    };
    let live = live_record(&dir);
    let launch = launch_decision(lock.is_some(), live);
    match (lock, launch) {
        (Some(lock), Launch::Claim) => Some(claim(&dir, lock, signal)),
        _ => forward_and_exit(&dir),
    }
}

/// Return whether a live record for this app can answer `app.activate`.
fn live_record(dir: &RuntimeDir) -> bool {
    match Discovery::scan(dir) {
        Ok(records) => should_forward(&records, APP_ID).is_some(),
        Err(err) => {
            log(
                Some(dir.path()),
                "warning",
                &format!("cannot scan the running instances: {err}"),
            );
            false
        }
    }
}

/// Start the activate server over a held lock.
///
/// A server that cannot start still returns a gate: the lock is held for the whole process
/// lifetime, because releasing it would let a later launch claim the session and open a second
/// window.
fn claim(dir: &RuntimeDir, lock: File, signal: &Arc<FocusSignal>) -> Gate {
    match Server::start(server_config(dir, signal)) {
        Ok(server) => Gate {
            _lock: lock,
            server: Some(server),
        },
        Err(err) => {
            log(
                Some(dir.path()),
                "warning",
                &format!("cannot start the single-instance server: {err}"),
            );
            Gate {
                _lock: lock,
                server: None,
            }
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
/// A failure exits with status two: the launch opened no window and raised none. A successful
/// forward exits with status zero.
fn forward_and_exit(dir: &RuntimeDir) -> ! {
    match raise_running(dir) {
        Ok(()) => std::process::exit(EXIT_FORWARDED),
        Err(err) => {
            log(
                Some(dir.path()),
                "error",
                &format!("cannot raise the running window: {err}"),
            );
            std::process::exit(EXIT_UNRAISED)
        }
    }
}

/// Ask the running window to raise itself, retrying while the first launch publishes its record.
fn raise_running(dir: &RuntimeDir) -> Result<(), LinkError> {
    raise_with(|| forward(dir), || std::thread::sleep(FORWARD_PAUSE))
}

/// Call *attempt* until it succeeds or the retry budget runs out, pausing between calls.
fn raise_with(
    mut attempt: impl FnMut() -> Result<(), LinkError>,
    mut pause: impl FnMut(),
) -> Result<(), LinkError> {
    let mut outcome = attempt();
    let mut tries = 1;
    while outcome.is_err() && should_retry(tries) {
        pause();
        outcome = attempt();
        tries += 1;
    }
    outcome
}

/// Return whether a launch that has tried *tries* times may try again.
fn should_retry(tries: u32) -> bool {
    tries <= FORWARD_RETRIES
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

/// Write one diagnostic line to the module log, or on stderr when the runtime directory is
/// unknown.
fn log(dir: Option<&Path>, level: &str, message: &str) {
    write_log(dir, &mut std::io::stderr(), &format!("{level}: {message}"));
}

/// Append *line* to the log under *dir*, or write it to *fallback* when no directory is known or
/// the log cannot be written.
fn write_log(dir: Option<&Path>, fallback: &mut impl Write, line: &str) {
    let logged = match dir {
        Some(dir) => append_line(&dir.join(LOG_NAME), line).is_ok(),
        None => false,
    };
    if !logged {
        let _ = writeln!(fallback, "{line}");
    }
}

/// Create or append *line* to *path*, owner-only where the platform has the notion.
fn append_line(path: &Path, line: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    writeln!(options.open(path)?, "{line}")
}

#[cfg(test)]
mod tests;
