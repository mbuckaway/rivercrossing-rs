// SPDX-License-Identifier: GPL-3.0-only

//! The `RiverCrossing` shell app and its eframe entry point.
//!
//! The app owns the state the views render, the one store thread, the sound player, the launch log
//! and the debug control channel. `logic` drives the native menu bar and the documented
//! accelerators, drains the store replies, persists a submitted ride, runs the queued commands,
//! answers the native dialogs and plays the queued cues; `frame_input` hands the
//! runtime the `ArtCraft` appearance the settings describe; `ui` renders
//! the menu bar (the in-window bar when no platform bar is installed), the console and the top
//! dialog.

use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use craft::dialogs::{FileDialog, Wake};
use craft::egui::{Context, Event, Ui, ViewportCommand};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::app::{ShellApp, run as run_shell};
use craft::ui::shell::embed::CloseDecision;
use craft::window::restore::Store;
use rivercrossing_ride::RideConfig;
use serde_json::json;
use time::OffsetDateTime;

use super::action::enable::RidePhase;
use super::action::spec::{CommandId, NativeDialog};
use super::automation::{self, Control, ControlConfig};
use super::help;
use super::logging::LaunchLog;
#[cfg(target_os = "macos")]
use super::macos;
use super::native::{self, NativeDialogs};
use super::native_menu::NativeBar;
use super::presenters::{publish_wordpress, simulator};
use super::publish_job::{self, PublishError, PublishOutcome, WordPressWriter};
use super::single_instance::{self, FocusSignal, Raise};
use super::sound::{SilentBackend, SoundPlayer};
use super::state::exports::{ExportKind, SimStart};
use super::state::{
    AppState, FILE_PICKER_UNAVAILABLE, LoadedRide, NativeTask, PendingNative, new_ride_seed,
};
use super::views;
use super::window::{self, APP_ID};
use super::worker::{StoreCommand, StoreReply, StoreWorker};

/// The per-launch file locations the app opens.
#[derive(Clone, Debug)]
pub struct AppPaths {
    /// The settings file, Python-schema compatible.
    pub settings: PathBuf,
    /// The `SQLite` database.
    pub db: PathBuf,
    /// The directory the launch log writes into.
    pub log_dir: PathBuf,
}

impl AppPaths {
    /// Return the current user's platform paths.
    #[must_use]
    pub fn defaults() -> Self {
        let settings = rivercrossing_store::default_settings_path();
        let log_dir = settings
            .parent()
            .map_or_else(PathBuf::new, std::path::Path::to_path_buf);
        Self {
            settings,
            db: rivercrossing_store::default_db_path(None),
            log_dir,
        }
    }

    /// Return explicit paths, for a headless host or a test.
    #[must_use]
    pub fn at(settings: PathBuf, db: PathBuf, log_dir: PathBuf) -> Self {
        Self {
            settings,
            db,
            log_dir,
        }
    }
}

/// One running publish attempt.
struct PublishJob {
    /// The attempt's one report.
    reports: Receiver<Result<PublishOutcome, PublishError>>,
    /// Set when the operator cancels.
    cancel: Arc<AtomicBool>,
    /// The worker thread, so a panic there is observed rather than skipped.
    handle: JoinHandle<()>,
}

/// One progress or finished report from the simulation thread.
enum SimReport {
    /// The completed fraction, 0.0..=1.0.
    Progress(f32),
    /// The finished ride, its outcome and the event count before the run.
    Done(Box<LoadedRide>, simulator::SimOutcome, usize),
}

/// One running simulation.
struct SimJob {
    /// The progress and final reports.
    reports: Receiver<SimReport>,
    /// The ride the worker hands back when it unwinds, so a failed run keeps it.
    returns: Receiver<Box<LoadedRide>>,
    /// Set when the operator cancels.
    cancel: Arc<AtomicBool>,
    /// The worker thread, so a panic there is observed rather than skipped.
    handle: JoinHandle<()>,
}

/// Hand the simulation's ride back if the run unwinds, so a panic loses no ride.
struct RideReturn {
    /// The ride while the worker runs.
    ride: Option<Box<LoadedRide>>,
    /// The channel the console reads it back from.
    to: mpsc::Sender<Box<LoadedRide>>,
}

impl Drop for RideReturn {
    fn drop(&mut self) {
        if let Some(ride) = self.ride.take() {
            let _ = self.to.send(ride);
        }
    }
}

/// The `RiverCrossing` app driven by the craft shell.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one independent launch or close flag; an enum for each would hide the state"
)]
pub struct RiverCrossingApp {
    /// The instant the app asks the root window to close; `None` keeps the window open.
    quit_after: Option<Instant>,
    /// The live automation channel, present in a debug build launched with `--control`.
    control: Option<Control>,
    /// The one-instance claim; `None` in a headless host and in a test.
    gate: Option<single_instance::Gate>,
    /// The wake path a second launch uses; `None` in a headless host and in a test.
    focus: Option<Arc<FocusSignal>>,
    /// Whether this session's compositor is Wayland.
    wayland: bool,
    /// Set by a focus signal: the next pass takes focus after the window is restored.
    raise_next: bool,
    /// The raise passes left while the viewport still reports the window minimized.
    raise_retries: u8,
    /// The state the views render.
    state: AppState,
    /// The one store thread, when the database opened.
    worker: Option<StoreWorker>,
    /// The console's cue player.
    sound: SoundPlayer,
    /// The browser that opens the user guide.
    browser: Box<dyn help::BrowserLauncher>,
    /// This launch's NDJSON log.
    log: Option<LaunchLog>,
    /// The native message boxes (R-85).
    native: NativeDialogs,
    /// The root window's platform menu bar; uninstalled off macOS and in a headless host.
    menubar: NativeBar,
    /// Set by a macOS close request: the next pass minimizes the window instead of quitting.
    minimize_next_frame: bool,
    /// Whether the operator confirmed the quit and the window may close.
    quit_confirmed: bool,
    /// The publish attempt running on its own thread.
    publish_job: Option<PublishJob>,
    /// The simulation running on its own thread.
    sim_job: Option<SimJob>,
}

impl fmt::Debug for RiverCrossingApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RiverCrossingApp")
            .field("quit_after", &self.quit_after)
            .field("control", &self.control.is_some())
            .field("gate", &self.gate.is_some())
            .field("focus", &self.focus.is_some())
            .field("wayland", &self.wayland)
            .field("raise_next", &self.raise_next)
            .field("raise_retries", &self.raise_retries)
            .field("state", &self.state)
            .field("worker", &self.worker.is_some())
            .field("sound_muted", &self.sound.is_muted())
            .field("browser", &self.browser)
            .field("log", &self.log.as_ref().map(LaunchLog::path))
            .field("native", &self.native)
            .field("menubar", &self.menubar.is_installed())
            .field("minimize_next_frame", &self.minimize_next_frame)
            .field("quit_confirmed", &self.quit_confirmed)
            .field("publish_job", &self.publish_job.is_some())
            .field("sim_job", &self.sim_job.is_some())
            .finish()
    }
}

