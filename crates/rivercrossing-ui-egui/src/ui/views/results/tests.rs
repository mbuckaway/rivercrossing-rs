// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the standings window's notice order and its Solo pane.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;
use rivercrossing_cards::{JokersMode, Shoe};
use rivercrossing_ride::{
    EntryMode, PlateModel, RideConfig, RideConfigParams, RideEngine, SnapshotKind, SystemClock,
};
use rivercrossing_roster::roster::Roster;
use rstest::rstest;

use super::{body, ensure_tables};
use crate::ui::presenters::results::{StandingsModel, StandingsRowModel};
use crate::ui::state::exports::ResultsTab;
use crate::ui::state::{AppState, LoadedRide};

/// The ride name the fixture uses.
const RIDE_NAME: &str = "GORBA EPIC 2026";

/// The seed every fixture ride stores.
const SEED: u64 = 7;

/// Return one standings row.
fn row(place: u32, name: &str, kind: SnapshotKind) -> StandingsRowModel {
    StandingsRowModel {
        place: Some(place),
        plate: "123".to_owned(),
        name: name.to_owned(),
        kind,
        sex: None,
        laps: 8,
        hand: "Full House — Aces over Fours".to_owned(),
        best5: "A♥ K♥ Q♥ J♥ 10♥".to_owned(),
        draw: "2♥".to_owned(),
        total_time: 5_640.0,
    }
}

/// Return a loaded mixed ride from the in-memory engine.
fn ride() -> LoadedRide {
    let config = RideConfig::new(RideConfigParams {
        name: RIDE_NAME.to_owned(),
        event_date: time::Date::from_calendar_date(2026, time::Month::June, 13)
            .expect("the mockup date"),
        venue: "GORBA Park".to_owned(),
        lap_km: 7.5,
        organizer: "GORBA".to_owned(),
        scorer: "M. Buckaway".to_owned(),
        entry_mode: EntryMode::Mixed,
        plate_model: PlateModel::RiderPooled,
        min_lap_s: 1200,
        planned_duration_s: 14_400,
        ..RideConfigParams::default()
    })
    .expect("the fixture config");
    let roster =
        Roster::new(EntryMode::Mixed, 4, PlateModel::RiderPooled, Some(SEED)).expect("the roster");
    let shoe = Shoe::new(8, 1, 7, JokersMode::Total).expect("the fixture shoe");
    let engine = RideEngine::new(config.clone(), shoe, SystemClock, roster.clone());
    LoadedRide {
        ride_id: 1,
        config,
        roster,
        engine,
    }
}

/// Return a loaded solo ride from the in-memory engine.
fn solo_ride() -> LoadedRide {
    let config = RideConfig::new(RideConfigParams {
        name: RIDE_NAME.to_owned(),
        event_date: time::Date::from_calendar_date(2026, time::Month::June, 13)
            .expect("the mockup date"),
        venue: "GORBA Park".to_owned(),
        lap_km: 7.5,
        organizer: "GORBA".to_owned(),
        scorer: "M. Buckaway".to_owned(),
        entry_mode: EntryMode::Solo,
        plate_model: PlateModel::RiderPooled,
        min_lap_s: 1200,
        planned_duration_s: 14_400,
        ..RideConfigParams::default()
    })
    .expect("the fixture config");
    let roster =
        Roster::new(EntryMode::Solo, 4, PlateModel::RiderPooled, Some(SEED)).expect("the roster");
    let shoe = Shoe::new(8, 1, 7, JokersMode::Total).expect("the fixture shoe");
    let engine = RideEngine::new(config.clone(), shoe, SystemClock, roster.clone());
    LoadedRide {
        ride_id: 1,
        config,
        roster,
        engine,
    }
}

/// Return a state with the fixture ride and *model*, showing *tab*.
fn results_state(model: StandingsModel, tab: ResultsTab) -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    {
        let mut app = state.borrow_mut();
        app.ride = Some(ride());
        app.results.model = Some(model);
        app.results.tab = tab;
    }
    state
}

/// Return a fixture showing the standings body over *state*.
fn results_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(1000.0, 720.0));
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

#[test]
fn test_results_given_a_stale_export_puts_the_notice_above_the_tabs() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: Vec::new(),
        stale: true,
    };
    let state = results_state(model, ResultsTab::Teams);

    // Act
    let fixture = results_fixture(&state);
    let notice = text_rect(
        &fixture,
        "A correction landed after the last export; export again.",
    );
    let teams = text_rect(&fixture, "Teams");

    // Assert: the design puts the notice above the notebook (`index.html:496`).
    assert!(
        notice.max.y <= teams.min.y,
        "the notice leads the tab strip: {notice:?} {teams:?}"
    );
}

