// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the table column fitter: the width rules and the resize storage.

use std::cell::RefCell;
use std::rc::Rc;

use craft::behavior::{ColumnKey, ColumnWidth};
use craft::egui::Vec2;
use craft::ui::contract::{CollectionEvent, ColumnEvent, ColumnSpec};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::list::RowEvent;
use craft::ui::testing::Fixture;

use super::{
    FitColumn, FitRequest, Resizes, Widths, clamped, fitted_specs, fitted_widths, label_min,
    store_resizes, title_min,
};
use crate::ui::state::AppState;

/// Return a plain column with *key* as its header.
fn column(key: &'static str, default: f32, weight: f32) -> FitColumn {
    FitColumn::new(ColumnKey::new(key), key, default).weight(weight)
}

/// Return the column minimums from *pairs*.
fn mins(pairs: &[(&'static str, f32)]) -> Vec<(ColumnKey, f32)> {
    pairs
        .iter()
        .map(|(key, min)| (ColumnKey::new(key), *min))
        .collect()
}

/// Return the stored widths from *pairs*.
fn stored(pairs: &[(&'static str, f32)]) -> Widths {
    pairs
        .iter()
        .map(|(key, width)| (ColumnKey::new(key), *width))
        .collect()
}

#[test]
fn test_label_min_adds_both_insets() {
    // Arrange
    let (text_width, inset) = (40.0, 6.0);

    // Act
    let min = label_min(text_width, inset);

    // Assert
    assert_eq!(min, 52.0);
}

#[test]
fn test_clamped_raises_a_width_below_its_min() {
    // Act
    let width = clamped(50.0, 80.0);

    // Assert
    assert_eq!(width, 80.0);
}

#[test]
fn test_clamped_keeps_a_width_above_its_min() {
    // Act
    let width = clamped(120.0, 80.0);

    // Assert
    assert_eq!(width, 120.0);
}

#[test]
fn test_fitted_widths_given_no_stored_uses_the_default_and_its_floor() {
    // Arrange
    let columns = [column("a", 100.0, 0.0), column("b", 40.0, 0.0)];
    let mins = mins(&[("a", 60.0), ("b", 80.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 1000.0,
        columns: &columns,
        stored: None,
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![100.0, 80.0]);
}

#[test]
fn test_fitted_widths_given_no_elastic_column_leaves_positive_slack_unused() {
    // Arrange
    let columns = [column("a", 100.0, 0.0), column("b", 100.0, 0.0)];
    let mins = mins(&[("a", 0.0), ("b", 0.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 500.0,
        columns: &columns,
        stored: None,
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![100.0, 100.0]);
}

#[test]
fn test_fitted_widths_given_positive_slack_shares_it_by_weight() {
    // Arrange
    let columns = [column("a", 100.0, 1.0), column("b", 100.0, 3.0)];
    let mins = mins(&[("a", 0.0), ("b", 0.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 600.0,
        columns: &columns,
        stored: None,
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![200.0, 400.0]);
}

#[test]
fn test_fitted_widths_given_a_stored_width_keeps_it_and_gives_it_no_slack() {
    // Arrange
    let columns = [column("a", 100.0, 1.0), column("b", 100.0, 1.0)];
    let mins = mins(&[("a", 0.0), ("b", 0.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 600.0,
        columns: &columns,
        stored: Some(&stored(&[("a", 300.0)])),
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![300.0, 300.0]);
}

#[test]
fn test_fitted_widths_given_a_stored_width_below_its_min_clamps_it_up() {
    // Arrange
    let columns = [column("a", 100.0, 0.0)];
    let mins = mins(&[("a", 80.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 1000.0,
        columns: &columns,
        stored: Some(&stored(&[("a", 30.0)])),
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![80.0]);
}

#[test]
fn test_fitted_widths_given_every_elastic_column_stored_shares_the_slack_equally() {
    // Arrange: the weights differ, and the equal share still wins when every elastic width is stored.
    let columns = [column("a", 100.0, 1.0), column("b", 100.0, 2.0)];
    let mins = mins(&[("a", 0.0), ("b", 0.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 400.0,
        columns: &columns,
        stored: Some(&stored(&[("a", 100.0), ("b", 100.0)])),
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![200.0, 200.0]);
}

#[test]
fn test_fitted_widths_given_negative_slack_shrinks_only_the_unstored_elastic_column() {
    // Arrange
    let columns = [column("a", 200.0, 1.0), column("b", 100.0, 0.0)];
    let mins = mins(&[("a", 100.0), ("b", 100.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 250.0,
        columns: &columns,
        stored: None,
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![150.0, 100.0]);
}

#[test]
fn test_fitted_widths_given_negative_slack_leaves_the_stored_elastic_column_alone() {
    // Arrange: the free column takes the whole deficit down to its floor.
    let columns = [column("a", 200.0, 1.0), column("b", 200.0, 1.0)];
    let mins = mins(&[("a", 100.0), ("b", 100.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 300.0,
        columns: &columns,
        stored: Some(&stored(&[("a", 200.0)])),
        mins: &mins,
    });

    // Assert: the stored column keeps 200 and the free column stops at its min of 100.
    assert_eq!(widths, vec![200.0, 100.0]);
}

#[test]
fn test_fitted_widths_given_negative_slack_past_every_floor_returns_the_mins() {
    // Arrange
    let columns = [column("a", 300.0, 1.0), column("b", 300.0, 0.0)];
    let mins = mins(&[("a", 100.0), ("b", 100.0)]);

    // Act
    let widths = fitted_widths(&FitRequest {
        room: 150.0,
        columns: &columns,
        stored: None,
        mins: &mins,
    });

    // Assert
    assert_eq!(widths, vec![100.0, 100.0]);
}

#[test]
fn test_title_min_grows_with_the_header_text() {
    // Arrange
    let seen: Rc<RefCell<(f32, f32)>> = Rc::new(RefCell::new((0.0, 0.0)));
    let sink = Rc::clone(&seen);
    let mut fixture = Fixture::new(move |ui| {
        *sink.borrow_mut() = (title_min(ui, "i"), title_min(ui, "WWWW"));
    });
    fixture.room(Vec2::new(400.0, 200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act
    let (narrow, wide) = *seen.borrow();

    // Assert
    assert!(
        wide > narrow,
        "the wider text measures wider: {narrow} {wide}"
    );
}

#[test]
fn test_fitted_specs_marks_every_column_resizable_and_fixed() {
    // Arrange
    let captured: Rc<RefCell<Vec<ColumnSpec>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&captured);
    let mut fixture = Fixture::new(move |ui| {
        let columns = [
            column("a", 100.0, 0.0),
            FitColumn::new(ColumnKey::new("b"), "b", 80.0)
                .weight(1.0)
                .numeric(),
        ];
        let (specs, _) = fitted_specs(ui, &columns, None);
        *sink.borrow_mut() = specs;
    });
    fixture.room(Vec2::new(400.0, 200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act
    let specs = captured.borrow();

    // Assert
    assert_eq!(specs.len(), 2);
    assert!(specs.iter().all(|spec| spec.resizable));
    assert!(
        specs
            .iter()
            .all(|spec| matches!(spec.width, ColumnWidth::Fixed(_)))
    );
    assert!(specs.first().is_some_and(|spec| !spec.tabular));
    assert!(specs.get(1).is_some_and(|spec| spec.tabular));
}

#[test]
fn test_store_resizes_given_a_resized_event_stores_the_clamped_width() {
    // Arrange
    let mut state = AppState::blank();
    let events: [CollectionEvent<usize, RowEvent>; 1] =
        [CollectionEvent::Column(ColumnEvent::Resized {
            key: ColumnKey::new("when"),
            width: 40.0,
        })];

    // Act
    store_resizes(
        &mut state,
        &Resizes {
            table: "audit_list",
            mins: &[(ColumnKey::new("when"), 90.0)],
            events: &events,
        },
    );

    // Assert
    let stored = state
        .column_widths
        .get("audit_list")
        .and_then(|widths| widths.get(&ColumnKey::new("when")))
        .copied();
    assert_eq!(stored, Some(90.0));
}

#[test]
fn test_store_resizes_given_no_column_event_stores_nothing() {
    // Arrange
    let mut state = AppState::blank();
    let events: [CollectionEvent<usize, RowEvent>; 1] = [CollectionEvent::Activate(0)];

    // Act
    store_resizes(
        &mut state,
        &Resizes {
            table: "audit_list",
            mins: &[(ColumnKey::new("when"), 90.0)],
            events: &events,
        },
    );

    // Assert
    assert_eq!(state.column_widths.len(), 0);
}
