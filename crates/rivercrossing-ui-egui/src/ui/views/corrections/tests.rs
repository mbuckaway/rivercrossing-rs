// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the Crossing Detail's aligned two-column value grid.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Ui, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::runtime::env::Env;
use craft::ui::testing::Fixture;
use rivercrossing_cards::Card;
use rivercrossing_ride::EntryId;

use super::{crossing_number, detail, dnf, edit_crossing, set_start};
use crate::ui::presenters::corrections::{CorrectionActions, CrossingDetailModel};
use crate::ui::state::{AppState, CorrectionTarget, CrossingDetailState};

/// Return the mockup's crossing.
fn model() -> CrossingDetailModel {
    CrossingDetailModel {
        rider: "Sam Ellis".to_owned(),
        team: "River Rats".to_owned(),
        plate: "123".to_owned(),
        lap: "4".to_owned(),
        time: "22:41".to_owned(),
        lap_time: "21:58".to_owned(),
        total: "1:31:12".to_owned(),
        card: "9♥".to_owned(),
        held: "No — credited".to_owned(),
    }
}

/// The four correction gates the fixture opens.
const ACTIONS: CorrectionActions = CorrectionActions {
    edit: true,
    edit_time: true,
    void_card: true,
    delete: true,
};

/// Return a state whose Crossing Detail is open on the mockup's crossing.
fn detail_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().crossing_detail = Some(CrossingDetailState {
        entry: EntryId("Sam Ellis".to_owned()),
        seq: 4,
        model: model(),
        actions: ACTIONS,
        card: None,
    });
    state
}

