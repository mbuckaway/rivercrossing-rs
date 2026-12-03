// SPDX-License-Identifier: GPL-3.0-only

//! The dialog host: the top [`DialogStack`] dialog shown as an `ArtCraft` `dialog::Dialog`.
//!
//! The title, the fields and the buttons in the frozen contract's order come from
//! [`crate::ui::dialogs::spec`]. The craft dialog owns Esc, Enter, the focus trap and the footer's
//! platform order; a clicked or activated button reports its frozen button through
//! [`DialogStack::activate`] and Esc through [`DialogStack::key`]. The ride setup's OK validates its
//! form and hands the config to the app; every other dialog only reports its event until its own
//! screen lands in a later release.

use std::borrow::Cow;

use craft::behavior::ColumnKey;
use craft::behavior::overlay::MinWidth;
use craft::behavior::{DisplayOrder, ItemSource, NavShape, Selection, SelectionChange};
use craft::egui::{
    Align, Align2, Color32, FontId, Layout, Rect, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use craft::theme::TypeRole;
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::theme::{Rgba, Srgba};
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::overlay::{OverlayFit, ViewportShare};
use craft::ui::contract::{
    Bind, CollectionEvent, Entry, Props as _, Show as _, ShowCollection as _, ShowContainer as _,
    Sizing,
};
use craft::ui::dialog::Dialog;
use craft::ui::display::{Badge, Shade, Text};
use craft::ui::list::{List, ListRow};
use craft::ui::notices::Notice;
use craft::ui::pickers::Select;
use craft::ui::primitives::Span;
use craft::ui::runtime::env::Env;
use craft::ui::runtime::overlay::CloseReason;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::style::UiTokens;
use craft::ui::table::Table;
use craft::ui::text::{NumberField, TextField};

use super::{
    audit, corrections, csv, issues, library, publish, results, riders, selftest, settings, setup,
    simulation, system, teams,
};
use crate::ui::dialogs::spec::{self, Button, DialogSpec};
use crate::ui::dialogs::stack::{self, Key};
use crate::ui::state::{AppState, NativeTask};
use crate::ui::table_fit::{FitColumn, TableFit, fitted_table};

#[cfg(test)]
mod tests;

/// The dialogs the mockups draw at the narrow tier (`design/mockups/chrome.css`,
/// `.dialog.narrow`).
const NARROW: [&str; 12] = [
    "start_blocked_dlg",
    "exit_running_dlg",
    "delete_ride_dlg",
    "resume_dlg",
    "set_start_dlg",
    "about_dlg",
    "manual_deal_dlg",
    "dnf_confirm_dlg",
    "void_card_confirm_dlg",
    "crossing_number_dlg",
    "publish_running_dlg",
    "sim_running_dlg",
];

/// The dialogs the mockups draw at the wide tier (`.dialog.wide`).
const WIDE: [&str; 8] = [
    "ride_setup_dlg",
    "rider_editor_dlg",
    "csv_preview_dlg",
    "team_editor_dlg",
    "rider_issues_dlg",
    "results_dlg",
    "ride_library_dlg",
    "audit_dlg",
];

/// The dialogs the mockups draw at the default tier (`.dialog`). It exists so
/// `test_tier_covers_every_dialog_exactly_once` fails when a new dialog names none of the tiers,
/// rather than letting it silently take the default.
#[cfg(test)]
const DEFAULT: [&str; 10] = [
    "shortcuts_dlg",
    "add_rider_dlg",
    "add_team_dlg",
    "edit_crossing_dlg",
    "settings_dlg",
    "selftest_dlg",
    "crossing_detail_dlg",
    "publish_wordpress_dlg",
    "simulation_dlg",
    "feature_unavailable_dlg",
];

/// The dialog tiers in points: `.dialog.narrow`, `.dialog` and `.dialog.wide`.
const TIER_NARROW: f32 = 440.0;
const TIER_DEFAULT: f32 = 760.0;
const TIER_WIDE: f32 = 980.0;

/// The overlay's width share of the viewport: the mockup's `min(tier, 96%)` sizing.
const OVERLAY_WIDTH_SHARE: f32 = 0.96;

/// The overlay's height share of the viewport, so a dialog taller than the window scrolls.
const OVERLAY_HEIGHT_SHARE: f32 = 0.9;

/// The name column, shared by the dialogs whose first column names a row.
pub(crate) const NAME: ColumnKey = ColumnKey::new("name");
/// The plate column.
pub(crate) const PLATE: ColumnKey = ColumnKey::new("plate");
/// The team column.
pub(crate) const TEAM: ColumnKey = ColumnKey::new("team");
/// The sex column.
pub(crate) const SEX: ColumnKey = ColumnKey::new("sex");
/// The lap column.
pub(crate) const LAP: ColumnKey = ColumnKey::new("lap");
/// The time column.
pub(crate) const TIME: ColumnKey = ColumnKey::new("time");
/// The date column.
pub(crate) const DATE: ColumnKey = ColumnKey::new("date");
/// The kind column.
pub(crate) const KIND: ColumnKey = ColumnKey::new("kind");
/// The count column.
pub(crate) const COUNT: ColumnKey = ColumnKey::new("count");
/// The status column.
pub(crate) const STATUS: ColumnKey = ColumnKey::new("status");
/// The issue column.
pub(crate) const ISSUE: ColumnKey = ColumnKey::new("issue");
/// The action column.
pub(crate) const ACTION: ColumnKey = ColumnKey::new("action");
/// The entry column.
pub(crate) const ENTRY: ColumnKey = ColumnKey::new("entry");
/// The reason column.
pub(crate) const REASON: ColumnKey = ColumnKey::new("reason");
/// The shortcut column.
pub(crate) const SHORTCUT: ColumnKey = ColumnKey::new("shortcut");
/// The place column.
pub(crate) const PLACE: ColumnKey = ColumnKey::new("place");
/// The best-hand column.
pub(crate) const HAND: ColumnKey = ColumnKey::new("hand");
/// The best-five-cards column.
pub(crate) const BEST5: ColumnKey = ColumnKey::new("best5");
/// The total-time column.
pub(crate) const TOTAL: ColumnKey = ColumnKey::new("total");
/// The draw column.
pub(crate) const DRAW: ColumnKey = ColumnKey::new("draw");

/// What closed the dialog this pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activation {
    /// A clicked or activated button.
    Button(Button),
    /// Esc, the close action, or another close that is not a pick.
    Escape,
}

