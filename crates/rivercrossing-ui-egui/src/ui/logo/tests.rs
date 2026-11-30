// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the logo decoder and the tile's two sizes.

use std::cell::Cell;
use std::rc::Rc;

use craft::egui::{Rect, Ui, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;
use pretty_assertions::assert_eq;

use super::{MAX_BYTES, Tile, decode, preview, tile};
use crate::ui::state::AppState;

/// Return the rect that *show* allocates on a room of *room*.
fn shown_rect(room: Vec2, mut show: impl FnMut(&mut Ui) -> Rect + 'static) -> Rect {
    let seen = Rc::new(Cell::new(Rect::NOTHING));
    let slot = Rc::clone(&seen);
    let mut fixture = Fixture::new(move |ui| {
        slot.set(show(ui));
    });
    fixture.room(room);
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    seen.get()
}

/// Write a `width` by `height` RGBA PNG of one colour to *path*.
fn write_png(path: &std::path::Path, width: u32, height: u32) {
    let file = std::fs::File::create(path).expect("a temporary file");
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a png header");
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|_| [10, 20, 30, 255])
        .collect();
    writer.write_image_data(&pixels).expect("the pixel data");
}

#[test]
fn test_decode_reads_a_png_at_its_size() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, 4, 3);

    // Act
    let image = decode(&path).expect("the png decodes");

    // Assert
    assert_eq!((image.width(), image.height()), (4, 3));
    assert_eq!(
        image.pixels[0],
        craft::egui::Color32::from_rgba_unmultiplied(10, 20, 30, 255)
    );
}

#[test]
fn test_decode_refuses_a_file_that_is_not_a_png() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    std::fs::write(&path, b"not a png").expect("the file writes");

    // Act
    let image = decode(&path);

    // Assert
    assert!(image.is_none());
}

#[test]
fn test_decode_refuses_an_oversized_sparse_file() {
    // Arrange: a sparse file needs no disk space, so the length check alone
    // refuses it before any read.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    let file = std::fs::File::create(&path).expect("the file creates");
    file.set_len(MAX_BYTES + 1).expect("the sparse file grows");

    // Act
    let image = decode(&path);

    // Assert
    assert!(image.is_none());
}

#[test]
fn test_decode_refuses_a_missing_file() {
    // Act
    let image = decode(std::path::Path::new("/nonexistent/logo.png"));

    // Assert
    assert!(image.is_none());
}

// -------------------------------------------------------------------- the tiles

#[test]
fn test_preview_allocates_the_64_pixel_square() {
    // Arrange
    let state = AppState::blank();

    // Act: the setup dialog's chip (`design/mockups/index.html`, `#s-setup`).
    let rect = shown_rect(Vec2::new(200.0, 120.0), move |ui| preview(ui, &state, None));

    // Assert
    assert_eq!(rect.size(), Vec2::new(64.0, 64.0));
}

#[test]
fn test_tile_allocates_the_40_pixel_square() {
    // Arrange
    let state = AppState::blank();

    // Act: the console header's tile.
    let rect = shown_rect(Vec2::new(200.0, 120.0), move |ui| tile(ui, &state, None));

    // Assert
    assert_eq!(rect.size(), Vec2::new(40.0, 40.0));
}

#[test]
fn test_tile_show_given_an_arbitrary_side_allocates_that_square() {
    // Arrange
    let state = AppState::blank();

    // Act
    let rect = shown_rect(Vec2::new(200.0, 120.0), move |ui| {
        Tile {
            state: &state,
            path: None,
        }
        .show(ui, 24.0)
    });

    // Assert
    assert_eq!(rect.size(), Vec2::new(24.0, 24.0));
}
