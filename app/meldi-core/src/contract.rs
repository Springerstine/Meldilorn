// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A module contract that does not name a transport.
//! The core accepts major version 1 only.

use std::fmt;

/// Type names from the module table.
pub const MODULE_TYPES: &[&str] = &[
    "chat-model",
    "decision-model",
    "tool",
    "memory-store",
    "workflow-engine",
    "policy",
    "profile-store",
    "secret-store",
    "sandbox",
    "trust-verifier",
    "ui",
];

/// The only major version this core accepts.
pub const ACCEPTED_MAJOR: u64 = 1;

/// Files, network, shell, secrets, and sandbox backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionManifest {
    pub files: Vec<String>,
    pub network: bool,
    pub shell: bool,
    pub secrets: Vec<String>,
    pub sandbox_backends: Vec<String>,
}

/// The four contract parts. The schema field is a reference, not a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleContract {
    pub module_type: String,
    pub version: String,
    pub config_schema: String,
    pub manifest: Option<PermissionManifest>,
}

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
pub trait ContractSubject {
    fn contract(&self) -> ModuleContract;
    fn call(&self) -> Result<&'static str, &'static str>;
}

/// Run the contract checks. An empty list means the subject passed.
pub fn check_contract(subject: &dyn ContractSubject) -> Vec<ContractFailure> {
    let contract = subject.contract();
    let mut failures = Vec::new();
    if !MODULE_TYPES.contains(&contract.module_type.as_str()) {
        failures.push(fail("type", "the module type is not known"));
    }
    match major_version(&contract.version) {
        None => failures.push(fail("version", "the version is not semantic versioning")),
        Some(major) if major != ACCEPTED_MAJOR => {
            failures.push(fail("major-version", "the major version is not accepted"));
        }
        Some(_) => {}
    }
    if contract.manifest.is_none() {
        failures.push(fail("manifest", "the permission manifest is missing"));
    }
    if let Err(err) = subject.call() {
        if !plain_error(err) {
            failures.push(fail("call", "the call did not return a plain error"));
        }
    }
    failures
}

fn fail(name: &'static str, detail: &'static str) -> ContractFailure {
    ContractFailure { name, detail }
}

fn plain_error(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| !ch.is_control() && ch != '\u{2028}' && ch != '\u{2029}')
}

fn major_version(text: &str) -> Option<u64> {
    let (core, rest) = split_pre_or_build(text)?;
    let mut parts = core.split('.');
    let major = numeric(parts.next()?)?;
    let _minor = numeric(parts.next()?)?;
    let _patch = numeric(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    check_tail(rest)?;
    Some(major)
}

fn split_pre_or_build(text: &str) -> Option<(&str, &str)> {
    if text.is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index] != b'-' && bytes[index] != b'+' {
        index += 1;
    }
    Some((&text[..index], &text[index..]))
}

fn check_tail(rest: &str) -> Option<()> {
    if rest.is_empty() {
        return Some(());
    }
    let (pre, build) = if let Some(pre) = rest.strip_prefix('-') {
        match pre.split_once('+') {
            Some((pre, build)) => (Some(pre), Some(build)),
            None => (Some(pre), None),
        }
    } else {
        (None, rest.strip_prefix('+'))
    };
    if let Some(pre) = pre {
        check_idents(pre, true)?;
    }
    if let Some(build) = build {
        check_idents(build, false)?;
    }
    Some(())
}

fn check_idents(text: &str, prerelease: bool) -> Option<()> {
    if text.is_empty() {
        return None;
    }
    for ident in text.split('.') {
        if ident.is_empty() || !ident.bytes().all(is_ident_byte) {
            return None;
        }
        if prerelease && ident.bytes().all(|byte| byte.is_ascii_digit()) && has_leading_zero(ident)
        {
            return None;
        }
    }
    Some(())
}

fn numeric(text: &str) -> Option<u64> {
    if text.is_empty() || has_leading_zero(text) || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

fn has_leading_zero(text: &str) -> bool {
    text.len() > 1 && text.as_bytes()[0] == b'0'
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

#[cfg(test)]
mod tests {
    use super::{
        check_contract, ContractSubject, ModuleContract, PermissionManifest, ACCEPTED_MAJOR,
    };

    struct Fixed {
        contract: ModuleContract,
        answer: Result<&'static str, &'static str>,
    }

    impl ContractSubject for Fixed {
        fn contract(&self) -> ModuleContract {
            self.contract.clone()
        }

        fn call(&self) -> Result<&'static str, &'static str> {
            self.answer
        }
    }

    fn sample() -> ModuleContract {
        ModuleContract {
            module_type: "tool".to_string(),
            version: "1.2.3".to_string(),
            config_schema: "tool.schema.json".to_string(),
            manifest: Some(PermissionManifest {
                files: Vec::new(),
                network: false,
                shell: false,
                secrets: Vec::new(),
                sandbox_backends: Vec::new(),
            }),
        }
    }

    #[test]
    fn a_good_contract_has_no_failures() {
        let subject = Fixed {
            contract: sample(),
            answer: Ok("ready"),
        };
        assert!(check_contract(&subject).is_empty());
        assert_eq!(ACCEPTED_MAJOR, 1);
    }

    #[test]
    fn a_bad_version_and_a_blank_error_are_named() {
        let mut contract = sample();
        contract.version = "1.2".to_string();
        contract.manifest = None;
        let subject = Fixed {
            contract,
            answer: Err(""),
        };
        let names: Vec<_> = check_contract(&subject)
            .into_iter()
            .map(|failure| failure.name)
            .collect();
        assert_eq!(names, vec!["version", "manifest", "call"]);
    }
}
