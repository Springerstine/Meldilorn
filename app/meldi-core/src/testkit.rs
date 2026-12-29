// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In-process contract suite. This file builds only with the `testkit` feature.
//! It does not start a process and it does not check trust.

use std::fmt;

use crate::contract::{
    major_version, ModuleContract, PermissionManifest, ACCEPTED_MAJOR, CALL_MAX, MODULE_TYPES,
    NAME_MAX,
};

/// One named check failure. The name is stable. The detail is plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractFailure {
    pub name: &'static str,
    pub detail: &'static str,
}

impl fmt::Display for ContractFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.name, self.detail)
    }
}

/// A subject the checks can call. It is not a transport.
/// `call` returns owned text so a later subject can build the answer.
pub trait ContractSubject {
    fn contract(&self) -> ModuleContract;
    fn call(&self) -> Result<String, String>;
}

/// One manifest list may hold this many entries.
const LIST_MAX: usize = 64;

/// Run the contract checks. An empty list means the subject passed.
///
/// ```
/// use meldi_core::testkit::{run_contract_suite, ContractSubject};
/// use meldi_core::{ModuleContract, PermissionManifest};
///
/// struct OwnTool;
///
/// impl ContractSubject for OwnTool {
///     fn contract(&self) -> ModuleContract {
///         ModuleContract {
///             module_type: "tool".to_string(),
///             version: "1.0.0".to_string(),
///             config_schema: "tool.schema.json".to_string(),
///             manifest: Some(PermissionManifest {
///                 files: Vec::new(),
///                 network: false,
///                 shell: false,
///                 secrets: Vec::new(),
///                 methods: Vec::new(),
///                 sandbox_backends: Vec::new(),
///             }),
///         }
///     }
///
///     fn call(&self) -> Result<String, String> {
///         Ok("ready".to_string())
///     }
/// }
///
/// assert!(run_contract_suite(&OwnTool).is_empty());
/// ```
pub fn run_contract_suite(subject: &dyn ContractSubject) -> Vec<ContractFailure> {
    let contract = subject.contract();
    let mut failures = Vec::new();
    if contract.module_type.len() > NAME_MAX {
        failures.push(fail("text-length", "the module type is too long"));
    } else if !MODULE_TYPES.contains(&contract.module_type.as_str()) {
        failures.push(fail("type", "the module type is not known"));
    }
    if contract.version.len() > NAME_MAX {
        failures.push(fail("text-length", "the version is too long"));
    } else {
        match major_version(&contract.version) {
            None => failures.push(fail("version", "the version is not semantic versioning")),
            Some(major) if major != ACCEPTED_MAJOR => {
                failures.push(fail("major-version", "the major version is not accepted"));
            }
            Some(_) => {}
        }
    }
    if contract.config_schema.len() > NAME_MAX {
        failures.push(fail(
            "text-length",
            "the config schema reference is too long",
        ));
    } else if contract.config_schema.trim().is_empty() {
        failures.push(fail(
            "config-schema",
            "the config schema reference is empty",
        ));
    }
    match &contract.manifest {
        None => failures.push(fail("manifest", "the permission manifest is missing")),
        Some(manifest) => check_manifest_lists(manifest, &mut failures),
    }
    match subject.call() {
        Ok(text) => {
            if text.len() > CALL_MAX {
                failures.push(fail("text-length", "the call text is too long"));
            }
            if text.chars().any(is_forbidden) {
                failures.push(fail("call", "the call text is not plain"));
            }
        }
        Err(text) => {
            if text.len() > CALL_MAX {
                failures.push(fail("text-length", "the call text is too long"));
            }
            if !plain_error(&text) {
                failures.push(fail("call", "the call did not return a plain error"));
            }
        }
    }
    failures
}

fn check_manifest_lists(manifest: &PermissionManifest, failures: &mut Vec<ContractFailure>) {
    check_list(&manifest.files, failures);
    check_list(&manifest.secrets, failures);
    check_list(&manifest.methods, failures);
    check_list(&manifest.sandbox_backends, failures);
}

