// SPDX-License-Identifier: GPL-3.0-only

//! The frozen dialog window ids that a dispatch match selects on.
//!
//! §15b freezes every id, and the action table, the review recipes and the automation selectors
//! all name them by string. A dispatch arm that re-spells an id can only fall to its catch-all, so
//! `AppState::open_window` and its review seam match these constants instead. A dialog that opens
//! through the generic `dialogs::spec` fallback needs no constant here.

/// The ride-setup form.
pub(crate) const RIDE_SETUP_DLG: &str = "ride_setup_dlg";

/// The cannot-start notice.
pub(crate) const START_BLOCKED_DLG: &str = "start_blocked_dlg";

/// The resume-dialog launch prompt.
pub(crate) const RESUME_DLG: &str = "resume_dlg";

/// The set-start-time form.
pub(crate) const SET_START_DLG: &str = "set_start_dlg";

/// The rider editor.
pub(crate) const RIDER_EDITOR_DLG: &str = "rider_editor_dlg";

/// The Import Riders CSV preview.
pub(crate) const CSV_PREVIEW_DLG: &str = "csv_preview_dlg";

/// The teams editor.
pub(crate) const TEAM_EDITOR_DLG: &str = "team_editor_dlg";

/// The rider-issues review.
pub(crate) const RIDER_ISSUES_DLG: &str = "rider_issues_dlg";

/// The edit-crossing form.
pub(crate) const EDIT_CROSSING_DLG: &str = "edit_crossing_dlg";

/// The manual deal form.
pub(crate) const MANUAL_DEAL_DLG: &str = "manual_deal_dlg";

/// The mark-DNF confirm.
pub(crate) const DNF_CONFIRM_DLG: &str = "dnf_confirm_dlg";

/// The void-card confirm.
pub(crate) const VOID_CARD_CONFIRM_DLG: &str = "void_card_confirm_dlg";

/// The ride library.
pub(crate) const RIDE_LIBRARY_DLG: &str = "ride_library_dlg";

/// The audit trail.
pub(crate) const AUDIT_DLG: &str = "audit_dlg";

/// The settings form.
pub(crate) const SETTINGS_DLG: &str = "settings_dlg";

/// The evaluator self-test.
pub(crate) const SELFTEST_DLG: &str = "selftest_dlg";

/// The plate prompt.
pub(crate) const CROSSING_NUMBER_DLG: &str = "crossing_number_dlg";

/// The standings window.
pub(crate) const RESULTS_DLG: &str = "results_dlg";

/// The publish form.
pub(crate) const PUBLISH_WORDPRESS_DLG: &str = "publish_wordpress_dlg";

/// The publish progress window.
pub(crate) const PUBLISH_RUNNING_DLG: &str = "publish_running_dlg";

/// The rider simulator form.
pub(crate) const SIMULATION_DLG: &str = "simulation_dlg";
