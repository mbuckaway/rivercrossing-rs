// SPDX-License-Identifier: GPL-3.0-only

//! The launch-path smoke tests: the empty shell window and the live automation channel.
//!
//! EPIC-1's launch smoke and EPIC-10's control-channel smoke. Both spawn the real binary, so
//! they need a display (or `xvfb-run`) and never belong to the unit sweep.

use std::io::{self, BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use craft::automation::client::ControlClient;
use serde_json::{Value, json};

/// The `RIVERCROSSING_SMOKE_QUIT_AFTER_MS` value that makes the window quit by itself.
const QUIT_AFTER_MS: &str = "750";

/// The longest the empty-window smoke waits for the app's startup record.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(20);

/// The longest the test waits for the window to close and the process to exit.
const EXIT_TIMEOUT: Duration = Duration::from_secs(60);

/// The exit-wait poll interval.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The fixed 64-hex token the control smoke authenticates with; the child never generates one.
const CONTROL_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The stderr line the app prints once the control server listens.
const LISTENING_PREFIX: &str = "control server listening on ";

/// The longest the control smoke waits for the listening line.
const LISTEN_TIMEOUT: Duration = Duration::from_secs(10);

/// The longest the control smoke waits for the child to exit after `app_quit`.
const CONTROL_EXIT_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest the control smoke waits for the app to answer an access-tree request.
///
/// The listening line prints before the first pass, so a request sent too early can lose its
/// connection to the debug lock deadline or return an unsettled tree. The smoke polls for the
/// first settled tree instead of guessing how long the first frame takes.
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// A smoke step's result.
type SmokeResult = Result<(), Box<dyn std::error::Error>>;

/// Clear *dir* and recreate it, so no earlier run's record answers a readiness poll.
fn fresh_dir(dir: &Path) -> io::Result<()> {
    if let Err(error) = std::fs::remove_dir_all(dir)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    std::fs::create_dir_all(dir)
}

/// Spawn the built binary with the debug quit seam armed, a per-run config root and piped stderr.
fn spawn_smoke_process(root: &Path) -> io::Result<Child> {
    Command::new(env!("CARGO_BIN_EXE_RiverCrossing"))
        .env("RIVERCROSSING_SMOKE_QUIT_AFTER_MS", QUIT_AFTER_MS)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .stderr(Stdio::piped())
        .spawn()
}

/// Return whether any launch log under *dir* records the app's startup.
fn startup_recorded(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.extension().and_then(std::ffi::OsStr::to_str) == Some("ndjson")
            && std::fs::read_to_string(&path)
                .is_ok_and(|text| text.contains(r#""event":"startup""#))
    })
}

/// Wait until the app records its startup, failing when it exits or the deadline passes first.
fn wait_for_startup(dir: &Path, child: &mut Child) -> SmokeResult {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    loop {
        if startup_recorded(dir) {
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            return Err(format!(
                "the smoke process exited ({status}) before it wrote a startup record"
            )
            .into());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "the smoke process wrote no startup record within {} s",
                STARTUP_TIMEOUT.as_secs()
            )
            .into());
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Wait for the child to exit, polling `try_wait` until the timeout, and return its output.
fn wait_for_exit(mut child: Child) -> io::Result<std::process::Output> {
    let deadline = Instant::now() + EXIT_TIMEOUT;
    loop {
        if child.try_wait()?.is_some() {
            return child.wait_with_output();
        }
        assert!(
            Instant::now() < deadline,
            "the smoke process did not exit within {} s",
            EXIT_TIMEOUT.as_secs()
        );
        thread::sleep(POLL_INTERVAL);
    }
}

#[test]
fn open_and_quit_smoke() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a per-run config root, so the startup record lands under the workspace.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = workspace.join("target/control/open-quit");
    fresh_dir(&root)?;
    let mut child = spawn_smoke_process(&root)?;

    // Act: the startup record proves the window opened; the quit seam then ends the run.
    wait_for_startup(&root.join("config").join("RiverCrossing"), &mut child)?;
    let output = wait_for_exit(child)?;

    // Assert
    assert!(
        output.status.success(),
        "the smoke run must exit successfully, got {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("panicked at"),
        "stderr shows a panic:\n{stderr}"
    );
    assert!(
        !stderr.contains("Error:"),
        "stderr shows an error:\n{stderr}"
    );
    Ok(())
}

/// Spawn the built binary with the control channel armed and every environment fallback removed.
///
/// The working directory is the workspace root, so the screenshot write root is the repository's
/// own `target/control`.
fn spawn_control_process(workspace: &Path) -> io::Result<Child> {
    // Keep the smoke's settings, logs and database under the workspace, in fresh directories.
    std::fs::create_dir_all(workspace.join("target/control/config"))?;
    std::fs::create_dir_all(workspace.join("target/control/data"))?;
    Command::new(env!("CARGO_BIN_EXE_RiverCrossing"))
        .args(["--control", "0", "--control-token", CONTROL_TOKEN])
        .current_dir(workspace)
        .env("XDG_CONFIG_HOME", workspace.join("target/control/config"))
        .env("XDG_DATA_HOME", workspace.join("target/control/data"))
        .env_remove("RIVERCROSSING_SMOKE_QUIT_AFTER_MS")
        .env_remove("RIVERCROSSING_CONTROL_PORT")
        .env_remove("RIVERCROSSING_CONTROL_TOKEN")
        .env_remove("RIVERCROSSING_CONTROL_TOKEN_FILE")
        .stderr(Stdio::piped())
        .spawn()
}

/// A spawned control app whose child is killed and reaped if the smoke fails before it exits.
struct ControlProcess {
    child: Option<Child>,
}

impl ControlProcess {
    /// Spawn the control app in `workspace`.
    fn spawn(workspace: &Path) -> io::Result<Self> {
        spawn_control_process(workspace).map(|child| Self { child: Some(child) })
    }

    /// Take the piped stderr so a reader thread can drain it.
    fn take_stderr(&mut self) -> io::Result<ChildStderr> {
        self.child
            .as_mut()
            .and_then(|child| child.stderr.take())
            .ok_or_else(|| io::Error::other("the control process has no piped stderr"))
    }

    /// Wait for the child to exit, killing and reaping it when the timeout passes.
    fn wait_for_exit(mut self) -> io::Result<ExitStatus> {
        let Some(mut child) = self.child.take() else {
            return Err(io::Error::other("the control process was already reaped"));
        };
        let deadline = Instant::now() + CONTROL_EXIT_TIMEOUT;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                child.kill().ok();
                child.wait().ok();
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the control process did not exit after app_quit",
                ));
            }
            thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for ControlProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            child.kill().ok();
            child.wait().ok();
        }
    }
}

