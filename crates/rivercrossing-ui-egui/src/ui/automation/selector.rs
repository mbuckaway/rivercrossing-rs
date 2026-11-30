// SPDX-License-Identifier: GPL-3.0-only

//! The `Selector` contract and its resolution to an on-screen rectangle.

use craft::egui::Rect;
use serde::{Deserialize, Serialize};

/// A stable handle on one UI node: a frozen action id first, an AccessKit role and label second.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Selector {
    /// A frozen action id, such as `mi_start_ride`.
    Action {
        /// The frozen action id.
        action: String,
    },
    /// An AccessKit role and label, optionally scoped to a window.
    RoleAndLabel {
        /// The AccessKit role spelling, compared case-insensitively.
        role: String,
        /// The exact accessible label.
        #[serde(alias = "name")]
        label: String,
        /// The window scope; unsupported while the live tree is root-only.
        #[serde(default)]
        window: Option<String>,
    },
}

/// One resolvable node: its AccessKit role, its label and its last-pass bounds in egui points.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// The AccessKit role spelling, as `format!("{:?}", role)` prints it.
    pub role: String,
    /// The accessible label.
    pub label: Option<String>,
    /// The node's bounds in egui points.
    pub bounds: Rect,
}

/// Return the bounds of the one node `selector` names.
///
/// # Errors
///
/// Return an error when the action id is unknown, the window scope is set, no node matches, or
/// more than one node matches without a window.
pub fn resolve(selector: &Selector, candidates: &[Candidate]) -> Result<Rect, String> {
    match_unique(selector, candidates).map(|found| found.bounds)
}

/// The role and the label that a selector compares against.
pub(crate) trait Labelled {
    /// Return the AccessKit role spelling.
    fn role(&self) -> &str;
    /// Return the label, when the node has one.
    fn label(&self) -> Option<&str>;
}

impl Labelled for Candidate {
    fn role(&self) -> &str {
        &self.role
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

/// Return the one item `selector` names, or the reason it names none or many.
///
/// The role compares case-insensitively and the label exactly. A window scope is an error while
/// the live tree is root-only, and more than one match needs that scope to disambiguate.
pub(crate) fn match_unique<'a, T: Labelled>(
    selector: &Selector,
    items: &'a [T],
) -> Result<&'a T, String> {
    let (role, label) = selector_target(selector)?;
    let matching: Vec<&T> = items
        .iter()
        .filter(|item| item.role().eq_ignore_ascii_case(role) && item.label() == Some(label))
        .collect();
    match matching.as_slice() {
        [] => Err(format!("no node matches role `{role}` and label `{label}`")),
        [found] => Ok(*found),
        many => Err(format!(
            "{} nodes match role `{role}` and label `{label}`; a window scope is required",
            many.len()
        )),
    }
}

/// Return the role and label `selector` names, or the reason it cannot be resolved.
fn selector_target(selector: &Selector) -> Result<(&str, &str), String> {
    let (role, label) = match selector {
        Selector::Action { action } => {
            action_target(action).ok_or_else(|| format!("unknown action `{action}`"))?
        }
        Selector::RoleAndLabel { role, label, .. } => (role.as_str(), label.as_str()),
    };
    if let Selector::RoleAndLabel {
        window: Some(window),
        ..
    } = selector
    {
        return Err(format!(
            "window-scoped selectors are not supported at EPIC-10 (window `{window}`)"
        ));
    }
    Ok((role, label))
}

/// The AccessKit role and label of the on-screen control an action id names.
///
/// The lookup belongs to the automation actions, which own the console-button contract.
pub(crate) fn action_target(action: &str) -> Option<(&'static str, &'static str)> {
    super::actions::action_target(action)
}
