// SPDX-License-Identifier: GPL-3.0-only

//! The UI layer: the shell app, its window identity and the automation surface.

pub(crate) mod action;
pub mod app;
pub(crate) mod appearance;
pub mod automation;
pub(crate) mod dialogs;
pub(crate) mod help;
pub(crate) mod ids;
pub(crate) mod layout;
pub(crate) mod logging;
pub(crate) mod logo;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod native;
pub(crate) mod native_menu;
pub(crate) mod presenters;
pub(crate) mod publish_job;
pub(crate) mod single_instance;
#[cfg_attr(
    test,
    expect(
        dead_code,
        reason = "the rodio backend needs a real output device, so the unit tests never build it"
    )
)]
pub(crate) mod sound;
pub(crate) mod state;
pub(crate) mod table_fit;
pub(crate) mod views;
pub mod window;
pub(crate) mod worker;