fn check_list(items: &[String], failures: &mut Vec<ContractFailure>) {
    if items.len() > LIST_MAX {
        failures.push(fail(
            "manifest-count",
            "a manifest list has too many entries",
        ));
    }
    if items.iter().any(|item| item.len() > NAME_MAX) {
        failures.push(fail("text-length", "a manifest entry is too long"));
    }
}

/// Run the sample echo module through the JSON-RPC host.
/// The sample is in-process. This path does not spawn a container.
pub fn run_echo_sample() -> Result<String, String> {
    crate::echo_module::run_echo_sample().map_err(|_| "the echo sample did not run".to_string())
}

/// The sample echo module as a contract subject.
pub struct EchoSample;

impl ContractSubject for EchoSample {
    fn contract(&self) -> ModuleContract {
        ModuleContract {
            module_type: "memory-store".to_string(),
            version: "1.0.0".to_string(),
            config_schema: "echo.schema.json".to_string(),
            manifest: Some(empty_manifest()),
        }
    }

    fn call(&self) -> Result<String, String> {
        run_echo_sample().map(|text| text.trim_end_matches('\n').to_string())
    }
}

/// An example subject that passes the suite.
pub struct PassingFake;

/// An example subject that fails because the major version is not accepted.
pub struct FailingFake;

impl ContractSubject for PassingFake {
    fn contract(&self) -> ModuleContract {
        sample("1.0.0")
    }

    fn call(&self) -> Result<String, String> {
        Ok("ready".to_string())
    }
}

impl ContractSubject for FailingFake {
    fn contract(&self) -> ModuleContract {
        sample("2.0.0")
    }

    fn call(&self) -> Result<String, String> {
        Ok("ready".to_string())
    }
}

fn sample(version: &str) -> ModuleContract {
    ModuleContract {
        module_type: "tool".to_string(),
        version: version.to_string(),
        config_schema: "tool.schema.json".to_string(),
        manifest: Some(empty_manifest()),
    }
}

fn empty_manifest() -> PermissionManifest {
    PermissionManifest {
        files: Vec::new(),
        network: false,
        shell: false,
        secrets: Vec::new(),
        methods: Vec::new(),
        sandbox_backends: Vec::new(),
    }
}

fn fail(name: &'static str, detail: &'static str) -> ContractFailure {
    ContractFailure { name, detail }
}

fn plain_error(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| !is_forbidden(ch))
}

