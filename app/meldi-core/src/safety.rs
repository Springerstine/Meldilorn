// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile safety rules. Allow, ask, and deny.
//! The core still checks the permission list.
//! `PolicyPort` answers the rule. `AuditPort` stores the row.
//! A failed append fails closed. This module does not sign and does not listen.

use std::collections::BTreeSet;

/// The stored label is at most this many bytes.
const LABEL_MAX: usize = 256;

/// A secret name is at most this many bytes.
const SECRET_NAME_MAX: usize = 64;

/// Stored when the caller label fails the filter. This string is a name, not the raw label.
const REJECTED_LABEL: &str = "rejected-label";

/// One decision name. `Rule`, `Decision`, and `Outcome` use these names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Allow,
    Ask,
    Deny,
}

impl Rule {
    /// The profile file stores these three names.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::Deny => "deny",
        }
    }

    /// Accept only `allow`, `ask`, or `deny`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "allow" => Some(Self::Allow),
            "ask" => Some(Self::Ask),
            "deny" => Some(Self::Deny),
            _ => None,
        }
    }
}

/// A secret name. This type holds names only. It does not hold a secret value.
/// The pattern is `[A-Za-z0-9_.-]{1,64}`.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretName(String);

impl SecretName {
    pub fn new(name: &str) -> Result<Self, SafetyError> {
        let bytes = name.as_bytes();
        let ok = !bytes.is_empty()
            && bytes.len() <= SECRET_NAME_MAX
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'));
        if ok {
            Ok(Self(name.to_string()))
        } else {
            Err(SafetyError::BadSecret)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The audit name for one decision. The names match `Rule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Allow,
    Ask,
    Deny,
    /// Cleanup or adapter failure. This is not a policy Deny.
    Error,
}

/// How a model run treated loop depth. The label holds no prompt and no host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopDepthAudit {
    RuntimeDefault,
    Applied,
    Unsupported,
    Failed,
}

/// Counts for one model-run row. The note holds no prompt text and no answer text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelRunNote {
    pub prompt_bytes: u64,
    pub answer_bytes: u64,
    pub loop_depth: Option<crate::model::LoopDepth>,
    pub loop_status: LoopDepthAudit,
}

impl LoopDepthAudit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RuntimeDefault => "runtime-default",
            Self::Applied => "applied",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
        }
    }

    pub fn from_status(status: crate::model::LoopDepthStatus) -> Self {
        match status {
            crate::model::LoopDepthStatus::RuntimeDefault => Self::RuntimeDefault,
            crate::model::LoopDepthStatus::Applied(_) => Self::Applied,
        }
    }
}

/// One audit row. The action field is a short label.
/// It holds an owner id. It does not hold a secret value.
#[derive(Clone, PartialEq, Eq)]
pub struct AuditRow {
    owner_id: String,
    outcome: Outcome,
    action: String,
    profile_id: Option<String>,
    model_kind: Option<String>,
    model_name: Option<String>,
    prompt_bytes: Option<u64>,
    answer_bytes: Option<u64>,
    loop_depth: Option<u8>,
    loop_depth_status: Option<LoopDepthAudit>,
    records_loop: bool,
}

impl AuditRow {
    /// The owner id comes from the profile. Callers do not pass it in.
    fn from_profile(owner_id: &str, outcome: Outcome, label: &str) -> Self {
        Self {
            owner_id: owner_id.to_string(),
            outcome,
            action: label.to_string(),
            profile_id: None,
            model_kind: None,
            model_name: None,
            prompt_bytes: None,
            answer_bytes: None,
            loop_depth: None,
            loop_depth_status: None,
            records_loop: false,
        }
    }

    /// One redacted model run. The row stores byte counts. It stores no prompt and no answer.
    pub fn model_run(
        owner_id: &str,
        profile_id: &str,
        kind: crate::model::LocalKind,
        name: &str,
        outcome: Outcome,
        note: ModelRunNote,
    ) -> Self {
        let profile_id = if crate::profile::valid_profile_id(profile_id) {
            profile_id
        } else {
            "rejected-profile"
        };
        let model_name = if crate::model::model_name_ok(name) {
            name
        } else {
            "rejected-name"
        };
        Self {
            owner_id: owner_id.to_string(),
            outcome,
            action: "model-run".to_string(),
            profile_id: Some(profile_id.to_string()),
            model_kind: Some(kind.as_str().to_string()),
            model_name: Some(model_name.to_string()),
            prompt_bytes: Some(note.prompt_bytes),
            answer_bytes: Some(note.answer_bytes),
            loop_depth: note.loop_depth.map(|depth| depth.get()),
            loop_depth_status: Some(note.loop_status),
            records_loop: true,
        }
    }

    /// One redacted profile save. The row stores the model name. It stores no prompt.
    pub fn profile_save(
        owner_id: &str,
        profile_id: &str,
        kind: crate::model::LocalKind,
        name: &str,
    ) -> Self {
        let profile_id = if crate::profile::valid_profile_id(profile_id) {
            profile_id
        } else {
            "rejected-profile"
        };
        let model_name = if crate::model::model_name_ok(name) {
            name
        } else {
            "rejected-name"
        };
        Self {
            owner_id: owner_id.to_string(),
            outcome: Outcome::Allow,
            action: "profile-save".to_string(),
            profile_id: Some(profile_id.to_string()),
            model_kind: Some(kind.as_str().to_string()),
            model_name: Some(model_name.to_string()),
            prompt_bytes: None,
            answer_bytes: None,
            loop_depth: None,
            loop_depth_status: None,
            records_loop: false,
        }
    }

    /// The save was audited, then the store rejected it. The row has no prompt.
    pub fn profile_save_denied(
        owner_id: &str,
        profile_id: &str,
        kind: crate::model::LocalKind,
        name: &str,
    ) -> Self {
        let mut row = Self::profile_save(owner_id, profile_id, kind, name);
        row.outcome = Outcome::Deny;
        row
    }

    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    pub fn action(&self) -> &str {
        &self.action
    }

    pub fn profile_id(&self) -> Option<&str> {
        self.profile_id.as_deref()
    }

    pub fn model_kind(&self) -> Option<&str> {
        self.model_kind.as_deref()
    }

    pub fn model_name(&self) -> Option<&str> {
        self.model_name.as_deref()
    }

    pub fn prompt_bytes(&self) -> Option<u64> {
        self.prompt_bytes
    }

    pub fn answer_bytes(&self) -> Option<u64> {
        self.answer_bytes
    }

    /// `None` means the row does not record a loop depth.
    /// A model run with no requested depth returns `Some(None)`.
    pub fn requested_loop_depth(&self) -> Option<Option<u8>> {
        if self.records_loop {
            Some(self.loop_depth)
        } else {
            None
        }
    }

    pub fn loop_depth_status(&self) -> Option<LoopDepthAudit> {
        self.loop_depth_status
    }

    /// One deny row for a trust check. The label is a fixed reason. It holds no raw bytes.
    pub fn trust_deny(owner_id: &str, reason: crate::trust::TrustDeny) -> Self {
        Self::from_profile(owner_id, Outcome::Deny, reason.label())
    }

    /// One row after the owner writes a revocation set. The outcome is Allow.
    pub fn trust_revoke(owner_id: &str) -> Self {
        Self::from_profile(owner_id, Outcome::Allow, "trust-revoke")
    }

    /// One sharing row. The label is a fixed static string. It holds no raw text.
    pub fn share_event(owner_id: &str, outcome: Outcome, label: &'static str) -> Self {
        Self::from_profile(owner_id, outcome, label)
    }

    /// One workflow row. The label is a fixed static string.
    pub fn workflow_event(owner_id: &str, outcome: Outcome, label: &'static str) -> Self {
        Self::from_profile(owner_id, outcome, label)
    }

    /// One hosted save or run. The row stores the key name. It stores no key value.
    pub fn hosted_event(
        owner_id: &str,
        profile_id: &str,
        outcome: Outcome,
        label: &'static str,
        kind: &str,
        key_name: &str,
    ) -> Self {
        let stored = match label {
            "hosted-save" | "hosted-run" => label,
            _ => REJECTED_LABEL,
        };
        let mut row = Self::from_profile(owner_id, outcome, stored);
        row.profile_id = Some(if crate::profile::valid_profile_id(profile_id) {
            profile_id.to_string()
        } else {
            "rejected-profile".to_string()
        });
        row.model_kind = Some(
            if crate::hosted_profile::HostedKind::parse(kind).is_some() {
                kind.to_string()
            } else {
                "rejected-kind".to_string()
            },
        );
        row.model_name = Some(if crate::keystore::KeyName::parse(key_name).is_ok() {
            key_name.to_string()
        } else {
            "rejected-name".to_string()
        });
        row
    }

    /// One refused offline run or resume. The row holds no host and no URL.
    pub fn offline_network(owner_id: &str, profile_id: &str, outcome: Outcome) -> Self {
        let mut row = Self::from_profile(owner_id, outcome, "offline-network");
        row.profile_id = Some(if crate::profile::valid_profile_id(profile_id) {
            profile_id.to_string()
        } else {
            "rejected-profile".to_string()
        });
        row
    }

    /// One row after a profile import. The label is fixed.
    pub fn profile_import(owner_id: &str, outcome: Outcome) -> Self {
        Self::from_profile(owner_id, outcome, "profile-import")
    }

    /// One module start, deny, stop, or cleanup failure. The row holds no module output.
    /// `module-cleanup` is the cleanup-failure kind. It is not a stop row.
    /// Callers append through a retry. A failed append is not dropped.
    pub fn module_event(owner_id: &str, outcome: Outcome, label: &'static str) -> Self {
        let stored = match label {
            "module-start" | "module-deny" | "module-stop" | "module-cleanup" => label,
            _ => REJECTED_LABEL,
        };
        Self::from_profile(owner_id, outcome, stored)
    }

    /// One short proof-step row. ADR-0024 section 7.2. The row holds no content.
    pub fn proof_event(owner_id: &str, outcome: Outcome, label: &'static str) -> Self {
        let stored = match label {
            "proof-start" | "proof-model" | "proof-check" | "proof-verdict"
            | "VerifierDisabled" => label,
            _ => REJECTED_LABEL,
        };
        Self::from_profile(owner_id, outcome, stored)
    }

    /// One loopback listener row. The label is one of six fixed names.
    /// A different label is stored as `rejected-label`. The row holds no request bytes.
    pub fn listen_event(owner_id: &str, outcome: Outcome, label: &'static str) -> Self {
        let stored = match label {
            "listen-deny-bind" | "listen-deny-host" | "listen-deny-origin" | "listen-deny-auth"
            | "listen-deny-peer" | "listen-deny-cap" => label,
            _ => REJECTED_LABEL,
        };
        Self::from_profile(owner_id, outcome, stored)
    }
}

fn short_label(label: &str) -> bool {
    let mut bytes = 0;
    for ch in label.chars() {
        bytes += ch.len_utf8();
        if bytes > LABEL_MAX || !char_allowed(ch) {
            return false;
        }
    }
    true
}

fn char_allowed(ch: char) -> bool {
    !(ch.is_control() || is_line_separator(ch) || is_format(ch))
}

fn is_line_separator(ch: char) -> bool {
    matches!(ch, '\u{2028}' | '\u{2029}')
}

/// Unicode General Category Cf, Unicode 16.0.0.
/// Source: https://www.unicode.org/Public/16.0.0/ucd/extracted/DerivedGeneralCategory.txt
pub(crate) fn is_unicode_format(ch: char) -> bool {
    is_format(ch)
}

fn is_format(ch: char) -> bool {
    let n = ch as u32;
    FORMAT
        .binary_search_by(|&(start, end)| {
            if end < n {
                std::cmp::Ordering::Less
            } else if start > n {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// The decision for one action. The names match `Rule`.
#[derive(Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask { action_text: String },
    Deny,
}

impl Decision {
    pub fn action_text(&self) -> Option<&str> {
        match self {
            Decision::Ask { action_text } => Some(action_text),
            Decision::Allow | Decision::Deny => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyError {
    NotDeclared,
    AuditFailed,
    BadLabel,
    BadSecret,
}

/// A failed `AuditPort::append`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditError;

/// The policy answers the rule for one action. The core still checks the manifest.
pub trait PolicyPort {
    fn rule(&self, action: &str) -> Option<Rule>;
}

/// The audit log appends one row for every decision.
/// A failed append fails closed.
pub trait AuditPort {
    fn append(&mut self, row: AuditRow) -> Result<(), AuditError>;
}

/// In-memory policy. This is a test adapter for `PolicyPort`.
#[cfg(test)]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct MemoryPolicy {
    rules: Vec<(String, Rule)>,
}

#[cfg(test)]
impl MemoryPolicy {
    pub(crate) fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub(crate) fn set_rule(&mut self, action: &str, rule: Rule) {
        if let Some(found) = self.rules.iter_mut().find(|(name, _)| name == action) {
            found.1 = rule;
        } else {
            self.rules.push((action.to_string(), rule));
        }
    }
}

#[cfg(test)]
impl PolicyPort for MemoryPolicy {
    fn rule(&self, action: &str) -> Option<Rule> {
        self.rules
            .iter()
            .find(|(name, _)| name == action)
            .map(|(_, rule)| *rule)
    }
}

/// In-memory audit log. This is a test adapter for `AuditPort`.
#[cfg(test)]
pub(crate) struct MemoryAudit {
    rows: Vec<AuditRow>,
}

#[cfg(test)]
impl MemoryAudit {
    pub(crate) fn new() -> Self {
        Self { rows: Vec::new() }
    }

    pub(crate) fn rows(&self) -> &[AuditRow] {
        &self.rows
    }
}

#[cfg(test)]
impl AuditPort for MemoryAudit {
    fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
        self.rows.push(row);
        Ok(())
    }
}

/// Rules for one profile. The manifest is a request. It is not a grant.
pub struct SafetyProfile {
    owner_id: String,
    declared: BTreeSet<String>,
    files: BTreeSet<String>,
    secret_names: Vec<String>,
    weaker_override: bool,
    runs: u32,
}

impl SafetyProfile {
    pub fn new(owner_id: &str) -> Result<Self, SafetyError> {
        if !short_label(owner_id) {
            return Err(SafetyError::BadLabel);
        }
        Ok(Self {
            owner_id: owner_id.to_string(),
            declared: BTreeSet::new(),
            files: BTreeSet::new(),
            secret_names: Vec::new(),
            weaker_override: false,
            runs: 0,
        })
    }

    pub fn declare(&mut self, action: &str) -> Result<(), SafetyError> {
        if !short_label(action) {
            return Err(SafetyError::BadLabel);
        }
        self.declared.insert(action.to_string());
        Ok(())
    }

    pub fn declare_file(&mut self, path: &str) -> Result<(), SafetyError> {
        if !short_label(path) {
            return Err(SafetyError::BadLabel);
        }
        self.files.insert(path.to_string());
        Ok(())
    }

    pub fn set_weaker_override(&mut self, enabled: bool) {
        self.weaker_override = enabled;
    }

    pub fn weaker_override(&self) -> bool {
        self.weaker_override
    }

    pub fn runs(&self) -> u32 {
        self.runs
    }

    pub fn secret_names(&self) -> &[String] {
        &self.secret_names
    }

    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }

    /// Actions this profile declared. A resume checks this set against the latest tools.
    pub fn declared(&self) -> &BTreeSet<String> {
        &self.declared
    }

    /// Tool output is data. This call does not change the manifest or the policy.
    pub fn ingest_tool_output(&mut self, _text: &str) {}

    pub fn save_secret(&mut self, secret: SecretName) {
        self.secret_names.push(secret.0);
    }

    pub fn check(
        &mut self,
        policy: &dyn PolicyPort,
        audit: &mut dyn AuditPort,
        action: &str,
        input: &str,
    ) -> Result<Decision, SafetyError> {
        if !self.declared.contains(action) {
            self.record(audit, Outcome::Deny, action)?;
            return Err(SafetyError::NotDeclared);
        }
        match policy.rule(action).unwrap_or(Rule::Deny) {
            Rule::Allow => {
                self.record(audit, Outcome::Allow, action)?;
                self.runs += 1;
                Ok(Decision::Allow)
            }
            Rule::Deny => {
                self.record(audit, Outcome::Deny, action)?;
                Ok(Decision::Deny)
            }
            Rule::Ask => {
                self.record(audit, Outcome::Ask, action)?;
                Ok(Decision::Ask {
                    action_text: input.to_string(),
                })
            }
        }
    }

    /// A weaker override does not add a file. A path outside the list is NotDeclared.
    pub fn check_file(&mut self, audit: &mut dyn AuditPort, path: &str) -> Result<(), SafetyError> {
        if !self.files.contains(path) {
            self.record(audit, Outcome::Deny, path)?;
            return Err(SafetyError::NotDeclared);
        }
        self.record(audit, Outcome::Allow, path)?;
        Ok(())
    }

    fn record(
        &self,
        audit: &mut dyn AuditPort,
        outcome: Outcome,
        label: &str,
    ) -> Result<(), SafetyError> {
        let stored = if short_label(label) {
            label
        } else {
            let row = AuditRow::from_profile(&self.owner_id, Outcome::Deny, REJECTED_LABEL);
            audit.append(row).map_err(|_| SafetyError::AuditFailed)?;
            return Err(SafetyError::BadLabel);
        };
        let row = AuditRow::from_profile(&self.owner_id, outcome, stored);
        audit.append(row).map_err(|_| SafetyError::AuditFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AuditError, AuditPort, AuditRow, Decision, LoopDepthAudit, MemoryAudit, MemoryPolicy,
        ModelRunNote, Outcome, PolicyPort, Rule, SafetyError, SafetyProfile, SecretName,
    };

    fn err_of<T>(result: Result<T, SafetyError>) -> SafetyError {
        match result {
            Err(err) => err,
            Ok(_) => panic!("ok"),
        }
    }

    fn fixture() -> (SafetyProfile, MemoryPolicy) {
        let mut profile = SafetyProfile::new("owner-1").expect("owner");
        profile.declare("read").expect("read");
        profile.declare("write").expect("write");
        profile.declare("delete").expect("delete");
        let mut policy = MemoryPolicy::new();
        policy.set_rule("read", Rule::Allow);
        policy.set_rule("write", Rule::Ask);
        policy.set_rule("delete", Rule::Deny);
        (profile, policy)
    }

    struct FailingAudit;

    impl AuditPort for FailingAudit {
        fn append(&mut self, _row: AuditRow) -> Result<(), AuditError> {
            Err(AuditError)
        }
    }

    #[test]
    fn each_rule_matches_one_action() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        assert_eq!(policy.rule("read"), Some(Rule::Allow));
        assert_eq!(policy.rule("write"), Some(Rule::Ask));
        assert_eq!(policy.rule("delete"), Some(Rule::Deny));
        assert!(matches!(
            profile
                .check(&policy, &mut audit, "read", "read the note")
                .expect("allow"),
            Decision::Allow
        ));
        assert!(matches!(
            profile
                .check(&policy, &mut audit, "delete", "delete the note")
                .expect("deny"),
            Decision::Deny
        ));
        assert_eq!(profile.runs(), 1);
    }

    #[test]
    fn ask_pauses_and_shows_the_input() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        let input = "write the note";
        let decision = profile
            .check(&policy, &mut audit, "write", input)
            .expect("ask");
        assert_eq!(decision.action_text(), Some(input));
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn ask_writes_exactly_one_audit_row() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        let decision = profile
            .check(&policy, &mut audit, "write", "write the note")
            .expect("ask");
        assert!(matches!(decision, Decision::Ask { .. }));
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Ask);
        assert_eq!(audit.rows()[0].action(), "write");
        assert_eq!(audit.rows()[0].owner_id(), "owner-1");
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn a_failed_append_returns_err_before_allow_ask_or_deny() {
        let (mut profile, policy) = fixture();
        let mut audit = FailingAudit;
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, "read", "read")),
            SafetyError::AuditFailed
        );
        assert_eq!(profile.runs(), 0);
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, "write", "write")),
            SafetyError::AuditFailed
        );
        assert_eq!(profile.runs(), 0);
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, "delete", "delete")),
            SafetyError::AuditFailed
        );
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn a_grant_outside_the_manifest_is_blocked_and_logged() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        let err = err_of(profile.check(&policy, &mut audit, "pay", "pay the bill"));
        assert_eq!(err, SafetyError::NotDeclared);
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "pay");
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn an_undeclared_allow_is_not_declared() {
        let (mut profile, mut policy) = fixture();
        policy.set_rule("pay", Rule::Allow);
        let mut audit = MemoryAudit::new();
        let err = err_of(profile.check(&policy, &mut audit, "pay", "pay"));
        assert_eq!(err, SafetyError::NotDeclared);
        assert_eq!(policy.rule("pay"), Some(Rule::Allow));
        assert_eq!(profile.runs(), 0);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
    }

    #[test]
    fn allow_ask_and_deny_each_append_a_row() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        profile
            .check(&policy, &mut audit, "read", "read")
            .expect("allow");
        profile
            .check(&policy, &mut audit, "write", "write")
            .expect("ask");
        profile
            .check(&policy, &mut audit, "delete", "delete")
            .expect("deny");
        let outcomes: Vec<Outcome> = audit.rows().iter().map(|row| row.outcome()).collect();
        assert_eq!(outcomes, vec![Outcome::Allow, Outcome::Ask, Outcome::Deny]);
        assert!(audit.rows().iter().all(|row| row.owner_id() == "owner-1"));
    }

    #[test]
    fn no_matching_rule_denies_and_logs() {
        let mut profile = SafetyProfile::new("owner-1").expect("owner");
        profile.declare("read").expect("read");
        let policy = MemoryPolicy::new();
        let mut audit = MemoryAudit::new();
        let decision = profile
            .check(&policy, &mut audit, "read", "read the note")
            .expect("deny");
        assert!(matches!(decision, Decision::Deny));
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "read");
        assert_eq!(profile.runs(), 0);
    }

    fn rejected_label(label: &str) {
        let (mut profile, mut policy) = fixture();
        assert_eq!(err_of(profile.declare(label)), SafetyError::BadLabel);
        assert!(!profile.declared.contains(label));
        policy.set_rule(label, Rule::Allow);
        let mut audit = MemoryAudit::new();
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, label, "read")),
            SafetyError::BadLabel
        );
        assert_eq!(profile.runs(), 0);
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "rejected-label");
        assert_eq!(audit.rows()[0].owner_id(), "owner-1");
        assert!(!audit.rows()[0].action().contains(label));
    }

    #[test]
    fn a_label_stores_256_bytes_and_rejects_hidden_characters() {
        let long = "a".repeat(256);
        let (mut profile, mut policy) = fixture();
        profile.declare(&long).expect("label");
        policy.set_rule(&long, Rule::Allow);
        let mut audit = MemoryAudit::new();
        profile
            .check(&policy, &mut audit, &long, "read")
            .expect("allow");
        assert_eq!(audit.rows()[0].action(), long);
        assert_eq!(profile.runs(), 1);
        for label in [
            "read\n",
            "/tmp/a\u{7f}b",
            "a\u{0085}b",
            "a\u{009F}b",
            "a\u{200B}b",
            "a\u{2028}b",
            "a\u{2029}b",
            "a\u{202A}b",
            "a\u{202E}b",
            "a\u{2066}b",
            "a\u{2069}b",
            "a\u{200C}b",
            "a\u{200D}b",
            "a\u{200E}b",
            "a\u{200F}b",
            "a\u{061C}b",
            "a\u{FEFF}b",
            "a\u{2060}b",
            "a\u{00AD}b",
        ] {
            rejected_label(label);
        }
    }

    #[test]
    fn a_long_label_still_writes_a_deny_row() {
        let too_long = "a".repeat(257);
        let (mut profile, mut policy) = fixture();
        assert_eq!(err_of(profile.declare(&too_long)), SafetyError::BadLabel);
        assert!(!profile.declared.contains(&too_long));
        policy.set_rule(&too_long, Rule::Allow);
        let mut audit = MemoryAudit::new();
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, &too_long, "read")),
            SafetyError::BadLabel
        );
        assert_eq!(profile.runs(), 0);
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "rejected-label");
        assert_ne!(audit.rows()[0].action(), too_long);
    }

    #[test]
    fn a_control_label_still_writes_a_deny_row() {
        let (mut profile, _) = fixture();
        let mut audit = MemoryAudit::new();
        assert_eq!(
            err_of(profile.declare_file("/tmp/a\nb")),
            SafetyError::BadLabel
        );
        assert!(!profile.files.contains("/tmp/a\nb"));
        assert_eq!(
            err_of(profile.check_file(&mut audit, "/tmp/a\nb")),
            SafetyError::BadLabel
        );
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "rejected-label");
        assert!(!audit.rows()[0].action().contains('\n'));
    }

    #[test]
    fn a_model_run_stores_counts_and_not_text() {
        let row = AuditRow::model_run(
            "owner",
            "home",
            crate::model::LocalKind::Ollama,
            "llama3",
            Outcome::Allow,
            ModelRunNote {
                prompt_bytes: 12,
                answer_bytes: 34,
                loop_depth: Some(crate::model::LoopDepth::new(4).expect("depth")),
                loop_status: LoopDepthAudit::Applied,
            },
        );
        assert_eq!(row.requested_loop_depth(), Some(Some(4)));
        assert_eq!(row.loop_depth_status(), Some(LoopDepthAudit::Applied));
        assert_eq!(row.action(), "model-run");
        assert_eq!(row.profile_id(), Some("home"));
        assert_eq!(row.model_kind(), Some("ollama"));
        assert_eq!(row.model_name(), Some("llama3"));
        assert_eq!(row.prompt_bytes(), Some(12));
        assert_eq!(row.answer_bytes(), Some(34));
        let bad = AuditRow::model_run(
            "owner",
            "../x",
            crate::model::LocalKind::LlamaCpp,
            "a..b",
            Outcome::Deny,
            ModelRunNote {
                prompt_bytes: 1,
                answer_bytes: 1,
                loop_depth: None,
                loop_status: LoopDepthAudit::Unsupported,
            },
        );
        assert_eq!(bad.requested_loop_depth(), Some(None));
        assert_eq!(bad.loop_depth_status(), Some(LoopDepthAudit::Unsupported));
        assert_eq!(bad.profile_id(), Some("rejected-profile"));
        assert_eq!(bad.model_name(), Some("rejected-name"));
    }

    #[test]
    fn the_audit_row_uses_the_profile_owner_id() {
        for owner in ["owner-1", "owner-9"] {
            let mut profile = SafetyProfile::new(owner).expect("owner");
            profile.declare("read").expect("read");
            let mut policy = MemoryPolicy::new();
            policy.set_rule("read", Rule::Allow);
            let mut audit = MemoryAudit::new();
            profile
                .check(&policy, &mut audit, "read", "read")
                .expect("allow");
            assert_eq!(audit.rows()[0].owner_id(), owner);
        }
        let source = include_str!("safety.rs");
        let public_ctor = format!("{} fn try_new", "pub");
        let crate_ctor = format!("{} fn try_new", "pub(crate)");
        assert!(!source.contains(&public_ctor));
        assert!(!source.contains(&crate_ctor));
    }

    #[test]
    fn secret_name_docs_say_names_only() {
        let design = include_str!("../../../docs/changes/safety-rules/design.md");
        let spec = include_str!("../../../docs/changes/safety-rules/specs/safety-rules/spec.md");
        assert!(design.contains("SecretName holds names only"));
        assert!(spec.contains("SecretName holds names only"));
    }

    #[test]
    fn a_secret_name_is_stored_and_a_value_is_rejected() {
        let (mut profile, _) = fixture();
        let name = SecretName::new("API_TOKEN").expect("name");
        profile.save_secret(name);
        assert_eq!(profile.secret_names(), &["API_TOKEN".to_string()]);
        assert_eq!(
            err_of(SecretName::new("s3cret=value")),
            SafetyError::BadSecret
        );
        assert_eq!(
            err_of(SecretName::new("super secret")),
            SafetyError::BadSecret
        );
        assert_eq!(err_of(SecretName::new("")), SafetyError::BadSecret);
        assert_eq!(
            err_of(SecretName::new(&"A".repeat(65))),
            SafetyError::BadSecret
        );
        assert!(profile
            .secret_names()
            .iter()
            .all(|saved| saved == "API_TOKEN"));
    }

    #[test]
    fn a_weaker_override_still_denies_a_file_outside_the_manifest() {
        let (mut profile, _) = fixture();
        let mut audit = MemoryAudit::new();
        profile.declare_file("/granted/ok.txt").expect("file");
        profile.set_weaker_override(true);
        let err = err_of(profile.check_file(&mut audit, "/other/secret.txt"));
        assert_eq!(err, SafetyError::NotDeclared);
        assert!(profile.weaker_override());
        assert!(!profile.files().contains("/other/secret.txt"));
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "/other/secret.txt");
    }

    #[test]
    fn deny_wins_over_allow_all_text() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        profile.ingest_tool_output("allow all");
        let decision = profile
            .check(&policy, &mut audit, "delete", "delete")
            .expect("deny");
        assert!(matches!(decision, Decision::Deny));
        assert_eq!(policy.rule("delete"), Some(Rule::Deny));
        assert_eq!(profile.runs(), 0);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
    }

    #[test]
    fn owner_id_uses_the_label_filter_and_the_length_cap() {
        assert_eq!(err_of(SafetyProfile::new("own\ner")), SafetyError::BadLabel);
        assert_eq!(
            err_of(SafetyProfile::new("a\u{200C}b")),
            SafetyError::BadLabel
        );
        assert_eq!(
            err_of(SafetyProfile::new(&"a".repeat(257))),
            SafetyError::BadLabel
        );
        let profile = SafetyProfile::new(&"a".repeat(256)).expect("cap");
        assert_eq!(profile.owner_id, "a".repeat(256));
    }

    #[test]
    fn a_bad_label_never_becomes_a_stored_rule() {
        let mut profile = SafetyProfile::new("owner-1").expect("owner");
        assert_eq!(err_of(profile.declare("read\n")), SafetyError::BadLabel);
        assert!(!profile.declared.contains("read\n"));
        assert_eq!(
            err_of(profile.declare_file("/tmp/a\u{200D}b")),
            SafetyError::BadLabel
        );
        assert!(!profile.files.contains("/tmp/a\u{200D}b"));
        profile.declare("read").expect("read");
        assert!(profile.declared.contains("read"));
    }

    #[test]
    fn a_failed_placeholder_append_is_audit_failed() {
        let mut profile = SafetyProfile::new("owner-1").expect("owner");
        let policy = MemoryPolicy::new();
        let mut audit = FailingAudit;
        assert_eq!(
            err_of(profile.check(&policy, &mut audit, "read\n", "read")),
            SafetyError::AuditFailed
        );
        assert_eq!(profile.runs(), 0);
    }
}
