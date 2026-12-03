// SPDX-License-Identifier: GPL-3.0-only

//! The `main_frame` console on the `ArtCraft` docked shell.
//!
//! The shell holds the title bar (with the in-window menu bar where no platform bar is installed), the tool
//! rail, the workspace and the status bar. The workspace holds the
//! ride header, the two flattened clocks (`Progress` plus a numeric read-out), the plate-entry row, and the two
//! docked panels: the crossings feed and the Riders / Needs Review review notebook.
//!
//! Every control keeps its frozen §15b id through `ui.push_id` and its accessible name. The ride state never
//! reads by colour alone: the badge beside the state label spells the same word. The console reads the
//! presenter models; it makes no decision of its own.

use std::borrow::Cow;

use craft::behavior::{ColumnKey, DisplayOrder, IconId, ItemSource, Selection};
use craft::egui::{Align, Color32, Id, Layout, Sense, Ui, UiBuilder, Vec2, vec2};
use craft::theme::variant::{Emphasis, Tone};
use craft::theme::{Srgba, TypeRole, Variant};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{
    Bind, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::display::{Badge, Divider, Progress, Shade, Text};
use craft::ui::fonts::FontRef;
use craft::ui::list::ListRow;
use craft::ui::notices::{Notice, NoticeAction};
use craft::ui::primitives::{DocRun, IconSpec};
use craft::ui::runtime::env::{Env, WindowKey};
use craft::ui::shell::{AppShell, Title, TitleBar};
use craft::ui::style::{DataColor, UiTokens};
use craft::ui::table::Table;
use craft::ui::tabs::{Tab, TabStrip};
use craft::ui::text::TextField;
use rivercrossing_ride::{RideStatus, RosterView};

use super::dialogs::tab_pick;
use super::menu;
use crate::ui::action::enable::{GateState, enabled, entry_open, ride_open};
use crate::ui::action::id::{
    ActionId, MI_AUDIT_TRAIL, MI_CHECK_RIDER_ISSUES, MI_OPEN_LIBRARY, MI_RIDER_EDITOR,
    MI_STANDINGS, MI_START_RIDE, MI_STOP_RIDE, MI_TEAM_EDITOR, MI_UNDO_CROSSING, WX_ID_PREFERENCES,
};
use crate::ui::layout;
use crate::ui::presenters::console as labels;
use crate::ui::presenters::data_source::{
    self, Counters, FeedRow, ReviewRow, StopLight, format_duration,
};
use crate::ui::state::{AppState, ConsoleTab};
use crate::ui::table_fit::{FitColumn, TableFit, fitted_table};
use crate::ui::window::APP_NAME;

#[cfg(test)]
mod tests;

/// The status label's text when no ride is open.
const NO_RIDE: &str = "NO RIDE";

/// The read-out of a statistic with no value yet: the mockup's em dash.
const NO_VALUE: &str = "—";

/// The plate field's hint while the entry is closed.
const ENTRY_CLOSED_HINT: &str = "start the ride to record";

/// The plate field's hint while the entry is open.
const ENTRY_OPEN_HINT: &str = "Plate";

/// The search field's accessible name.
const SEARCH_LABEL: &str = "Search crossings";

/// The last-crossing line with no crossings yet.
const NO_CROSSINGS: &str = "No crossings yet";

/// The crossings feed's visible rows before it scrolls inside its panel.
const FEED_ROWS: u16 = 8;

/// The review tables' visible rows before they scroll inside their panel.
const REVIEW_ROWS: u16 = 8;

/// The clock read-out's point size: the mockup's `.readout` 22 px.
const CLOCK_READING_SIZE: f32 = 22.0;

/// The Start and Stop ride buttons, gated by and dispatching their §15 actions.
const RUN_BUTTONS: [(ActionId, &str, Variant); 2] = [
    (MI_START_RIDE, labels::START_RIDE_LABEL, Variant::PRIMARY),
    (MI_STOP_RIDE, labels::STOP_RIDE_LABEL, Variant::SECONDARY),
];

/// The tool rail: the seven navigation entries, each dispatching the same action as the menu.
///
/// The labels are the design's rail words (`design/mockups/index.html`, `.app-rail`), shorter than
/// the registry's own: the rail is a fixed-width column, and a full action label elides in it. The
/// icons are catalog meanings, so the set follows the theme's icon pack.
const RAIL: [(ActionId, &str, &str); 7] = [
    (MI_OPEN_LIBRARY, "Library", "folder_open"),
    (MI_RIDER_EDITOR, "Riders", "grid"),
    (MI_TEAM_EDITOR, "Teams", "layers"),
    (MI_CHECK_RIDER_ISSUES, "Issues", "warning"),
    (MI_STANDINGS, "Standings", "gauge"),
    (MI_AUDIT_TRAIL, "Audit", "clock"),
    (WX_ID_PREFERENCES, "Settings", "settings"),
];

/// The crossing's wall-clock column.
const TIME: ColumnKey = ColumnKey::new("time");
/// The crossings feed's label and plate columns.
const NAME: ColumnKey = ColumnKey::new("name");
/// The team column.
const TEAM: ColumnKey = ColumnKey::new("team");
/// The plate column.
const PLATE: ColumnKey = ColumnKey::new("plate");
/// The dealt-card column.
const CARD: ColumnKey = ColumnKey::new("card");
/// The lap column.
const LAP: ColumnKey = ColumnKey::new("lap");
/// The lap-time column.
const LAP_TIME: ColumnKey = ColumnKey::new("lap_time");
/// The total-time column.
const TOTAL: ColumnKey = ColumnKey::new("total");
/// The review-issue column.
const ISSUE: ColumnKey = ColumnKey::new("issue");

/// The crossings feed's stored widths, keyed by this table id.
const FEED_TABLE: &str = "crossings_list";
/// The review roster's stored widths.
const RIDERS_TABLE: &str = "console_riders_list";
/// The flagged-crossings table's stored widths.
const FLAGGED_TABLE: &str = "flagged_list";

/// Show the whole console on the docked shell.
pub(crate) fn show(ui: &mut Ui, state: &mut AppState, menu_bar: bool) {
    AppShell::new(WindowKey::main())
        .title_bar(move |ui, _, state: &mut AppState| {
            title_bar(ui, state, menu_bar);
        })
        .status(true, |ui, _, state| status_bar(ui, state))
        .body_label("Console")
        .body(|ui, _, state| body(ui, state))
        .show(ui, state);
}

// ----------------------------------------------------------------- title bar

/// Show the title bar: the in-window menu bar where no platform bar is installed, then the product and ride title.
///
/// The title is leading content, not the bar's own `Title`: a bar title sits in the gap, centred,
/// which is not the design's left-aligned `RiverCrossing — <ride>` (`design/mockups/index.html`,
/// `.app-titlebar`). With the frame's own title bar hidden, this is the window's only title row.
fn title_bar(ui: &mut Ui, state: &mut AppState, menu_bar: bool) {
    let _ = TitleBar::new().show_titled(
        ui,
        Title::new(""),
        |ui, _| {
            if menu_bar {
                menu::show(ui, state);
            }
            let _ = Text::new(ride_title(state)).show(ui);
        },
        |_, _| {},
    );
}

/// Return the title bar's text: the product name, with the ride's name when one is open.
fn ride_title(state: &AppState) -> String {
    match &state.ride {
        Some(ride) => format!("{APP_NAME} — {}", ride.config.name),
        None => APP_NAME.to_owned(),
    }
}

// -------------------------------------------------------------------- the rail

/// The height of the feed's heading row: the title, the count and the search field.
const SEARCH_ROW_HEIGHT: f32 = 24.0;

/// The ride header card's height: one row of statistics.
const HEADER_CARD_HEIGHT: f32 = 56.0;

/// The header card's `Current lap` slot: the room the design gives the lap at the card's end.
const LAP_SLOT_WIDTH: f32 = 96.0;

/// The clock card's height: the design's pair of clocks under the ride header.
const CLOCK_CARD_HEIGHT: f32 = 64.0;

/// The plate-entry card's height: one row of controls.
const ENTRY_CARD_HEIGHT: f32 = 56.0;

/// The rail's width: 118 points, spent deliberately on the rail's words.
///
/// The approved mockup's rail column is 58 px (`design/mockups/chrome.css`, `.app-rail`), with each
/// word set at 9.5 px under its glyph. This app shows the same words at its own caption size, so its
/// rail is wider than the mockup's and the slot follows the content.
const RAIL_WIDTH: f32 = 118.0;

/// The rail hint for a ride-gated entry while no ride is open.
const NEEDS_RIDE: &str = "Open a ride first";

/// The rail hint for the Teams entry on a solo-only ride.
const MIXED_RIDES_ONLY: &str = "Mixed rides only";

/// The rail hint for the Audit entry before the ride has an audit row.
const NO_AUDIT_ROWS: &str = "No audit rows yet";

/// The rail hint for a muted entry that no other sentence explains.
const NOT_AVAILABLE_NOW: &str = "Not available now";

/// Show the tool rail: one navigation button per entry, each gated and dispatching its §15 action.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn rail(ui: &mut Ui, state: &mut AppState) {
    let gate = state.gate();
    let column = vec2(RAIL_WIDTH, ui.available_height());
    ui.allocate_ui_with_layout(column, Layout::top_down(Align::Center), |ui| {
        for (id, label, icon) in RAIL {
            let on = state.implemented(id) && enabled(id, &gate);
            let hint = rail_hint(id, gate);
            ui.push_id(id.as_str(), |ui| {
                if rail_entry(ui, label, icon, on, hint) {
                    rail_activate(state, id, on, hint);
                }
            });
        }
    });
}

