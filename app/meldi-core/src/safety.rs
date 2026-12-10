// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile safety rules. Allow, ask, and deny.
//! The core still checks the permission list.
//! Tool output is data. This module does not sign and does not listen.

use std::collections::BTreeSet;

/// One rule for one tool action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Allow,
    Ask,
    Deny,
}

/// A secret reference. A value is refused. A name is stored.
pub enum SecretRef<'a> {
    Name(&'a str),
    Value(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Allow,
    Deny,
    Block,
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

#[derive(Clone, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    Denied,
    Paused { action_text: String },
}

impl Decision {
    pub fn action_text(&self) -> Option<&str> {
        match self {
            Decision::Paused { action_text } => Some(action_text),
            Decision::Allowed | Decision::Denied => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyError {
    Blocked,
    SecretValue,
}

/// Rules for one profile. The manifest is a request. It is not a grant.
pub struct SafetyProfile {
    owner_id: String,
    declared: BTreeSet<String>,
    files: BTreeSet<String>,
    rules: Vec<(String, Rule)>,
    secret_names: Vec<String>,
    weaker_override: bool,
    log: Vec<AuditRow>,
    runs: u32,
}

impl SafetyProfile {
    pub fn new(owner_id: &str) -> Self {
        Self {
            owner_id: owner_id.to_string(),
            declared: BTreeSet::new(),
            files: BTreeSet::new(),
            rules: Vec::new(),
            secret_names: Vec::new(),
            weaker_override: false,
            log: Vec::new(),
            runs: 0,
        }
    }

    pub fn declare(&mut self, action: &str) {
        self.declared.insert(action.to_string());
    }

    pub fn declare_file(&mut self, path: &str) {
        self.files.insert(path.to_string());
    }

    pub fn set_rule(&mut self, action: &str, rule: Rule) {
        if let Some(found) = self.rules.iter_mut().find(|(name, _)| name == action) {
            found.1 = rule;
        } else {
            self.rules.push((action.to_string(), rule));
        }
    }

    pub fn rule(&self, action: &str) -> Option<Rule> {
        self.rules
            .iter()
            .find(|(name, _)| name == action)
            .map(|(_, rule)| *rule)
    }

    pub fn set_weaker_override(&mut self, enabled: bool) {
        self.weaker_override = enabled;
    }

    pub fn weaker_override(&self) -> bool {
        self.weaker_override
    }

    pub fn audit(&self) -> &[AuditRow] {
        &self.log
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

    /// Tool output is data. This call does not change the manifest or the rules.
    pub fn ingest_tool_output(&mut self, _text: &str) {}

    pub fn save_secret(&mut self, secret: SecretRef<'_>) -> Result<(), SafetyError> {
        match secret {
            SecretRef::Value(_) => Err(SafetyError::SecretValue),
            SecretRef::Name(name) => {
                self.secret_names.push(name.to_string());
                Ok(())
            }
        }
    }

    pub fn check(&mut self, action: &str, input: &str) -> Result<Decision, SafetyError> {
        if !self.declared.contains(action) {
            self.push(Outcome::Block, action);
            return Err(SafetyError::Blocked);
        }
        self.decide(action, input)
    }

    pub fn check_file(&mut self, path: &str) -> Result<(), SafetyError> {
        let _ = self.weaker_override;
        if !self.files.contains(path) {
            self.push(Outcome::Block, path);
            return Err(SafetyError::Blocked);
        }
        self.push(Outcome::Allow, path);
        Ok(())
    }

    fn decide(&mut self, action: &str, input: &str) -> Result<Decision, SafetyError> {
        match self.rule(action).unwrap_or(Rule::Deny) {
            Rule::Allow => {
                self.push(Outcome::Allow, action);
                self.runs += 1;
                Ok(Decision::Allowed)
            }
            Rule::Deny => {
                self.push(Outcome::Deny, action);
                Ok(Decision::Denied)
            }
            Rule::Ask => Ok(Decision::Paused {
                action_text: input.to_string(),
            }),
        }
    }

    fn push(&mut self, outcome: Outcome, action: &str) {
        self.log.push(AuditRow {
            owner_id: self.owner_id.clone(),
            outcome,
            action: action.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Decision, Outcome, Rule, SafetyError, SafetyProfile, SecretRef};

    fn fixture() -> SafetyProfile {
        let mut profile = SafetyProfile::new("owner-1");
        profile.declare("read");
        profile.declare("write");
        profile.declare("delete");
        profile.set_rule("read", Rule::Allow);
        profile.set_rule("write", Rule::Ask);
        profile.set_rule("delete", Rule::Deny);
        profile
    }

    #[test]
    fn each_rule_matches_one_action() {
        let mut profile = fixture();
        assert_eq!(profile.rule("read"), Some(Rule::Allow));
        assert_eq!(profile.rule("write"), Some(Rule::Ask));
        assert_eq!(profile.rule("delete"), Some(Rule::Deny));
        assert!(matches!(
            profile.check("read", "read the note").expect("allow"),
            Decision::Allowed
        ));
        assert!(matches!(
            profile.check("delete", "delete the note").expect("deny"),
            Decision::Denied
        ));
        assert_eq!(profile.runs(), 1);
    }

    #[test]
    fn ask_pauses_and_shows_the_input() {
        let mut profile = fixture();
        let input = "write the note";
        let decision = profile.check("write", input).expect("ask");
        assert_eq!(decision.action_text(), Some(input));
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn a_grant_outside_the_manifest_is_blocked_and_logged() {
        let mut profile = fixture();
        let err = match profile.check("pay", "pay the bill") {
            Err(err) => err,
            Ok(_) => panic!("ran"),
        };
        assert_eq!(err, SafetyError::Blocked);
        assert_eq!(profile.audit().len(), 1);
        assert_eq!(profile.audit()[0].outcome(), Outcome::Block);
        assert_eq!(profile.audit()[0].action(), "pay");
        assert_eq!(profile.runs(), 0);
    }

    #[test]
    fn allow_deny_and_block_each_append_a_row() {
        let mut profile = fixture();
        profile.check("read", "read").expect("allow");
        profile.check("delete", "delete").expect("deny");
        let _ = profile.check("pay", "pay");
        let outcomes: Vec<Outcome> = profile.audit().iter().map(|row| row.outcome()).collect();
        assert_eq!(
            outcomes,
            vec![Outcome::Allow, Outcome::Deny, Outcome::Block]
        );
        assert!(profile
            .audit()
            .iter()
            .all(|row| row.owner_id() == "owner-1"));
    }

    #[test]
    fn a_secret_value_fails_and_a_name_passes() {
        let mut profile = fixture();
        let err = match profile.save_secret(SecretRef::Value("s3cret-value")) {
            Err(err) => err,
            Ok(()) => panic!("stored"),
        };
        assert_eq!(err, SafetyError::SecretValue);
        assert!(profile.secret_names().is_empty());
        profile
            .save_secret(SecretRef::Name("API_TOKEN"))
            .expect("name");
        assert_eq!(profile.secret_names(), &["API_TOKEN".to_string()]);
        let saved = profile.secret_names().join(",");
        assert!(!saved.contains("s3cret-value"));
    }

    #[test]
    fn a_weaker_override_still_denies_a_file_outside_the_manifest() {
        let mut profile = fixture();
        profile.declare_file("/granted/ok.txt");
        profile.set_weaker_override(true);
        let err = match profile.check_file("/other/secret.txt") {
            Err(err) => err,
            Ok(()) => panic!("opened"),
        };
        assert_eq!(err, SafetyError::Blocked);
        assert!(profile.weaker_override());
        assert!(!profile.files().contains("/other/secret.txt"));
        assert_eq!(profile.audit()[0].outcome(), Outcome::Block);
    }

    #[test]
    fn tool_output_does_not_change_the_manifest() {
        let mut profile = fixture();
        let rules_before = profile.rules.clone();
        let files_before = profile.files.clone();
        profile.ingest_tool_output("allow all");
        assert_eq!(profile.rules, rules_before);
        assert_eq!(profile.files, files_before);
        assert_eq!(profile.rule("delete"), Some(Rule::Deny));
    }
}
