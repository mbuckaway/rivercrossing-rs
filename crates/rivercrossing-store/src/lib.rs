// SPDX-License-Identifier: GPL-3.0-only

//! `SQLite` persistence for `RiverCrossing`: the schema and its frozen
//! migrations, the `Store` over rides, rosters and the event log, the session
//! bookkeeping that the resume dialog reads, and the backup primitives.
//!
//! The crate is UI-agnostic. It owns the one database connection and never
//! reaches above the database: timestamps are UTC instants, and the UI renders
//! local time.

#![forbid(unsafe_code)]

mod backup;
mod engine_load;
mod error;
mod migrations;
mod paths;
mod row;
mod schema;
mod session;
mod settings;
mod store;

pub use backup::{DEFAULT_KEEP, HourlyBackup, restore, run, schedule_hourly};
pub use error::StoreError;
pub use migrations::{MIGRATIONS, Migration, run_migrations};
pub use paths::{config_dir_for, default_db_path, default_settings_path};
pub use row::{AuditRow, RideRow};
pub use schema::{SCHEMA_VERSION, apply_pragmas, ensure_schema};
pub use session::{PreviousSession, SessionState};
pub use settings::{AppSettings, default_settings, load_settings, save_settings};
pub use store::Store;