/// Run a clicked rail entry, or name why it cannot run.
///
/// The rail mutes an entry it cannot run but never swallows its click: a muted click opens the
/// feature-unavailable dialog with the entry's hint, so the operator sees the reason instead of a
/// dead cell (`CODINGSTANDARDS-UX.md` §5: never fail silently). An entry with no hint falls back to
/// the generic sentence.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn rail_activate(state: &mut AppState, id: ActionId, enabled: bool, hint: Option<&'static str>) {
    if enabled {
        let _ = state.act(id);
        return;
    }
    state.open_unavailable(hint.unwrap_or(NOT_AVAILABLE_NOW));
}

/// Return why a rail entry is muted, or `None` when it can run.
///
/// The rail already asks [`enabled`] for the entry's state; this names the gate input that a muted
/// entry waits on, so the cell explains itself instead of reading as broken
/// (`CODINGSTANDARDS-UX.md` §7: a greyed-out control with no explanation is worse than no gating).
/// With no ride open, every muted entry waits on the ride; with one open, the two gate inputs that
/// mute a rail entry name themselves, and an entry the rail mutes for another reason carries the
/// generic sentence rather than a wrong one.
fn rail_hint(action: ActionId, gate: GateState) -> Option<&'static str> {
    if enabled(action, &gate) {
        return None;
    }
    if !ride_open(gate.phase) {
        return Some(NEEDS_RIDE);
    }
    let hint = match action {
        MI_TEAM_EDITOR => MIXED_RIDES_ONLY,
        MI_AUDIT_TRAIL => NO_AUDIT_ROWS,
        _ => NOT_AVAILABLE_NOW,
    };
    Some(hint)
}

/// Show one rail entry: the icon over its word, in a cell of its own.
///
/// The design stacks them (`design/mockups/index.html`, `.app-rail`), which a craft `Button` cannot
/// do — it puts the icon beside the label. The cell keeps the button's contract by hand: it senses
/// a click, fills under the pointer, and reports itself to assistive technology as a button named
/// by its word.
///
/// A muted cell still acts: its click opens the feature-unavailable dialog, so the cell senses
/// clicks and reports itself enabled. Only its fill and its ink shade stay muted. It also carries
/// *hint* as its tooltip and its accessible description, so the reason it is muted is never
/// hover-only for the pointer and never silent for a screen reader.
///
/// Each cell's id comes from the [`Ui::push_id`] scope that [`rail`] opens, so the hover belongs to
/// one entry and the fill never lights a neighbour.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn rail_entry(
    ui: &mut Ui,
    label: &'static str,
    icon: &'static str,
    enabled: bool,
    hint: Option<&'static str>,
) -> bool {
    let env = Env::of(ui);
    let pad = env.tokens.space.pad.regular;
    let (rect, response) =
        ui.allocate_exact_size(vec2(RAIL_WIDTH, RAIL_ENTRY_HEIGHT), Sense::click());
    if enabled && response.hovered() {
        let fill = Color32::from(Srgba::from(env.tokens.color.state.hover));
        let corners = UiTokens::corner(env.tokens.shape.radius.control);
        ui.painter().rect_filled(rect.shrink(2.0), corners, fill);
    }
    let icon_rect = craft::egui::Rect::from_center_size(
        craft::egui::pos2(rect.center().x, rect.top() + pad + 8.0),
        craft::egui::Vec2::splat(16.0),
    );
    ui.scope_builder(UiBuilder::new().max_rect(icon_rect), |ui| {
        let _ = craft::ui::display::Icon::new(IconSpec::svg(IconId::new(icon))).show(ui);
    });
    let caption = craft::egui::Rect::from_min_max(
        craft::egui::pos2(rect.left(), icon_rect.bottom() + 2.0),
        rect.max,
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(caption)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            let shade = if enabled { Shade::Normal } else { Shade::Muted };
            let _ = Text::new(label)
                .role(TypeRole::Caption)
                .shade(shade)
                .show(ui);
        },
    );
    // The cell acts whether or not the gate lets it run, so it is enabled for assistive
    // technology; the gate reason rides in the description below.
    response
        .widget_info(|| craft::egui::WidgetInfo::labeled(craft::egui::Role::Button, true, label));
    let response = match hint {
        Some(hint) => response.on_hover_text(hint),
        None => response,
    };
    response.clicked()
}

