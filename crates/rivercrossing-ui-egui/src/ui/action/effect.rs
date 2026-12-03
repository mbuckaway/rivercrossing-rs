// SPDX-License-Identifier: GPL-3.0-only

//! The reasons a dispatch refuses an action.

use super::id::ActionId;

/// Why a dispatch refused an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DispatchError {
    /// The id is not in the action table.
    UnknownAction(ActionId),
    /// The §15 gate refuses the action in the current ride state.
    Disabled(ActionId),
    /// The action opens a window this release does not build; carries the window id.
    NotImplemented(&'static str),
}