/// Drain the child's stderr on a reader thread, forwarding every line to the returned receiver and
/// appending it to *log* for a failing run's artifact.
fn spawn_stderr_reader(stderr: ChildStderr, log: &Path) -> Receiver<String> {
    let (lines, received) = mpsc::channel();
    let log = log.to_path_buf();
    thread::spawn(move || {
        let mut sink = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .ok();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(file) = sink.as_mut() {
                writeln!(file, "{line}").ok();
            }
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    received
}

/// Name the smoke step that failed.
fn step(name: &str, result: SmokeResult) -> SmokeResult {
    result.map_err(|error| format!("{name}: {error}").into())
}

/// Wait for the listening line and return the bound address it names.
fn wait_for_address(lines: &Receiver<String>) -> Result<SocketAddr, String> {
    let deadline = Instant::now() + LISTEN_TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let line = lines.recv_timeout(left).map_err(|_| {
            format!(
                "the app did not print `{LISTENING_PREFIX}<addr>` within {} s",
                LISTEN_TIMEOUT.as_secs()
            )
        })?;
        if let Some(address) = line
            .strip_prefix(LISTENING_PREFIX)
            .and_then(|rest| rest.trim().parse().ok())
        {
            return Ok(address);
        }
    }
}

/// Return the node array of a `ui.accessTree` result, or an empty slice when the shape is wrong.
fn tree_nodes(tree: &Value) -> &[Value] {
    tree.get("nodes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// Connect and wait until the app answers an access-tree request with a settled tree.
///
/// Each attempt uses a fresh connection, because a request that lands while the app is inside a
/// pass loses its connection. A non-empty tree proves that a pass has run, so this polls for
/// readiness instead of sleeping for a guessed settle time.
fn wait_for_ready_client(address: SocketAddr) -> Result<ControlClient, String> {
    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        let last = match ControlClient::connect(address, CONTROL_TOKEN) {
            Ok(mut client) => match client.call("ui.accessTree", json!({})) {
                Ok(tree) if !tree_nodes(&tree).is_empty() => return Ok(client),
                Ok(tree) => format!("the first access tree has no nodes: {tree}"),
                Err(error) => error,
            },
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(format!(
                "the app did not answer an access-tree request within {} s: {last}",
                READY_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Assert the settled root tree has a root and nodes.
fn assert_access_tree(client: &mut ControlClient) -> SmokeResult {
    let tree = client.call("ui.accessTree", json!({}))?;
    assert!(
        !tree_nodes(&tree).is_empty(),
        "the settled access tree has nodes: {tree}"
    );
    assert!(
        tree.get("root").is_some_and(|root| !root.is_null()),
        "the settled access tree has a root: {tree}"
    );
    Ok(())
}

/// Return whether any tree node's name or value equals *text*.
fn tree_mentions(tree: &Value, text: &str) -> bool {
    tree_nodes(tree).iter().any(|node| {
        node.get("name").and_then(Value::as_str) == Some(text)
            || node.get("value").and_then(Value::as_str) == Some(text)
    })
}

/// Assert `mi_new_ride` answers ok and the settled tree shows the setup dialog.
fn assert_command_opens_setup(client: &mut ControlClient) -> SmokeResult {
    let opened = client.call("ui.command", json!({"name": "mi_new_ride"}))?;
    assert_eq!(opened, json!({"ok": true}));
    let tree = client.call("ui.accessTree", json!({}))?;
    assert!(
        tree_mentions(&tree, "Ride Setup"),
        "the setup dialog is open: {tree}"
    );
    Ok(())
}

/// Assert a PNG lands under the control root and a parent escape is refused.
fn assert_screenshot(client: &mut ControlClient, workspace: &Path) -> SmokeResult {
    let shot = client.call("ui.screenshot", json!({"path": "smoke.png"}))?;
    assert!(
        shot.get("width")
            .and_then(Value::as_u64)
            .is_some_and(|width| width > 0),
        "the screenshot reply reports a width: {shot}"
    );
    let png = std::fs::read(workspace.join("target/control/smoke.png"))?;
    assert!(
        png.starts_with(b"\x89PNG\r\n\x1a\n"),
        "smoke.png is a PNG ({} bytes)",
        png.len()
    );

    let escaped = client.call("ui.screenshot", json!({"path": "../escape.png"}));
    let refusal = escaped
        .err()
        .ok_or("a parent-escape screenshot path is refused")?;
    assert!(
        refusal.contains("must stay inside the control directory"),
        "the refusal names the escape: {refusal}"
    );
    assert!(
        !workspace.join("target/escape.png").exists(),
        "no file is written outside the control root"
    );
    Ok(())
}

/// Assert `app_quit` replies and the process exits successfully.
fn assert_quit(client: &mut ControlClient, app: ControlProcess) -> SmokeResult {
    let bye = client.call("ui.command", json!({"name": "app_quit"}))?;
    assert_eq!(bye, json!({"bye": true}));
    let status = app.wait_for_exit()?;
    assert!(status.success(), "the control run exits 0, got {status:?}");
    Ok(())
}

#[test]
fn control_channel_smoke() -> SmokeResult {
    // Arrange: the real binary, the fixed token and the repository root as its working directory.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut app = ControlProcess::spawn(&workspace)?;
    let lines = spawn_stderr_reader(
        app.take_stderr()?,
        &workspace.join("target/control/control-smoke.log"),
    );
    let address = wait_for_address(&lines)?;
    let mut client = wait_for_ready_client(address)?;

    // Act and assert: the authorized sequence only. Every other window (console, exit confirm,
    // setup, rider editor, settings, results) and the resize seam have a Tier A semantic or golden
    // test, so this smoke stays on the four authorized channel operations.
    step("access tree", assert_access_tree(&mut client))?;
    step("new ride command", assert_command_opens_setup(&mut client))?;
    step("screenshot", assert_screenshot(&mut client, &workspace))?;
    step("app_quit", assert_quit(&mut client, app))
}