/// The height of one rail entry: the icon, a gap, and its word.
const RAIL_ENTRY_HEIGHT: f32 = 54.0;

// ----------------------------------------------------------------- status bar

/// Show the status bar: the six count chips and the ride, export or notice read-out.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn status_bar(ui: &mut Ui, state: &mut AppState) {
    let counters = counters(state);
    let readout = status_readout(state);
    let exported = state.exported_file.clone();
    ui.push_id("main_statusbar", |ui| {
        let _ = Bar::new("Status", BarKind::Status).show(ui, |ui, _| {
            chip(
                ui,
                "crossings_count_lbl",
                format!("Crossings {}", counters.crossings),
            );
            chip(
                ui,
                "cards_count_lbl",
                format!("Cards dealt {}", counters.cards_dealt),
            );
            chip(
                ui,
                "on_course_lbl",
                format!("On course {}", counters.on_course),
            );
            chip(
                ui,
                "shoe_lbl",
                format!("Shoe {}/{}", counters.shoe_remaining, counters.shoe_total),
            );
            chip(
                ui,
                "riders_count_lbl",
                format!("Riders {}", counters.riders),
            );
            chip(ui, "teams_count_lbl", format!("Teams {}", counters.teams));
            let _ = Divider::vertical().show(ui);
            if let Some(path) = &exported {
                if export_notice(ui, path) {
                    state.open_export = Some(path.clone());
                    state.exported_file = None;
                }
            } else {
                let _ = Text::new(readout.clone()).show(ui);
            }
        });
    });
}

/// Show the finished export's success notice; return whether the operator chose Open.
///
/// The notice names the file, not its directory, and offers the one next step the operator wants.
fn export_notice(ui: &mut Ui, path: &std::path::Path) -> bool {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    ui.push_id("export_notice", |ui| {
        Notice::new(Tone::Good, format!("Exported {file}"))
            .action(NoticeAction::new("Open"))
            .show(ui)
            .action
            == Some(0)
    })
    .inner
}

/// Show one count chip under its frozen id.
fn chip(ui: &mut Ui, id: &'static str, label: String) {
    ui.push_id(id, |ui| {
        let _ = Badge::new(label)
            .variant(Variant::look(Emphasis::Solid, Tone::Neutral))
            .show(ui);
    });
}

/// Return the ride's counters, or the all-zero counters with no ride.
fn counters(state: &AppState) -> Counters {
    match &state.ride {
        Some(ride) => data_source::counters(&ride.engine, &ride.roster),
        None => empty_counters(),
    }
}

/// Return the status read-out: the last notice, else the ride's state word and elapsed time.
///
/// The design's bar reads `Shift 1 · RUNNING · 02:14:07` (`design/mockups/index.html`,
/// `.app-statusbar`); this app has no shift, so the word and the elapsed time carry it. No notice
/// carries a file path: the store's paths belong in the log.
fn status_readout(state: &AppState) -> String {
    if let Some(notice) = &state.notice {
        return notice.clone();
    }
    let word = status_word(state);
    if state.ride.is_none() {
        return word;
    }
    let (elapsed, _, _) = clock_readings(state);
    format!("{word} · {}", format_duration(elapsed))
}

/// Return the ride state's word, or the no-ride word.
fn status_word(state: &AppState) -> String {
    let (status, stopped) = match &state.ride {
        Some(ride) => (Some(ride.engine.state()), ride.engine.stopped()),
        None => (None, false),
    };
    status.map_or_else(
        || NO_RIDE.to_owned(),
        |status| data_source::status_text(status, stopped),
    )
}

// ------------------------------------------------------------------ workspace

/// Show the workspace: the header, the clocks, the entry row and the two docked panels.
fn body(ui: &mut Ui, state: &mut AppState) {
    // The design's workspace is a rail column beside everything else (`design/mockups/index.html`,
    // `.app-body`): the rail spans the header, the clocks, the entry row and the docks. It is body
    // content, not a shell slot, because the slot measures its extent from the content it clips —
    // a button elided to that measure would hold the rail at the ellipsis width for ever.
    let full = ui.available_size();
    ui.horizontal_top(|ui| {
        rail(ui, state);
        let _ = Divider::vertical().show(ui);
        // The workspace takes the rest of the body, and the docks take the rest of the workspace:
        // a nested `ui.vertical` sizes to its content, which leaves the docks a strip and the
        // window a dead band under them. The width is handed down, because a nested layout reports
        // a room wider than the window and the second card then draws past the right edge.
        let used = ui.cursor().left();
        let gutter = Env::of(ui).tokens.space.pad.regular;
        let rest = vec2((full.x - used - gutter).max(0.0), full.y);
        ui.allocate_ui_with_layout(rest, Layout::top_down(Align::Min), |ui| {
            header(ui, state, rest.x);
            clocks_row(ui, state, rest.x);
            entry_row(ui, state, rest.x);
            docks(ui, state);
        });
    });
}

