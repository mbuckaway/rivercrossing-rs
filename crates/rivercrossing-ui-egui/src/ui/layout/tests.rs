// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the console dock geometry: the split at a sash and the feed's derived floor.

use rstest::rstest;

use super::{FEED_MIN, dock_widths};

#[test]
fn test_feed_min_sums_the_six_base_columns() {
    // Act
    let floor = FEED_MIN;

    // Assert: the six base widths, 80 + 50 + 150 + 130 + 60 + 50.
    assert_eq!(floor.to_bits(), 520.0_f32.to_bits());
}

#[test]
fn test_dock_widths_given_a_sash_inside_the_range_honours_it() {
    // Arrange: a 1500-point workspace whose review floor leaves the sash room.
    let total: f32 = 1500.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, 850.0);

    // Assert: the feed takes the sash, the review takes the rest.
    assert_eq!(feed.to_bits(), 850.0_f32.to_bits());
    assert_eq!(review.to_bits(), 642.0_f32.to_bits());
}

#[test]
fn test_dock_widths_given_a_sash_below_the_feed_floor_clamps_up() {
    // Arrange: a sash dragged past the feed's six base columns.
    let total: f32 = 1500.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, 100.0);

    // Assert: the feed keeps its 520-point floor and the review takes the rest.
    assert_eq!(feed.to_bits(), 520.0_f32.to_bits());
    assert_eq!(review.to_bits(), 972.0_f32.to_bits());
}

#[test]
fn test_dock_widths_given_a_sash_above_the_ceiling_clamps_down() {
    // Arrange: a sash dragged past the review pane's floor.
    let total: f32 = 1500.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, 2000.0);

    // Assert: the review keeps its 360-point floor and the feed takes the rest.
    assert_eq!(feed.to_bits(), 1132.0_f32.to_bits());
    assert_eq!(review.to_bits(), 360.0_f32.to_bits());
}

#[rstest]
#[case::at_the_feed_floor(520.0)]
#[case::at_the_default(850.0)]
#[case::at_the_ceiling(1132.0)]
#[case::past_the_ceiling(4000.0)]
fn test_dock_widths_given_a_sash_keeps_the_widths_summing_to_the_total(#[case] sash: f32) {
    // Arrange
    let total: f32 = 1500.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, sash);

    // Assert: the two panes and the handle fill the workspace exactly.
    assert_eq!((feed + handle + review).to_bits(), total.to_bits());
}

#[test]
fn test_dock_widths_given_a_narrow_window_keeps_the_feed_floor_and_leaves_the_rest_to_review() {
    // Arrange: a window too narrow for the default sash and the review floor together.
    let total: f32 = 700.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, 0.0);

    // Assert: the feed keeps its floor and the review takes the remainder.
    assert_eq!(feed.to_bits(), 520.0_f32.to_bits());
    assert_eq!(review.to_bits(), 172.0_f32.to_bits());
}

#[test]
fn test_dock_widths_given_a_window_narrower_than_the_feed_floor_never_returns_a_negative_review() {
    // Arrange: a window narrower than the feed's own floor.
    let total: f32 = 400.0;
    let handle: f32 = 8.0;

    // Act
    let (feed, review) = dock_widths(total, handle, 2600.0);

    // Assert: the feed keeps its floor and the review is empty, never negative.
    assert_eq!(feed.to_bits(), 520.0_f32.to_bits());
    assert_eq!(review.to_bits(), 0.0_f32.to_bits());
}