/// Show the top dialog, when one is open.
pub(crate) fn show(ui: &mut Ui, state: &mut AppState) {
    // The id is `&'static str`, so the read ends here and the body can take the state mutably.
    let Some(id) = state.dialogs.top().map(|dialog| dialog.id) else {
        return;
    };
    let Some(spec) = spec::spec(id) else {
        return;
    };
    let mut open = true;
    let output = ui
        .push_id(spec.id, |ui| {
            let title = dialog_title(state, spec);
            let shown = Dialog::new(title)
                .overlay(|overlay| {
                    // The mockup sizes a dialog `min(tier, 100%)`. Craft's 80% width cap would
                    // hold a 980 pt dialog to 880 in the documented 1100 pt window, so widen the
                    // cap to keep the tier whenever the window can hold it; the height cap stays
                    // so a tall dialog scrolls.
                    overlay
                        .fit(OverlayFit::ContentCapped(ViewportShare::new(
                            OVERLAY_WIDTH_SHARE,
                            OVERLAY_HEIGHT_SHARE,
                        )))
                        .min_width(MinWidth::Points(tier(spec)))
                })
                .buttons(footer_buttons(state, spec))
                .close_on_enter(true)
                .opened(Bind::bound(&mut open))
                .show(ui, |ui, _| {
                    // The body pins the content to the tier, so a fill-width child cannot
                    // stretch the dialog past it.
                    ui.set_width(body_min_width(ui, spec));
                    body(ui, state, spec.id);
                });
            shown.output
        })
        .inner;
    apply(state, spec, activation(output.closed, output.picked, spec));
}

/// Show the pending native confirmation, when an action raised one.
///
/// The action has not run yet: the confirmation queues its command only when the operator picks
/// the confirm button. Cancel, Esc and a backdrop click clear the confirmation and run nothing.
/// Cancel is the accepting button, so it holds the keyboard focus and Enter is the safe answer.
pub(crate) fn show_native(ui: &mut Ui, state: &mut AppState) {
    let Some(native) = state.pending_native.as_ref() else {
        return;
    };
    if matches!(native.then, NativeTask::ExportFile { .. }) {
        // A save picker has no in-app stand-in; an unavailable host posts the notice instead.
        return;
    }
    let title = AppState::native_title(native.dialog);
    let message = state.native_message(native);
    let confirm = format!("Confirm {}", AppState::native_confirm_label(native));
    let then = native.then.clone();
    let mut open = true;
    let output = ui
        .push_id(("native-confirm", then.as_str()), |ui| {
            let buttons = [
                FooterButton::new("Cancel", DialogRole::Accept),
                FooterButton::new(confirm, DialogRole::Destructive),
            ];
            Dialog::new(title)
                .buttons(buttons)
                .opened(Bind::bound(&mut open))
                .show(ui, |ui, _| {
                    let _ = Text::new(message.clone()).show(ui);
                })
                .output
        })
        .inner;
    if output.picked == Some(1) {
        let _ = state.confirm_native();
    } else if output.picked.is_some() || output.closed.is_some() {
        let _ = state.cancel_native();
    }
}

/// Return the button a footer pick or the dialog's close reports.
fn activation(
    closed: Option<CloseReason>,
    picked: Option<usize>,
    spec: &DialogSpec,
) -> Option<Activation> {
    if let Some(index) = picked {
        return spec.buttons.get(index).copied().map(Activation::Button);
    }
    match closed? {
        CloseReason::Enter | CloseReason::Activated => {
            Some(Activation::Button(stack::primary_button(spec)))
        }
        _ => Some(Activation::Escape),
    }
}

/// Return the footer role of *button*: the Enter button accepts, the cancel leaves, and the
/// destructive outcomes take the danger look.
fn button_role(spec: &DialogSpec, button: Button) -> DialogRole {
    if button == stack::primary_button(spec) {
        return DialogRole::Accept;
    }
    if button == spec.cancel {
        return DialogRole::Cancel;
    }
    if is_danger(button) {
        return DialogRole::Destructive;
    }
    DialogRole::Other
}

/// Return whether the button destroys something. An OK that is neither the default nor the cancel
/// is the Exit Running dialog's "quit and keep the ride running", the one destructive OK.
fn is_danger(button: Button) -> bool {
    matches!(
        button,
        Button::Ok | Button::Delete | Button::Custom("delete_btn" | "void_card_btn")
    )
}

/// Return the mockup width tier of *spec*; a spec in neither the narrow nor the wide list takes the
/// default.
pub(crate) fn tier(spec: &DialogSpec) -> f32 {
    if NARROW.contains(&spec.id) {
        return TIER_NARROW;
    }
    if WIDE.contains(&spec.id) {
        return TIER_WIDE;
    }
    TIER_DEFAULT
}

/// The dialog frame's border width on each side, in points.
const FRAME_BORDER_EACH_SIDE: f32 = 1.0;

/// Return the body width for *spec*: the content width that pins the frame to its tier.
///
/// The overlay floor asks the layer for the same width; the body carries it, because the pinned
/// craft build caps a floating dialog at 80% of the room, and the frame still adds the regular pad
/// on both sides plus a one-point border on each side.
pub(crate) fn body_min_width(ui: &Ui, spec: &DialogSpec) -> f32 {
    let pad = Env::of(ui).tokens.space.pad.regular;
    (tier(spec) - 2.0 * pad - 2.0 * FRAME_BORDER_EACH_SIDE).max(0.0)
}

/// Return the footer buttons: the frozen labels, roles and enabled states.
fn footer_buttons(state: &AppState, spec: &DialogSpec) -> Vec<FooterButton> {
    spec.buttons
        .iter()
        .map(|button| {
            FooterButton::new(
                button_label(state, spec.id, *button),
                button_role(spec, *button),
            )
            .enabled(button_enabled(state, spec.id, *button))
        })
        .collect()
}

/// Show the dialog's body, dispatched by its frozen window id.
fn body(ui: &mut Ui, state: &mut AppState, id: &str) {
    // Frozen field ids repeat across windows (`plate_input` is the console's and the deal
    // dialog's), and a dialog renders over the console in the same pass; a per-window scope keeps
    // the widget ids unique.
    ui.push_id(("dialog", id), |ui| body_in(ui, state, id));
}