/// Show the header strip: the status badge, the logo tile, the ride identity and the current lap.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn header(ui: &mut Ui, state: &mut AppState, width: f32) {
    let (light, word, lap) = ride_identity(state);
    card(ui, width, HEADER_CARD_HEIGHT, |ui, rect| {
        // Two placed regions: the badge, the word and the statistics on the left, the lap at the
        // card's end where the design puts it. A right-to-left child in the same row only took the
        // width the statistics had already left.
        let pad = Env::of(ui).tokens.space.pad.regular;
        let inner = rect.shrink(pad);
        let left = craft::egui::Rect::from_min_max(
            inner.min,
            craft::egui::pos2(inner.right() - LAP_SLOT_WIDTH - pad, inner.bottom()),
        );
        let lap_rect = craft::egui::Rect::from_min_max(
            craft::egui::pos2(inner.right() - LAP_SLOT_WIDTH, inner.top()),
            inner.max,
        );
        let bounded = |rect| {
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min))
        };
        ui.scope_builder(bounded(left), |ui| {
            ui.push_id("ride_status_panel", |ui| {
                ui.horizontal(|ui| {
                    // The design draws one badge; the lamp's id and the label's id both name it, so
                    // the state word reads once and neither frozen control leaves the contract.
                    ui.push_id("ride_status_light", |ui| {
                        ui.push_id("ride_status_lbl", |ui| {
                            ride_badge(ui, light, word);
                        });
                    });
                    ui.add_space(Env::of(ui).tokens.space.pad.regular);
                    logo_tile(ui, state);
                    ui.add_space(Env::of(ui).tokens.space.pad.regular);
                    ride_values(ui, state);
                });
            });
        });
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(lap_rect)
                .layout(Layout::right_to_left(Align::Min)),
            |ui| {
                let reading = lap.map_or_else(|| NO_VALUE.to_owned(), |lap| lap.to_string());
                stat(
                    ui,
                    "current_lap_lbl",
                    "Current lap",
                    reading,
                    LAP_SLOT_WIDTH,
                );
            },
        );
    });
}

/// Return the stop-light mode, the state word and the current lap, when a ride is open.
fn ride_identity(state: &AppState) -> (StopLight, String, Option<u32>) {
    let (status, stopped, lap) = match &state.ride {
        Some(ride) => (
            Some(ride.engine.state()),
            ride.engine.stopped(),
            Some(data_source::current_lap(ride.engine.crossings())),
        ),
        None => (None, false, None),
    };
    let light = data_source::stop_light_mode(status, stopped);
    let word = status.map_or_else(
        || NO_RIDE.to_owned(),
        |status| data_source::status_text(status, stopped),
    );
    (light, word, lap)
}

/// Show the ride status badge in its state tone.
fn ride_badge(ui: &mut Ui, light: StopLight, word: String) {
    let variant = match light {
        StopLight::Off => Variant::look(Emphasis::Soft, Tone::Neutral),
        StopLight::Green => Variant::look(Emphasis::Soft, Tone::Good),
        StopLight::Yellow => Variant::look(Emphasis::Soft, Tone::Warn),
        StopLight::Red => Variant::look(Emphasis::Soft, Tone::Bad),
    };
    let _ = Badge::new(word).variant(variant).show(ui);
}

/// Show the ride header's logo tile: the organizer's logo, or the design's placeholder.
fn logo_tile(ui: &mut Ui, state: &AppState) {
    let path = state
        .ride
        .as_ref()
        .and_then(|ride| ride.config.logo_path.as_deref());
    crate::ui::logo::tile(ui, state, path);
}

/// The ride header's six read-outs: each value's frozen id, its caption and its cell width.
const HEADER_STATS: [(&str, &str, f32); 6] = [
    ("ride_name_value", "Ride", 170.0),
    ("ride_date_value", "Date", 100.0),
    ("ride_venue_value", "Venue", 120.0),
    ("ride_organizer_value", "Organizer", 110.0),
    ("ride_scorer_value", "Scorer", 100.0),
    ("ride_lap_km_value", "Lap km", 70.0),
];

/// Show the six ride identity read-outs, every one an em dash until a ride is open.
fn ride_values(ui: &mut Ui, state: &AppState) {
    let blank = || NO_VALUE.to_owned();
    let (name, date, venue, organizer, scorer, lap_km) = match &state.ride {
        Some(ride) => (
            ride.config.name.clone(),
            format_date(ride.config.event_date),
            ride.config.venue.clone(),
            ride.config.organizer.clone(),
            ride.config.scorer.clone(),
            format!("{:.1}", ride.config.lap_km),
        ),
        None => (blank(), blank(), blank(), blank(), blank(), blank()),
    };
    let values = [name, date, venue, organizer, scorer, lap_km];
    for ((id, caption, width), value) in HEADER_STATS.into_iter().zip(values) {
        stat(ui, id, caption, value, width);
    }
}

/// Show one label-over-value statistic, the design's header unit; the value carries its frozen id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn stat(ui: &mut Ui, id: &'static str, caption: &'static str, value: String, width: f32) {
    // A fixed cell per statistic keeps the captions and their values in columns; sizing to content
    // ran the line together, and one shared width wrapped the ride's name.
    let cell = vec2(width, ui.available_height());
    let layout = Layout::top_down(Align::Min);
    let _ = ui.allocate_ui_with_layout(cell, layout, |ui| {
        ui.set_min_width(width);
        let _ = Text::new(caption)
            .role(TypeRole::Caption)
            .shade(Shade::Muted)
            .show(ui);
        let _ = Text::new(value)
            .id(Id::unique(id))
            .role(TypeRole::Label)
            .show(ui);
    });
}

/// Show the two flattened clock columns.
fn clocks_row(ui: &mut Ui, state: &mut AppState, width: f32) {
    let (elapsed, remaining, total) = clock_readings(state);
    let views = [
        ClockView {
            panel: "elapsed_clock_panel",
            clock: "elapsed_clock",
            label: "clock_elapsed_lbl",
            caption: "Elapsed",
            fraction: data_source::clock_fraction(elapsed, total),
            reading: format_duration(elapsed),
        },
        ClockView {
            panel: "remaining_clock_panel",
            clock: "remaining_clock",
            label: "clock_remaining_lbl",
            caption: "Remaining",
            fraction: data_source::clock_fraction(remaining, total),
            reading: format_duration(remaining),
        },
    ];
    // Two equal cards across the workspace, as the design lays them out.
    let gap = Env::of(ui).tokens.space.pad.regular;
    let half = ((width - gap - gap) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        for (index, view) in views.into_iter().enumerate() {
            if index > 0 {
                ui.add_space(gap);
            }
            clock_column(ui, view, half);
        }
    });
}

