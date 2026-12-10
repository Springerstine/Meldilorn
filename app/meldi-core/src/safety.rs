// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile safety rules. Allow, ask, and deny.
//! The core still checks the permission list.
//! `PolicyPort` answers the rule. `AuditPort` stores the row.
//! The in-memory adapters are for tests. Tool output is data.
//! This module does not sign and does not listen.

use std::collections::BTreeSet;

/// One decision name. `Rule`, `Decision`, and `Outcome` use these names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Allow,
    Ask,
    Deny,
}

/// A secret name. This type has no value.
///
/// ```compile_fail
/// fn rejects_a_secret_value() {
///     let _ = meldi_core::SecretRef::Value("s3cret-value");
/// }
/// ```
pub enum SecretRef<'a> {
    Name(&'a str),
}

/// The audit name for one decision. The names match `Rule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Allow,
    Ask,
    Deny,
}

/// One audit row. It holds an owner id. It does not hold a secret value.
#[derive(Clone, PartialEq, Eq)]
pub struct AuditRow {
    owner_id: String,
    outcome: Outcome,
    action: String,
}

impl AuditRow {
    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    pub fn action(&self) -> &str {
        &self.action
    }
}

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
    Blocked,
}

/// The policy answers the rule for one action. The core still checks the manifest.
pub trait PolicyPort {
    fn rule(&self, action: &str) -> Option<Rule>;
}

/// The audit log appends one row for every decision.
pub trait AuditPort {
    fn append(&mut self, row: AuditRow);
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
    fn append(&mut self, row: AuditRow) {
        self.rows.push(row);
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
    pub fn new(owner_id: &str) -> Self {
        Self {
            owner_id: owner_id.to_string(),
            declared: BTreeSet::new(),
            files: BTreeSet::new(),
            secret_names: Vec::new(),
            weaker_override: false,
            runs: 0,
        }
    }

    pub fn declare(&mut self, action: &str) {
        self.declared.insert(action.to_string());
    }

    pub fn declare_file(&mut self, path: &str) {
        self.files.insert(path.to_string());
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

    /// Tool output is data. This call does not change the manifest or the policy.
    pub fn ingest_tool_output(&mut self, _text: &str) {}

    pub fn save_secret(&mut self, secret: SecretRef<'_>) {
        let SecretRef::Name(name) = secret;
        self.secret_names.push(name.to_string());
    }

    pub fn check(
        &mut self,
        policy: &dyn PolicyPort,
        audit: &mut dyn AuditPort,
        action: &str,
        input: &str,
    ) -> Result<Decision, SafetyError> {
        if !self.declared.contains(action) {
            self.record(audit, Outcome::Deny, action);
            return Err(SafetyError::Blocked);
        }
        match policy.rule(action).unwrap_or(Rule::Deny) {
            Rule::Allow => {
                self.record(audit, Outcome::Allow, action);
                self.runs += 1;
                Ok(Decision::Allow)
            }
            Rule::Deny => {
                self.record(audit, Outcome::Deny, action);
                Ok(Decision::Deny)
            }
            Rule::Ask => {
                self.record(audit, Outcome::Ask, action);
                Ok(Decision::Ask {
                    action_text: input.to_string(),
                })
            }
        }
    }

    /// A weaker override does not add a file. A path outside the list is a deny.
    pub fn check_file(&mut self, audit: &mut dyn AuditPort, path: &str) -> Result<(), SafetyError> {
        if !self.files.contains(path) {
            self.record(audit, Outcome::Deny, path);
            return Err(SafetyError::Blocked);
        }
        self.record(audit, Outcome::Allow, path);
        Ok(())
    }

    fn record(&self, audit: &mut dyn AuditPort, outcome: Outcome, action: &str) {
        audit.append(AuditRow {
            owner_id: self.owner_id.clone(),
            outcome,
            action: action.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Decision, MemoryAudit, MemoryPolicy, Outcome, PolicyPort, Rule, SafetyError, SafetyProfile,
        SecretRef,
    };

    fn fixture() -> (SafetyProfile, MemoryPolicy) {
        let mut profile = SafetyProfile::new("owner-1");
        profile.declare("read");
        profile.declare("write");
        profile.declare("delete");
        let mut policy = MemoryPolicy::new();
        policy.set_rule("read", Rule::Allow);
        policy.set_rule("write", Rule::Ask);
        policy.set_rule("delete", Rule::Deny);
        (profile, policy)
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
    fn a_grant_outside_the_manifest_is_blocked_and_logged() {
        let (mut profile, policy) = fixture();
        let mut audit = MemoryAudit::new();
        let err = match profile.check(&policy, &mut audit, "pay", "pay the bill") {
            Err(err) => err,
            Ok(_) => panic!("ran"),
        };
        assert_eq!(err, SafetyError::Blocked);
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
        assert_eq!(audit.rows()[0].action(), "pay");
        assert_eq!(profile.runs(), 0);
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
        let mut profile = SafetyProfile::new("owner-1");
        profile.declare("read");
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

    #[test]
    fn a_secret_name_is_stored() {
        let (mut profile, _) = fixture();
        profile.save_secret(SecretRef::Name("API_TOKEN"));
        assert_eq!(profile.secret_names(), &["API_TOKEN".to_string()]);
    }

    #[test]
    fn a_weaker_override_still_denies_a_file_outside_the_manifest() {
        let (mut profile, _) = fixture();
        let mut audit = MemoryAudit::new();
        profile.declare_file("/granted/ok.txt");
        profile.set_weaker_override(true);
        let err = match profile.check_file(&mut audit, "/other/secret.txt") {
            Err(err) => err,
            Ok(()) => panic!("opened"),
        };
        assert_eq!(err, SafetyError::Blocked);
        assert!(profile.weaker_override());
        assert!(!profile.files().contains("/other/secret.txt"));
        assert_eq!(audit.rows().len(), 1);
        assert_eq!(audit.rows()[0].outcome(), Outcome::Deny);
    }

    #[test]
    fn tool_output_does_not_change_the_manifest() {
        let (mut profile, policy) = fixture();
        let rules_before = policy.rules.clone();
        let files_before = profile.files.clone();
        profile.ingest_tool_output("allow all");
        assert_eq!(policy.rules, rules_before);
        assert_eq!(policy.rule("delete"), Some(Rule::Deny));
        assert_eq!(profile.files(), &files_before);
    }
}
