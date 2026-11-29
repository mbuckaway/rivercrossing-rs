// SPDX-License-Identifier: GPL-3.0-only

//! The `RiverCrossing` binary's testable seams.
//!
//! The binary shell lives in `main.rs`; the debug-only control-flag parser, its usage text and its
//! server-token notice live here, so the unit tests can drive every flag without opening a window.
//! The module is debug-only, so a release build ships an empty library and the control path stays
//! inert.

#[cfg(debug_assertions)]
pub mod control_args;
