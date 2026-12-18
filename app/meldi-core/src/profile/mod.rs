// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile save, diff, rollback, and copy.
//! The codec sits behind a port. Callers do not parse JSON.

mod bundle;
mod codec;
mod sha384;
mod store;
mod templates;

use std::fmt;
use std::path::{Component, Path};

use crate::model::{LoopDepth, ModelRef};

pub use bundle::{
    check_pin, export_profile, import_profile, pin_module, BundleError, ImportedProfile, ModulePin,
};
pub use store::{PlainDiff, ProfileStore, Version};
pub use templates::{instantiate, starter_templates, StarterTemplate};

/// Labels for an outside edit at save. The order is fixed.
pub fn save_conflict_labels() -> [&'static str; 3] {
    ["Keep mine", "Keep theirs", "Save as copy"]
}

/// One saved profile. The core stores no domain field.
#[derive(Clone, PartialEq, Eq)]
pub struct Profile {
    id: String,
    owner_id: String,
    name: String,
    tools: Vec<String>,
    model: Option<ModelRef>,
}

impl Profile {
    pub fn new(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
    ) -> Result<Self, StoreError> {
        Self::new_with_model(id, owner_id, name, tools, None)
    }

    pub fn new_with_model(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
        model: Option<ModelRef>,
    ) -> Result<Self, StoreError> {
        Self::from_parts(id, owner_id, name, tools, model)
    }

    pub(crate) fn from_parts(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
        model: Option<ModelRef>,
    ) -> Result<Self, StoreError> {
        if !valid_profile_id(id) {
            return Err(StoreError::BadId);
        }
        let model = match model {
            None => None,
            Some(model) => {
                let mut checked =
                    ModelRef::new(model.kind, &model.name).ok_or(StoreError::BadModel)?;
                if let Some(depth) = model.loop_depth {
                    let depth = LoopDepth::new(depth.get()).ok_or(StoreError::BadModel)?;
                    checked = checked.with_loop_depth(Some(depth));
                }
                Some(checked)
            }
        };
        Ok(Self {
            id: id.to_string(),
            owner_id: owner_id.to_string(),
            name: name.to_string(),
            tools,
            model,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tools(&self) -> &[String] {
        &self.tools
    }

    pub fn model(&self) -> Option<&ModelRef> {
        self.model.as_ref()
    }
}

/// The choice the owner makes after an outside edit stops a save.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveChoice<'a> {
    KeepMine,
    KeepTheirs,
    SaveAsCopy { new_id: &'a str },
}

impl SaveChoice<'_> {
    pub fn label(self) -> &'static str {
        match self {
            Self::KeepMine => "Keep mine",
            Self::KeepTheirs => "Keep theirs",
            Self::SaveAsCopy { .. } => "Save as copy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    OutsideEdit,
    BadId,
    UnknownProfile,
    UnknownVersion,
    Codec,
    Io,
    SameId,
    ProfileExists,
    IdsExhausted,
    BadModel,
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::OutsideEdit => "an outside edit stops this save",
            Self::BadId => "the profile id is not one path segment",
            Self::UnknownProfile => "the profile is not in the store",
            Self::UnknownVersion => "the version is not in the profile",
            Self::Codec => "the profile bytes are not strict JSON",
            Self::Io => "the profile store could not use the files",
            Self::SameId => "the copy uses the same profile id",
            Self::ProfileExists => "the profile id is already in the store",
            Self::IdsExhausted => "the version counter cannot advance",
            Self::BadModel => "the model name is not allowed",
        };
        formatter.write_str(text)
    }
}

pub(crate) fn valid_profile_id(id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let mut parts = Path::new(id).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(part)), None) => part == id,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