/// Return the elapsed, remaining and planned seconds the clocks read.
fn clock_readings(state: &AppState) -> (f64, f64, f64) {
    match &state.ride {
        Some(ride) => {
            let seconds = data_source::clock_seconds(&ride.engine, state.clock_frozen);
            let total = f64::from(ride.config.planned_duration_s);
            if ride.engine.state() == RideStatus::Draft {
                (0.0, 0.0, total)
            } else {
                (seconds, (total - seconds).max(0.0), total)
            }
        }
        None => (0.0, 0.0, 0.0),
    }
}

/// One clock column's frozen ids, caption, progress and read-out.
struct ClockView {
    /// The `*_clock_panel` id.
    panel: &'static str,
    /// The `*_clock` id of the progress bar.
    clock: &'static str,
    /// The `clock_*_lbl` id of the numeric read-out.
    label: &'static str,
    /// The visible caption.
    caption: &'static str,
    /// The bar's filled fraction.
    fraction: f32,
    /// The numeric read-out.
    reading: String,
}

/// Show one clock column: the caption and read-out over the progress bar.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn clock_column(ui: &mut Ui, view: ClockView, width: f32) {
    let ClockView {
        panel,
        clock,
        label,
        caption,
        fraction,
        reading,
    } = view;
    card(ui, width, CLOCK_CARD_HEIGHT, |ui, _| {
        ui.push_id(panel, |ui| {
            ui.horizontal(|ui| {
                let _ = Text::new(caption)
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.push_id(label, |ui| {
                        // The mockup sets the read-out in the mono face at 22 px (`.readout`);
                        // `Text::spans` ignores the type role, so the span names its own colour.
                        let ink = DataColor::new(Color32::from(Srgba::from(
                            Env::of(ui).tokens.color.text.normal,
                        )));
                        let span = DocRun::new(
                            reading.as_str(),
                            FontRef::monospace(),
                            CLOCK_READING_SIZE,
                            ink,
                        );
                        let _ = Text::spans(&[span]).show(ui);
                    });
                });
            });
            ui.push_id(clock, |ui| {
                let _ = Progress::new(fraction)
                    .label(caption)
                    .sizing(Sizing::FillWidth)
                    .show(ui);
            });
        });
    });
}

// ------------------------------------------------------------------ entry row

/// Show the Start and Stop buttons, the plate field, Record and Undo, and the last-crossing line.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn entry_row(ui: &mut Ui, state: &mut AppState, width: f32) {
    let entry_open = entry_open(state.phase());
    let hint = if entry_open {
        ENTRY_OPEN_HINT
    } else {
        ENTRY_CLOSED_HINT
    };
    let last = last_crossing(state);
    let gate = state.gate();
    card(ui, width, ENTRY_CARD_HEIGHT, |ui, _| {
        ui.horizontal(|ui| {
            run_buttons(ui, state, gate);
            ui.add_space(Env::of(ui).tokens.space.pad.regular);
            let submitted = ui
                .push_id("plate_input", |ui| {
                    TextField::new(labels::PLATE_LABEL, Bind::bound(&mut state.plate))
                        .placeholder(hint)
                        .submits()
                        .enabled(entry_open)
                        .show(ui)
                        .submitted
                })
                .inner;
            if submitted {
                state.submit_plate();
            }
            ui.push_id("record_btn", |ui| {
                let clicked = Button::new(labels::RECORD_LABEL)
                    .variant(Variant::PRIMARY)
                    .enabled(entry_open)
                    .show(ui)
                    .clicked();
                if clicked {
                    state.submit_plate();
                }
            });
            ui.push_id("undo_btn", |ui| {
                let clicked = Button::new(labels::UNDO_LABEL)
                    .variant(Variant::SECONDARY)
                    .enabled(enabled(MI_UNDO_CROSSING, &gate))
                    .show(ui)
                    .clicked();
                if clicked {
                    let _ = state.act(MI_UNDO_CROSSING);
                }
            });
            ui.push_id("last_crossing_lbl", |ui| {
                let _ = Text::new(last).shade(Shade::Muted).show(ui);
            });
        });
    });
}

/// Show the Start and Stop buttons, each gated by and dispatching its §15 action.
fn run_buttons(ui: &mut Ui, state: &mut AppState, gate: GateState) {
    for (id, label, variant) in RUN_BUTTONS {
        ui.push_id(id.as_str(), |ui| {
            let clicked = Button::new(label)
                .variant(variant)
                .enabled(enabled(id, &gate))
                .show(ui)
                .clicked();
            if clicked {
                let _ = state.act(id);
            }
        });
    }
}

/// Return the last-crossing line's text.
fn last_crossing(state: &AppState) -> String {
    match &state.ride {
        Some(ride) => data_source::feed_rows(&ride.engine, &ride.roster)
            .first()
            .map_or_else(|| NO_CROSSINGS.to_owned(), last_crossing_text),
        None => NO_CROSSINGS.to_owned(),
    }
}

/// Return one feed row's summary text.
fn last_crossing_text(row: &FeedRow) -> String {
    format!("Last: {} lap {}", row.plate, row.lap)
}

// ------------------------------------------------------------------- the docks

/// Show the crossings feed and the review notebook as two docked panels split by the main splitter.
fn docks(ui: &mut Ui, state: &mut AppState) {
    let handle = split_width(ui);
    let total = ui.available_width();
    let (feed, review) = layout::dock_widths(total, handle, state.dock_sash);
    let ceiling = layout::sash_ceiling(total, handle);
    // The room left in the workspace, measured from the allotted rect: `available_height` inside a
    // content-sized parent reports the content's own height, which leaves the docks a strip and a
    // dead band under them (`design/screenshots/current-ui/console-dark-window.jpg`, D13).
    let height = (ui.max_rect().bottom() - ui.cursor().top()).max(0.0);
    ui.horizontal_top(|ui| {
        dock(ui, feed, height, |ui| feed_panel(ui, state, height));
        split_handle(ui, state, vec2(handle, height), ceiling);
        dock(ui, review, height, |ui| review_panel(ui, state, height));
    });
}