/// Return a fixture showing the Crossing Detail body over *state*.
fn detail_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        detail(ui, &shown.borrow());
    });
    fixture.room(Vec2::new(760.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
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

/// Assert that each of *captions* starts at *origin*, within a pixel.
fn assert_column(fixture: &Fixture, origin: f32, captions: &[&str]) {
    for caption in captions {
        let left = text_rect(fixture, caption).min.x;
        assert!(
            (left - origin).abs() < 0.5,
            "{caption} starts at the column origin: {left} vs {origin}"
        );
    }
}

#[test]
fn test_detail_given_no_crossing_draws_nothing() {
    // Arrange: the dialog may show before its crossing is set, as any other report body.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("crossing_detail_dlg", None)
        .expect("the detail dialog opens");
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(760.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);

    // Act
    let texts: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: the dialog's own title paints, but the body draws no field caption.
    assert!(
        texts.contains(&"Crossing Detail"),
        "the dialog title paints: {texts:?}"
    );
    let captions: Vec<&str> = texts
        .iter()
        .copied()
        .filter(|text| {
            [
                "Rider", "Plate", "Time", "Total", "Team", "Lap", "Lap time", "Card",
            ]
            .contains(text)
        })
        .collect();
    assert_eq!(
        captions,
        Vec::<&str>::new(),
        "no crossing means no field grid"
    );
}

#[test]
fn test_detail_given_eight_values_aligns_the_right_column() {
    // Arrange
    let state = detail_state();

    // Act
    let fixture = detail_fixture(&state);
    let team = text_rect(&fixture, "Team").min.x;

    // Assert: every right-column caption starts at the same x, however wide its neighbour is.
    assert_column(&fixture, team, &["Lap", "Lap time", "Card"]);
}

#[test]
fn test_detail_given_eight_values_aligns_the_left_column() {
    // Arrange
    let state = detail_state();

    // Act
    let fixture = detail_fixture(&state);
    let rider = text_rect(&fixture, "Rider").min.x;

    // Assert
    assert_column(&fixture, rider, &["Plate", "Time", "Total"]);
}

/// Assert that each of *captions* sits one pane's width right of *origin*.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn assert_second_column(fixture: &Fixture, origin: f32, pane: f32, captions: &[&str]) {
    for caption in captions {
        let left = text_rect(fixture, caption).min.x;
        assert!(
            ((left - origin) - pane).abs() < 0.5,
            "{caption} shares the column width: {} vs {pane}",
            left - origin
        );
    }
}

#[test]
fn test_detail_given_eight_values_gives_both_columns_the_same_width() {
    // Arrange
    let state = detail_state();

    // Act
    let fixture = detail_fixture(&state);
    let rider = text_rect(&fixture, "Rider").min.x;
    let team = text_rect(&fixture, "Team").min.x;

    // Assert: the two panes are equal, so the right column is centred between them.
    let pane = team - rider;
    assert!(
        pane > 1.0,
        "the right column stands clear of the left: {rider} {team}"
    );
    assert_second_column(&fixture, rider, pane, &["Lap", "Lap time", "Card"]);
}

#[test]
fn test_detail_given_the_held_status_puts_the_notice_under_the_grid() {
    // Arrange
    let state = detail_state();

    // Act
    let fixture = detail_fixture(&state);
    let card = text_rect(&fixture, "9♥");
    let notice = text_rect(&fixture, "Held card: No — credited");

    // Assert: the design puts the held card's notice below the grid (`#s-crossing-detail`).
    assert!(
        notice.min.y >= card.max.y,
        "the notice follows the grid: {notice:?} {card:?}"
    );
}

/// Return a fixture showing the Crossing Detail dialog in a wide room, and its body pad.
fn detail_dialog_fixture() -> (Fixture, f32) {
    // A room wide enough that stretchy columns once pulled the dialog to its 80 % cap.
    let state = detail_state();
    state
        .borrow_mut()
        .dialogs
        .open("crossing_detail_dlg", None)
        .expect("the detail dialog opens");
    let pad = Rc::new(RefCell::new(0.0_f32));
    let sink = Rc::clone(&pad);
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        *sink.borrow_mut() = Env::of(ui).tokens.space.pad.regular;
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(1600.0, 1000.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    let pad = *pad.borrow();
    (fixture, pad)
}

#[test]
fn test_detail_given_the_dialog_keeps_the_grid_inside_its_body() {
    // Arrange
    let (fixture, pad) = detail_dialog_fixture();
    let dialog = fixture
        .by_role(Role::DIALOG)
        .first()
        .map(|target| target.rect)
        .expect("the detail dialog shows");
    let inner = dialog.shrink(pad);
    let captions = [
        "Rider", "Plate", "Time", "Total", "Team", "Lap", "Lap time", "Card",
    ];

    // Act
    let outside: Vec<&str> = captions
        .iter()
        .copied()
        .filter(|caption| !inner.contains_rect(text_rect(&fixture, caption)))
        .collect();

    // Assert
    assert_eq!(
        outside,
        Vec::<&str>::new(),
        "every caption sits inside the padded dialog: {inner:?}"
    );
}

#[test]
fn test_detail_given_the_dialog_reads_the_columns_left_to_right() {
    // Arrange
    let (fixture, _pad) = detail_dialog_fixture();

    // Act
    let rider = text_rect(&fixture, "Rider").min.x;
    let team = text_rect(&fixture, "Team").min.x;

    // Assert
    assert!(
        team > rider,
        "the columns read left to right: {rider} {team}"
    );
}

#[test]
fn test_detail_given_the_dialog_puts_the_notice_below_the_columns() {
    // Arrange
    let (fixture, _pad) = detail_dialog_fixture();

    // Act
    let team = text_rect(&fixture, "Team");
    let notice = text_rect(&fixture, "Held card: No — credited");

    // Assert
    assert!(
        notice.min.y > team.max.y,
        "the notice follows the columns: {notice:?} {team:?}"
    );
}

// --------------------------------------------------- correction dialogs

/// Return a fixture showing *body* over *state*.
fn body_fixture(state: &Rc<RefCell<AppState>>, body: fn(&mut Ui, &mut AppState)) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(520.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

/// Return a state whose Edit Crossing dialog is open on the mockup's crossing, with *card* held.
fn edit_state(add: bool, card: Option<Card>) -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    let mut app = state.borrow_mut();
    app.correction = CorrectionTarget {
        entry: Some(EntryId("sam".to_owned())),
        seq: Some(4),
        add,
    };
    app.crossing_detail = Some(CrossingDetailState {
        entry: EntryId("sam".to_owned()),
        seq: 4,
        model: model(),
        actions: ACTIONS,
        card,
    });
    drop(app);
    state
}

#[test]
fn test_edit_crossing_given_a_selected_crossing_shows_the_void_button() {
    // Arrange
    let state = edit_state(false, Some(Card::parse("9H").expect("the card code")));

    // Act
    let fixture = body_fixture(&state, edit_crossing);
    let button = fixture
        .by_label("Void card…")
        .expect("the edit dialog carries its void action");

    // Assert
    assert_eq!(fixture.tree().name_of(button.node), Some("Void card…"));
    assert_eq!(fixture.tree().role_of(button.node), Some(Role::BUTTON));
    assert!(
        button.rect.width() > 0.0 && button.rect.height() > 0.0,
        "the void button has an area: {button:?}"
    );
}

#[test]
fn test_edit_crossing_given_the_void_button_clicked_opens_the_void_dialog() {
    // Arrange
    let state = edit_state(false, Some(Card::parse("9H").expect("the card code")));
    let mut fixture = body_fixture(&state, edit_crossing);
    let button = fixture.by_label("Void card…").expect("the void button");

    // Act
    fixture.click(&button);

    // Assert
    assert_eq!(
        state.borrow().dialogs.top().map(|dialog| dialog.id),
        Some("void_card_confirm_dlg")
    );
}

#[test]
fn test_edit_crossing_given_add_mode_hides_the_void_button() {
    // Arrange
    let state = edit_state(true, Some(Card::parse("9H").expect("the card code")));

    // Act
    let fixture = body_fixture(&state, edit_crossing);

    // Assert
    assert!(
        fixture.by_label("Void card…").is_none(),
        "Add Crossing offers no void action"
    );
}

#[test]
fn test_dnf_given_a_typed_entry_writes_it_to_the_entry_field() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    let mut fixture = body_fixture(&state, dnf);
    let field = fixture.by_label("Entry").expect("the Entry field");

    // Act
    fixture.click(&field);
    fixture.type_text("Alpha");

    // Assert: Entry is a typed field, not a read-only sentence.
    assert_eq!(state.borrow().correction_entry, "Alpha");
}

#[test]
fn test_set_start_given_an_empty_date_shows_no_epoch_date() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("set_start_dlg", None)
        .expect("the start dialog opens");

    // Act
    let fixture = body_fixture(&state, set_start);

    // Assert
    let shows_epoch = fixture
        .texts()
        .iter()
        .any(|run| run.text == "1/1/70" || run.text == "1970-01-01");
    assert!(
        !shows_epoch,
        "an empty value shows no fabricated epoch date"
    );
}

