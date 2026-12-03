// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;
use std::sync::Mutex;

use craft::behavior::placement::Placement;
use craft::egui;
use craft::ui::shell::app::native_options;
use craft::window::restore::{MAIN, Store};
use rivercrossing_store::AppSettings;

use super::{first_run_placement, seeded_store, spec_with_store};

/// The tolerance for a window size, position or scale, in points.
const POINT_EPSILON: f32 = f32::EPSILON;

/// Assert that each component of *actual* is within `POINT_EPSILON` of *expected*.
fn assert_points_close(actual: [f32; 2], expected: [f32; 2]) {
    assert!(
        (actual[0] - expected[0]).abs() < POINT_EPSILON
            && (actual[1] - expected[1]).abs() < POINT_EPSILON,
        "{actual:?} is not within {POINT_EPSILON} of {expected:?}"
    );
}

/// Return the spec over an in-memory placement store, so the tests touch no user file.
fn memory_spec() -> craft::ui::shell::app::AppSpec {
    spec_with_store(Arc::new(Mutex::new(Store::in_memory())))
}

#[test]
fn test_spec_title_given_the_product_name_reads_rivercrossing() {
    // Act
    let title = memory_spec().title;

    // Assert
    assert_eq!(title, "RiverCrossing");
}

#[test]
fn test_spec_app_id_given_the_binary_name_reads_rivercrossing() {
    // Act
    let app_id = memory_spec().app_id;

    // Assert
    assert_eq!(app_id, "rivercrossing");
}

#[test]
fn test_spec_default_size_given_the_design_reads_the_console_minimum() {
    // Act
    let size = memory_spec().defaults.size;

    // Assert
    assert_points_close(size, [1100.0, 780.0]);
}

#[test]
fn test_spec_min_size_given_the_design_reads_the_console_minimum() {
    // Act
    let min = memory_spec().defaults.min;

    // Assert
    assert_points_close(min, [1100.0, 780.0]);
}

#[test]
fn test_spec_placement_given_a_store_keeps_that_store() {
    // Arrange
    let store = Arc::new(Mutex::new(Store::in_memory()));

    // Act
    let spec = spec_with_store(Arc::clone(&store));

    // Assert
    assert!(Arc::ptr_eq(&spec.placement, &store));
}

#[test]
fn test_spec_given_no_store_opens_the_app_placement_file() {
    // Act
    let spec = super::spec();

    // Assert
    assert_eq!(spec.app_id, "rivercrossing");
}

#[test]
fn test_native_options_given_the_spec_carry_the_sizes() {
    // Act
    let viewport = native_options(&memory_spec()).viewport;

    // Assert
    assert_eq!(viewport.title, Some("RiverCrossing".to_owned()));
    assert_eq!(viewport.inner_size, Some(egui::vec2(1100.0, 780.0)));
    assert_eq!(viewport.min_inner_size, Some(egui::vec2(1100.0, 780.0)));
}

#[test]
fn test_first_run_placement_uses_the_settings_geometry() {
    // Arrange
    let settings = AppSettings {
        window_geometry: Some([100, 200, 1100, 780]),
        ..AppSettings::default()
    };

    // Act
    let placement = first_run_placement(&settings);

    // Assert
    let placement = placement.expect("a sized rectangle yields a placement");
    assert_eq!(placement.position_px, Some([100, 200]));
    assert_points_close(placement.normal.pos, [100.0, 200.0]);
    assert_points_close(placement.normal.size, [1100.0, 780.0]);
    assert!((placement.scale - 1.0).abs() < POINT_EPSILON);
}

#[test]
fn test_first_run_placement_given_no_geometry_is_none() {
    // Arrange
    let settings = AppSettings {
        window_geometry: None,
        ..AppSettings::default()
    };

    // Act
    let placement = first_run_placement(&settings);

    // Assert
    assert_eq!(placement, None);
}

#[test]
fn test_first_run_placement_given_a_zero_size_is_none() {
    // Arrange
    let settings = AppSettings {
        window_geometry: Some([10, 10, 0, 0]),
        ..AppSettings::default()
    };

    // Act
    let placement = first_run_placement(&settings);

    // Assert
    assert_eq!(placement, None);
}

#[test]
fn test_seeded_store_sets_main_from_the_settings() {
    // Arrange
    let settings = AppSettings {
        window_geometry: Some([40, 60, 1200, 800]),
        ..AppSettings::default()
    };
    let store = Store::in_memory();

    // Act
    let store = seeded_store(store, &settings);

    // Assert
    assert_eq!(
        store.get(MAIN).map(|placement| placement.normal.size),
        Some([1200.0, 800.0])
    );
}

#[test]
fn test_seeded_store_keeps_a_saved_main() {
    // Arrange
    let settings = AppSettings {
        window_geometry: Some([40, 60, 1200, 800]),
        ..AppSettings::default()
    };
    let mut store = Store::in_memory();
    store.set(MAIN, &Placement::new([900.0, 700.0], 1.0));

    // Act
    let store = seeded_store(store, &settings);

    // Assert
    assert_eq!(
        store.get(MAIN).map(|placement| placement.normal.size),
        Some([900.0, 700.0])
    );
}

#[test]
fn test_seeded_store_given_no_geometry_keeps_main_unset() {
    // Arrange
    let settings = AppSettings {
        window_geometry: None,
        ..AppSettings::default()
    };

    // Act
    let store = seeded_store(Store::in_memory(), &settings);

    // Assert
    assert_eq!(store.get(MAIN), None);
}