impl RiverCrossingApp {
    /// Build the app over the current user's files and the default sound device.
    ///
    /// A `quit_after` duration becomes a deadline counted from now; a duration that overshoots the
    /// platform clock leaves no deadline, so the window stays open.
    #[must_use]
    pub fn new(quit_after: Option<Duration>, control: Option<Control>) -> Self {
        Self::build(
            quit_after,
            control,
            AppPaths::defaults(),
            SoundPlayer::with_default_backend(),
            NativeDialogs::new(Wake::none()),
        )
    }

    /// Build the running app over *ctx*'s repaint wake, with the native message boxes.
    #[must_use]
    pub fn new_with_context(
        ctx: &Context,
        quit_after: Option<Duration>,
        control: Option<Control>,
    ) -> Self {
        let repaint = ctx.clone();
        Self::build(
            quit_after,
            control,
            AppPaths::defaults(),
            SoundPlayer::with_default_backend(),
            NativeDialogs::new(Wake::new(move || repaint.request_repaint())),
        )
    }

    /// Build the app over explicit paths and the silent sound backend.
    ///
    /// A headless host or a snapshot test uses this; the console still renders, but a cue never
    /// opens an audio device.
    #[must_use]
    pub fn headless(
        quit_after: Option<Duration>,
        control: Option<Control>,
        paths: AppPaths,
    ) -> Self {
        Self::build(
            quit_after,
            control,
            paths,
            SoundPlayer::new(Box::new(SilentBackend)),
            NativeDialogs::headless(Wake::none()),
        )
    }

