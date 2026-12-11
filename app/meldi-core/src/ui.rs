// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The page reaches the core only through this trait.
//! This module does not open a socket. It does not sign.

/// One row in the profile list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
}

/// The settings the profile editor shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEditor {
    pub id: String,
    pub name: String,
    pub model_name: String,
    pub tools: String,
    pub memory_mode: String,
    pub offline_only: bool,
}

/// The page calls this trait. Adapters live outside the page crate.
pub trait UiPort {
    fn profiles(&self) -> Vec<ProfileSummary>;
    fn editor(&self) -> Option<ProfileEditor>;
}
