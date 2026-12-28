// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The page reaches the core only through this trait.
//! This module does not open a socket. It does not sign.

use crate::model::ModelRef;

/// One row in the profile list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub model: Option<ModelRef>,
    pub version: u64,
    pub offline_only: bool,
    pub needs_network: Vec<String>,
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

/// The page calls this trait.
/// This slice only reads. `PageProfiles` in the page crate is a fixture.
/// It does not save. The next slice: the shell owns the adapter.
/// That adapter saves through the profile store.
pub trait UiPort {
    fn profiles(&self) -> Vec<ProfileSummary>;
    fn editor(&self) -> Option<ProfileEditor>;
}