    /// Build the app over *paths* and *sound*.
    #[expect(
        clippy::too_many_arguments,
        reason = "the launch seams: the quit deadline, the control channel, the file paths, the player and the native dialogs"
    )]
    fn build(
        quit_after: Option<Duration>,
        control: Option<Control>,
        paths: AppPaths,
        sound: SoundPlayer,
        native: NativeDialogs,
    ) -> Self {
        let (settings, warnings) = rivercrossing_store::load_settings(&paths.settings);
        let verbose = settings.verbose_logging;
        // The launch log opens first, so every later warning rides it rather than a bare stderr.
        let (log, log_warnings) =
            LaunchLog::open(&paths.log_dir, verbose, OffsetDateTime::now_utc());
        let mut app = Self {
            quit_after: quit_after.and_then(|after| Instant::now().checked_add(after)),
            control,
            gate: None,
            focus: None,
            wayland: single_instance::on_wayland(),
            raise_next: false,
            raise_retries: 0,
            state: AppState::new(settings, paths.settings),
            worker: None,
            sound,
            browser: Box::new(help::SystemLauncher),
            log: Some(log),
            native,
            menubar: NativeBar::default(),
            minimize_next_frame: false,
            quit_confirmed: false,
            publish_job: None,
            sim_job: None,
        };
        app.sound.set_muted(!app.state.settings.sound_on);
        for warning in warnings.iter().chain(&log_warnings) {
            app.report(warning);
        }
        app.event("startup", json!({ "app_id": APP_ID }));
        match StoreWorker::start(paths.db) {
            Ok(worker) => {
                worker.send(StoreCommand::PreviousSession);
                worker.send(StoreCommand::Rides);
                app.worker = Some(worker);
                app.state.startup_backup();
            }
            Err(error) => {
                let message = error.to_string();
                app.state.note(message.clone());
                app.event("store-error", json!({ "message": message }));
                app.report(&format!("the database did not open: {error}"));
            }
        }
        app
    }

    /// Execute one automation command, as `ui.command` does without the control channel.
    ///
    /// # Errors
    ///
    /// Return the automation message for an unknown, gated or unbuilt command.
    pub fn command(&mut self, name: &str) -> Result<serde_json::Value, String> {
        automation::command(&mut self.state, name)
    }

    /// Load one ride from *path*'s database into the state, synchronously.
    ///
    /// A headless host and the snapshot tests seed a fixture ride this way; the running app loads
    /// rides through the store worker instead.
    ///
    /// # Errors
    ///
    /// Return the store's failure when the database, the ride or its roster cannot be read.
    pub fn load_ride_from(
        &mut self,
        path: &Path,
        ride_id: i64,
    ) -> Result<(), rivercrossing_store::StoreError> {
        let store = rivercrossing_store::Store::open(path)?;
        let engine = store.load_engine(ride_id)?;
        let roster = store.roster_for(ride_id)?;
        let config = engine.config().clone();
        let mut ride = LoadedRide {
            ride_id,
            config,
            roster,
            engine,
        };
        ride.roster.set_status(ride.engine.state());
        self.state.ride = Some(ride);
        self.state.audit_row_count = 0;
        self.state.refresh_models();
        Ok(())
    }

    /// Answer every save picker with *paths* (tests).
    #[cfg(test)]
    pub(crate) fn answer_file_pickers_with(&mut self, paths: Vec<PathBuf>) {
        self.native.set_override(Some(Box::new(move |_request| {
            craft::dialogs::Answer::Paths(paths.clone())
        })));
    }

    /// Open the user guide through *launcher* (tests).
    #[cfg(test)]
    pub(crate) fn set_browser(&mut self, launcher: Box<dyn help::BrowserLauncher>) {
        self.browser = launcher;
    }

    /// Export the open ride's roster as CSV.
    ///
    /// The File ▸ Export Riders CSV command raises the OS save picker; a headless host and the
    /// snapshot tests call this directly.
    ///
    /// # Errors
    ///
    /// Return the no-ride refusal and the CSV crate's refusal.
    pub fn export_csv(&mut self, path: &Path) -> Result<(), String> {
        self.state.export_csv(path)
    }

    /// Preview *path* and open the CSV preview dialog.
    ///
    /// The File ▸ Import Riders CSV command raises the OS open picker; a headless host and the
    /// snapshot tests call this directly.
    ///
    /// # Errors
    ///
    /// Return the CSV reader's refusal.
    pub fn open_csv_preview(&mut self, path: &Path) -> Result<(), String> {
        self.state.preview_csv(path)
    }

    /// Open the ride library with *rows* (a headless host and the snapshot tests).
    pub fn show_library(&mut self, rows: Vec<rivercrossing_store::RideRow>) {
        self.state.set_library_rows(rows);
        self.state.open_library();
    }

    /// Open the typed delete confirmation for *row* (a headless host and the snapshot tests).
    pub fn show_delete_ride(&mut self, row: rivercrossing_store::RideRow) {
        self.state.set_library_rows(vec![row]);
        self.state.library.selected = Some(0);
        let _ = self.state.delete_library_selected();
    }

    /// Open the audit viewer with *rows* (a headless host and the snapshot tests).
    pub fn show_audit(&mut self, rows: Vec<rivercrossing_store::AuditRow>) {
        self.state.open_audit();
        self.state.set_audit_rows(rows);
    }

    /// Open the publish form (a headless host and the snapshot tests).
    pub fn show_publish(&mut self) {
        self.state.open_publish();
    }

    /// Open the resume prompt on a pinned previous session (a headless host and the snapshot tests).
    pub fn show_resume(&mut self) {
        let Some(ride) = self.state.ride.as_ref() else {
            return;
        };
        let row = rivercrossing_store::RideRow {
            id: ride.ride_id,
            name: ride.config.name.clone(),
            event_date: ride.config.event_date,
            status: ride.engine.state(),
            entries: u32::try_from(ride.roster.entries().len()).unwrap_or(0),
        };
        let session = rivercrossing_store::PreviousSession {
            state: rivercrossing_store::SessionState::RunningAtExit,
            ride_id: Some(ride.ride_id),
            ended_at: Some(time::OffsetDateTime::UNIX_EPOCH),
        };
        self.state.set_library_rows(vec![row]);
        self.state.previous_session = Some(session);
        self.state.reconcile_launch();
    }

    /// Open the blocked-start dialog through the console's own start gate.
    pub fn show_start_blocked(&mut self) {
        self.state.start_ride();
    }

    /// Open the feature-unavailable dialog with *message* (a headless host and the snapshot tests).
    pub fn show_feature_unavailable(&mut self, message: &str) {
        self.state.open_unavailable(message);
    }

    /// Open the rider editor's Add form.
    pub fn show_add_rider(&mut self) {
        self.state.open_rider_editor();
        self.state.open_add_rider();
    }

    /// Open the team editor's Add form.
    pub fn show_add_team(&mut self) {
        self.state.open_team_editor();
        self.state.open_add_team();
    }

    /// Open the set-start dialog on the open ride.
    pub fn show_set_start(&mut self) {
        self.state.open_set_start();
    }

    /// Open the add-crossing form.
    pub fn show_edit_crossing(&mut self) {
        self.state.open_add_crossing();
    }

    /// Open the manual-deal form.
    pub fn show_manual_deal(&mut self) {
        self.state.open_manual_deal();
    }

    /// Open the DNF form.
    pub fn show_dnf(&mut self) {
        self.state.open_dnf();
    }

    /// Open the void-card form on the open crossing.
    pub fn show_void_card(&mut self) {
        self.state.open_void_card();
    }

    /// Open the plate prompt on the open crossing.
    pub fn show_crossing_number(&mut self) {
        self.state.open_crossing_number();
    }

    /// Open the publish progress window in its running state for *url*.
    ///
    /// The review harness supplies the site it wants the window to name, so production holds no
    /// placeholder address.
    pub fn show_publish_running(&mut self, url: &str) {
        format!("Publishing to {url}…").clone_into(&mut self.state.publish_status);
        let _ = self.state.dialogs.open("publish_running_dlg", None);
    }

    /// Open the simulation progress window in its running state at *progress*.
    ///
    /// The review harness supplies the fraction it wants the window to show, so production holds no
    /// placeholder reading.
    pub fn show_sim_running(&mut self, progress: f32) {
        "Simulating…".clone_into(&mut self.state.sim_status);
        self.state.sim_progress = progress;
        let _ = self.state.dialogs.open("sim_running_dlg", None);
    }

    /// Open the first crossing's detail (a headless host and the snapshot tests).
    pub fn open_first_crossing_detail(&mut self) -> bool {
        let Some((entry, seq)) = self.state.ride.as_ref().and_then(|ride| {
            ride.engine
                .crossings()
                .first()
                .map(|crossing| (crossing.entry_id.clone(), crossing.seq))
        }) else {
            return false;
        };
        self.state.open_crossing_detail(&entry, seq);
        true
    }

    /// Queue the hourly backup check now (a headless host and the snapshot tests).
    pub fn backup_now(&mut self) {
        self.state.queue_backup();
    }

    /// Write one field on the top dialog, as `ui.set` does.
    ///
    /// # Errors
    ///
    /// Return the automation message when no dialog is open or it does not declare the field.
    pub fn set_dialog_field(&mut self, field: &str, value: &str) -> Result<(), String> {
        automation::set(&mut self.state, &json!({ "field": field, "value": value }))
            .map(|_reply| ())
    }

    /// Answer the native dialogs in-app (the control channel's host).
    pub fn set_native_unavailable(&mut self) {
        self.native.set_unavailable();
    }

    /// Ask the native message box for the pending confirmation.
    fn raise_native_dialogs(&mut self) {
        if self.state.native_in_app {
            // The host cannot show native dialogs; the in-app modal owns the pending task.
            return;
        }
        let Some(pending) = self.state.pending_native.take() else {
            return;
        };
        let message = self.state.native_message(&pending);
        self.event(
            "native-dialog",
            json!({ "kind": pending.dialog.as_str(), "task": pending.then.as_str() }),
        );
        self.native.ask(&pending, &message);
    }

    /// Apply the native answers: a confirm runs the task, an unavailable host restores the in-app
    /// modal, a save picker queues its export, and a cancel runs nothing.
    fn answer_native_dialogs(&mut self) {
        for (pending, answer) in self.native.answers() {
            if let (NativeTask::ChooseLogo, craft::dialogs::Answer::Paths(paths)) =
                (&pending.then, &answer)
            {
                // The picker's answer is the form's logo path; there is nothing else to raise.
                self.state.setup_logo = paths
                    .first()
                    .map_or_else(String::new, |path| path.to_string_lossy().into_owned());
                continue;
            }
            match (&pending.then, &answer) {
                (NativeTask::ChooseCsv, craft::dialogs::Answer::Paths(paths)) => {
                    self.pick_csv(paths);
                }
                (NativeTask::ExportRosterCsv, craft::dialogs::Answer::Paths(paths)) => {
                    self.pick_roster(paths);
                }
                (NativeTask::ExportFile { kind }, craft::dialogs::Answer::Paths(paths)) => {
                    self.pick_export(*kind, paths);
                }
                (
                    NativeTask::ChooseLogo
                    | NativeTask::ChooseCsv
                    | NativeTask::ExportFile { .. }
                    | NativeTask::ExportRosterCsv,
                    craft::dialogs::Answer::Unavailable(reason),
                ) => {
                    self.event("native-unavailable", json!({ "reason": reason }));
                    self.state.note(FILE_PICKER_UNAVAILABLE);
                }
                (_, craft::dialogs::Answer::Unavailable(reason)) => {
                    self.restore_in_app(pending, reason);
                }
                _ => {
                    self.run_accepted(&pending, &answer);
                }
            }
        }
    }

    /// Restore a native box as the in-app modal after an unavailable host.
    fn restore_in_app(&mut self, pending: PendingNative, reason: &str) {
        self.event("native-unavailable", json!({ "reason": reason }));
        self.state.pending_native = Some(pending);
        self.state.native_in_app = true;
    }

    /// Run the task that *answer* accepts, when it accepts one.
    fn run_accepted(&mut self, pending: &PendingNative, answer: &craft::dialogs::Answer) {
        if let Some(task) = native::accepted_task(pending, answer) {
            self.run_outgoing_task(task);
        }
    }

    /// Queue the picked export, when the picker returned a path.
    fn pick_export(&mut self, kind: ExportKind, paths: &[PathBuf]) {
        if let Some(path) = paths.first() {
            self.queue_picked_export(kind, path);
        }
    }

    /// Queue *kind*'s export to the picked *path*, noting a composition refusal.
    fn queue_picked_export(&mut self, kind: ExportKind, path: &Path) {
        if let Err(message) = self.state.queue_export(kind, path) {
            self.state.note(message);
        }
        self.event("export-chosen", json!({ "kind": kind.as_str() }));
        self.detail("export-queued", json!({ "kind": kind.as_str() }));
    }

    /// Run a confirmed task, including the publish outcomes the app itself owns.
    fn run_outgoing_task(&mut self, task: NativeTask) {
        match task {
            NativeTask::OpenPublished { link } => {
                self.open_target(&link);
            }
            NativeTask::RetryPublish => {
                if let Err(message) = self.state.retry_publish() {
                    self.state.note(message);
                }
            }
            other => self.state.run_native_task(other),
        }
    }

    /// Record a finished backup: the path goes to the log, and only a backup the operator asked
    /// for earns a notice. The status bar belongs to the ride, and it names no directory.
    fn backup_reply(&mut self, path: &Path) {
        self.event("backup", json!({ "path": path.display().to_string() }));
        if self.state.take_backup_announcement() {
            self.state.note(BACKUP_WRITTEN);
        }
    }

    /// Open *target* with the platform's handler, posting a notice when it cannot.
    fn open_target(&mut self, target: &str) {
        if let Some(notice) =
            open_notice(target, &|value| craft::platform::open::open_external(value))
        {
            self.state.note(notice);
        }
    }

    /// Append one lifecycle record to the launch log.
    fn event(&mut self, name: &str, fields: serde_json::Value) {
        if let Some(log) = self.log.as_mut() {
            log.event(name, fields);
        }
    }

    /// Append one operator trace record to the launch log, when verbose logging is on.
    fn detail(&mut self, name: &str, fields: serde_json::Value) {
        if let Some(log) = self.log.as_mut() {
            log.detail(name, fields);
        }
    }

    /// Record one launch warning in the launch log, the app's one diagnostics sink.
    fn report(&mut self, message: &str) {
        if let Some(log) = self.log.as_mut() {
            log.event("warning", json!({ "message": message }));
        }
    }

    /// Drain the store thread's replies into the state.
    fn drain_worker(&mut self) {
        let replies = self
            .worker
            .as_ref()
            .map(StoreWorker::drain)
            .unwrap_or_default();
        for reply in replies {
            self.apply_reply(reply);
        }
    }

    /// Drain the state's dispatched action ids and dialog transitions into the verbose trace.
    ///
    /// The log writes each line only when verbose logging is on, so this is cheap when it is off.
    /// The setting is re-read here, so the Settings checkbox takes effect on the next pass.
    fn drain_traces(&mut self) {
        if let Some(log) = self.log.as_mut() {
            log.set_verbose(self.state.settings.verbose_logging);
        }
        for id in self.state.take_dispatched_actions() {
            self.detail("action", json!({ "id": id }));
        }
        for transition in self.state.take_dialog_transitions() {
            let name = if transition.opened {
                "dialog-open"
            } else {
                "dialog-close"
            };
            self.detail(name, json!({ "dialog": transition.id }));
        }
    }

    /// Apply one store reply to the state.
    fn apply_reply(&mut self, reply: Result<StoreReply, rivercrossing_store::StoreError>) {
        self.detail("store-reply", json!({ "kind": reply_kind(&reply) }));
        match reply {
            Ok(reply @ StoreReply::Ride { .. }) => self.apply_ride_reply(reply),
            Ok(StoreReply::RideCreated(id)) => {
                self.event("ride-created", json!({ "ride_id": id }));
                self.request_load(id);
            }
            Ok(StoreReply::RideUpdated { id, config }) => self.apply_ride_update(id, config),
            Ok(StoreReply::PreviousSession(session)) => {
                self.event(
                    "previous-session",
                    json!({
                        "state": session.state.as_str(),
                        "ride_id": session.ride_id,
                    }),
                );
                self.state.apply_previous_session(session);
            }
            Ok(StoreReply::Rides(rows)) => {
                let count = rows.len();
                self.event("rides", json!({ "count": count }));
                self.state.set_library_rows(rows);
                self.state.reconcile_launch();
            }
            Ok(StoreReply::RideDeleted { id }) => {
                self.library_changed(("ride-deleted", "Ride deleted"), id);
            }
            Ok(StoreReply::RideDuplicated(id)) => {
                self.library_changed(("ride-duplicated", "Ride duplicated"), id);
            }
            Ok(StoreReply::AuditRows(rows)) => self.apply_audit_rows(rows),
            Ok(StoreReply::Backup(path)) => self.backup_reply(&path),
            Ok(StoreReply::Exported { kind, path }) => {
                self.event(
                    "export",
                    json!({ "kind": kind.as_str(), "path": path.display().to_string() }),
                );
                self.state.record_export(kind, &path);
            }
            Ok(StoreReply::ExportFailed { kind, message }) => {
                self.event(
                    "export-failed",
                    json!({ "kind": kind.as_str(), "message": message }),
                );
                self.state.note(message);
            }
            Err(error) => self.apply_store_error(&error.to_string()),
        }
    }

    /// Post a store failure as the notice and the log event.
    fn apply_store_error(&mut self, message: &str) {
        self.state.note(message.to_owned());
        self.event("store-error", json!({ "message": message }));
    }

    /// Report a library change and ask the store for the fresh rows.
    fn library_changed(&mut self, change: (&str, &str), id: i64) {
        let (event, note) = change;
        self.event(event, json!({ "ride_id": id }));
        self.state.note(note);
        self.send_store(StoreCommand::Rides);
    }

    /// Apply an edited setup to the open ride, leaving its shoe, roster and event log alone.
    ///
    /// The dialog closes only once the store confirms the write, so a refused edit keeps the
    /// operator's values on screen.
    fn apply_ride_update(&mut self, id: i64, config: RideConfig) {
        match self.update_open_engine(id, config) {
            Some(Ok(())) => {
                self.state.note(RIDE_UPDATED);
                self.state.close_setup_dialog();
            }
            Some(Err(message)) => self.state.note(message),
            None => {}
        }
        self.event("ride-updated", json!({ "ride_id": id }));
    }

    /// Replace the open ride's setup when it is *id*; return `None` for another ride.
    fn update_open_engine(&mut self, id: i64, config: RideConfig) -> Option<Result<(), String>> {
        let ride = self.state.ride.as_mut()?;
        if ride.ride_id != id {
            return None;
        }
        match ride.engine.update_config(config.clone()) {
            Ok(()) => {
                ride.config = config;
                ride.roster.set_status(ride.engine.state());
                Some(Ok(()))
            }
            Err(error) => Some(Err(error.to_string())),
        }
    }

    /// Load the ride a store reply carries, and point the store at it.
    fn apply_ride_reply(&mut self, reply: StoreReply) {
        let StoreReply::Ride {
            id: ride_id,
            config,
            roster,
            engine,
            audit_row_count,
        } = reply
        else {
            return;
        };
        let mut ride = LoadedRide {
            ride_id,
            config,
            roster: *roster,
            engine: *engine,
        };
        ride.roster.set_status(ride.engine.state());
        self.event("ride-loaded", json!({ "ride_id": ride_id }));
        self.state.ride = Some(ride);
        self.state.audit_row_count = audit_row_count;
        self.state.refresh_models();
        self.send_store(StoreCommand::SetActiveRide { id: ride_id });
    }

    /// Show one ride's audit rows and refresh the §15 row count.
    fn apply_audit_rows(&mut self, rows: Vec<rivercrossing_store::AuditRow>) {
        self.state.audit_row_count = rows.len();
        self.state.set_audit_rows(rows);
    }

    /// Send one command to the store thread, when it is running.
    fn send_store(&self, command: StoreCommand) {
        if let Some(worker) = &self.worker {
            worker.send(command);
        }
    }

    /// Ask the store thread to rebuild *id*.
    fn request_load(&self, id: i64) {
        self.send_store(StoreCommand::LoadRide { id });
    }

    /// Persist the ride setup the operator submitted, and ask for its rebuild.
    fn start_pending_create(&mut self) {
        let Some(config) = self.state.pending_create.take() else {
            return;
        };
        let seed = new_ride_seed();
        self.event("create-ride", json!({ "name": config.name, "seed": seed }));
        if let Some(worker) = &self.worker {
            worker.send(StoreCommand::CreateRide {
                config,
                seed: Some(seed),
            });
        }
    }

    /// Run the command an action queued.
    fn run_pending_command(&mut self) {
        let Some(command) = self.state.pending_command.take() else {
            return;
        };
        self.event("command", json!({ "command": command.as_str() }));
        match command {
            CommandId::StartRide => self.state.start_ride(),
            CommandId::StopRide => self.state.stop_ride(),
            CommandId::UndoCrossing => self.state.undo_crossing(),
            CommandId::FinishRide => self.state.finish_ride(),
            CommandId::ReopenRide => self.state.reopen_ride(),
            CommandId::BackupNow => self.state.queue_backup(),
            CommandId::ClearRide => self.state.clear_ride(),
            CommandId::AppQuit => self.state.confirm_quit(),
            CommandId::ExportHtml
            | CommandId::ExportPdf
            | CommandId::ExportPoster
            | CommandId::ExportPosterHtml
            | CommandId::ExportCsv => {
                if let Some(kind) = ExportKind::from_command(command) {
                    self.raise_export_picker(kind);
                }
            }
            // The roster CSV writes through the same save picker the results exports use.
            CommandId::ExportRosterCsv => self.raise_roster_picker(),
            CommandId::PreviewHtml => self.preview(ExportKind::Html),
            CommandId::PreviewPosterHtml => self.preview(ExportKind::PosterHtml),
            CommandId::PreviewPdf => self.preview(ExportKind::Pdf),
            CommandId::OpenUserGuide => self.open_user_guide(),
            CommandId::DuplicateRide => self.state.duplicate_open_ride(),
        }
    }

    /// Write the bundled guide beside the settings file and open it in the browser.
    ///
    /// The settings file lives in the per-user config directory, so the guide lands at
    /// `config_dir_for(...)/user-guide.html` and opens with the platform handler.
    fn open_user_guide(&mut self) {
        let directory = self
            .state
            .settings_path
            .parent()
            .map_or_else(PathBuf::new, Path::to_path_buf);
        match help::write_user_guide(&directory) {
            Ok(path) => self.launch_guide(&path),
            Err(error) => self.state.note(error.to_string()),
        }
    }

    /// Open *path*, posting the launcher's message when it cannot start.
    fn launch_guide(&mut self, path: &Path) {
        if let Err(message) = self.browser.open(path) {
            self.state
                .note(format!("cannot open the user guide: {message}"));
        }
    }

    /// Ask the save picker where to write *kind*.
    fn raise_export_picker(&mut self, kind: ExportKind) {
        let pending = PendingNative {
            dialog: NativeDialog::Confirm,
            then: NativeTask::ExportFile { kind },
        };
        let dialog = FileDialog::save()
            .title("Save export")
            .filter(kind.extension().to_uppercase(), &[kind.extension()])
            .file_name(self.state.export_file_name(kind));
        self.event("export-picker", json!({ "kind": kind.as_str() }));
        self.native.ask_file(&pending, dialog);
    }

    /// Raise the platform's open picker for the organizer logo.
    fn choose_logo(&mut self) {
        let pending = PendingNative {
            dialog: NativeDialog::Confirm,
            then: NativeTask::ChooseLogo,
        };
        let dialog = FileDialog::open()
            .title("Choose the organizer logo")
            .filter("PNG", &["png"]);
        self.event("logo-picker", json!({}));
        self.native.ask_file(&pending, dialog);
    }

    /// Raise the platform's open picker for the riders CSV.
    fn choose_csv(&mut self) {
        let pending = PendingNative {
            dialog: NativeDialog::Confirm,
            then: NativeTask::ChooseCsv,
        };
        let dialog = FileDialog::open()
            .title("Import Riders CSV")
            .filter("CSV", &["csv"]);
        self.event("csv-picker", json!({}));
        self.native.ask_file(&pending, dialog);
    }

    /// Raise the platform's save picker for the roster CSV.
    fn raise_roster_picker(&mut self) {
        let pending = PendingNative {
            dialog: NativeDialog::Confirm,
            then: NativeTask::ExportRosterCsv,
        };
        let file_name = roster_file_name(
            self.state
                .ride
                .as_ref()
                .map(|ride| ride.config.name.as_str()),
        );
        let dialog = FileDialog::save()
            .title("Save roster CSV")
            .filter("CSV", &["csv"])
            .file_name(file_name);
        self.event("roster-picker", json!({}));
        self.native.ask_file(&pending, dialog);
    }

    /// Preview the picked riders CSV and open the preview dialog.
    fn pick_csv(&mut self, paths: &[PathBuf]) {
        let Some(path) = paths.first() else {
            return;
        };
        if let Err(message) = self.open_csv_preview(path) {
            self.state.note(message);
        }
    }

    /// Write the picked roster CSV, posting the writer's refusal when it cannot.
    fn pick_roster(&mut self, paths: &[PathBuf]) {
        let Some(path) = paths.first() else {
            return;
        };
        if let Err(message) = self.export_csv(path) {
            self.state.note(message);
        }
        self.event("roster-export", json!({}));
    }

    /// Open the last file that *kind* wrote, or post why it cannot.
    fn preview(&mut self, kind: ExportKind) {
        match self.state.preview_target(kind) {
            Ok(path) => self.open_target(&path.to_string_lossy()),
            Err(message) => self.state.note(message),
        }
    }

    /// Start the publish a confirmed form queued, on its own thread.
    fn start_pending_publish(&mut self) {
        let Some(start) = self.state.pending_publish.take() else {
            return;
        };
        if self.publish_job.is_some() {
            self.state.pending_publish = Some(start);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let thread_cancel = Arc::clone(&cancel);
        let (sender, reports) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("rivercrossing-publish".to_owned())
            .spawn(move || {
                let writer = WordPressWriter;
                let report = publish_job::run_publish(&writer, &start, &|| {
                    thread_cancel.load(Ordering::Relaxed)
                });
                let _ = sender.send(report);
            });
        let Ok(handle) = spawned else {
            self.state.note("the publish thread could not start");
            let _ = self.state.dialogs.cancel();
            return;
        };
        self.event("publish-started", json!({}));
        self.detail("publish-start", json!({}));
        self.publish_job = Some(PublishJob {
            reports,
            cancel,
            handle,
        });
    }

    /// Apply the publish thread's report: close the window and raise the native outcome.
    fn drain_publish(&mut self) {
        let Some(job) = self.publish_job.as_ref() else {
            return;
        };
        let finished = job.handle.is_finished();
        let Some(report) = job.reports.try_iter().last() else {
            if finished {
                // The worker ended without its one report, so it panicked: never leave the
                // progress dialog up with an inert Cancel.
                self.publish_job = None;
                let _ = self.state.dialogs.cancel();
                self.state.note("the publish stopped unexpectedly");
            }
            return;
        };
        self.publish_job = None;
        let _ = self.state.dialogs.cancel();
        match report {
            Ok(PublishOutcome::Published(page)) => {
                self.event(
                    "publish",
                    json!({ "link": page.link, "created": page.created }),
                );
                self.detail("publish-done", json!({ "created": page.created }));
                self.state.publish_form = None;
                self.state.raise_native(
                    NativeDialog::Confirm,
                    NativeTask::OpenPublished { link: page.link },
                );
            }
            Ok(PublishOutcome::Cancelled) => {
                self.event("publish", json!({ "cancelled": true }));
                self.detail("publish-cancelled", json!({}));
                self.state.note("Publish cancelled");
            }
            Err(error) => {
                let message = error.to_string();
                self.event("publish", json!({ "error": message }));
                self.detail("publish-failed", json!({ "message": message }));
                self.state.note(message);
                self.state
                    .raise_native(NativeDialog::Confirm, NativeTask::RetryPublish);
            }
        }
    }

    /// Start the simulation a confirmed form queued, on its own thread.
    fn start_pending_sim(&mut self) {
        let Some(start) = self.state.pending_sim.take() else {
            return;
        };
        if self.sim_job.is_some() {
            self.state.pending_sim = Some(start);
            return;
        }
        if self.state.ride.is_none() {
            self.state.note("Open a ride first");
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let thread_cancel = Arc::clone(&cancel);
        let (sender, reports) = mpsc::channel();
        let (return_sender, returns) = mpsc::channel::<Box<LoadedRide>>();
        let (ride_sender, ride_receiver) = mpsc::channel::<Box<LoadedRide>>();
        let spawned = std::thread::Builder::new()
            .name("rivercrossing-sim".to_owned())
            .spawn(move || {
                run_sim_worker(SimWorker {
                    ride_receiver,
                    start,
                    sender,
                    return_sender,
                    thread_cancel,
                });
            });
        let Ok(handle) = spawned else {
            self.state.note("the simulation thread could not start");
            let _ = self.state.dialogs.cancel();
            return;
        };
        // The ride moves to the waiting worker only now that the thread exists, so a refused
        // spawn leaves the operator's ride open.
        let Some(ride) = self.state.ride.take() else {
            let _ = self.state.dialogs.cancel();
            return;
        };
        let _ = ride_sender.send(Box::new(ride));
        self.event("simulation-started", json!({}));
        self.detail("sim-start", json!({}));
        self.sim_job = Some(SimJob {
            reports,
            returns,
            cancel,
            handle,
        });
    }

    /// Apply the simulation thread's progress and final report.
    fn drain_sim(&mut self) {
        let Some(job) = self.sim_job.as_ref() else {
            return;
        };
        let mut finished = None;
        for report in job.reports.try_iter() {
            match report {
                SimReport::Progress(fraction) => self.state.set_sim_progress(fraction),
                SimReport::Done(ride, outcome, pre_events) => {
                    finished = Some((ride, outcome, pre_events));
                }
            }
        }
        if let Some((ride, outcome, pre_events)) = finished {
            self.sim_job = None;
            self.event("simulation", json!({ "recorded": outcome.recorded }));
            self.detail("sim-done", json!({ "recorded": outcome.recorded }));
            self.state.finish_simulation(*ride, outcome, pre_events);
            return;
        }
        if !job.handle.is_finished() {
            return;
        }
        // The worker ended without its final report, so it panicked. Take back the ride its
        // return guard handed over and close the progress dialog instead of leaving it inert.
        let recovered = self
            .sim_job
            .take()
            .and_then(|job| job.returns.try_iter().last());
        if let Some(ride) = recovered {
            self.state.ride = Some(*ride);
        }
        let _ = self.state.dialogs.cancel();
        self.state.note("the simulation stopped unexpectedly");
    }

    /// Pass the in-app cancel requests to the running jobs.
    fn sync_cancel_flags(&mut self) {
        if std::mem::take(&mut self.state.publish_cancel)
            && let Some(job) = self.publish_job.as_ref()
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if std::mem::take(&mut self.state.sim_cancel)
            && let Some(job) = self.sim_job.as_ref()
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Send the store commands that the views queued.
    fn drain_pending_store(&mut self) {
        let commands = std::mem::take(&mut self.state.pending_store);
        if let Some(worker) = &self.worker {
            if let Some(job) = self.state.pending_export.take() {
                worker.send(StoreCommand::Export(Box::new(job)));
            }
            for command in commands {
                worker.send(command);
            }
        }
    }

    /// Play the cues the console queued.
    fn play_pending_cues(&mut self) {
        let cues = std::mem::take(&mut self.state.pending_cues);
        self.sound.set_muted(!self.state.settings.sound_on);
        for cue in cues {
            if self.sound.play(cue).is_some() {
                self.event("cue", json!({ "cue": cue.as_str() }));
            }
        }
    }

    /// Close the window at the quit deadline, or ask for a frame at it.
    fn quit_deadline(&self, ctx: &Context) {
        let Some(deadline) = self.quit_after else {
            return;
        };
        let now = Instant::now();
        if now >= deadline {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            ctx.request_repaint_after(deadline - now);
        }
    }

    /// Take the raise this pass owes: restore the window, then focus it.
    ///
    /// A raise takes two passes, because restoring the window is asynchronous and `Focus` does
    /// nothing while the window is still minimized. The signal pass restores the window; the next
    /// pass focuses it (or asks for attention on Wayland, whose compositor ignores focus requests).
    fn raise_window(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.raise_next) {
            for step in Raise::plan(self.wayland) {
                ctx.send_viewport_cmd(step.command());
            }
            // A viewport that still reports minimized drops the focus command. Keep the raise armed
            // for a bounded number of further passes rather than clearing it for good.
            if viewport_minimized(ctx) && self.raise_retries > 0 {
                self.raise_retries -= 1;
                self.raise_next = true;
                ctx.request_repaint();
            }
        }
        if self
            .focus
            .as_ref()
            .is_some_and(|signal| signal.take_pending())
        {
            self.raise_retries = RAISE_EXTRA_PASSES;
            self.raise_next = true;
            ctx.send_viewport_cmd(Raise::Unminimize.command());
            // Restoring the window completes on the platform thread; ask for the pass that focuses.
            ctx.request_repaint();
        }
    }
}

impl Drop for RiverCrossingApp {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take()
            && let Err(error) = worker.shutdown()
        {
            self.report(&format!("the database did not close cleanly: {error}"));
        }
        if let Some(gate) = self.gate.take()
            && let Err(error) = gate.shutdown()
        {
            self.report(&format!(
                "the single-instance server did not stop cleanly: {error}"
            ));
        }
    }
}

