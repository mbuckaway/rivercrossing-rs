// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the live channel's `ui.resize` seam: the viewport-side parser and the resize
//! reply, so the Tier B smoke no longer has to drive `ui.resize` to exercise them.

use craft::automation::args::ControlOptions;
use craft::automation::control::Reply;
use craft::egui::Context;
use serde_json::{Map, Value, json};

use super::{ControlConfig, command_reply, dimension, resize};
use crate::ui::state::AppState;

/// The parsed object of `value`, or a panic when the test built a non-object.
fn object(value: Value) -> Map<String, Value> {
    let Value::Object(map) = value else {
        panic!("the test params are an object");
    };
    map
}

/// The `{"ok":..., "result"/"error":...}` value a `Reply::Done` carries.
fn reply_value(reply: Reply) -> Value {
    match reply {
        Reply::Done(value) => value,
        _ => panic!("expected a Done reply"),
    }
}

// ------------------------------------------------------- control config

#[test]
fn test_control_config_debug_redacts_the_token() {
    // Arrange
    let config = ControlConfig {
        options: ControlOptions {
            token: Some("deadbeef".to_owned()),
            ..ControlOptions::default()
        },
        token: "deadbeef".to_owned(),
    };

    // Act
    let printed = format!("{config:?}");

    // Assert
    assert!(!printed.contains("deadbeef"), "{printed}");
    assert!(printed.contains("<redacted>"), "{printed}");
}

#[test]
fn test_control_config_debug_given_a_blank_token_prints_it_blank() {
    // Arrange
    let config = ControlConfig {
        options: ControlOptions::default(),
        token: String::new(),
    };

    // Act
    let printed = format!("{config:?}");

    // Assert
    assert!(printed.contains("token: \"\""), "{printed}");
}

// ------------------------------------------------------------- dimension
#[test]
fn test_dimension_given_a_valid_side_returns_it() {
    // Arrange
    let params = object(json!({"width": 900.0}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(result, Ok(900.0));
}

#[test]
fn test_dimension_given_the_minimum_side_returns_it() {
    // Arrange
    let params = object(json!({"width": 1.0}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(result, Ok(1.0));
}

#[test]
fn test_dimension_given_the_maximum_side_returns_it() {
    // Arrange
    let params = object(json!({"width": 16_384.0}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(result, Ok(16_384.0));
}

#[test]
fn test_dimension_given_a_missing_key_names_it() {
    // Arrange
    let params = object(json!({}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(result, Err("missing `width`".to_owned()));
}

#[test]
fn test_dimension_given_a_non_number_refuses_it() {
    // Arrange
    let params = object(json!({"width": "wide"}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(result, Err("`width` must be a number".to_owned()));
}

#[test]
fn test_dimension_given_a_side_below_the_minimum_refuses_it() {
    // Arrange: the parser refuses rather than clamps, so 0.5 never reaches the viewport.
    let params = object(json!({"width": 0.5}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(
        result,
        Err("`width` must be between 1 and 16384".to_owned())
    );
}

#[test]
fn test_dimension_given_a_side_above_the_maximum_refuses_it() {
    // Arrange
    let params = object(json!({"width": 16_384.5}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(
        result,
        Err("`width` must be between 1 and 16384".to_owned())
    );
}

#[test]
fn test_dimension_given_a_non_finite_side_refuses_it() {
    // Arrange: 1e40 overflows f32 to infinity, which the finite check refuses.
    let params = object(json!({"width": 1e40}));

    // Act
    let result = dimension(&params, "width");

    // Assert
    assert_eq!(
        result,
        Err("`width` must be between 1 and 16384".to_owned())
    );
}

// ---------------------------------------------------------------- resize

#[test]
fn test_resize_given_a_valid_size_replies_ok() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"width": 900.0, "height": 700.0}), &ctx);

    // Assert
    assert_eq!(reply_value(reply), json!({"ok": true, "result": null}));
}

#[test]
fn test_resize_given_non_object_params_refuses_them() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!([900, 700]), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "params must be an object"})
    );
}

#[test]
fn test_resize_given_a_missing_width_names_it() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"height": 700.0}), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "missing `width`"})
    );
}

#[test]
fn test_resize_given_a_non_numeric_width_refuses_it() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"width": "wide", "height": 700.0}), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "`width` must be a number"})
    );
}

#[test]
fn test_resize_given_a_width_below_the_minimum_refuses_it() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"width": 0.0, "height": 700.0}), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "`width` must be between 1 and 16384"})
    );
}

#[test]
fn test_resize_given_a_missing_height_names_it() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"width": 900.0}), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "missing `height`"})
    );
}

#[test]
fn test_resize_given_a_non_numeric_height_refuses_it() {
    // Arrange
    let ctx = Context::default();

    // Act
    let reply = resize(&json!({"width": 900.0, "height": "tall"}), &ctx);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "`height` must be a number"})
    );
}

// ------------------------------------------------------------- ui.command

#[test]
fn test_command_reply_given_params_without_a_string_name_refuses_them() {
    // Arrange
    let mut state = AppState::blank();
    let mut close = false;

    // Act
    let reply = command_reply(&mut state, &json!({"name": 7}), &mut close);

    // Assert
    assert_eq!(
        reply_value(reply),
        json!({"ok": false, "error": "ui.command needs a string `name`"})
    );
    assert!(!close);
}