/// Show the body of dialog *id* inside the window's id scope.
fn body_in(ui: &mut Ui, state: &mut AppState, id: &str) {
    match id {
        "ride_setup_dlg" => setup::body(ui, state),
        "add_rider_dlg" => riders::form_body(ui, state),
        "add_team_dlg" => teams::form_body(ui, state),
        "edit_crossing_dlg" => corrections::edit_crossing(ui, state),
        "manual_deal_dlg" => corrections::manual_deal(ui, state),
        "dnf_confirm_dlg" => corrections::dnf(ui, state),
        "void_card_confirm_dlg" => corrections::void_card(ui, state),
        "crossing_number_dlg" => corrections::crossing_number(ui, state),
        "set_start_dlg" => corrections::set_start(ui, state),
        "publish_wordpress_dlg" => publish::form_body(ui, state),
        "simulation_dlg" => simulation::form_body(ui, state),
        other => report_body(ui, state, other),
    }
}

/// Show a dialog whose body is a report or a table.
fn report_body(ui: &mut Ui, state: &mut AppState, id: &str) {
    match id {
        "rider_editor_dlg" => riders::editor_body(ui, state),
        "team_editor_dlg" => teams::editor_body(ui, state),
        "csv_preview_dlg" => csv::body(ui, state),
        "rider_issues_dlg" => issues::body(ui, state),
        "ride_library_dlg" => library::body(ui, state),
        "audit_dlg" => audit::body(ui, state),
        "results_dlg" => results::body(ui, state),
        "shortcuts_dlg" => system::shortcuts(ui, state),
        "selftest_dlg" => selftest::body(ui, state),
        "crossing_detail_dlg" => corrections::detail(ui, state),
        other => notice_body(ui, state, other),
    }
}

/// Show a dialog whose body is a message, a notice or a progress window.
fn notice_body(ui: &mut Ui, state: &mut AppState, id: &str) {
    match id {
        "delete_ride_dlg" => library::delete_body(ui, state),
        "resume_dlg" => {
            message_body(
                ui,
                state.launch_message.as_deref(),
                state.launch_ride_name.as_deref(),
            );
        }
        "exit_running_dlg" => {
            message_body(
                ui,
                state.quit_message.as_deref(),
                state.quit_ride_name.as_deref(),
            );
        }
        "start_blocked_dlg" => blocked_body(ui, state),
        "feature_unavailable_dlg" => {
            message_body(ui, state.unavailable_message.as_deref(), None);
        }
        "settings_dlg" => settings::body(ui, state),
        "about_dlg" => system::about(ui),
        "publish_running_dlg" => publish::running_body(ui, state),
        "sim_running_dlg" => simulation::running_body(ui, state),
        _ => {}
    }
}

/// Show a dialog's message line, with the ride name emphasised.
fn message_body(ui: &mut Ui, message: Option<&str>, name: Option<&str>) {
    let shown = message.unwrap_or_default();
    ui.push_id("message_lbl", |ui| {
        let _ = Text::styled(message_spans(shown, name)).show(ui);
    });
}

/// Return the message's styled spans: the ride name is the strong value the mockup emphasises.
fn message_spans(message: &str, name: Option<&str>) -> Vec<Span<'static>> {
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return vec![Span::new(message.to_owned())];
    };
    let Some(at) = message.find(name) else {
        return vec![Span::new(message.to_owned())];
    };
    let mut spans = Vec::with_capacity(3);
    let before = message.get(..at).unwrap_or_default();
    if !before.is_empty() {
        spans.push(Span::new(before.to_owned()));
    }
    spans.push(Span::new(name.to_owned()).strong());
    let after = message.get(at + name.len()..).unwrap_or_default();
    if !after.is_empty() {
        spans.push(Span::new(after.to_owned()));
    }
    spans
}

/// Show why the ride cannot start: the notice over the frozen reason list.
fn blocked_body(ui: &mut Ui, state: &AppState) {
    let reasons: Vec<String> = state
        .notice
        .clone()
        .unwrap_or_default()
        .split("; ")
        .map(str::to_owned)
        .collect();
    let _ = Notice::new(Tone::Bad, "The ride cannot start yet.").show(ui);
    ui.push_id("start_blocked_list", |ui| {
        let _ = List::<usize>::new("Cannot start").max_rows(6).show_items(
            ui,
            &Lines(&reasons),
            &mut |key, _| ListRow::new(reasons.get(*key).cloned().unwrap_or_default()),
        );
    });
}

/// Route the activation to the dialog stack.
fn apply(state: &mut AppState, spec: &DialogSpec, activation: Option<Activation>) {
    let Some(activation) = activation else {
        return;
    };
    let Activation::Button(button) = activation else {
        escape(state, spec);
        return;
    };
    if button == Button::Ok && !spec.destructive && state.submit_top_form().is_some() {
        // A refused form keeps the dialog open and shows its messages in the infobar; a submitted
        // one closes itself.
        return;
    }
    route(state, spec, button);
}

/// Route one button to its dialog's action, or close the dialog.
fn route(state: &mut AppState, spec: &DialogSpec, button: Button) {
    if spec.id == "exit_running_dlg" && button == Button::Ok {
        // OK is "Quit — keep ride running": the ride keeps timing on the wall clock.
        state.confirm_quit();
        escape(state, spec);
        return;
    }
    if route_editor(state, spec.id, button) || route_running(state, spec.id, button) {
        return;
    }
    if button == spec.cancel || is_close(button) {
        escape(state, spec);
        return;
    }
    let _ = state.dialogs.activate(button);
}

/// Run an editor or list dialog's own action for *button*; return whether it had one.
fn route_editor(state: &mut AppState, id: &str, button: Button) -> bool {
    match (id, button) {
        ("ride_library_dlg", Button::Custom("duplicate_btn")) => {
            let _ = state.duplicate_library_selected();
        }
        ("ride_library_dlg", Button::Delete) => {
            let _ = state.delete_library_selected();
        }
        ("delete_ride_dlg", Button::Delete) => {
            let _ = state.submit_delete_ride();
        }
        ("resume_dlg", Button::Custom("continue_btn")) => state.resume_continue(),
        ("resume_dlg", Button::Custom("library_btn")) => state.resume_library(),
        ("selftest_dlg", Button::Custom("rerun_btn")) => state.rerun_selftest(),
        ("crossing_detail_dlg", Button::Custom("edit_btn")) => state.open_crossing_number(),
        ("crossing_detail_dlg", Button::Custom("edit_time_btn")) => state.open_edit_crossing(),
        ("crossing_detail_dlg", Button::Custom("void_card_btn")) => state.open_void_card(),
        ("crossing_detail_dlg", Button::Custom("delete_btn")) => {
            let _ = state.raise_delete_crossing();
        }
        _ => return false,
    }
    true
}

