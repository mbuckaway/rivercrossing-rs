// SPDX-License-Identifier: GPL-3.0-only

//! The pure dispatch: look the action up, apply the §15 gate, then return its target.

use super::effect::DispatchError;
use super::enable::{GateState, enabled};
use super::id::ActionId;
use super::spec::{Target, spec};

/// Dispatch the action in the gate state.
///
/// # Errors
///
/// Returns `UnknownAction` when the id is not in the action table, and `Disabled` when the §15
/// gate refuses the action in this state.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the frozen registry signature takes the gate state by reference"
)]
pub(crate) fn dispatch(id: ActionId, gate: &GateState) -> Result<Target, DispatchError> {
    let action = spec(id).ok_or(DispatchError::UnknownAction(id))?;
    if !enabled(id, gate) {
        return Err(DispatchError::Disabled(id));
    }
    Ok(action.target)
}

#[cfg(test)]
mod tests;
