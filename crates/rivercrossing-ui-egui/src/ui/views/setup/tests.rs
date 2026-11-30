// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the ride-setup form: the three-column format grid, the lock notice, the logo
//! row, the ISO date field and the tie-break chips' drag, click and keyboard reorder paths.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Key, Modifiers, Rect, Vec2};
use craft::theme::Srgba;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::runtime::env::Env;
use craft::ui::testing::Fixture;
use craft::ui::testing::focus::AccessActionKind;
use rivercrossing_cards::JokersMode;
use rivercrossing_ride::{EntryMode, PlateModel};
use rstest::rstest;

use super::{body, cap_choices, earlier, reordered, slot_at};
use crate::ui::presenters::setup::{CAP_DISABLED, CAP_MAX, CAP_MIN};
use crate::ui::state::{AppState, SetupRadios};

/// Return a blank state with the ride-setup dialog open, so its fields can be seeded.
fn setup_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    let opened = state.borrow_mut().dialogs.open("ride_setup_dlg", None);

    // The frozen dialog accepts its own id.
    assert_eq!(opened, Ok(()));
    state
}

/// Return a fixture showing the ride-setup body over *state* in a wide room.
fn setup_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(900.0, 1400.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

/// Return the painted texts of the latest frame.
fn texts(fixture: &Fixture) -> Vec<&str> {
    fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect()
}

/// Return whether the latest frame painted *needle* anywhere.
fn paints(fixture: &Fixture, needle: &str) -> bool {
    fixture.texts().iter().any(|run| run.text.contains(needle))
}

/// Return the rect of the first painted run whose text is exactly *text*.
fn text_rect(fixture: &Fixture, text: &str) -> Rect {
    fixture
        .texts()
        .iter()
        .find(|run| run.text == text)
        .map(|run| run.rect)
        .expect("the run shows")
}

/// Return whether two rects share a vertical band.
fn same_row(left: Rect, right: Rect) -> bool {
    left.min.y < right.max.y && right.min.y < left.max.y
}

// ------------------------------------------------------------------ the notice

#[test]
fn test_body_shows_the_lock_notice() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);

    // Assert
    assert!(
        paints(&fixture, "lock once the ride starts"),
        "the mockup's lock notice shows"
    );
}

#[test]
fn test_body_puts_the_lock_notice_above_the_fields() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let notice = text_rect(&fixture, "Ride name");
    let lock = fixture
        .texts()
        .iter()
        .find(|run| run.text.contains("lock once the ride starts"))
        .map(|run| run.rect)
        .expect("the lock notice shows");

    // Assert
    assert!(
        lock.max.y <= notice.min.y,
        "the notice comes first: {lock:?} {notice:?}"
    );
}

#[test]
fn test_body_keeps_the_error_notice() {
    // Arrange: the presenter refused the last save.
    let state = setup_state();
    state.borrow_mut().setup_errors = Some(vec!["Ride name is required".to_owned()]);

    // Act
    let fixture = setup_fixture(&state);

    // Assert
    assert!(paints(&fixture, "Ride name is required"));
}

// ------------------------------------------------------------------- the format

#[test]
fn test_body_places_team_size_and_plate_model_beside_entry_mode() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let entry = text_rect(&fixture, "Entry mode");
    let team = text_rect(&fixture, "Team size");
    let plate = text_rect(&fixture, "Plate model");

    // Assert: the mockup's `.grid3` first row.
    assert!(same_row(entry, team), "Team size shares Entry mode's row");
    assert!(
        same_row(entry, plate),
        "Plate model shares Entry mode's row"
    );
}

#[test]
fn test_body_places_decks_jokers_and_jokers_counted_on_one_row() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let entry = text_rect(&fixture, "Entry mode");
    let decks = text_rect(&fixture, "Decks");
    let jokers = text_rect(&fixture, "Jokers");
    let counted = text_rect(&fixture, "Jokers counted");

    // Assert: the grid's second row, under the first.
    assert!(same_row(decks, jokers), "Decks and Jokers share a row");
    assert!(same_row(decks, counted), "Jokers counted shares their row");
    assert!(
        decks.min.y >= entry.max.y,
        "the second row sits under the first"
    );
}

#[test]
fn test_body_names_the_format_head_without_a_section() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let shown = texts(&fixture);

    // Assert: the mockup draws a quiet "Format" caption, never a "Cards" or "Ride" section.
    assert!(shown.contains(&"Format"), "the format caption shows");
    assert!(!shown.contains(&"Cards"), "the Cards section is gone");
    assert!(!shown.contains(&"Ride"), "the Ride section is gone");
}