/// Show the main splitter as a draggable handle: the pointer moves the sash, and a release saves it.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn split_handle(ui: &mut Ui, state: &mut AppState, room: Vec2, ceiling: f32) {
    ui.push_id("main_splitter", |ui| {
        let (rect, response) = ui.allocate_exact_size(room, Sense::drag());
        let active = response.hovered() || response.dragged();
        let env = Env::of(ui);
        let (colour, width) = if active {
            (env.tokens.color.state.hover, 2.0)
        } else {
            (env.tokens.color.line.border, 1.0)
        };
        let stroke = craft::egui::Stroke::new(width, Color32::from(Srgba::from(colour)));
        let x = rect.center().x;
        ui.painter().line_segment(
            [
                craft::egui::pos2(x, rect.top()),
                craft::egui::pos2(x, rect.bottom()),
            ],
            stroke,
        );
        response.widget_info(|| {
            craft::egui::WidgetInfo::labeled(craft::egui::Role::Splitter, true, "Main splitter")
        });
        if response.dragged() {
            state.dock_sash =
                (state.dock_sash + response.drag_delta().x).clamp(layout::FEED_MIN, ceiling);
        }
        if response.drag_stopped() {
            state.settings.splitter_sash = Some(state.saved_dock_sash());
            state.persist_settings();
        }
    });
}

/// Show one dock at `width` by `height`: a filling stack that offers the panel a definite room.
///
/// A `Panel` fills the room its host gives it, and a scrolling body reports that room as unbounded —
/// so without this wrapper the panel takes its content's height and leaves a dead band under it.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn dock(ui: &mut Ui, width: f32, height: f32, mut content: impl FnMut(&mut Ui)) {
    // An inline `Panel` sizes to its content and its scrolling body reports an unbounded room, so it
    // leaves the dead band the audit calls D13. The dock draws the panel surface at the rect it is
    // given and lays the content inside it, which is the design's card (`design/mockups/index.html`,
    // `.panel`).
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let env = Env::of(ui);
    let fill = Color32::from(Srgba::from(env.tokens.color.surface.panel));
    let corners = UiTokens::corner(env.tokens.shape.radius.panel);
    ui.painter().rect_filled(rect, corners, fill);
    let line = Color32::from(Srgba::from(env.tokens.color.line.border));
    ui.painter().rect_stroke(
        rect,
        corners,
        craft::egui::Stroke::new(1.0, line),
        craft::egui::StrokeKind::Inside,
    );
    let pad = env.tokens.space.pad.regular;
    let inside = UiBuilder::new()
        .max_rect(rect.shrink(pad))
        .layout(Layout::top_down(Align::Min));
    ui.scope_builder(inside, |ui| {
        content(ui);
    });
}

/// Paint a panel surface: the design's fill, hairline and corner radius.
fn surface(ui: &Ui, rect: craft::egui::Rect) {
    let env = Env::of(ui);
    let corners = UiTokens::corner(env.tokens.shape.radius.panel);
    let fill = Color32::from(Srgba::from(env.tokens.color.surface.panel));
    let line = Color32::from(Srgba::from(env.tokens.color.line.border));
    ui.painter().rect_filled(rect, corners, fill);
    ui.painter().rect_stroke(
        rect,
        corners,
        craft::egui::Stroke::new(1.0, line),
        craft::egui::StrokeKind::Inside,
    );
}

/// Show `content` on a panel card `width` by `height` points.
///
/// The surface is painted at the rect the layout gives, as the dock does, so the card takes exactly
/// that size whatever its content measures.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn card(ui: &mut Ui, width: f32, height: f32, content: impl FnOnce(&mut Ui, craft::egui::Rect)) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    surface(ui, rect);
    let pad = Env::of(ui).tokens.space.pad.regular;
    let inside = UiBuilder::new()
        .max_rect(rect.shrink(pad))
        .layout(Layout::top_down(Align::Min));
    ui.scope_builder(inside, |ui| content(ui, rect));
    ui.add_space(pad);
}

/// Return the splitter handle's width from the theme's pointer tolerance.
fn split_width(ui: &Ui) -> f32 {
    craft::ui::runtime::env::Env::of(ui).tokens.size.hit.target
}

/// Show the crossings feed panel: the search field over the feed table.
#[expect(
    clippy::excessive_nesting,
    clippy::too_many_lines,
    reason = "the layout nests one builder closure per container, which the egui builder API requires and one screen's widget order reads top to bottom in a single function"
)]
fn feed_panel(ui: &mut Ui, state: &mut AppState, room: f32) {
    let rows = feed_rows(state);
    let visible = data_source::filter_rows(&rows, &state.search);
    let show_lap_time = state.settings.show_lap_time;
    let show_total = state.settings.show_total_times;
    let columns = feed_columns(show_lap_time, show_total);
    let count = visible.len();
    dock(ui, ui.available_width(), room, |ui| {
        ui.horizontal(|ui| {
            panel_heading(ui, "Crossings", Some(count));
            let end = vec2(ui.available_width(), SEARCH_ROW_HEIGHT);
            ui.allocate_ui_with_layout(end, Layout::right_to_left(Align::Min), |ui| {
                ui.push_id("crossings_search", |ui| {
                    let _ =
                        TextField::search(SEARCH_LABEL, Bind::bound(&mut state.search)).show(ui);
                });
            });
        });
        let mut selection = Selection::<usize>::default();
        // The room is measured at the table's own call site: the docks nest twice, so an outer
        // measurement is wider than the feed gets.
        fitted_table(
            ui,
            state,
            TableFit {
                table: FEED_TABLE,
                columns: &columns,
                show: |ui: &mut Ui, specs| {
                    Table::<usize>::new("Crossings", specs)
                        .striped(true)
                        .max_rows(FEED_ROWS)
                        .empty(NO_CROSSINGS)
                        .selection(Bind::bound(&mut selection))
                        .show_items(ui, &FeedSource(&visible), &mut |key, icx| {
                            let mut row = ListRow::new(feed_time(&visible, *key))
                                .cells(icx.cells())
                                .striped(icx.row.striped);
                            if let Some(feed) = visible.get(*key) {
                                row = row
                                    .cell(PLATE, feed.plate.clone())
                                    .cell(NAME, feed.name.clone())
                                    .cell(TEAM, feed.team.clone())
                                    .cell(CARD, feed.card.clone().unwrap_or_default())
                                    .cell(LAP, feed.lap.to_string());
                                if show_lap_time {
                                    row = row.cell(LAP_TIME, format_duration(feed.lap_time));
                                }
                                if show_total {
                                    row = row.cell(TOTAL, format_duration(feed.total_time));
                                }
                            }
                            row
                        })
                        .events
                },
            },
        );
        open_crossing(state, &visible, selection.lead);
    });
}