/// Run a lifecycle, simulator or publish dialog's own action for *button*; return whether it had
/// one.
fn route_running(state: &mut AppState, id: &str, button: Button) -> bool {
    match (id, button) {
        ("exit_running_dlg", Button::Custom("finish_first_btn")) => state.finish_and_quit(),
        ("simulation_dlg", Button::Custom("new_ride_btn")) => {
            let today = time::OffsetDateTime::now_utc().date();
            if let Err(message) = state.create_sim_test_ride(today) {
                state.note(message);
            }
        }
        ("simulation_dlg", Button::Custom("gen_riders_btn")) => {
            if let Err(message) = state.generate_sim_riders() {
                state.note(message);
            }
        }
        ("simulation_dlg", Button::Custom("check_btn")) => state.check_simulation(),
        ("simulation_dlg", Button::Custom("go_btn")) => {
            if let Err(message) = state.submit_simulation() {
                state.note(message);
            }
        }
        ("publish_running_dlg", Button::Custom("cancel_btn")) => state.request_publish_cancel(),
        ("sim_running_dlg", Button::Custom("cancel_btn")) => state.request_sim_cancel(),
        _ => return false,
    }
    true
}

/// Close the dialog as its cancel: Esc, the close action, or the safe button.
fn escape(state: &mut AppState, spec: &DialogSpec) {
    if spec.id == "simulation_dlg" {
        state.persist_sim_settings();
    }
    let _ = state.dialogs.key(Key::Escape);
}

/// Return whether the button only dismisses its dialog.
fn is_close(button: Button) -> bool {
    button == Button::Close
}

/// Return the dialog's displayed title; the Add and Setup windows retitle in edit mode.
fn dialog_title(state: &AppState, spec: &DialogSpec) -> &'static str {
    match spec.id {
        "ride_setup_dlg" if state.setup_edit.is_some() => "Edit Ride",
        "add_rider_dlg" if state.rider_editor.editing.is_some() => "Edit Rider",
        "add_team_dlg" if state.team_editor.editing.is_some() => "Edit Team",
        "edit_crossing_dlg" if state.correction.add => "Add Crossing at Time",
        _ => spec.title,
    }
}

/// Return the human label of a dialog button.
fn button_label(state: &AppState, id: &str, button: Button) -> &'static str {
    match (id, button) {
        ("add_rider_dlg" | "ride_setup_dlg", Button::Ok) => "Save",
        ("add_team_dlg", Button::Ok) if state.team_editor.editing.is_some() => "Save",
        ("add_team_dlg", Button::Ok) => "Add",
        ("csv_preview_dlg", Button::Ok) => "Import",
        ("ride_library_dlg", Button::Ok) => "Open",
        ("ride_library_dlg", Button::Custom("duplicate_btn")) => "Duplicate…",
        ("publish_wordpress_dlg", Button::Ok) => "Publish",
        ("simulation_dlg", Button::Custom("new_ride_btn")) => "New Ride",
        ("simulation_dlg", Button::Custom("gen_riders_btn")) => "Generate Riders",
        ("simulation_dlg", Button::Custom("check_btn")) => "Check",
        ("simulation_dlg", Button::Custom("go_btn")) => "GO",
        ("publish_running_dlg" | "sim_running_dlg", Button::Custom("cancel_btn"))
        | (_, Button::Cancel) => "Cancel",
        ("exit_running_dlg", Button::Ok) => "Quit — keep ride running",
        ("feature_unavailable_dlg", Button::Close) | (_, Button::Ok) => "OK",
        (_, Button::Close) => "Close",
        (_, Button::Delete) => "Delete",
        (_, Button::Custom("continue_btn")) => "Continue",
        (_, Button::Custom("library_btn")) => "Open Library",
        (_, Button::Custom("finish_first_btn")) => "Finish first",
        (_, Button::Custom("rerun_btn")) => "Run again",
        ("crossing_detail_dlg", Button::Custom("edit_btn")) => "Edit Plate",
        ("crossing_detail_dlg", Button::Custom("edit_time_btn")) => "Edit Time…",
        ("crossing_detail_dlg", Button::Custom("void_card_btn")) => "Void Card…",
        ("crossing_detail_dlg", Button::Custom("delete_btn")) => "Delete…",
        (_, Button::Custom(id)) => id,
    }
}

/// Return whether the dialog button accepts a click.
fn button_enabled(state: &AppState, id: &str, button: Button) -> bool {
    let actions = state.crossing_detail.as_ref().map(|detail| detail.actions);
    match (id, button) {
        ("csv_preview_dlg", Button::Ok) => state
            .csv_preview
            .model
            .as_ref()
            .is_some_and(|model| model.can_import),
        ("delete_ride_dlg", Button::Delete) => state.delete_ride_armed(),
        ("ride_library_dlg", Button::Ok | Button::Custom("duplicate_btn")) => state.library_ready(),
        ("ride_library_dlg", Button::Delete) => state.library_delete_ready(),
        ("simulation_dlg", Button::Custom("new_ride_btn")) => state.sim_new_ride_enabled(),
        ("simulation_dlg", Button::Custom("go_btn")) => state.sim_go_enabled(),
        ("crossing_detail_dlg", Button::Custom("edit_btn")) => {
            actions.is_some_and(|actions| actions.edit)
        }
        ("crossing_detail_dlg", Button::Custom("edit_time_btn")) => {
            actions.is_some_and(|actions| actions.edit_time)
        }
        ("crossing_detail_dlg", Button::Custom("void_card_btn")) => {
            actions.is_some_and(|actions| actions.void_card)
        }
        ("crossing_detail_dlg", Button::Custom("delete_btn")) => {
            actions.is_some_and(|actions| actions.delete)
        }
        _ => true,
    }
}

// ------------------------------------------------------------------- controls