#[test]
fn test_body_draws_no_section_heading() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let headings: Vec<&str> = fixture
        .by_role(Role::HEADING)
        .into_iter()
        .filter_map(|target| fixture.tree().name_of(target.node))
        .collect();

    // Assert: the mockup's body is flat, so no ruled section heading is drawn, while the "Format"
    // caption and a field caption still paint.
    assert!(
        headings.is_empty(),
        "the flat body draws no section heading: {headings:?}"
    );
    let shown = texts(&fixture);
    assert!(shown.contains(&"Format"), "the Format caption paints");
    assert!(shown.contains(&"Ride name"), "the Ride name field paints");
}

/// The ride-setup captions in the mockup's reading order (`design/mockups/index.html`, `#s-setup`).
const MOCKUP_ORDER: [&str; 20] = [
    "Ride name",
    "Date",
    "Start time",
    "Venue",
    "Organizer",
    "Scorer",
    "Lap length (km)",
    "Duration (H:MM)",
    "Min lap (M:SS)",
    "Card cap",
    "Format",
    "Entry mode",
    "Team size",
    "Plate model",
    "Decks",
    "Jokers",
    "Jokers counted",
    "Short laps",
    "Tie-break order",
    "Organizer logo",
];

/// Return *labels* in the order the body draws them: down the body, then across each row.
fn drawn_order(fixture: &Fixture, labels: &[&'static str]) -> Vec<&'static str> {
    let mut keyed: Vec<(f32, f32, &'static str)> = labels
        .iter()
        .map(|label| {
            let rect = fixture
                .texts()
                .iter()
                .find(|run| run.text == *label)
                .map_or_else(|| panic!("the caption {label} shows"), |run| run.rect);
            (rect.min.y, rect.min.x, *label)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    keyed.into_iter().map(|(_, _, label)| label).collect()
}

#[test]
fn test_body_fields_follow_the_mockups_order() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let order = drawn_order(&fixture, &MOCKUP_ORDER);

    // Assert: the identity grid, the Format head, the format grid, then the three trailing rows.
    assert_eq!(order, MOCKUP_ORDER.to_vec());
}

/// Each frozen `ride_setup_dlg` control and the text it renders.
const FROZEN_CONTROLS: [(&str, &str); 26] = [
    ("name_input", "Ride name"),
    ("date_picker", "Date"),
    ("start_time_picker", "Start time"),
    ("venue_input", "Venue"),
    ("lap_km_spin", "Lap length (km)"),
    ("organizer_input", "Organizer"),
    ("scorer_input", "Scorer"),
    ("duration_input", "Duration (H:MM)"),
    ("min_lap_input", "Min lap (M:SS)"),
    ("cap_choice", "Card cap"),
    ("solo_radio", "Solo"),
    ("mixed_radio", "Mixed (teams)"),
    ("team_size_spin", "Team size"),
    ("pooled_radio", "Rider plates (pooled)"),
    ("relay_radio", "Team relay"),
    ("decks_spin", "Decks"),
    ("jokers_spin", "Jokers"),
    ("jokers_per_deck_radio", "Per deck"),
    ("jokers_total_radio", "Total"),
    ("hold_short_radio", "Hold short-lap cards for review"),
    ("always_deal_radio", "Always deal cards"),
    ("tiebreak_list", "Tie-break order"),
    ("logo_preview_bmp", "LOGO"),
    ("logo_status_lbl", "NO LOGO"),
    ("logo_browse_btn", "Browse…"),
    ("setup_infobar", "Ride name is required"),
];

/// Assert the frozen *control* keeps its access node: the exact *caption* and, where §15b's name
/// suffix records a kind, the node's *role*.
///
/// Three controls carry a name check only. `tiebreak_list` is a `_list` that this port renders as
/// chips named by their labels under a caption; `logo_preview_bmp` is a `_bmp` whose blank
/// placeholder is the caption text; and `setup_infobar` is an `_infobar` whose message text is the
/// node `by_label` resolves, not the alert that carries it. None of the three captions resolves to
/// an access node of the frozen kind, so a role assertion would need the rendered output changed.
#[expect(
    clippy::too_many_arguments,
    reason = "a test helper takes the fixture, the frozen control id, its caption and the role §15b records"
)]
fn assert_frozen_kind(fixture: &Fixture, control: &str, caption: &str, role: Option<Role>) {
    let target = fixture.by_label(caption).unwrap_or_else(|| {
        panic!("the frozen control {control} renders its access node `{caption}`")
    });
    assert_eq!(
        fixture.tree().name_of(target.node),
        Some(caption),
        "the frozen control {control} keeps the name `{caption}`"
    );
    if let Some(role) = role {
        assert_eq!(
            fixture.tree().role_of(target.node),
            Some(role),
            "the frozen control {control} keeps its {role:?} kind"
        );
    }
}

#[rstest]
#[case::name_input("name_input", "Ride name", Some(Role::TEXT_INPUT))]
#[case::date_picker("date_picker", "Date", Some(Role::TEXT_INPUT))]
#[case::start_time_picker("start_time_picker", "Start time", Some(Role::TEXT_INPUT))]
#[case::venue_input("venue_input", "Venue", Some(Role::TEXT_INPUT))]
#[case::lap_km_spin("lap_km_spin", "Lap length (km)", Some(Role::SPIN_BUTTON))]
#[case::organizer_input("organizer_input", "Organizer", Some(Role::TEXT_INPUT))]
#[case::scorer_input("scorer_input", "Scorer", Some(Role::TEXT_INPUT))]
#[case::duration_input("duration_input", "Duration (H:MM)", Some(Role::TEXT_INPUT))]
#[case::min_lap_input("min_lap_input", "Min lap (M:SS)", Some(Role::TEXT_INPUT))]
#[case::cap_choice("cap_choice", "Card cap", Some(Role::COMBO_BOX))]
#[case::solo_radio("solo_radio", "Solo", Some(Role::RADIO_BUTTON))]
#[case::mixed_radio("mixed_radio", "Mixed (teams)", Some(Role::RADIO_BUTTON))]
#[case::team_size_spin("team_size_spin", "Team size", Some(Role::SPIN_BUTTON))]
#[case::pooled_radio("pooled_radio", "Rider plates (pooled)", Some(Role::RADIO_BUTTON))]
#[case::relay_radio("relay_radio", "Team relay", Some(Role::RADIO_BUTTON))]
#[case::decks_spin("decks_spin", "Decks", Some(Role::SPIN_BUTTON))]
#[case::jokers_spin("jokers_spin", "Jokers", Some(Role::SPIN_BUTTON))]
#[case::jokers_per_deck_radio("jokers_per_deck_radio", "Per deck", Some(Role::RADIO_BUTTON))]
#[case::jokers_total_radio("jokers_total_radio", "Total", Some(Role::RADIO_BUTTON))]
#[case::hold_short_radio(
    "hold_short_radio",
    "Hold short-lap cards for review",
    Some(Role::RADIO_BUTTON)
)]
#[case::always_deal_radio("always_deal_radio", "Always deal cards", Some(Role::RADIO_BUTTON))]
#[case::tiebreak_list("tiebreak_list", "Tie-break order", None)]
#[case::logo_preview_bmp("logo_preview_bmp", "LOGO", None)]
#[case::logo_status_lbl("logo_status_lbl", "NO LOGO", Some(Role::LABEL))]
#[case::logo_browse_btn("logo_browse_btn", "Browse…", Some(Role::BUTTON))]
#[case::setup_infobar("setup_infobar", "Ride name is required", None)]
fn test_body_given_a_frozen_control_keeps_its_kind_and_name(
    #[case] control: &str,
    #[case] caption: &str,
    #[case] role: Option<Role>,
) {
    // Arrange: the infobar renders only when the presenter refused the last save.
    let state = setup_state();
    state.borrow_mut().setup_errors = Some(vec!["Ride name is required".to_owned()]);

    // Act
    let fixture = setup_fixture(&state);

    // Assert: the frozen control's access node keeps the name, and the kind, that §15b records.
    assert_frozen_kind(&fixture, control, caption, role);
}

