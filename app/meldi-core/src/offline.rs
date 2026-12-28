// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Offline-only checks. Loopback local models stay allowed.
//! This module does not open a socket.

use crate::grant::{check_network_grant, CoreDeny};
use crate::profile::Profile;

/// Built-in tools that stay on this computer.
const LOCAL_TOOLS: &[&str] = &["read_note", "list_notes"];

/// True when the URL host is loopback. The local client uses the same hosts.
pub fn url_is_loopback(url: &str) -> bool {
    url.starts_with("http://127.0.0.1:") || url.starts_with("http://[::1]:")
}

/// Names of modules that need the network. Local models and note tools stay off the list.
pub fn modules_that_need_network(profile: &Profile) -> Vec<String> {
    let mut names = Vec::new();
    for tool in profile.tools() {
        if !LOCAL_TOOLS.contains(&tool.as_str()) {
            names.push(tool.clone());
        }
    }
    names
}

/// Allow a local loopback model call. Deny any other model path when offline only.
pub fn allow_model_call(offline_only: bool, loopback: bool) -> Result<(), CoreDeny> {
    if loopback {
        return Ok(());
    }
    check_network_grant(offline_only)
}

/// WHILE offline only, refuse a run when a module needs the network.
pub fn allow_profile_run(profile: &Profile) -> Result<(), CoreDeny> {
    if !profile.offline_only() {
        return Ok(());
    }
    if modules_that_need_network(profile).is_empty() {
        Ok(())
    } else {
        Err(CoreDeny::OfflineOnly)
    }
}

#[cfg(test)]
mod tests {
    use super::{allow_model_call, allow_profile_run, modules_that_need_network, url_is_loopback};
    use crate::grant::{check_network_grant, CoreDeny};
    use crate::model::{LocalKind, ModelRef};
    use crate::profile::Profile;

    fn local_profile(offline: bool) -> Profile {
        let model = ModelRef::new(LocalKind::Ollama, "llama3").expect("name");
        Profile::new_with_model(
            "home",
            "owner",
            "Home",
            vec!["read_note".to_string(), "list_notes".to_string()],
            Some(model),
        )
        .expect("profile")
        .with_offline_only(offline)
    }

    #[test]
    fn missing_network_need_is_empty_for_local_modules() {
        let names = modules_that_need_network(&local_profile(false));
        assert!(names.is_empty());
    }

    #[test]
    fn an_unknown_tool_needs_the_network() {
        let profile =
            Profile::new("home", "owner", "Home", vec!["fetch_page".to_string()]).expect("profile");
        assert_eq!(
            modules_that_need_network(&profile),
            vec!["fetch_page".to_string()]
        );
    }

    #[test]
    fn offline_only_denies_a_network_grant() {
        assert_eq!(check_network_grant(true), Err(CoreDeny::OfflineOnly));
        assert_eq!(check_network_grant(false), Ok(()));
    }

    #[test]
    fn loopback_model_calls_stay_allowed_when_offline_only() {
        assert!(url_is_loopback("http://127.0.0.1:11434/"));
        assert!(url_is_loopback("http://[::1]:8080/"));
        assert!(!url_is_loopback("http://example.com:11434/"));
        assert_eq!(allow_model_call(true, true), Ok(()));
        assert_eq!(allow_model_call(true, false), Err(CoreDeny::OfflineOnly));
        assert_eq!(allow_model_call(false, false), Ok(()));
    }

    #[test]
    fn offline_only_refuses_a_run_that_needs_the_network() {
        assert_eq!(allow_profile_run(&local_profile(true)), Ok(()));
        let profile = Profile::new("home", "owner", "Home", vec!["fetch_page".to_string()])
            .expect("profile")
            .with_offline_only(true);
        assert_eq!(allow_profile_run(&profile), Err(CoreDeny::OfflineOnly));
    }
}
