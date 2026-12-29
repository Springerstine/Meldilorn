// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A module contract that does not name a transport.
//! The core accepts major version 1 only.
//! The checks live behind the `testkit` feature.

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

/// A type name or a version may be this many bytes.
#[cfg(feature = "testkit")]
pub(crate) const NAME_MAX: usize = 256;

/// Call text may be this many bytes.
#[cfg(feature = "testkit")]
pub(crate) const CALL_MAX: usize = 4096;

/// Files, network, shell, secrets, methods, and sandbox backends.
/// A method that is not on this list is denied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionManifest {
    pub files: Vec<String>,
    pub network: bool,
    pub shell: bool,
    pub secrets: Vec<String>,
    pub methods: Vec<String>,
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

#[cfg(feature = "testkit")]
pub(crate) fn major_version(text: &str) -> Option<u64> {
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

#[cfg(feature = "testkit")]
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

#[cfg(feature = "testkit")]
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

#[cfg(feature = "testkit")]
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

#[cfg(feature = "testkit")]
fn numeric(text: &str) -> Option<u64> {
    if text.is_empty() || has_leading_zero(text) || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

#[cfg(feature = "testkit")]
fn has_leading_zero(text: &str) -> bool {
    text.len() > 1 && text.as_bytes()[0] == b'0'
}

#[cfg(feature = "testkit")]
fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}