#[test]
fn test_body_frozen_control_cases_cover_the_registry() {
    // Arrange: the id list the automation contract freezes for the window.
    let registry = crate::ui::ids::controls("ride_setup_dlg").expect("the frozen setup window");
    let mut listed: Vec<&str> = registry.to_vec();
    listed.sort_unstable();
    let mut covered: Vec<&str> = FROZEN_CONTROLS
        .iter()
        .map(|(control, _)| *control)
        .collect();
    covered.sort_unstable();

    // Assert: every frozen id has a case, so no control escapes the access-tree check.
    assert_eq!(covered, listed);
}

#[test]
fn test_cap_choices_given_the_presenters_range_lists_no_cap_then_every_cap() {
    // Act
    let choices = cap_choices();
    let names: Vec<&str> = choices.iter().map(|(name, _)| name.as_str()).collect();
    let values: Vec<&str> = choices.iter().map(|(_, value)| value.as_str()).collect();

    // Assert: the no-cap item leads, then one item per cap in the presenter's validator range,
    // with each item storing the text it shows.
    assert_eq!(names.first().copied(), Some(CAP_DISABLED));
    let expected: Vec<String> = (CAP_MIN..=CAP_MAX).map(|cap| cap.to_string()).collect();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    let caps: Vec<&str> = names.iter().skip(1).copied().collect();
    assert_eq!(caps, expected);
    assert_eq!(values, names);
}