/// Show a dock's heading band: its title, and the count the design puts beside it.
fn panel_heading(ui: &mut Ui, title: &'static str, count: Option<usize>) {
    ui.horizontal(|ui| {
        let _ = Text::new(title).show(ui);
        if let Some(count) = count {
            let _ = Text::new(format!("· {count}")).shade(Shade::Muted).show(ui);
        }
    });
}

/// Return the feed rows for the open ride, or none.
fn feed_rows(state: &AppState) -> Vec<FeedRow> {
    match &state.ride {
        Some(ride) => data_source::feed_rows(&ride.engine, &ride.roster),
        None => Vec::new(),
    }
}

/// Return the feed's row label: the crossing's time, or an empty label for a key off the end.
fn feed_time(rows: &[FeedRow], key: usize) -> String {
    rows.get(key)
        .map_or_else(String::new, |row| row.time.clone())
}

/// Return the feed's columns, with the two optional time columns when their settings are on.
fn feed_columns(show_lap_time: bool, show_total: bool) -> Vec<FitColumn> {
    // The design's feed: `Time · Plate · Name · Team · Card · Lap`, with the two time columns
    // behind the View settings (`design/mockups/index.html`, the console). Name and team take the
    // slack, so a long generated name is not clipped to `FIRST…`. The six base widths also sum to
    // the feed's floor (`layout::FEED_MIN`), so one edit keeps the floor and the design in step.
    let [time, plate, name, team, card, lap] = layout::FEED_BASE_WIDTHS;
    let mut columns = vec![
        FitColumn::new(TIME, "Time", time).numeric(),
        FitColumn::new(PLATE, "Plate", plate).numeric(),
        FitColumn::new(NAME, "Name", name).weight(2.0),
        FitColumn::new(TEAM, "Team", team).weight(1.0),
        FitColumn::new(CARD, "Card", card),
        FitColumn::new(LAP, "Lap", lap).numeric(),
    ];
    if show_lap_time {
        columns.push(FitColumn::new(LAP_TIME, "Lap time", 80.0).numeric());
    }
    if show_total {
        columns.push(FitColumn::new(TOTAL, "Total", 80.0).numeric());
    }
    columns
}

/// Open the selected crossing's detail, when the row names an entry.
fn open_crossing(state: &mut AppState, rows: &[FeedRow], lead: Option<usize>) {
    if let Some(feed) = lead.and_then(|key| rows.get(key))
        && !feed.entry.0.is_empty()
    {
        state.open_crossing_detail(&feed.entry, feed.lap);
    }
}

/// Show the review panel: the Riders / Needs Review notebook.
fn review_panel(ui: &mut Ui, state: &mut AppState, room: f32) {
    dock(ui, ui.available_width(), room, |ui| {
        let shown = tab_index(state.console_tab);
        let out = ui
            .push_id("review_notebook", |ui| {
                TabStrip::new("Review notebook").shown(shown).show_items(
                    ui,
                    &REVIEW_TABS,
                    &mut |key, _| Tab::new(tab_title(*key)).closable(false),
                )
            })
            .inner;
        if let Some(picked) = tab_pick(&out.response.events, out.picked) {
            state.console_tab = tab_of(picked);
        }
        match state.console_tab {
            ConsoleTab::Riders => riders_tab(ui, state),
            ConsoleTab::NeedsReview => review_tab(ui, state),
        }
    });
}

/// Return the tab key the displayed tab shows.
fn tab_index(tab: ConsoleTab) -> u8 {
    match tab {
        ConsoleTab::Riders => 0,
        ConsoleTab::NeedsReview => 1,
    }
}

/// Return the tab for a picked key.
fn tab_of(key: u8) -> ConsoleTab {
    if key == 0 {
        ConsoleTab::Riders
    } else {
        ConsoleTab::NeedsReview
    }
}

/// Return a tab's title.
fn tab_title(key: u8) -> &'static str {
    if key == 0 { "Riders" } else { "Needs Review" }
}

/// Show the live roster: name, plate and team.
#[expect(
    clippy::excessive_nesting,
    reason = "the layout nests one builder closure per container, which the egui builder API requires"
)]
fn riders_tab(ui: &mut Ui, state: &mut AppState) {
    let rows = rider_rows(state);
    let mut selection = Selection::<usize>::default();
    ui.push_id(RIDERS_TABLE, |ui| {
        let columns = rider_columns();
        fitted_table(
            ui,
            state,
            TableFit {
                table: RIDERS_TABLE,
                columns: &columns,
                show: |ui: &mut Ui, specs| {
                    Table::<usize>::new("Riders", specs)
                        .striped(true)
                        .max_rows(REVIEW_ROWS)
                        .empty("No riders")
                        .selection(Bind::bound(&mut selection))
                        .show_items(ui, &RiderSource(&rows), &mut |key, icx| {
                            let mut row = ListRow::new(rider_name(&rows, *key))
                                .cells(icx.cells())
                                .striped(icx.row.striped);
                            if let Some(rider) = rows.get(*key) {
                                row = row
                                    .cell(PLATE, rider.plate.clone())
                                    .cell(LAP, rider.laps.to_string());
                            }
                            row
                        })
                        .events
                },
            },
        );
    });
    if let Some(key) = selection.lead
        && let Some(rider) = rows.get(key)
    {
        state.open_rider_at(&rider.plate);
    }
}

/// One live roster row.
struct RiderRow {
    /// The rider's resolved plate.
    plate: String,
    /// The rider's full name.
    name: String,
    /// The laps the rider's entry has crossed, as the design's review table shows them.
    laps: u32,
}

/// Return the live roster's flattened rows.
fn rider_rows(state: &AppState) -> Vec<RiderRow> {
    let Some(ride) = &state.ride else {
        return Vec::new();
    };
    // Each entry's laps: its crossings, counted once for every rider of the entry.
    let mut laps: std::collections::HashMap<&rivercrossing_ride::EntryId, u32> =
        std::collections::HashMap::new();
    for crossing in ride.engine.crossings() {
        *laps.entry(&crossing.entry_id).or_default() += 1;
    }
    let mut rows = Vec::new();
    for entry in RosterView::entries(&ride.roster) {
        let entry_laps = laps.get(&entry.id).copied().unwrap_or(0);
        for rider in &entry.riders {
            let plate = rider
                .plate
                .clone()
                .filter(|plate| !plate.is_empty())
                .unwrap_or_else(|| entry.plate.clone());
            rows.push(RiderRow {
                plate,
                name: rider.full_name.clone(),
                laps: entry_laps,
            });
        }
    }
    rows
}

