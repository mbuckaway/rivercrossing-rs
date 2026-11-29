// SPDX-License-Identifier: GPL-3.0-only

//! The evaluator self-test's read-only mono output in its own scrolling panel.

use craft::egui::Ui;
use craft::ui::contract::{Pad, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::layout_components::Stack;
use craft::ui::style::{SurfaceKind, TypeRole};

use crate::ui::state::AppState;

#[cfg(test)]
mod tests;

/// The report panel's height before it scrolls, as the design caps the report at 280 points
/// (`design/mockups/index.html`, `#s-selftest` `max-height:280px`).
pub(crate) const REPORT_HEIGHT: f32 = 280.0;

/// Show the self-test lines in a bounded panel that scrolls.
pub(crate) fn body(ui: &mut Ui, state: &mut AppState) {
    let lines = state.selftest_lines.clone();
    let _ = Stack::new()
        .id_salt("selftest_panel")
        .pad(Pad::Regular)
        .scroll(Scroll::vertical())
        .room_height(REPORT_HEIGHT)
        .fill_width()
        .surface(SurfaceKind::Panel)
        .show(ui, |ui, _| {
            ui.push_id("selftest_output", |ui| {
                for line in &lines {
                    let _ = Text::new(line.clone()).role(TypeRole::Mono).show(ui);
                }
            });
        });
}