// --------------------------------------------------------------------- the logo

#[test]
fn test_body_logo_status_defaults_to_no_logo() {
    // Arrange: no logo chosen.
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let shown = texts(&fixture);

    // Assert: §15b's default word.
    assert!(shown.contains(&"NO LOGO"), "the default status is NO LOGO");
    assert!(
        !paints(&fixture, "No logo chosen"),
        "the old wording is gone"
    );
}

#[test]
fn test_body_logo_status_reads_ready_for_a_chosen_logo() {
    // Arrange
    let state = setup_state();
    state.borrow_mut().setup_logo = "logo.png".to_owned();

    // Act
    let fixture = setup_fixture(&state);
    let shown = texts(&fixture);

    // Assert: the chip names the file and its 64×64 preview, as the design draws it.
    assert!(shown.contains(&"Ready"), "a chosen logo reads ready");
    assert!(
        shown.contains(&"logo.png · 64×64"),
        "the chip names the chosen file and its size"
    );
}

// ------------------------------------------------------------------- the radios

/// Open the setup form over *seed*'s radio choices, click *label*, and return the state.
fn click_radio(seed: SetupRadios, label: &str) -> Rc<RefCell<AppState>> {
    let state = setup_state();
    state.borrow_mut().setup_radios = seed;
    let mut fixture = setup_fixture(&state);
    let target = fixture.by_label(label).expect("the radio shows");

    fixture.click(&target);
    state
}

#[test]
fn test_body_clicking_mixed_switches_the_entry_mode_to_mixed() {
    // Arrange, Act
    let state = click_radio(SetupRadios::default(), "Mixed (teams)");

    // Assert
    assert_eq!(state.borrow().setup_radios.entry_mode, EntryMode::Mixed);
}

#[test]
fn test_body_clicking_solo_switches_the_entry_mode_back_to_solo() {
    // Arrange
    let seed = SetupRadios {
        entry_mode: EntryMode::Mixed,
        ..SetupRadios::default()
    };

    // Act
    let state = click_radio(seed, "Solo");

    // Assert
    assert_eq!(state.borrow().setup_radios.entry_mode, EntryMode::Solo);
}

#[test]
fn test_body_clicking_team_relay_switches_the_plate_model() {
    // Arrange, Act
    let state = click_radio(SetupRadios::default(), "Team relay");

    // Assert
    assert_eq!(
        state.borrow().setup_radios.plate_model,
        PlateModel::TeamRelay
    );
}

#[test]
fn test_body_clicking_pooled_switches_the_plate_model_back() {
    // Arrange
    let seed = SetupRadios {
        plate_model: PlateModel::TeamRelay,
        ..SetupRadios::default()
    };

    // Act
    let state = click_radio(seed, "Rider plates (pooled)");

    // Assert
    assert_eq!(
        state.borrow().setup_radios.plate_model,
        PlateModel::RiderPooled
    );
}

#[test]
fn test_body_clicking_per_deck_switches_the_jokers_mode() {
    // Arrange, Act: the design's default counts jokers across the ride.
    let state = click_radio(SetupRadios::default(), "Per deck");

    // Assert
    assert_eq!(state.borrow().setup_radios.jokers_mode, JokersMode::PerDeck);
}

#[test]
fn test_body_clicking_total_switches_the_jokers_mode_back() {
    // Arrange
    let seed = SetupRadios {
        jokers_mode: JokersMode::PerDeck,
        ..SetupRadios::default()
    };

    // Act
    let state = click_radio(seed, "Total");

    // Assert
    assert_eq!(state.borrow().setup_radios.jokers_mode, JokersMode::Total);
}

#[test]
fn test_body_clicking_always_deal_releases_the_short_lap_cards() {
    // Arrange, Act
    let state = click_radio(SetupRadios::default(), "Always deal cards");

    // Assert
    assert!(!state.borrow().setup_radios.hold_short_laps);
}