/// The `.btn.small` height in points (`design/mockups/chrome.css`).
const SMALL_BUTTON_HEIGHT: f32 = 22.0;

/// The `.btn.small` side padding in points (`design/mockups/chrome.css`).
const SMALL_BUTTON_PAD: f32 = 9.0;

/// The focus ring's width, in points.
const FOCUS_RING_WIDTH: f32 = 2.0;

/// The gap between a control and its focus ring, in points.
const FOCUS_RING_GAP: f32 = 1.0;

/// The pointer and enablement facts a small button's look reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SmallState {
    /// Whether the button accepts a click.
    enabled: bool,
    /// Whether the pointer rests over the button.
    hovered: bool,
    /// Whether the pointer holds the button down.
    pressed: bool,
}

/// The colours a small button paints.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SmallLook {
    /// The pill's fill.
    fill: Rgba,
    /// The pill's 1 pt edge.
    edge: Rgba,
    /// The caption's ink.
    ink: Rgba,
}

/// Return the colours a small button of *variant* paints in *state*.
fn small_look(tokens: &UiTokens, variant: Variant, state: SmallState) -> SmallLook {
    let colors = &tokens.color;
    if !state.enabled {
        return SmallLook {
            fill: colors.state.disabled_fill,
            edge: colors.line.border,
            ink: colors.text.disabled,
        };
    }
    let (rest, hover, pressed, edge, ink) = if variant == Variant::PRIMARY {
        (
            colors.accent.strong,
            colors.accent.strong_hover,
            colors.accent.strong_pressed,
            colors.accent.strong,
            colors.text.on_strong,
        )
    } else if variant == Variant::DANGER {
        (
            colors.status.bad.solid,
            colors.status.bad.solid_hover,
            colors.status.bad.solid_pressed,
            colors.status.bad.solid,
            colors.text.on_status,
        )
    } else {
        (
            colors.surface.panel,
            colors.state.hover,
            colors.state.pressed,
            colors.line.control_edge,
            colors.text.normal,
        )
    };
    let fill = if state.pressed {
        pressed
    } else if state.hovered {
        hover
    } else {
        rest
    };
    SmallLook { fill, edge, ink }
}

/// Show a small pill button; return whether it was clicked this pass.
///
/// Craft's `Button` takes its height, padding and label role from its tokens, so the mockup's
/// `.btn.small` (22 pt high, 9 pt side padding, a caption label) is painted here. The access node
/// keeps the stock button's role and label, so a role-and-label selector resolves it unchanged.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "the pill takes its label, variant and enabled flag, three independent paint inputs; a struct would only rename them and one screen's widget order reads top to bottom in a single function"
)]
pub(crate) fn small_button(
    ui: &mut Ui,
    label: &'static str,
    variant: Variant,
    enabled: bool,
) -> bool {
    let env = Env::of(ui);
    let font = FontId::proportional(env.tokens.typography.caption.size);
    let resting = small_look(
        &env.tokens,
        variant,
        SmallState {
            enabled,
            hovered: false,
            pressed: false,
        },
    );
    let width = ui
        .painter()
        .layout_no_wrap(
            label.to_owned(),
            font.clone(),
            Color32::from(Srgba::from(resting.ink)),
        )
        .size()
        .x;
    let size = vec2(width + 2.0 * SMALL_BUTTON_PAD, SMALL_BUTTON_HEIGHT);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let look = small_look(
        &env.tokens,
        variant,
        SmallState {
            enabled,
            hovered: response.hovered(),
            pressed: response.is_pointer_button_down_on(),
        },
    );
    let corners = UiTokens::corner(env.tokens.shape.radius.pill);
    ui.painter()
        .rect_filled(rect, corners, Color32::from(Srgba::from(look.fill)));
    ui.painter().rect_stroke(
        rect,
        corners,
        Stroke::new(
            env.tokens.stroke.thin,
            Color32::from(Srgba::from(look.edge)),
        ),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        Color32::from(Srgba::from(look.ink)),
    );
    if response.has_focus() {
        focus_ring(ui, rect);
    }
    enabled && response.clicked()
}

/// Ring a focused control in the theme's focus line.
pub(crate) fn focus_ring(ui: &Ui, rect: Rect) {
    let env = Env::of(ui);
    let corners = UiTokens::corner(env.tokens.shape.radius.pill);
    let ink = Color32::from(Srgba::from(env.tokens.color.line.focus));
    ui.painter().rect_stroke(
        rect.expand(FOCUS_RING_GAP),
        corners,
        Stroke::new(FOCUS_RING_WIDTH, ink),
        StrokeKind::Outside,
    );
}

// --------------------------------------------------------------------- fields

/// Show one text field bound to a dialog's frozen field id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_text_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    text_field_sized(ui, state, id, label, 1, CONTROL_SIZING);
}

/// The width a number field takes: the design's narrow numeric input, not the full column.
const NUMBER_FIELD_WIDTH: f32 = 120.0;

/// The plate field's width (`design/mockups/index.html`, `#s-crossing-number` `width:140px`).
const PLATE_FIELD_WIDTH: f32 = 140.0;

/// The sizing of a form control: content width. Craft's fill-width leaf measures against the form
/// column rather than the row cell, which pushes a `pair`'s right-hand control off the row; content
/// sizing keeps each control in its own column.
pub(crate) const CONTROL_SIZING: Sizing = Sizing::Content;

/// Show one full-row text field that fills the dialog's form, for a single-column form.
///
/// Craft's content sizing collapses an empty field to its text, and its fill sizing would overrun a
/// `pair`/`triple` cell; a single-column dialog has no cell to overrun, so it fills.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_text_field_filled(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    text_field_sized(ui, state, id, label, 1, Sizing::FillWidth);
}

/// Show one full-row text field of *lines* rows that fills the dialog's form.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_text_field_lines_filled(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    lines: usize,
) {
    text_field_sized(ui, state, id, label, lines, Sizing::FillWidth);
}

/// Show one text field of *lines* rows, sized by *sizing*, bound to a dialog's frozen field id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn text_field_sized(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    lines: usize,
    sizing: Sizing,
) {
    let stored = state.dialogs.field(id).unwrap_or_default().to_owned();
    let mut value = stored.clone();
    ui.push_id(id, |ui| {
        field_caption(ui, label);
        // An empty content-sized field collapses to its text; the caller that needs a wider box
        // passes `Sizing::FillWidth` instead.
        let _ = TextField::new(label, Bind::bound(&mut value))
            .lines(lines)
            .sizing(sizing)
            .show(ui);
    });
    if value != stored {
        let _ = state.dialogs.set_field(id, value);
    }
}