/// Return the roster table's columns.
fn rider_columns() -> Vec<FitColumn> {
    // The design's review table is `Plate · Name`; a third content column ran past the dock and
    // cut the team name (D22).
    vec![
        FitColumn::new(PLATE, "Plate", 80.0).numeric(),
        FitColumn::new(NAME, "Name", 160.0).weight(1.0),
        FitColumn::new(LAP, "Laps", 80.0).numeric(),
    ]
}

/// Return the roster's row label: the rider's name, or an empty label for a key off the end.
fn rider_name(rows: &[RiderRow], key: usize) -> String {
    rows.get(key)
        .map_or_else(String::new, |row| row.name.clone())
}

/// Show the "Needs Review" tab: the held-only filter, the review button and the flagged rows.
#[expect(
    clippy::excessive_nesting,
    clippy::too_many_lines,
    reason = "the layout nests one builder closure per container, which the egui builder API requires and one screen's widget order reads top to bottom in a single function"
)]
fn review_tab(ui: &mut Ui, state: &mut AppState) {
    let rows = flagged_rows(state);
    let first_plate = rows.first().map(|row| row.plate.clone());
    let mut selection = Selection::<usize>::default();
    let mut open_plate = None;
    ui.horizontal(|ui| {
        ui.push_id("show_held_only_chk", |ui| {
            let _ = Checkbox::new(Bind::bound(&mut state.held_only))
                .label("Show held only")
                .show(ui);
        });
        let review = ui
            .push_id("review_btn", |ui| {
                Button::new("Review…")
                    .variant(Variant::SECONDARY)
                    .enabled(first_plate.is_some())
                    .show(ui)
                    .clicked()
            })
            .inner;
        if review && let Some(plate) = first_plate {
            open_plate = Some(plate);
        }
    });
    ui.push_id(FLAGGED_TABLE, |ui| {
        let columns = flagged_columns();
        fitted_table(
            ui,
            state,
            TableFit {
                table: FLAGGED_TABLE,
                columns: &columns,
                show: |ui: &mut Ui, specs| {
                    Table::<usize>::new("Needs review", specs)
                        .striped(true)
                        .max_rows(REVIEW_ROWS)
                        .empty("No crossings need review")
                        .selection(Bind::bound(&mut selection))
                        .show_items(ui, &ReviewSource(&rows), &mut |key, icx| {
                            let mut row = ListRow::new(flagged_name(&rows, *key))
                                .cells(icx.cells())
                                .striped(icx.row.striped);
                            if let Some(review) = rows.get(*key) {
                                row = row
                                    .cell(ISSUE, review.issue.clone())
                                    .cell(CARD, review.card.clone())
                                    .cell(PLATE, review.plate.clone())
                                    .cell(LAP, review.lap.to_string())
                                    .cell(LAP_TIME, format_duration(review.lap_time));
                            }
                            row
                        })
                        .events
                },
            },
        );
    });
    if let Some(key) = selection.lead
        && let Some(review) = rows.get(key)
    {
        open_plate = Some(review.plate.clone());
    }
    if let Some(plate) = open_plate {
        state.open_rider_at(&plate);
    }
}

/// Return the flagged crossing rows for the open ride, or none.
fn flagged_rows(state: &AppState) -> Vec<ReviewRow> {
    match &state.ride {
        Some(ride) => data_source::review_rows(&ride.engine, &ride.roster, state.held_only),
        None => Vec::new(),
    }
}

/// Return the flagged table's columns.
fn flagged_columns() -> Vec<FitColumn> {
    vec![
        FitColumn::new(NAME, "Rider", 256.0).weight(1.0),
        FitColumn::new(ISSUE, "Issue", 136.0),
        FitColumn::new(CARD, "Card", 76.0),
        FitColumn::new(PLATE, "Plate", 64.0),
        FitColumn::new(LAP, "Lap", 52.0),
        FitColumn::new(LAP_TIME, "Lap time", 48.0),
    ]
}

/// Return the flagged table's row label: the rider's name, or an empty label for a key off the end.
fn flagged_name(rows: &[ReviewRow], key: usize) -> String {
    rows.get(key)
        .map_or_else(String::new, |row| row.rider.clone())
}

// ------------------------------------------------------------------ the sources

/// The crossings feed as a keyed collection source.
struct FeedSource<'a>(&'a [FeedRow]);

impl DisplayOrder<usize> for FeedSource<'_> {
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
        self.0.get(at).map(|row| Cow::Borrowed(row.name.as_str()))
    }
}

impl ItemSource<usize> for FeedSource<'_> {}

/// The live roster as a keyed collection source.
struct RiderSource<'a>(&'a [RiderRow]);

impl DisplayOrder<usize> for RiderSource<'_> {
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
        self.0.get(at).map(|row| Cow::Borrowed(row.name.as_str()))
    }
}

impl ItemSource<usize> for RiderSource<'_> {}

/// The flagged crossings as a keyed collection source.
struct ReviewSource<'a>(&'a [ReviewRow]);

impl DisplayOrder<usize> for ReviewSource<'_> {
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
        self.0.get(at).map(|row| Cow::Borrowed(row.rider.as_str()))
    }
}

impl ItemSource<usize> for ReviewSource<'_> {}

/// The review notebook's two tabs as a keyed collection source.
#[derive(Clone, Copy, Debug, Default)]
struct ReviewTabs;

impl DisplayOrder<u8> for ReviewTabs {
    fn len(&self) -> usize {
        2
    }

    fn key(&self, at: usize) -> u8 {
        u8::from(at != 0)
    }

    fn index_of(&self, key: &u8) -> Option<usize> {
        match key {
            0 => Some(0),
            1 => Some(1),
            _ => None,
        }
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(tab_title(u8::from(at != 0))))
    }
}

impl ItemSource<u8> for ReviewTabs {}

/// The shared review notebook source.
const REVIEW_TABS: ReviewTabs = ReviewTabs;

// --------------------------------------------------------------------- helpers

/// Return the all-zero counters for the no-ride console.
fn empty_counters() -> Counters {
    Counters {
        crossings: 0,
        cards_dealt: 0,
        on_course: 0,
        shoe_remaining: 0,
        shoe_total: 0,
        riders: 0,
        teams: 0,
    }
}

/// Return *date* as the header's `YYYY-MM-DD` text.
fn format_date(date: time::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}