fn is_forbidden(ch: char) -> bool {
    ch.is_control()
        || ch == '\u{2028}'
        || ch == '\u{2029}'
        || matches!(
            ch,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

#[cfg(test)]
mod tests {
    use super::{run_contract_suite, ContractSubject, FailingFake, PassingFake};
    use crate::contract::{ModuleContract, CALL_MAX, NAME_MAX};

    /// A stored record. It is not a Rust module and it is not a transport.
    struct StoredRecord {
        version: &'static str,
        schema: &'static str,
        answer: Result<String, String>,
    }

    impl ContractSubject for StoredRecord {
        fn contract(&self) -> ModuleContract {
            ModuleContract {
                module_type: "memory-store".to_string(),
                version: self.version.to_string(),
                config_schema: self.schema.to_string(),
                manifest: Some(super::empty_manifest()),
            }
        }

        fn call(&self) -> Result<String, String> {
            self.answer.clone()
        }
    }

    #[test]
    fn a_passing_fake_has_zero_failures() {
        assert!(run_contract_suite(&PassingFake).is_empty());
    }

    #[test]
    fn a_rejected_major_is_named() {
        let failures = run_contract_suite(&FailingFake);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].name, "major-version");
    }

    #[test]
    fn a_stored_record_uses_the_same_suite() {
        let pass = StoredRecord {
            version: "1.4.0-beta.1",
            schema: "record.schema.json",
            answer: Err("the record is closed".to_string()),
        };
        assert!(run_contract_suite(&pass).is_empty());
        let fail = StoredRecord {
            version: "9.0.0",
            schema: "record.schema.json",
            answer: Ok("row".to_string()),
        };
        let failures = run_contract_suite(&fail);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].name, "major-version");
    }

    #[test]
    fn an_empty_schema_is_named() {
        let subject = StoredRecord {
            version: "1.0.0",
            schema: "",
            answer: Ok("row".to_string()),
        };
        let names: Vec<_> = run_contract_suite(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["config-schema"]);
    }

    #[test]
    fn a_long_version_is_named() {
        let mut contract = super::sample("1.0.0");
        contract.version = "1".repeat(NAME_MAX + 1);
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "text-length"));
    }

    #[test]
    fn a_long_type_is_named() {
        let mut contract = super::sample("1.0.0");
        contract.module_type = "a".repeat(NAME_MAX + 1);
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "text-length"));
    }

    #[test]
    fn a_long_call_is_named() {
        let subject = Owned {
            contract: super::sample("1.0.0"),
            answer: Ok("a".repeat(CALL_MAX + 1)),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "text-length"));
    }

    #[test]
    fn a_bidi_error_is_not_plain() {
        let subject = Owned {
            contract: super::sample("1.0.0"),
            answer: Err("closed\u{200E}".to_string()),
        };
        let names: Vec<_> = run_contract_suite(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["call"]);
    }

    struct Owned {
        contract: ModuleContract,
        answer: Result<String, String>,
    }

    impl ContractSubject for Owned {
        fn contract(&self) -> ModuleContract {
            self.contract.clone()
        }

        fn call(&self) -> Result<String, String> {
            self.answer.clone()
        }
    }

    #[test]
    fn a_blank_schema_is_named() {
        let subject = StoredRecord {
            version: "1.0.0",
            schema: "   ",
            answer: Ok("row".to_string()),
        };
        let names: Vec<_> = run_contract_suite(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["config-schema"]);
    }

    #[test]
    fn a_long_schema_is_named() {
        let mut contract = super::sample("1.0.0");
        contract.config_schema = "a".repeat(NAME_MAX + 1);
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "text-length"));
    }

    #[test]
    fn a_long_file_list_is_named() {
        let mut contract = super::sample("1.0.0");
        let manifest = contract.manifest.as_mut().expect("manifest");
        manifest.files = vec!["ok.txt".to_string(); super::LIST_MAX + 1];
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "manifest-count"));
    }

    #[test]
    fn a_long_secret_name_is_named() {
        let mut contract = super::sample("1.0.0");
        let manifest = contract.manifest.as_mut().expect("manifest");
        manifest.secrets = vec!["s".repeat(NAME_MAX + 1)];
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "text-length"));
    }

    #[test]
    fn a_long_backend_list_is_named() {
        let mut contract = super::sample("1.0.0");
        let manifest = contract.manifest.as_mut().expect("manifest");
        manifest.sandbox_backends = vec!["wasm".to_string(); super::LIST_MAX + 1];
        let subject = Owned {
            contract,
            answer: Ok("ready".to_string()),
        };
        assert!(run_contract_suite(&subject)
            .iter()
            .any(|failure| failure.name == "manifest-count"));
    }

    #[test]
    fn a_bidi_ok_text_is_not_plain() {
        let subject = Owned {
            contract: super::sample("1.0.0"),
            answer: Ok("ready\u{200E}".to_string()),
        };
        let names: Vec<_> = run_contract_suite(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["call"]);
    }

    #[test]
    fn a_blank_error_is_named() {
        let mut contract = super::sample("1.2");
        contract.manifest = None;
        let subject = Owned {
            contract,
            answer: Err(String::new()),
        };
        let names: Vec<_> = run_contract_suite(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["version", "manifest", "call"]);
    }
}
