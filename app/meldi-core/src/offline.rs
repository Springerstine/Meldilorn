// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Offline-only checks. Loopback local models stay allowed.
//! This module does not open a socket.

use crate::grant::{check_network_grant, CoreDeny};
use crate::profile::Profile;

/// Built-in tools that stay on this computer.
const LOCAL_TOOLS: &[&str] = &["read_note", "list_notes"];

/// True when the URL is a canonical loopback URL.
/// The scheme is lowercase `http://` or `https://`.
/// The host is exactly `127.0.0.1` or `[::1]`.
/// The port is a canonical decimal from 1 to 65535, with no leading zero.
/// The rest is empty or starts with `/`.
/// This check rejects `@`, `\`, `?`, `#`, whitespace, and control characters.
/// It is stricter than `meldi-local::host_is_loopback`.
pub fn url_is_loopback(url: &str) -> bool {
    if url
        .bytes()
        .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return false;
    }
    if url.contains('@') || url.contains('\\') || url.contains('?') || url.contains('#') {
        return false;
    }
    let rest = if let Some(rest) = url.strip_prefix("http://") {
        rest
    } else if let Some(rest) = url.strip_prefix("https://") {
        rest
    } else {
        return false;
    };
    let after_host = if let Some(after) = rest.strip_prefix("127.0.0.1:") {
        after
    } else if let Some(after) = rest.strip_prefix("[::1]:") {
        after
    } else {
        return false;
    };
    let port_text = match after_host.split_once('/') {
        Some((port, _)) => port,
        None => after_host,
    };
    if port_text.is_empty()
        || !port_text.bytes().all(|byte| byte.is_ascii_digit())
        || (port_text.len() > 1 && port_text.starts_with('0'))
    {
        return false;
    }
    match port_text.parse::<u16>() {
        Ok(port) => port != 0,
        Err(_) => false,
    }
}

/// True when the tool stays on this computer.
pub fn tool_is_local(name: &str) -> bool {
    LOCAL_TOOLS.contains(&name)
}

/// Names of modules that need the network. Local models and note tools stay off the list.
/// A hosted provider needs the network. The name is the provider, such as `openai`.
pub fn modules_that_need_network(profile: &Profile) -> Vec<String> {
    let mut names = Vec::new();
    for tool in profile.tools() {
        if !tool_is_local(tool) {
            names.push(tool.clone());
        }
    }
    if let Some(hosted) = profile.hosted_model() {
        names.push(hosted.kind.as_str().to_string());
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
        assert!(url_is_loopback("https://127.0.0.1:11434/"));
        assert!(url_is_loopback("https://[::1]:8080/"));
        assert!(url_is_loopback("http://127.0.0.1:9/api/generate"));
        assert!(!url_is_loopback("http://example.com:11434/"));
        assert_eq!(allow_model_call(true, true), Ok(()));
        assert_eq!(allow_model_call(true, false), Err(CoreDeny::OfflineOnly));
        assert_eq!(allow_model_call(false, false), Ok(()));
    }

    #[test]
    fn loopback_urls_reject_tricks_and_non_canonical_ports() {
        for url in [
            "http://127.0.0.1:11434@evil.com/",
            "http://127.0.0.1:80\\@evil.com/",
            "http://[::1]:8080@evil.com/",
            "http://127.0.0.1:11434/?x=1",
            "http://127.0.0.1:11434/#frag",
            "http://0.0.0.0:11434/",
            "http://localhost:11434/",
            "http://[::ffff:127.0.0.1]:11434/",
            "http://[::1%25lo]:11434/",
            "http://0177.0.0.1:11434/",
            "http://0x7f000001:11434/",
            "http://127.0.0.1:abc/",
            "http://127.0.0.1:011434/",
            "http://127.0.0.1:00080/",
            "http://[::1]:011434/",
            "http://127.0.0.1:0/",
            "http://127.0.0.1:00/",
            "http://[::1]:0/",
            "http://127.0.0.1:65536/",
            "HTTP://127.0.0.1:11434/",
            "http://127.0.0.1:11434 ",
            "http://127.0.0.1:11434/\n",
        ] {
            assert!(!url_is_loopback(url), "{url}");
        }
    }

    #[test]
    fn offline_only_refuses_a_run_that_needs_the_network() {
        assert_eq!(allow_profile_run(&local_profile(true)), Ok(()));
        let profile = Profile::new("home", "owner", "Home", vec!["fetch_page".to_string()])
            .expect("profile")
            .with_offline_only(true);
        assert_eq!(allow_profile_run(&profile), Err(CoreDeny::OfflineOnly));
    }

    #[test]
    fn a_hosted_provider_needs_the_network() {
        let hosted = crate::hosted_profile::parse_hosted_model("openai", "gpt-test", "openai/home")
            .expect("hosted");
        let profile = Profile::new("home", "owner", "Home", vec!["read_note".to_string()])
            .expect("profile")
            .with_hosted_model(Some(hosted))
            .expect("hosted");
        assert_eq!(
            modules_that_need_network(&profile),
            vec!["openai".to_string()]
        );
    }
}