impl ShellApp for RiverCrossingApp {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(super::appearance::root_env(&self.state.settings))
    }

    fn ui(&mut self, ui: &mut Ui) {
        // The in-window bar is the fallback: a platform menu bar replaces it where one is
        // installed (macOS). It renders in the console shell's title bar.
        views::console::show(ui, &mut self.state, !self.menubar.is_installed());
        views::dialogs::show(ui, &mut self.state);
        views::dialogs::show_native(ui, &mut self.state);
        self.native.show_pending();
        if let Some(control) = self.control.as_mut() {
            control.ui(&mut self.state, ui.ctx());
        }
        if activation_consumed(ui.ctx()) {
            // The activation only queues its effect; the next frame's logic pass runs it, so ask
            // for that frame rather than waiting for the next input or the scheduled deadline.
            ui.ctx().request_repaint();
        }
    }

    fn logic(&mut self, ctx: &Context) {
        self.raise_window(ctx);
        self.menubar.drive(ctx, &mut self.state);
        self.answer_native_dialogs();
        self.drain_worker();
        self.drain_pending_store();
        self.start_pending_create();
        self.raise_native_dialogs();
        if std::mem::take(&mut self.state.choose_logo) {
            self.choose_logo();
        }
        if std::mem::take(&mut self.state.choose_csv) {
            self.choose_csv();
        }
        if let Some(path) = self.state.take_open_export() {
            self.open_target(&path.to_string_lossy());
        }
        if let Some(link) = self.state.take_open_link() {
            self.open_target(&link);
        }
        self.run_pending_command();
        self.sync_cancel_flags();
        self.start_pending_publish();
        self.drain_publish();
        self.start_pending_sim();
        self.drain_sim();
        self.play_pending_cues();
        let _ = self.state.due_hourly_backup(OffsetDateTime::now_utc());
        self.drain_pending_store();
        if let Some(control) = self.control.as_mut() {
            control.logic(&mut self.state, ctx);
        }
        if std::mem::take(&mut self.state.close_requested) {
            self.quit_confirmed = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if std::mem::take(&mut self.minimize_next_frame) {
            // A macOS close request hides the window. `hold_close` already sent Minimized(false)
            // and Focus in the pass that held the close, so the minimize goes in this next pass.
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        self.quit_deadline(ctx);
        self.drain_traces();
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next = next_hour_instant(now);
        if let Some(deadline) = self.quit_after {
            next = next.min(deadline);
        }
        if self.publish_job.is_some() || self.sim_job.is_some() {
            next = next.min(now + JOB_POLL_INTERVAL);
        }
        if self.state.phase() == RidePhase::Running {
            next = next.min(now + CLOCK_TICK_INTERVAL);
        }
        Some(next)
    }

    fn close_requested(&mut self) -> CloseDecision {
        if self.quit_confirmed || self.quit_after.is_some() || self.control.is_some() {
            return CloseDecision::Close;
        }
        if cfg!(target_os = "macos") {
            // macOS hides the window instead of quitting: the app keeps running and the Dock
            // icon brings it back. Quit runs only from File ▸ Exit (⌘Q), which asks its confirm.
            self.minimize_next_frame = true;
            return CloseDecision::Hold;
        }
        self.state.request_quit();
        CloseDecision::Hold
    }
}

/// Open the `RiverCrossing` window and run the app until the window closes.
///
/// # Errors
///
/// Return the eframe error when the window cannot open or the event loop stops with an error.
pub fn run(quit_after: Option<Duration>, control: Option<ControlConfig>) -> eframe::Result {
    let signal = Arc::new(FocusSignal::new());
    // An automation or smoke launch is a distinct instance by construction: it never forwards to,
    // or blocks, the operator's window.
    let gate = if wants_gate(control.is_some(), quit_after.is_some()) {
        single_instance::gate(&signal)
    } else {
        None
    };
    let paths = AppPaths::defaults();
    let (settings, _) = rivercrossing_store::load_settings(&paths.settings);
    let placement = Arc::new(Mutex::new(window::seeded_store(
        Store::open(APP_ID),
        &settings,
    )));
    run_shell(window::spec_with_store(placement), move |ctx| {
        ctx.enable_accesskit();
        // Register before the app exists, so a second launch that arrives while the window opens
        // still leaves a pending raise for the first logic pass.
        signal.register(ctx.clone());
        // AppKit's window tab bar is off before the first frame: it is a title-row strip the app
        // never uses, and it contributes View ▸ Hide Tab Bar and Show All Tabs.
        #[cfg(target_os = "macos")]
        macos::disallow_window_tabs();
        let automation = control.is_some();
        let control = control.map(|config| {
            Control::start(config, ctx).unwrap_or_else(|error| start_failure(&error))
        });
        let mut app = RiverCrossingApp::new_with_context(ctx, quit_after, control);
        app.focus = Some(Arc::clone(&signal));
        app.gate = gate;
        if automation {
            // The control host cannot press an OS dialog; its confirmations render in-app.
            app.set_native_unavailable();
        }
        // Install the platform menu bar here, in eframe's creator closure: winit builds its default
        // menu before this and would replace one installed earlier.
        app.menubar.install(ctx, &app.state, app.log.as_mut());
        app
    })
}

/// The raise passes allowed after the window still reports minimized, where the focus command is
/// dropped: at most two extra passes past the restore.
const RAISE_EXTRA_PASSES: u8 = 2;

/// The pause between two polls of a running job's channel.
const JOB_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The wall clock's tick: one second, so the console's elapsed and remaining readouts advance while a
/// ride is live.
const CLOCK_TICK_INTERVAL: Duration = Duration::from_secs(1);

/// What the status bar says after a backup the operator asked for. It names no file: the path is in
/// the log.
const BACKUP_WRITTEN: &str = "Backup written";

/// What the status bar says after an Edit Ride save reaches the live engine and the database.
const RIDE_UPDATED: &str = "Ride setup saved";

/// Return whether the viewport reports the window minimized.
fn viewport_minimized(ctx: &Context) -> bool {
    ctx.input(|input| input.viewport().minimized == Some(true))
}

/// Run the simulation on its worker thread and report its progress and final ride.
///
/// The ride moves to this thread only after it was spawned, and [`RideReturn`] hands it back if
/// the run unwinds.
fn run_sim_worker(worker: SimWorker) {
    let Ok(ride) = worker.ride_receiver.recv() else {
        return;
    };
    let mut home = RideReturn {
        ride: Some(ride),
        to: worker.return_sender,
    };
    let Some(ride) = home.ride.as_mut() else {
        return;
    };
    let progress = worker.sender.clone();
    let outcome = simulator::run_simulation(
        &mut ride.engine,
        &ride.roster,
        &worker.start.settings,
        &mut |fraction| {
            let _ = progress.send(SimReport::Progress(fraction));
        },
        &|| worker.thread_cancel.load(Ordering::Relaxed),
    );
    let Some(ride) = home.ride.take() else {
        return;
    };
    let _ = worker
        .sender
        .send(SimReport::Done(ride, outcome, worker.start.pre_events));
}

/// The channels and settings one simulation worker owns.
struct SimWorker {
    /// The ride the console hands over after the spawn succeeds.
    ride_receiver: mpsc::Receiver<Box<LoadedRide>>,
    /// The run's scripted settings.
    start: SimStart,
    /// The progress and final reports.
    sender: mpsc::Sender<SimReport>,
    /// The channel the ride returns on when the run unwinds.
    return_sender: mpsc::Sender<Box<LoadedRide>>,
    /// Set when the operator cancels.
    thread_cancel: Arc<AtomicBool>,
}

/// Return the verbose-trace kind of one store reply, or `"error"` for a failure.
fn reply_kind(reply: &Result<StoreReply, rivercrossing_store::StoreError>) -> &'static str {
    match reply {
        Err(_) => "error",
        Ok(StoreReply::Rides(_)) => "rides",
        Ok(StoreReply::RideCreated(_)) => "ride-created",
        Ok(StoreReply::RideUpdated { .. }) => "ride-updated",
        Ok(StoreReply::Ride { .. }) => "ride",
        Ok(StoreReply::AuditRows(_)) => "audit-rows",
        Ok(StoreReply::RideDeleted { .. }) => "ride-deleted",
        Ok(StoreReply::RideDuplicated(_)) => "ride-duplicated",
        Ok(StoreReply::PreviousSession(_)) => "previous-session",
        Ok(StoreReply::Backup(_)) => "backup",
        Ok(StoreReply::Exported { .. }) => "exported",
        Ok(StoreReply::ExportFailed { .. }) => "export-failed",
    }
}