#[test]
fn test_results_given_the_solo_tab_renders_the_solo_table() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: vec![row(1, "Solo Star", SnapshotKind::Solo)],
        stale: false,
    };
    let state = results_state(model, ResultsTab::Solo);

    // Act
    let fixture = results_fixture(&state);
    let entry = text_rect(&fixture, "Solo Star");

    // Assert: the Solo pane paints its own row, not an empty label.
    assert!(entry.width() > 1.0, "the solo row shows: {entry:?}");
}

#[test]
fn test_results_given_a_solo_ride_draws_one_table_without_the_notebook() {
    // Arrange: a solo ride shows its own standings, whichever notebook tab was stored.
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: vec![row(1, "Solo Star", SnapshotKind::Solo)],
        stale: false,
    };
    let state = Rc::new(RefCell::new(AppState::blank()));
    {
        let mut app = state.borrow_mut();
        app.ride = Some(solo_ride());
        app.results.model = Some(model);
        app.results.tab = ResultsTab::Teams;
    }

    // Act
    let fixture = results_fixture(&state);

    // Assert: the Solo columns paint, the solo row shows and no Teams/Solo notebook does.
    assert_eq!(
        shown_headers(&fixture),
        [
            "Place", "Plate", "Entry", "Laps", "Hand", "Best 5", "Draw", "Total"
        ]
    );
    assert!(text_rect(&fixture, "Solo Star").width() > 1.0);
    assert!(
        fixture.by_label("Teams").is_none(),
        "a solo ride draws no notebook"
    );
}

#[test]
fn test_results_given_the_solo_tab_uses_its_own_columns() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: vec![row(1, "Solo Star", SnapshotKind::Solo)],
        stale: false,
    };
    let state = results_state(model, ResultsTab::Solo);

    // Act
    let fixture = results_fixture(&state);

    // Assert: the Solo pane's own column set, its Type column dropped and its Draw column shown.
    let shown = shown_headers(&fixture);
    assert_eq!(
        shown,
        [
            "Place", "Plate", "Entry", "Laps", "Hand", "Best 5", "Draw", "Total"
        ]
    );
}

#[test]
fn test_results_given_the_teams_tab_lists_the_best5_after_the_hand() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: Vec::new(),
        stale: false,
    };
    let state = results_state(model, ResultsTab::Teams);

    // Act
    let fixture = results_fixture(&state);

    // Assert: the Teams pane keeps its Type column and puts Best 5 after the hand.
    let shown = shown_headers(&fixture);
    assert_eq!(
        shown,
        [
            "Place", "Plate", "Entry", "Type", "Laps", "Hand", "Best 5", "Total"
        ]
    );
}

#[test]
fn test_results_given_the_teams_tab_does_not_elide_a_header() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: Vec::new(),
        stale: false,
    };
    let state = results_state(model, ResultsTab::Teams);
    let headers = [
        "Place", "Plate", "Entry", "Type", "Laps", "Hand", "Best 5", "Total",
    ];

    // Act
    let fixture = results_fixture(&state);
    let elided: Vec<&str> = fixture
        .texts()
        .iter()
        .filter(|run| headers.contains(&run.text.as_str()) && run.elided)
        .map(|run| run.text.as_str())
        .collect();

    // Assert: each column is at least as wide as its header.
    assert_eq!(elided, Vec::<&str>::new());
}

#[test]
fn test_results_given_a_hand_shows_its_best5_cards() {
    // Arrange
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: Vec::new(),
        stale: false,
    };
    let state = results_state(model, ResultsTab::Teams);

    // Act
    let fixture = results_fixture(&state);
    let cards = text_rect(&fixture, "A♥ K♥ Q♥ J♥ 10♥");

    // Assert: the cell draws the five cards, not the prose hand name.
    assert!(cards.width() > 1.0, "the best5 cell shows: {cards:?}");
}

#[test]
fn test_results_given_an_open_ride_draws_no_headline_line() {
    // Arrange: the design's body opens on the notice or the notebook (`#s-results`), never a title
    // line; the dialog's own title already names the window.
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: Vec::new(),
        stale: false,
    };
    let state = results_state(model, ResultsTab::Teams);

    // Act
    let fixture = results_fixture(&state);
    let headline = fixture
        .texts()
        .iter()
        .any(|run| run.text.starts_with("Standings —"));
    let headers = shown_headers(&fixture);

    // Assert: the table headers paint, and no headline does above them.
    assert_eq!(
        headers,
        [
            "Place", "Plate", "Entry", "Type", "Laps", "Hand", "Best 5", "Total"
        ],
        "the Teams table headers paint"
    );
    assert!(!headline, "the dialog draws no headline above the notebook");
}