/// Show one narrow text field bound to a dialog's frozen field id.
///
/// The design's plate input is a fixed narrow box rather than the body's whole width
/// (`design/mockups/index.html`, `#s-crossing-number`).
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_narrow_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    let cell = vec2(PLATE_FIELD_WIDTH, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(cell, Layout::top_down(Align::Min), |ui| {
        text_field_sized(ui, state, id, label, 1, Sizing::FillWidth);
    });
}

/// Show a field's caption above its control.
///
/// A field's label names it for assistive technology; the design also draws it, muted and small,
/// above the control (`design/mockups/index.html`, `.field label`). Without this a form is a column
/// of unlabelled boxes.
pub(crate) fn field_caption(ui: &mut Ui, caption: &'static str) {
    let _ = Text::new(caption)
        .role(TypeRole::Caption)
        .shade(Shade::Muted)
        .show(ui);
}

/// Show two fields side by side: the design's two-column form (`design/mockups/index.html`,
/// `.grid2`).
pub(crate) fn pair(ui: &mut Ui, content: impl FnOnce(&mut Ui, &mut Ui)) {
    ui.columns(2, |columns| {
        let (left, right) = columns.split_at_mut(1);
        if let (Some(left), Some(right)) = (left.first_mut(), right.first_mut()) {
            content(left, right);
        }
    });
}

/// Show three fields side by side: the design's three-column form (`design/mockups/index.html`,
/// `.grid3`).
pub(crate) fn triple(ui: &mut Ui, content: impl FnOnce(&mut Ui, &mut Ui, &mut Ui)) {
    ui.columns(3, |columns| {
        let (head, tail) = columns.split_at_mut(1);
        let (middle, last) = tail.split_at_mut(1);
        if let (Some(first), Some(second), Some(third)) =
            (head.first_mut(), middle.first_mut(), last.first_mut())
        {
            content(first, second, third);
        }
    });
}

/// Show the design's two-pane split (`design/mockups/index.html`, `.split`): a filling left pane
/// and a `right_width` wide right pane, in one row as tall as its taller pane.
///
/// The panes are separate child rooms, so one closure draws both from one borrow of the app state.
/// The row hugs its content, so a short list leaves no empty band beneath it; the caller's table
/// caps how tall the list grows with its own `max_rows`.
pub(crate) fn split(ui: &mut Ui, right_width: f32, content: impl FnOnce(&mut Ui, &mut Ui)) {
    let total = ui.available_width();
    // A room narrower than the record pane gives the pane the whole width, never an inverted rect.
    let right_width = right_width.min(total);
    let gap = Env::of(ui)
        .tokens
        .space
        .pad
        .regular
        .min((total - right_width).max(0.0));
    let left_width = (total - right_width - gap).max(0.0);
    let top_left = ui.cursor().min;
    let bottom = ui.max_rect().right_bottom().y;
    let right_left = top_left.x + left_width + gap;
    let left_room = Rect::from_min_max(top_left, pos2(top_left.x + left_width, bottom));
    let right_room = Rect::from_min_max(
        pos2(right_left, top_left.y),
        pos2(right_left + right_width, bottom),
    );
    let seam = ui.next_auto_id();
    let pane = |ui: &mut Ui, salt: &'static str, room: Rect| {
        let mut pane = ui.new_child(
            UiBuilder::new()
                .id_salt(seam.with(salt))
                .max_rect(room)
                .layout(Layout::top_down(Align::Min)),
        );
        pane.set_width(room.width());
        pane
    };
    let mut left_ui = pane(ui, "left", left_room);
    let mut right_ui = pane(ui, "right", right_room);
    content(&mut left_ui, &mut right_ui);
    // The row is as tall as the taller pane; a short list leaves no empty band beneath it.
    let height = left_ui.min_size().y.max(right_ui.min_size().y);
    ui.advance_cursor_after_rect(Rect::from_min_size(top_left, vec2(total, height)));
}

/// Show one masked text field bound to a dialog's frozen field id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_secret_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    let stored = state.dialogs.field(id).unwrap_or_default().to_owned();
    let mut value = stored.clone();
    ui.push_id(id, |ui| {
        field_caption(ui, label);
        let _ = TextField::new(label, Bind::bound(&mut value))
            .masked()
            .show(ui);
    });
    if value != stored {
        let _ = state.dialogs.set_field(id, value);
    }
}

/// The date field's placeholder while it holds no date.
pub(crate) const DATE_PLACEHOLDER: &str = "YYYY-MM-DD";

/// Show one ISO-date text field bound to a dialog's frozen field id.
///
/// The mockup writes the date as a plain `YYYY-MM-DD` input, so the field carries the text and the
/// presenter parses and refuses it; no date parsing lives here.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn iso_date_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    iso_date_field_sized(ui, state, id, label, CONTROL_SIZING);
}

/// Show one ISO-date field that fills a single-column dialog's form.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn iso_date_field_filled(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
) {
    iso_date_field_sized(ui, state, id, label, Sizing::FillWidth);
}

/// Show one ISO-date text field, sized by *sizing*, bound to a dialog's frozen field id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn iso_date_field_sized(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    sizing: Sizing,
) {
    let stored = state.dialogs.field(id).unwrap_or_default().to_owned();
    let mut value = stored.clone();
    ui.push_id(id, |ui| {
        field_caption(ui, label);
        let _ = TextField::new(label, Bind::bound(&mut value))
            .placeholder(DATE_PLACEHOLDER)
            .sizing(sizing)
            .show(ui);
    });
    if value != stored {
        let _ = state.dialogs.set_field(id, value);
    }
}

/// How a stacked number field steps and writes its value back.
#[derive(Clone, Copy)]
enum NumberKind {
    /// Whole numbers: a 1.0 step and a snapped typed value, written back with no decimals.
    Whole,
    /// Decimals: a 0.1 step, written back with one decimal.
    Decimal,
}

impl NumberKind {
    /// Return the step one arrow or wheel notch applies.
    const fn step(self) -> f64 {
        match self {
            Self::Whole => 1.0,
            Self::Decimal => 0.1,
        }
    }