/// Return whether this launch claims the one-instance lock.
///
/// An automation or smoke launch is a distinct instance by construction: it never forwards to, or
/// blocks, the operator's window.
fn wants_gate(control: bool, quit_after: bool) -> bool {
    !control && !quit_after
}

/// Whether this pass consumed a pointer click or a key press.
fn activation_consumed(ctx: &Context) -> bool {
    ctx.input(|input| {
        input.pointer.any_click()
            || input
                .events
                .iter()
                .any(|event| matches!(event, Event::Key { pressed: true, .. }))
    })
}

/// Return the notice for a failed `open`, or `None` when the handler started.
fn open_notice(target: &str, opener: &dyn Fn(&str) -> Result<(), String>) -> Option<String> {
    opener(target)
        .err()
        .map(|error| format!("cannot open {target}: {error}"))
}

/// Return the roster CSV's suggested file name: the ride's slug, or the plain fallback.
fn roster_file_name(ride: Option<&str>) -> String {
    ride.map_or_else(
        || "roster.csv".to_owned(),
        |name| format!("{}-roster.csv", publish_wordpress::slugify(name)),
    )
}

/// Return the instant of the next whole UTC hour, or *now* when the clock is at it.
fn next_hour_instant(now: Instant) -> Instant {
    let now_utc = OffsetDateTime::now_utc();
    let seconds = 3_600 - (i64::from(now_utc.minute()) * 60 + i64::from(now_utc.second()));
    let wait = u64::try_from(seconds.clamp(1, 3_600)).unwrap_or(3_600);
    now + Duration::from_secs(wait)
}

/// Report a control-server start failure on stderr and exit with the usage status.
fn start_failure(error: &str) -> ! {
    writeln!(std::io::stderr(), "error: {error}").ok();
    std::process::exit(2)
}

#[cfg(test)]
mod tests;
