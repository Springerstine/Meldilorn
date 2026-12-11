// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Starter templates. They are data. They are not industry branches.

use super::{Profile, StoreError};

pub struct StarterTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub help: &'static str,
}

pub fn starter_templates() -> &'static [StarterTemplate] {
    &[
        StarterTemplate {
            id: "software-development",
            name: "Software development",
            help: "This profile starts a software task on this computer.",
        },
        StarterTemplate {
            id: "research",
            name: "Research",
            help: "This profile starts a research task on this computer.",
        },
        StarterTemplate {
            id: "cad-simulation",
            name: "CAD and simulation",
            help: "This profile starts a design task on this computer.",
        },
    ]
}

pub fn instantiate(template_id: &str, owner_id: &str) -> Result<Profile, StoreError> {
    let Some(template) = starter_templates()
        .iter()
        .find(|item| item.id == template_id)
    else {
        return Err(StoreError::UnknownProfile);
    };
    if crate::share::valid_owner_id(owner_id).is_err() {
        return Err(StoreError::BadId);
    }
    Profile::new(template.id, owner_id, template.name, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::{instantiate, starter_templates};
    use crate::share::owner_id_from_bytes;

    #[test]
    fn the_three_starters_become_valid_profiles() {
        let owner = owner_id_from_bytes(&[7u8; 16]);
        let names: Vec<&str> = starter_templates().iter().map(|item| item.name).collect();
        assert_eq!(
            names,
            vec!["Software development", "Research", "CAD and simulation"]
        );
        for template in starter_templates() {
            let profile = instantiate(template.id, &owner).expect("profile");
            assert_eq!(profile.id(), template.id);
            assert_eq!(profile.owner_id(), owner);
            assert!(template.help.ends_with('.'));
        }
        assert!(instantiate("missing", &owner).is_err());
        assert!(instantiate("research", "owner").is_err());
    }
}