    /// Return the digits written back after the decimal point.
    const fn decimals(self) -> usize {
        match self {
            Self::Whole => 0,
            Self::Decimal => 1,
        }
    }

    /// Return whether a typed value snaps to the step.
    const fn snaps_typed(self) -> bool {
        matches!(self, Self::Whole)
    }
}

/// Show one whole-number field bound to a dialog's field, written back as a plain integer.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_whole_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    default: f64,
    range: std::ops::RangeInclusive<f64>,
) {
    stack_number_field(ui, state, id, label, default, range, NumberKind::Whole);
}

/// Show one decimal field bound to a dialog's field, written back with one decimal.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_decimal_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    default: f64,
    range: std::ops::RangeInclusive<f64>,
) {
    stack_number_field(ui, state, id, label, default, range, NumberKind::Decimal);
}

/// Show one number field bound to a dialog's field, stepped and written back as *kind* says.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn stack_number_field(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    default: f64,
    range: std::ops::RangeInclusive<f64>,
    kind: NumberKind,
) {
    let stored = state.dialogs.field(id).unwrap_or_default().to_owned();
    let mut value = Some(stored.trim().parse().unwrap_or(default));
    ui.push_id(id, |ui| {
        field_caption(ui, label);
        // A narrow cell: the design's numeric inputs are a tenth of a column wide, not the column.
        let cell = craft::egui::vec2(NUMBER_FIELD_WIDTH, ui.spacing().interact_size.y);
        let _ = ui.allocate_ui_with_layout(
            cell,
            craft::egui::Layout::top_down(craft::egui::Align::Min),
            |ui| {
                let _ = NumberField::new(label, Bind::bound(&mut value))
                    .range(range)
                    .step(kind.step())
                    .snap_typed(kind.snaps_typed())
                    .show(ui);
            },
        );
    });
    let decimals = kind.decimals();
    let text = value.map_or_else(String::new, |number| format!("{number:.decimals$}"));
    if text != stored {
        let _ = state.dialogs.set_field(id, text);
    }
}

/// Show one decimal field over a value the caller holds, in a cell *width* points wide and written
/// back with one decimal.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn decimal_value(
    ui: &mut Ui,
    id: &'static str,
    label: &'static str,
    value: &mut f64,
    width: f32,
    range: std::ops::RangeInclusive<f64>,
) {
    let mut number = Some(*value);
    ui.push_id(id, |ui| {
        // A fixed cell plus a fill-width leaf, the same pattern the plate field
        // uses: the leaf then measures against the cell instead of its text.
        let cell = craft::egui::vec2(width, ui.spacing().interact_size.y);
        let _ = ui.allocate_ui_with_layout(
            cell,
            craft::egui::Layout::top_down(craft::egui::Align::Min),
            |ui| {
                let _ = NumberField::new(label, Bind::bound(&mut number))
                    .range(range)
                    .step(0.1)
                    .sizing(Sizing::FillWidth)
                    .show(ui);
            },
        );
    });
    if let Some(number) = number {
        *value = number;
    }
}

/// Show one select bound to a dialog's field; *choices* pairs each visible label with its stored
/// value, and the first entry shows while the stored value names none of them.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_select(
    ui: &mut Ui,
    state: &mut AppState,
    id: &'static str,
    label: &'static str,
    choices: &[(&'static str, &'static str)],
) {
    let stored = state.dialogs.field(id).unwrap_or_default().to_owned();
    field_caption(ui, label);
    if let Some(value) = select_value(ui, id, label, &stored, choices) {
        let _ = state.dialogs.set_field(id, value);
    }
}

/// Show one select over *choices*; return the stored value picked this pass, when it changed.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn select_value(
    ui: &mut Ui,
    id: &'static str,
    label: &'static str,
    stored: &str,
    choices: &[(&'static str, &'static str)],
) -> Option<&'static str> {
    let names: Vec<String> = choices.iter().map(|(name, _)| (*name).to_owned()).collect();
    let current = choices
        .iter()
        .position(|(_, value)| *value == stored)
        .unwrap_or(0);
    let picked = pick(ui, id, label, &names, current);
    if picked == current {
        return None;
    }
    choices.get(picked).map(|(_, value)| *value)
}

/// Show one select over choices built at run time; return the value picked this pass, when it
/// changed.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn select_owned(
    ui: &mut Ui,
    id: &'static str,
    label: &'static str,
    stored: &str,
    choices: &[(String, String)],
) -> Option<String> {
    let names: Vec<String> = choices.iter().map(|(name, _)| name.clone()).collect();
    let current = choices
        .iter()
        .position(|(_, value)| *value == stored)
        .unwrap_or(0);
    let picked = pick(ui, id, label, &names, current);
    if picked == current {
        return None;
    }
    choices.get(picked).map(|(_, value)| value.clone())
}

// ---------------------------------------------------------------------- tabs

/// Return the tab the user picked: a selection change, an activation, or the overflow menu's pick.
///
/// The console's review notebook and the results notebook both drive their `TabStrip` through it.
pub(crate) fn tab_pick<E>(events: &[CollectionEvent<u8, E>], picked: Option<u8>) -> Option<u8> {
    events
        .iter()
        .find_map(|event| match event {
            CollectionEvent::Selection(SelectionChange::Set(keys)) => keys.last().copied(),
            CollectionEvent::Activate(key) => Some(*key),
            _ => None,
        })
        .or(picked)
}

/// Show a select of *names* with *current* picked; return the picked index.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn pick(
    ui: &mut Ui,
    id: &'static str,
    label: &'static str,
    names: &[String],
    current: usize,
) -> usize {
    let mut picked = current;
    let entries: Vec<Entry<usize>> = names
        .iter()
        .enumerate()
        .map(|(at, name)| Entry::new(at, name.clone()))
        .collect();
    ui.push_id(id, |ui| {
        let _ = Select::new(label, Bind::bound(&mut picked), &entries)
            .sizing(CONTROL_SIZING)
            .show(ui);
    });
    picked
}

/// The `"true"` spelling a check box writes into a dialog's frozen field map; the other value is
/// `"false"`. The field map holds text, so the protocol lives in one named place.
pub(crate) const FIELD_ON: &str = "true";