#[rstest]
#[case::teams("Teams", ResultsTab::Solo, ResultsTab::Teams)]
#[case::solo("Solo", ResultsTab::Teams, ResultsTab::Solo)]
fn test_results_clicking_a_tab_shows_that_tab(
    #[case] label: &str,
    #[case] start: ResultsTab,
    #[case] expected: ResultsTab,
) {
    // Arrange: the notebook starts on the tab the click leaves.
    let model = StandingsModel {
        teams: vec![row(1, "River Rats", SnapshotKind::Team)],
        solo: vec![row(1, "Solo Star", SnapshotKind::Solo)],
        stale: false,
    };
    let state = results_state(model, start);
    let mut fixture = results_fixture(&state);
    let tab = fixture.by_label(label).expect("the notebook tab");

    // Act
    fixture.click(&tab);

    // Assert: the click reaches the notebook's stored tab.
    assert_eq!(state.borrow().results.tab, expected);
}

#[test]
fn test_results_given_an_open_ride_without_a_model_draws_nothing() {
    // Arrange: a ride is open but its standings have not been built.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().ride = Some(ride());

    // Act
    let fixture = results_fixture(&state);

    // Assert: neither the notebook nor an empty table paints.
    assert_eq!(shown_headers(&fixture), Vec::<&str>::new());
    assert!(
        fixture.by_label("Teams").is_none(),
        "no notebook without a model"
    );
}

// --------------------------------------------------------------- the cache

/// Return a state whose model holds 20 teams, built but not yet tabled.
fn many_team_state() -> AppState {
    let mut state = AppState::blank();
    state.ride = Some(ride());
    let teams: Vec<StandingsRowModel> = (1..=20)
        .map(|place| row(place, &format!("Team {place}"), SnapshotKind::Team))
        .collect();
    state.results.model = Some(StandingsModel {
        teams,
        solo: Vec::new(),
        stale: false,
    });
    state
}

#[test]
fn test_results_tables_given_no_model_build_nothing() {
    // Arrange: a ride is open but its standings have not been built.
    let mut state = AppState::blank();
    state.ride = Some(ride());

    // Act
    ensure_tables(&mut state);

    // Assert
    assert!(state.results.tables.is_none());
}

#[test]
fn test_results_tables_keep_a_row_for_every_entry() {
    // Arrange: more teams than the table shows at once, so scrolling must stay complete.
    let mut state = many_team_state();

    // Act
    ensure_tables(&mut state);

    // Assert
    let tables = state.results.tables.as_ref().expect("the tables are built");
    assert_eq!(tables.teams.rows.len(), 20);
    assert_eq!(tables.teams.rows[19].label, "Team 20");
}

#[test]
fn test_results_tables_are_reused_until_the_model_is_rebuilt() {
    // Arrange: a table built from the model, then marked so a rebuild is visible.
    let mut state = many_team_state();
    ensure_tables(&mut state);
    state
        .results
        .tables
        .as_mut()
        .expect("the tables are built")
        .teams
        .rows[0]
        .label = "cached".to_owned();

    // Act: the second pass over an unchanged model.
    ensure_tables(&mut state);

    // Assert: the same table is reused, not rebuilt from the model.
    assert_eq!(
        state
            .results
            .tables
            .as_ref()
            .expect("the tables are built")
            .teams
            .rows[0]
            .label,
        "cached"
    );
}

#[test]
fn test_refresh_results_clears_the_table_cache() {
    // Arrange
    let mut state = many_team_state();
    ensure_tables(&mut state);

    // Act
    state.refresh_results();

    // Assert: the rebuilt model has no tables until the next pass builds them.
    assert!(state.results.tables.is_none());
    ensure_tables(&mut state);
    assert!(state.results.tables.is_some());
}

/// Return the column headers the fixture paints, left to right.
fn shown_headers(fixture: &Fixture) -> Vec<&str> {
    let candidates = [
        "Place", "Plate", "Entry", "Type", "Laps", "Hand", "Best 5", "Draw", "Total",
    ];
    let mut headers: Vec<(f32, &str)> = fixture
        .texts()
        .iter()
        .filter(|run| candidates.contains(&run.text.as_str()))
        .map(|run| (run.rect.min.x, run.text.as_str()))
        .collect();
    headers.sort_by(|left, right| left.0.total_cmp(&right.0));
    headers.into_iter().map(|(_, text)| text).collect()
}