#[test]
fn test_body_clicking_hold_short_laps_restores_the_hold() {
    // Arrange
    let seed = SetupRadios {
        hold_short_laps: false,
        ..SetupRadios::default()
    };

    // Act
    let state = click_radio(seed, "Hold short-lap cards for review");

    // Assert
    assert!(state.borrow().setup_radios.hold_short_laps);
}

#[test]
fn test_body_browse_button_raises_the_picker() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let browse = fixture.by_label("Browse…").expect("the Browse button");

    // Act
    fixture.click(&browse);

    // Assert: the app raises the platform picker on its next logic pass.
    assert!(state.borrow().choose_logo);
}

// --------------------------------------------------------------------- the date

#[test]
fn test_body_date_field_shows_the_seeded_iso_date() {
    // Arrange
    let state = setup_state();
    let seeded = state
        .borrow_mut()
        .dialogs
        .set_field("date_picker", "2026-06-13");
    assert_eq!(seeded, Ok(()));

    // Act
    let fixture = setup_fixture(&state);
    let shown = texts(&fixture);

    // Assert: the mockup writes the date as `2026-06-13`.
    assert!(shown.contains(&"2026-06-13"), "the date field shows ISO");
}

#[test]
fn test_body_an_empty_date_field_shows_the_iso_placeholder() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);

    // Assert: the format hint stands in for the empty field.
    assert!(
        fixture.texts().iter().any(|run| run.text == "YYYY-MM-DD"),
        "the empty date field offers its format as a placeholder"
    );
}

#[test]
fn test_body_typing_an_iso_date_persists_it_to_the_dialog() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let field = fixture.by_label("Date").expect("the date field");

    // Act
    fixture.click(&field);
    fixture.type_text("2026-06-13");

    // Assert
    assert_eq!(
        state.borrow().dialogs.field("date_picker"),
        Some("2026-06-13")
    );
}

#[test]
fn test_setup_given_a_malformed_date_the_dialog_shows_the_presenter_message() {
    // Arrange: the setup dialog on a refused date, with its footer OK on screen.
    let state = setup_state();
    let seeded = state
        .borrow_mut()
        .dialogs
        .set_field("date_picker", "2026-13-45");
    assert_eq!(seeded, Ok(()));
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(1100.0, 1400.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    let save = fixture.by_label("Save").expect("the footer OK button");

    // Act: the footer OK runs the presenter's validation and keeps the dialog open.
    fixture.click(&save);
    fixture.idle(1);

    // Assert: the form's own infobar paints the presenter's refusal. The presenter's test holds
    // the one exact-string assertion; this one proves the view displays it.
    assert!(
        paints(&fixture, "Date must be YYYY-MM-DD, got '2026-13-45'"),
        "the refused date shows on the form: {:?}",
        texts(&fixture)
    );
}

// ---------------------------------------------------------------- tie-break chips

#[test]
fn test_body_chips_size_to_their_labels() {
    // Arrange
    let state = setup_state();

    // Act
    let fixture = setup_fixture(&state);
    let best = fixture.by_label("Best hand").expect("the first chip");
    let laps = fixture.by_label("Laps").expect("the second chip");

    // Assert: content width, not one fixed cell.
    assert!(
        best.rect.width() > laps.rect.width(),
        "the chip sizes to its label: {best:?} {laps:?}"
    );
    assert!(
        laps.rect.min.x >= best.rect.max.x,
        "the chips keep their gap: {best:?} {laps:?}"
    );
}

#[test]
fn test_body_clicking_a_chip_moves_it_one_place_earlier() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");

    // Act: a single-pointer path beside the drag.
    fixture.click(&chip);

    // Assert: the leading chip cycles to the end.
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["laps", "total_time", "high_card"]
    );
}

#[test]
fn test_body_a_focused_chip_moves_earlier_on_enter() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");

    // Act: the keyboard path.
    fixture.access(AccessActionKind::Focus, &chip);
    fixture.key(Key::Enter, Modifiers::NONE);

    // Assert
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["laps", "total_time", "high_card"]
    );
}

#[test]
fn test_body_a_focused_chip_moves_earlier_on_space() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");

    // Act: Space is the keyboard's other activation key.
    fixture.access(AccessActionKind::Focus, &chip);
    fixture.key(Key::Space, Modifiers::NONE);

    // Assert
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["laps", "total_time", "high_card"]
    );
}