/// Show a check box bound to a dialog's `"true"`/`"false"` field; return the new value when it
/// changed.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn stack_flag(
    ui: &mut Ui,
    state: &AppState,
    id: &'static str,
    label: &'static str,
) -> Option<bool> {
    let stored = state.dialogs.field(id) == Some(FIELD_ON);
    let mut on = stored;
    ui.push_id(id, |ui| {
        let _ = Checkbox::new(Bind::bound(&mut on)).label(label).show(ui);
    });
    (on != stored).then_some(on)
}

/// Show a radio group over its frozen `_radio` controls; *options* pairs each value with its frozen
/// id and its label. Return the value picked this pass.
///
/// The group's visible caption stands above its members, as the design's `.field label` does, and
/// the members sit in one horizontal row. The row takes `Spatial` navigation, so Up and Down move
/// between rows while Left and Right move between members.
#[expect(
    clippy::excessive_nesting,
    clippy::too_many_arguments,
    reason = "the layout nests one builder closure per container, which the egui builder API requires and a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn radio_group(
    ui: &mut Ui,
    group: &'static str,
    picked: u8,
    options: &[(u8, &'static str, &'static str)],
) -> u8 {
    let mut chosen = picked;
    ui.push_id(group, |ui| {
        field_caption(ui, group);
        let _ = RadioGroup::new(group, Bind::bound(&mut chosen))
            .nav(NavShape::Spatial)
            .show(ui, |ui, _| {
                ui.horizontal(|ui| {
                    for (value, name, label) in options {
                        ui.push_id(*name, |ui| {
                            let _ = Radio::new(*value).label(*label).show(ui);
                        });
                    }
                });
            });
    });
    chosen
}

/// Show a notice under a frozen id.
#[expect(
    clippy::too_many_arguments,
    reason = "the notice takes its frozen id, its tone and the message it shows, three independent inputs"
)]
pub(crate) fn notice(ui: &mut Ui, id: &'static str, tone: Tone, message: impl Into<String>) {
    ui.push_id(id, |ui| {
        let _ = Notice::new(tone, message.into()).show(ui);
    });
}

/// Show a read-only value under a frozen id, after its caption.
#[expect(
    clippy::too_many_arguments,
    reason = "the stat row takes its frozen id, its caption and the value it shows under it, three independent inputs"
)]
pub(crate) fn value(
    ui: &mut Ui,
    id: &'static str,
    caption: &'static str,
    value: impl Into<String>,
) {
    ui.push_id(id, |ui| {
        ui.vertical(|ui| {
            // The caption reads muted and small, as the design's field captions do.
            let _ = Text::new(caption)
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
            let _ = Text::new(value.into()).show(ui);
        });
    });
}

// --------------------------------------------------------------------- tables

/// One row of a dialog table: its accessible label and its cells.
#[derive(Default)]
pub(crate) struct TableRow {
    /// The row's label, which also names it to assistive technology.
    pub(crate) label: String,
    /// The row's cells, by column.
    pub(crate) cells: Vec<(ColumnKey, String)>,
    /// The row's cells drawn as a badge, by column.
    pub(crate) badges: Vec<(ColumnKey, BadgeCell)>,
}

/// One cell drawn as a badge in a tone, over its column's text.
pub(crate) struct BadgeCell {
    /// The badge's text.
    pub(crate) text: String,
    /// The badge's tone.
    pub(crate) tone: Tone,
}

/// A dialog table's columns and rows.
pub(crate) struct TableData {
    /// The table's columns: their design widths and weights.
    pub(crate) fit: Vec<FitColumn>,
    /// The table's rows.
    pub(crate) rows: Vec<TableRow>,
}

impl TableData {
    /// Return the label of the row at *key*.
    fn label(&self, key: usize) -> String {
        self.rows
            .get(key)
            .map_or_else(String::new, |row| row.label.clone())
    }
}

/// The table's rows as a keyed collection source.
struct Rows<'a>(&'a TableData);

impl DisplayOrder<usize> for Rows<'_> {
    fn len(&self) -> usize {
        self.0.rows.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.rows.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0
            .rows
            .get(at)
            .map(|row| Cow::Borrowed(row.label.as_str()))
    }
}

impl ItemSource<usize> for Rows<'_> {}

/// A list of plain lines as a keyed collection source.
struct Lines<'a>(&'a [String]);

impl DisplayOrder<usize> for Lines<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|line| Cow::Borrowed(line.as_str()))
    }
}

impl ItemSource<usize> for Lines<'_> {}

/// Show one dialog table; return the row picked this pass, when it differs from *selected*.
#[expect(
    clippy::excessive_nesting,
    clippy::too_many_arguments,
    reason = "the layout nests one builder closure per container, which the egui builder API requires and a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
pub(crate) fn table(
    ui: &mut Ui,
    state: &mut AppState,
    name: &'static str,
    data: &TableData,
    visible: u16,
    empty: &'static str,
    selected: Option<usize>,
) -> Option<usize> {
    let mut selection = selected.map_or_else(Selection::default, Selection::single);
    ui.push_id(name, |ui| {
        // The room is measured at the table's own call site: a docked or scoped parent reports a
        // wider room than the table gets.
        fitted_table(
            ui,
            state,
            TableFit {
                table: name,
                columns: &data.fit,
                show: |ui: &mut Ui, specs| {
                    Table::<usize>::new(name, specs)
                        .striped(true)
                        .max_rows(visible)
                        .empty(empty)
                        .selection(Bind::bound(&mut selection))
                        .show_items(ui, &Rows(data), &mut |key, icx| {
                            let mut row = ListRow::new(data.label(*key))
                                .cells(icx.cells())
                                .striped(icx.row.striped);
                            if let Some(entry) = data.rows.get(*key) {
                                for (column, text) in &entry.cells {
                                    row = row.cell(column.clone(), text.clone());
                                }
                                for (column, badge) in &entry.badges {
                                    row = row.cell_field(column.clone(), badge_of(badge), |_| {});
                                }
                            }
                            row
                        })
                        .events
                },
            },
        );
    });
    if selection.lead == selected {
        None
    } else {
        selection.lead
    }
}

/// Return the badge a row's badge cell draws.
fn badge_of(cell: &BadgeCell) -> Badge {
    Badge::new(cell.text.clone()).variant(Variant::look(Emphasis::Soft, cell.tone))
}
