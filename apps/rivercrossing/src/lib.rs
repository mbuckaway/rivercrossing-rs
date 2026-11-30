// SPDX-License-Identifier: GPL-3.0-only

//! The `RiverCrossing` binary's testable seams.
//!
//! The binary shell lives in `main.rs`; the debug-only control-flag parser, its usage text, its
//! server-token notice and the smoke-quit reader live here, so the unit tests can drive every
//! launch seam without opening a window.
//! The module is debug-only, so a release build ships an empty library and the control path stays
//! inert.

#[cfg(debug_assertions)]
pub mod control_args;