#[test]
fn test_set_start_given_an_empty_date_shows_the_placeholder() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("set_start_dlg", None)
        .expect("the start dialog opens");

    // Act
    let fixture = body_fixture(&state, set_start);

    // Assert
    assert!(
        fixture.texts().iter().any(|run| run.text == "YYYY-MM-DD"),
        "the empty date field offers its format as a placeholder"
    );
}

#[test]
fn test_edit_crossing_given_no_credited_card_hides_the_void_button() {
    // Arrange
    let state = edit_state(false, None);

    // Act
    let fixture = body_fixture(&state, edit_crossing);

    // Assert: there is no card to void.
    assert!(
        fixture.by_label("Void card…").is_none(),
        "a crossing with no card offers no void action"
    );
}

#[test]
fn test_set_start_typing_an_iso_date_persists_it_to_the_dialog() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("set_start_dlg", None)
        .expect("the start dialog opens");
    let mut fixture = body_fixture(&state, set_start);
    let field = fixture.by_label("Start date").expect("the date field");

    // Act
    fixture.click(&field);
    fixture.type_text("2026-06-13");

    // Assert: the field writes the ISO text back to the frozen field.
    assert_eq!(
        state.borrow().dialogs.field("start_date_picker"),
        Some("2026-06-13")
    );
}

#[test]
fn test_set_start_given_a_non_iso_date_is_rejected_by_the_presenter() {
    // Arrange: the field keeps whatever the operator types.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("set_start_dlg", None)
        .expect("the start dialog opens");
    state
        .borrow_mut()
        .dialogs
        .set_field("start_date_picker", "13/06/2026")
        .expect("the date field");
    let fixture = body_fixture(&state, set_start);

    // Act: the form hands the raw text to the presenter's validator.
    let rejected = crate::ui::presenters::setup::parse_date("13/06/2026");

    // Assert: the view shows the typed text unchanged, and the presenter refuses it.
    assert!(
        fixture.texts().iter().any(|run| run.text == "13/06/2026"),
        "the field shows the typed date unchanged"
    );
    assert_eq!(
        rejected,
        Err("Date must be YYYY-MM-DD, got '13/06/2026'".to_owned())
    );
}

/// Return the widths of the form's single-line text fields.
fn text_widths(fixture: &Fixture) -> Vec<f32> {
    fixture
        .by_role(Role::TEXT_INPUT)
        .into_iter()
        .map(|target| target.rect.width())
        .collect()
}

#[test]
fn test_set_start_fields_fill_the_body_width() {
    // Arrange: the dialog frame pins its body to the set-start tier's body width.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("set_start_dlg", None)
        .expect("the start dialog opens");
    let spec = crate::ui::dialogs::spec::spec("set_start_dlg").expect("the frozen start dialog");
    let expected = Rc::new(RefCell::new(0.0_f32));
    let sink = Rc::clone(&expected);
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        *sink.borrow_mut() = crate::ui::views::dialogs::body_min_width(ui, spec);
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(520.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);

    // Act
    let widths = text_widths(&fixture);
    let expected = *expected.borrow();
    let off: Vec<f32> = widths
        .iter()
        .copied()
        .filter(|width| (width - expected).abs() > 4.0)
        .collect();

    // Assert: both fields fill the narrow body, within a few points of its body width.
    assert_eq!(widths.len(), 2, "the dialog has two text fields");
    assert!(
        off.is_empty(),
        "both fields fill the {expected}-point body: {widths:?}"
    );
}

#[test]
fn test_crossing_number_field_is_the_mockups_plate_width() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("crossing_number_dlg", None)
        .expect("the plate dialog opens");

    // Act
    let fixture = body_fixture(&state, crossing_number);
    let field = fixture
        .by_role(Role::TEXT_INPUT)
        .first()
        .map(|target| target.rect)
        .expect("the plate field shows");

    // Assert: the mockup's narrow `width:140px` plate input, not the body width.
    assert!(
        (field.width() - 140.0).abs() <= 8.0,
        "the plate field is the mockup's 140 pt: {field:?}"
    );
}
