// SPDX-License-Identifier: GPL-3.0-only

//! The console dock geometry: the main splitter's sash, the feed and review floors, and the split.
//!
//! The console view and [`crate::ui::state`] both read these, so they sit below both rather than in
//! either.

#[cfg(test)]
mod tests;

/// The main splitter's default sash, in points from the workspace's left edge (the Python oracle's
/// `DEFAULT_SASH`, `design/docs-md/xrc-windows.md`).
pub(crate) const DEFAULT_SASH: f32 = 850.0;

/// The review pane's floor. Its six Needs-Review columns total more than any pane this window
/// allows (632 points of columns), so the table scrolls inside the dock, as it does today.
pub(crate) const REVIEW_MIN: f32 = 360.0;

/// The six base feed-column design widths (`Time · Plate · Name · Team · Card · Lap`). The
/// [`FEED_BASE_WIDTHS`] array and [`FEED_MIN`] both read them, so editing a design width cannot
/// leave the floor stale.
const FEED_TIME_WIDTH: f32 = 80.0;
const FEED_PLATE_WIDTH: f32 = 50.0;
const FEED_NAME_WIDTH: f32 = 150.0;
const FEED_TEAM_WIDTH: f32 = 130.0;
const FEED_CARD_WIDTH: f32 = 60.0;
const FEED_LAP_WIDTH: f32 = 50.0;

/// The crossings feed's six base column design widths, in column order.
pub(crate) const FEED_BASE_WIDTHS: [f32; 6] = [
    FEED_TIME_WIDTH,
    FEED_PLATE_WIDTH,
    FEED_NAME_WIDTH,
    FEED_TEAM_WIDTH,
    FEED_CARD_WIDTH,
    FEED_LAP_WIDTH,
];

/// The crossings feed's floor: the sum of its six base columns.
pub(crate) const FEED_MIN: f32 = FEED_TIME_WIDTH
    + FEED_PLATE_WIDTH
    + FEED_NAME_WIDTH
    + FEED_TEAM_WIDTH
    + FEED_CARD_WIDTH
    + FEED_LAP_WIDTH;

/// Return the sash's upper bound: the room left after the handle and the review pane's floor, and
/// never below the feed's own floor.
pub(crate) fn sash_ceiling(total: f32, handle: f32) -> f32 {
    (total - handle - REVIEW_MIN).max(FEED_MIN)
}

/// Return the feed and review widths split at *sash* around a *handle*-wide splitter.
///
/// The feed takes the room up to the sash, floored at [`FEED_MIN`] and capped so the review pane
/// keeps [`REVIEW_MIN`]; the review takes the rest of the workspace.
pub(crate) fn dock_widths(total: f32, handle: f32, sash: f32) -> (f32, f32) {
    let feed = sash.clamp(FEED_MIN, sash_ceiling(total, handle));
    let review = (total - feed - handle).max(0.0);
    (feed, review)
}
