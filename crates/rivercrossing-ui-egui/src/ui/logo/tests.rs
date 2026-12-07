// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the logo decoder and the tile's two sizes.

use std::cell::Cell;
use std::rc::Rc;

use craft::egui::{Rect, Ui, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;
use pretty_assertions::assert_eq;

use super::{LogoTextures, MAX_BYTES, MAX_SIDE, Tile, decode, preview, tile, within_side_limit};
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

/// Write a `width` by `height` PNG of *pixel* repeated, in its colour type.
#[expect(
    clippy::too_many_arguments,
    reason = "the helper writes a PNG from its path, size, colour type and the pixel it repeats"
)]
fn write_png_colour(
    path: &std::path::Path,
    width: u32,
    height: u32,
    color_type: png::ColorType,
    pixel: &[u8],
) {
    let file = std::fs::File::create(path).expect("a temporary file");
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(color_type);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a png header");
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|_| pixel.iter().copied())
        .collect();
    writer.write_image_data(&pixels).expect("the pixel data");
}

/// Write a `width` by `height` RGBA PNG of one colour to *path*.
fn write_png(path: &std::path::Path, width: u32, height: u32) {
    write_png_colour(
        path,
        width,
        height,
        png::ColorType::Rgba,
        &[10, 20, 30, 255],
    );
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
fn test_decode_given_an_rgb_png_expands_every_pixel_to_rgba() {
    // Arrange: the tile paints RGBA, so the decoder expands a truecolour PNG.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png_colour(&path, 2, 1, png::ColorType::Rgb, &[10, 20, 30]);

    // Act
    let image = decode(&path).expect("the png decodes");

    // Assert
    assert_eq!(
        image.pixels,
        vec![
            craft::egui::Color32::from_rgba_unmultiplied(10, 20, 30, 255),
            craft::egui::Color32::from_rgba_unmultiplied(10, 20, 30, 255),
        ]
    );
}

#[test]
fn test_decode_given_a_greyscale_png_refuses_it() {
    // Arrange: a grey frame carries no colour the tile can paint.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png_colour(&path, 2, 1, png::ColorType::Grayscale, &[128]);

    // Act
    let image = decode(&path);

    // Assert
    assert_eq!(image.as_ref().map(|image| image.size), None);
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
    assert_eq!(image.as_ref().map(|image| image.size), None);
}

#[test]
fn test_decode_refuses_a_valid_png_padded_past_the_byte_limit() {
    // Arrange: the file opens as a valid PNG and is then extended past the
    // byte limit, so only the length check can refuse it.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, 4, 3);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("the png opens");
    file.set_len(MAX_BYTES + 1).expect("the sparse tail grows");

    // Act
    let image = decode(&path);

    // Assert
    assert_eq!(image.as_ref().map(|image| image.size), None);
}

#[test]
fn test_decode_accepts_a_valid_png_padded_to_the_byte_limit() {
    // Arrange: a valid PNG whose sparse tail reaches the byte limit exactly, so only a
    // check that treats the limit as exclusive refuses it.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, 4, 3);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("the png opens");
    file.set_len(MAX_BYTES).expect("the sparse tail grows");

    // Act
    let image = decode(&path);

    // Assert
    assert_eq!(image.map(|image| image.size), Some([4, 3]));
}

#[test]
fn test_max_bytes_is_four_mebibytes() {
    // Assert: the decoder's size limit is exactly 4 MiB, not a near miss.
    assert_eq!(MAX_BYTES, 4 * 1024 * 1024);
}

#[test]
fn test_decode_refuses_a_missing_file() {
    // Act
    let image = decode(std::path::Path::new("/nonexistent/logo.png"));

    // Assert
    assert_eq!(image.as_ref().map(|image| image.size), None);
}

#[test]
fn test_decode_accepts_a_png_at_the_max_side() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, MAX_SIDE, 1);

    // Act
    let image = decode(&path).expect("the png decodes");

    // Assert
    assert_eq!(image.size, [MAX_SIDE as usize, 1]);
}

#[test]
fn test_decode_refuses_a_png_one_pixel_over_the_max_side() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, MAX_SIDE + 1, 1);

    // Act
    let image = decode(&path);

    // Assert
    assert_eq!(image.as_ref().map(|image| image.size), None);
}

#[test]
fn test_within_side_limit_given_the_maximum_accepts_it() {
    // Act
    let fits = within_side_limit(MAX_SIDE, MAX_SIDE);

    // Assert
    assert!(fits);
}

#[test]
fn test_within_side_limit_given_one_pixel_more_refuses_it() {
    // Act
    let fits = within_side_limit(MAX_SIDE + 1, 1);

    // Assert
    assert!(!fits);
}

// -------------------------------------------------------------------- the cache

#[test]
fn test_logo_textures_debug_reports_the_loaded_count() {
    // Arrange
    let logos = LogoTextures::default();

    // Act
    let printed = format!("{logos:?}");

    // Assert
    assert!(printed.contains("loaded: 0"), "{printed}");
}

/// Return a fixture that renders nothing, so its context can load a texture.
fn idle_fixture() -> Fixture {
    let mut fixture = Fixture::new(|_ui| {});
    fixture.room(Vec2::new(200.0, 120.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(1);
    fixture
}

#[test]
fn test_texture_given_the_same_file_returns_the_cached_handle() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, 4, 3);
    let fixture = idle_fixture();
    let logos = LogoTextures::default();

    // Act
    let first = logos.texture(fixture.ctx(), &path);
    let second = logos.texture(fixture.ctx(), &path);

    // Assert: the second read hands back the first decode's texture.
    assert_eq!(
        first.map(|handle| handle.id()),
        second.map(|handle| handle.id())
    );
    assert_eq!(logos.cached_count(), 1);
}

#[test]
fn test_texture_given_a_missing_file_returns_none() {
    // Arrange
    let fixture = idle_fixture();
    let logos = LogoTextures::default();

    // Act
    let texture = logos.texture(fixture.ctx(), std::path::Path::new("/nonexistent/logo.png"));

    // Assert
    assert_eq!(texture.map(|handle| handle.id()), None);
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

#[test]
fn test_tile_show_given_a_decodable_logo_paints_the_image_and_no_caption() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    write_png(&path, 4, 3);
    let state = AppState::blank();
    let logo = path.clone();
    let mut fixture = Fixture::new(move |ui| {
        let _ = tile(ui, &state, Some(logo.as_path()));
    });
    fixture.room(Vec2::new(200.0, 120.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());

    // Act
    fixture.idle(2);
    let captions = fixture
        .texts()
        .iter()
        .filter(|run| run.text == "logo")
        .count();

    // Assert: the decoded image replaces the placeholder's caption.
    assert_eq!(captions, 0);
}

#[test]
fn test_tile_show_given_an_undecodable_logo_shows_the_file_stem() {
    // Arrange
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("logo.png");
    std::fs::write(&path, b"not a png").expect("the file writes");
    let state = AppState::blank();
    let logo = path.clone();
    let mut fixture = Fixture::new(move |ui| {
        let _ = tile(ui, &state, Some(logo.as_path()));
    });
    fixture.room(Vec2::new(200.0, 120.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());

    // Act
    fixture.idle(2);
    let captions = fixture
        .texts()
        .iter()
        .filter(|run| run.text == "logo")
        .count();

    // Assert: a moved or corrupt file keeps the placeholder.
    assert_eq!(captions, 1);
}