#[test]
fn test_body_enter_with_no_chip_focused_keeps_the_order() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);

    // Act
    fixture.key(Key::Enter, Modifiers::NONE);

    // Assert
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["high_card", "laps", "total_time"]
    );
}

#[test]
fn test_body_a_focused_chip_draws_the_focus_ring() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");
    let focus = craft::egui::Color32::from(Srgba::from(
        Env::of_root(fixture.ctx()).tokens.color.line.focus,
    ));
    fixture.access(AccessActionKind::Focus, &chip);

    // Act
    let shapes = fixture.frame_shapes();

    // Assert
    let ringed = shapes.iter().any(|shape| {
        matches!(shape, craft::egui::Shape::Rect(rect) if rect.stroke.color == focus && rect.stroke.width > 0.0)
    });
    assert!(ringed, "the focused chip shows its ring");
}

#[test]
fn test_body_given_a_chip_dragged_onto_the_next_place_moves_it_there() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");
    // A drop just past the first chip's end names the second slot.
    let by = Vec2::new(chip.rect.width() / 2.0 + 2.0, 0.0);

    // Act
    fixture.drag(&chip, by);

    // Assert
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["laps", "high_card", "total_time"]
    );
}

#[test]
fn test_body_dragging_a_chip_onto_its_own_place_keeps_the_order() {
    // Arrange
    let state = setup_state();
    let mut fixture = setup_fixture(&state);
    let chip = fixture.by_label("Best hand").expect("the first chip");
    // A drop left of every chip names the first slot, where the chip already is.
    let by = Vec2::new(-chip.rect.width(), 0.0);

    // Act
    fixture.drag(&chip, by);

    // Assert
    assert_eq!(
        state.borrow().setup_tiebreak,
        ["high_card", "laps", "total_time"]
    );
}

// ---------------------------------------------------------------- the pure helpers

#[test]
fn test_earlier_given_the_first_chip_wraps_to_the_end() {
    // Act
    let at = earlier(0, 3);

    // Assert
    assert_eq!(at, 2);
}

#[test]
fn test_earlier_given_the_last_chip_moves_one_back() {
    // Act
    let at = earlier(2, 3);

    // Assert
    assert_eq!(at, 1);
}

#[test]
fn test_earlier_given_a_middle_chip_moves_one_back() {
    // Act
    let at = earlier(1, 3);

    // Assert
    assert_eq!(at, 0);
}

#[test]
fn test_reordered_given_the_first_chip_moves_it_to_the_end() {
    // Act
    let order = reordered(["a", "b", "c"], 0, 2);

    // Assert
    assert_eq!(order, ["b", "c", "a"]);
}

#[test]
fn test_reordered_moves_the_last_chip_to_the_front() {
    // Act
    let order = reordered(["a", "b", "c"], 2, 0);

    // Assert
    assert_eq!(order, ["c", "a", "b"]);
}

#[test]
fn test_reordered_clamps_a_slot_past_the_end() {
    // Act
    let order = reordered(["a", "b", "c"], 0, 9);

    // Assert
    assert_eq!(order, ["b", "c", "a"]);
}

#[test]
fn test_reordered_given_an_unknown_chip_keeps_the_order() {
    // Act
    let order = reordered(["a", "b", "c"], 3, 0);

    // Assert
    assert_eq!(order, ["a", "b", "c"]);
}

#[test]
fn test_slot_at_left_of_every_chip_names_the_first() {
    // Act
    let slot = slot_at(&[10.0, 40.0, 70.0], 0.0);

    // Assert
    assert_eq!(slot, 0);
}

#[test]
fn test_slot_at_on_a_chips_centre_names_that_chip() {
    // Act
    let slot = slot_at(&[10.0, 40.0, 70.0], 40.0);

    // Assert
    assert_eq!(slot, 1);
}

#[test]
fn test_slot_at_right_of_every_chip_names_the_last() {
    // Act
    let slot = slot_at(&[10.0, 40.0, 70.0], 90.0);

    // Assert
    assert_eq!(slot, 2);
}

#[test]
fn test_slot_at_given_no_chips_names_the_first() {
    // Act: an empty row, which the guarded `saturating_sub(1)` must not underflow.
    let slot = slot_at(&[], 5.0);

    // Assert
    assert_eq!(slot, 0);
}

#[test]
fn test_earlier_given_no_chips_stays_at_the_first() {
    // Act: one chip-less list, where the first place is also the last.
    let at = earlier(0, 0);

    // Assert
    assert_eq!(at, 0);
}
