// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sharing gate. Default deny. The owner approves a scope before a receiver can read it.
//! This module does not open a file and it does not listen.

#[cfg(test)]
use crate::safety::AuditError;
use crate::safety::{is_unicode_format, AuditPort, AuditRow, Outcome};

/// Dialog label for Keep. Phase 3 Q9.
pub const GIVE_A_COPY: &str = "Give a copy";
/// Dialog label for Delete. Phase 3 Q9.
pub const END_WITH_NO_COPY: &str = "End with no copy";
/// Dialog label for Cancel. Phase 3 Q9.
pub const TURN_SHARING_BACK_ON: &str = "Turn sharing back on";
/// Dialog label for Esc or a dialog close. Phase 3 Q9.
pub const DECIDE_LATER: &str = "Decide later";

const AUDIT_APPROVE: &str = "share-approve";
const AUDIT_DENY: &str = "share-deny";
const AUDIT_TURN_OFF: &str = "share-turn-off";
const AUDIT_KEEP: &str = "share-keep";
const AUDIT_DELETE: &str = "share-delete";
const AUDIT_CANCEL: &str = "share-cancel";
const AUDIT_NO_ANSWER: &str = "share-no-answer";
const AUDIT_SOURCE_DELETED: &str = "share-source-deleted";
const AUDIT_RECEIVER_DELETED: &str = "share-receiver-deleted";
const AUDIT_ADD_RECEIVER: &str = "share-add-receiver";
const AUDIT_CHANGE_SCOPE: &str = "share-change-scope";

const RESIDUE: &str =
    "SQLite free pages, the WAL, and backups can keep bytes. This is not a secure erase.";

/// Why a share call failed. The label is fixed. It holds no raw text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareDeny {
    BadScope,
    BadText,
    Denied,
    RulesUnreadable,
    NotOwner,
    AlreadyTerminal,
    BadOwner,
    AuditFailed,
}

impl ShareDeny {
    pub fn label(self) -> &'static str {
        match self {
            Self::BadScope => "share-deny-bad-scope",
            Self::BadText => "share-deny-bad-text",
            Self::Denied => "share-deny",
            Self::RulesUnreadable => "share-deny-rules-unreadable",
            Self::NotOwner => "share-deny-not-owner",
            Self::AlreadyTerminal => "share-deny-terminal",
            Self::BadOwner => "share-deny-bad-owner",
            Self::AuditFailed => "share-deny-audit-failed",
        }
    }
}

impl std::fmt::Display for ShareDeny {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// One owner choice. Esc and a dialog close are `NoAnswer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareChoice {
    Keep,
    Delete,
    Cancel,
    NoAnswer,
}

/// A scope name. ASCII, 1 to 128 bytes, no folding and no truncation.
#[derive(Clone, PartialEq, Eq)]
pub struct ScopeName(String);

impl ScopeName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Inputs for one gate. The gate does not read a clock or a file.
pub struct ShareParts {
    pub owner: [u8; 16],
    pub source_profile: String,
    pub scope: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Row {
    id: u64,
    text: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Party {
    profile: String,
    owner_id: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Pending {
    id: u64,
    snapshot: Vec<Row>,
    receivers: Vec<Party>,
    no_answer_written: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct Kept {
    receiver_profile: String,
    receiver_owner: String,
    row: Row,
}

/// One audit row. The state is a fixed label. The row has no snapshot text.
#[derive(Clone, PartialEq, Eq)]
pub struct ShareAudit {
    owner_id: String,
    time: u64,
    state: String,
    pending_id: u64,
    source_profile: String,
    receiver_profile: String,
    scope: String,
}

impl ShareAudit {
    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }
    pub fn time(&self) -> u64 {
        self.time
    }
    pub fn state(&self) -> &str {
        &self.state
    }
    pub fn pending_id(&self) -> u64 {
        self.pending_id
    }
    pub fn source_profile(&self) -> &str {
        &self.source_profile
    }
    pub fn receiver_profile(&self) -> &str {
        &self.receiver_profile
    }
    pub fn scope(&self) -> &str {
        &self.scope
    }
}

/// In-memory sharing gate. A store adapter persists `to_bytes`.
pub struct ShareGate {
    owner_id: String,
    source_profile: String,
    scope: String,
    approved: bool,
    live: bool,
    rules_ok: bool,
    clock: u64,
    next_row: u64,
    next_pending: u64,
    rows: Vec<Row>,
    receivers: Vec<Party>,
    unapproved: Vec<Party>,
    pending: Option<Pending>,
    kept: Vec<Kept>,
    indexes: Vec<String>,
    audits: Vec<ShareAudit>,
    audit_port: Box<dyn AuditPort>,
}

impl ShareGate {
    pub fn new(parts: ShareParts, audit: Box<dyn AuditPort>) -> Result<Self, ShareDeny> {
        let owner_id = owner_id_from_bytes(&parts.owner);
        let source_profile = checked_id(&parts.source_profile)?;
        let scope = parse_scope_name(&parts.scope)?.0;
        Ok(Self {
            owner_id,
            source_profile,
            scope,
            approved: false,
            live: false,
            rules_ok: true,
            clock: 0,
            next_row: 1,
            next_pending: 1,
            rows: Vec::new(),
            receivers: Vec::new(),
            unapproved: Vec::new(),
            pending: None,
            kept: Vec::new(),
            indexes: Vec::new(),
            audits: Vec::new(),
            audit_port: audit,
        })
    }

    pub fn unreadable(audit: Box<dyn AuditPort>) -> Self {
        Self {
            owner_id: owner_id_from_bytes(&[0; 16]),
            source_profile: "source".to_string(),
            scope: "scope".to_string(),
            approved: false,
            live: false,
            rules_ok: false,
            clock: 0,
            next_row: 1,
            next_pending: 1,
            rows: Vec::new(),
            receivers: Vec::new(),
            unapproved: Vec::new(),
            pending: None,
            kept: Vec::new(),
            indexes: Vec::new(),
            audits: Vec::new(),
            audit_port: audit,
        }
    }

    /// Install an audit port that rejects every append. The next write fails closed.
    #[cfg(test)]
    pub fn fail_audit(&mut self) {
        self.audit_port = Box::new(FailAudit);
    }

    pub fn audits(&self) -> &[ShareAudit] {
        &self.audits
    }

    pub fn residue_note() -> &'static str {
        RESIDUE
    }

    pub fn second_confirm() -> bool {
        false
    }

    pub fn dialog_labels() -> [&'static str; 4] {
        [
            GIVE_A_COPY,
            END_WITH_NO_COPY,
            TURN_SHARING_BACK_ON,
            DECIDE_LATER,
        ]
    }

    pub fn approve(
        &mut self,
        caller_owner: &str,
        profile: &str,
        owner: &[u8; 16],
    ) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let profile = checked_id(profile)?;
        let owner_id = owner_id_from_bytes(owner);
        if let Some(party) = self
            .unapproved
            .iter()
            .find(|party| party.profile == profile)
        {
            if party.owner_id != owner_id {
                return Err(ShareDeny::NotOwner);
            }
        }
        if self.pending.is_some() {
            let stored = self
                .receivers
                .iter()
                .find(|party| party.profile == profile)
                .map(|party| party.owner_id.clone());
            let pending_owner = self.pending.as_ref().and_then(|pending| {
                pending
                    .receivers
                    .iter()
                    .find(|party| party.profile == profile)
                    .map(|party| party.owner_id.clone())
            });
            if stored.as_deref() != Some(owner_id.as_str())
                && pending_owner.as_deref() != Some(owner_id.as_str())
                && (stored.is_some() || pending_owner.is_some())
            {
                return Err(ShareDeny::NotOwner);
            }
        }
        self.audit(AUDIT_APPROVE, 0, &profile)?;
        self.unapproved.retain(|party| party.profile != profile);
        if let Some(party) = self
            .receivers
            .iter_mut()
            .find(|party| party.profile == profile)
        {
            party.owner_id = owner_id.clone();
        } else {
            self.receivers.push(Party {
                profile: profile.clone(),
                owner_id: owner_id.clone(),
            });
        }
        if let Some(pending) = self.pending.as_mut() {
            for party in &mut pending.receivers {
                if party.profile == profile {
                    party.owner_id = owner_id;
                    break;
                }
            }
        }
        self.approved = true;
        if self.pending.is_none() {
            self.live = true;
        }
        Ok(())
    }

    pub fn put(&mut self, caller_owner: &str, text: &str) -> Result<u64, ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if text.len() > u16::MAX as usize || self.rows.len() >= u16::MAX as usize {
            return Err(ShareDeny::BadText);
        }
        sharing_text_ok(text)?;
        let id = self.next_row;
        self.next_row += 1;
        self.rows.push(Row {
            id,
            text: text.to_string(),
        });
        Ok(id)
    }

    pub fn read_live(
        &mut self,
        caller_owner: &str,
        caller_profile: &str,
    ) -> Result<Vec<String>, ShareDeny> {
        self.ready()?;
        if caller_owner == self.owner_id && caller_profile == self.source_profile {
            return Ok(self.rows.iter().map(|row| row.text.clone()).collect());
        }
        if !self.approved || !self.live || self.pending.is_some() {
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile)?;
            return Err(ShareDeny::Denied);
        }
        if !self.receiver_matches(caller_owner, caller_profile) {
            self.audit(AUDIT_DENY, 0, caller_profile)?;
            return Err(ShareDeny::Denied);
        }
        Ok(self.rows.iter().map(|row| row.text.clone()).collect())
    }

    pub fn in_flight_read(&mut self, caller_profile: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        if self.pending.is_some() || !self.live {
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile)?;
            return Err(ShareDeny::Denied);
        }
        Ok(())
    }

    pub fn turn_off(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if !self.approved {
            self.audit(AUDIT_DENY, 0, "")?;
            return Err(ShareDeny::Denied);
        }
        if self.pending.is_some() {
            return Ok(());
        }
        let id = self.next_pending;
        let receiver = self
            .receivers
            .first()
            .map(|party| party.profile.clone())
            .unwrap_or_default();
        self.audit(AUDIT_TURN_OFF, id, &receiver)?;
        self.next_pending += 1;
        self.pending = Some(Pending {
            id,
            snapshot: self.rows.clone(),
            receivers: self.receivers.clone(),
            no_answer_written: false,
        });
        self.live = false;
        self.indexes = vec!["cache".to_string(), "embedding".to_string()];
        Ok(())
    }

    pub fn choose(&mut self, caller_owner: &str, choice: ShareChoice) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if choice == ShareChoice::NoAnswer {
            return self.no_answer(caller_owner);
        }
        let Some(pending) = self.pending.clone() else {
            return Err(ShareDeny::AlreadyTerminal);
        };
        let receiver = pending
            .receivers
            .first()
            .map(|party| party.profile.clone())
            .unwrap_or_default();
        match choice {
            ShareChoice::Keep => {
                self.audit(AUDIT_KEEP, pending.id, &receiver)?;
                for party in &pending.receivers {
                    for row in &pending.snapshot {
                        self.kept.push(Kept {
                            receiver_profile: party.profile.clone(),
                            receiver_owner: party.owner_id.clone(),
                            row: row.clone(),
                        });
                    }
                }
                self.pending = None;
                self.live = false;
                self.indexes.clear();
            }
            ShareChoice::Delete => {
                self.audit(AUDIT_DELETE, pending.id, &receiver)?;
                self.pending = None;
                self.kept.clear();
                self.indexes.clear();
                self.live = false;
            }
            ShareChoice::Cancel => {
                self.audit(AUDIT_CANCEL, pending.id, &receiver)?;
                self.pending = None;
                self.indexes.clear();
                self.live = true;
            }
            ShareChoice::NoAnswer => {}
        }
        Ok(())
    }

    pub fn esc(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        self.no_answer(caller_owner)
    }

    pub fn dialog_close(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        self.no_answer(caller_owner)
    }

    pub fn open_again(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let Some(pending) = &self.pending else {
            return Ok(());
        };
        if pending.no_answer_written {
            return Ok(());
        }
        let id = pending.id;
        let receiver = pending
            .receivers
            .first()
            .map(|party| party.profile.clone())
            .unwrap_or_default();
        self.audit(AUDIT_NO_ANSWER, id, &receiver)?;
        if let Some(pending) = self.pending.as_mut() {
            pending.no_answer_written = true;
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn forget_no_answer_audit(&mut self) {
        if let Some(pending) = self.pending.as_mut() {
            pending.no_answer_written = false;
        }
        self.audits.retain(|row| row.state != AUDIT_NO_ANSWER);
    }

    pub fn delete_row(&mut self, caller_owner: &str, id: u64) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        self.rows.retain(|row| row.id != id);
        if let Some(pending) = self.pending.as_mut() {
            pending.snapshot.retain(|row| row.id != id);
        }
        Ok(())
    }

    pub fn edit_row(&mut self, caller_owner: &str, id: u64, text: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        sharing_text_ok(text)?;
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            row.text = text.to_string();
        }
        Ok(())
    }

    pub fn view_snapshot(&mut self, caller_owner: &str) -> Result<Vec<String>, ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let Some(pending) = &self.pending else {
            return Err(ShareDeny::Denied);
        };
        Ok(pending
            .snapshot
            .iter()
            .map(|row| row.text.clone())
            .collect())
    }

    pub fn export_snapshot(&mut self, caller_owner: &str) -> Result<Vec<String>, ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        self.audit(AUDIT_DENY, self.pending_id(), "")?;
        Err(ShareDeny::Denied)
    }

    pub fn diff_snapshot(&mut self, caller_owner: &str, target: &str) -> Result<(), ShareDeny> {
        self.owner_surface(caller_owner, target)
    }

    pub fn search_snapshot(&mut self, caller_owner: &str, target: &str) -> Result<(), ShareDeny> {
        self.owner_surface(caller_owner, target)
    }

    pub fn embeddings_snapshot(
        &mut self,
        caller_owner: &str,
        target: &str,
    ) -> Result<(), ShareDeny> {
        self.owner_surface(caller_owner, target)
    }

    pub fn backup_listing(&mut self, caller_owner: &str, target: &str) -> Result<(), ShareDeny> {
        self.owner_surface(caller_owner, target)
    }

    pub fn export_kept(
        &self,
        caller_owner: &str,
        receiver_profile: &str,
    ) -> Result<Vec<String>, ShareDeny> {
        if !self.rules_ok {
            return Err(ShareDeny::RulesUnreadable);
        }
        let Some(owner) = self.profile_owner(receiver_profile) else {
            return Err(ShareDeny::NotOwner);
        };
        if owner != caller_owner {
            return Err(ShareDeny::NotOwner);
        }
        Ok(self
            .kept
            .iter()
            .filter(|row| {
                row.receiver_profile == receiver_profile && row.receiver_owner == caller_owner
            })
            .map(|row| row.row.text.clone())
            .collect())
    }

    pub fn kept_owner(
        &self,
        caller_owner: &str,
        receiver_profile: &str,
    ) -> Result<&str, ShareDeny> {
        if !self.rules_ok {
            return Err(ShareDeny::RulesUnreadable);
        }
        self.kept
            .iter()
            .find(|row| {
                row.receiver_profile == receiver_profile && row.receiver_owner == caller_owner
            })
            .map(|row| row.receiver_owner.as_str())
            .ok_or(ShareDeny::NotOwner)
    }

    pub fn receiver_write(
        &mut self,
        caller_owner: &str,
        caller_profile: &str,
    ) -> Result<(), ShareDeny> {
        self.ready()?;
        if caller_owner != self.owner_id
            || caller_profile != self.source_profile
            || self.pending.is_some()
        {
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile)?;
            return Err(ShareDeny::Denied);
        }
        Ok(())
    }

    pub fn change_scope(&mut self, caller_owner: &str, scope: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let name = parse_scope_name(scope)?;
        self.audit(AUDIT_CHANGE_SCOPE, self.pending_id(), "")?;
        if self.pending.is_none() {
            self.scope = name.0;
        }
        Ok(())
    }

    pub fn add_receiver(
        &mut self,
        caller_owner: &str,
        profile: &str,
        owner: &[u8; 16],
    ) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let profile = checked_id(profile)?;
        let owner_id = owner_id_from_bytes(owner);
        self.audit(AUDIT_ADD_RECEIVER, self.pending_id(), &profile)?;
        let known = self.receivers.iter().any(|party| party.profile == profile)
            || self.unapproved.iter().any(|party| party.profile == profile);
        if !known {
            self.unapproved.push(Party { profile, owner_id });
        }
        Ok(())
    }

    pub fn delete_receiver(&mut self, caller_owner: &str, profile: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let profile = checked_id(profile)?;
        let id = self.pending_id();
        self.audit(AUDIT_RECEIVER_DELETED, id, &profile)?;
        self.receivers.retain(|party| party.profile != profile);
        self.unapproved.retain(|party| party.profile != profile);
        let Some(pending) = self.pending.as_mut() else {
            return Ok(());
        };
        pending.receivers.retain(|party| party.profile != profile);
        let empty = pending.receivers.is_empty();
        if empty {
            self.pending = None;
            self.indexes.clear();
        }
        Ok(())
    }

    pub fn delete_source_profile(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        let id = self.pending_id();
        self.audit(AUDIT_SOURCE_DELETED, id, "")?;
        self.pending = None;
        self.indexes.clear();
        self.live = false;
        Ok(())
    }

    pub fn source_rows(&self, caller_owner: &str) -> Result<Vec<String>, ShareDeny> {
        if !self.rules_ok {
            return Err(ShareDeny::RulesUnreadable);
        }
        self.source_only(caller_owner)?;
        Ok(self.rows.iter().map(|row| row.text.clone()).collect())
    }

    pub fn indexes(&self) -> &[String] {
        &self.indexes
    }

    pub fn pending_open(&self) -> bool {
        self.pending.is_some()
    }

    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn source_id(&self) -> &str {
        &self.source_profile
    }

    pub fn shared_scope(&self) -> &str {
        &self.scope
    }

    pub fn share_is_live(&self) -> bool {
        self.approved && self.live && self.pending.is_none()
    }

    pub fn first_receiver_id(&self) -> &str {
        if let Some(pending) = &self.pending {
            pending
                .receivers
                .first()
                .map(|party| party.profile.as_str())
                .unwrap_or("")
        } else {
            self.receivers
                .first()
                .map(|party| party.profile.as_str())
                .unwrap_or("")
        }
    }

    pub fn confirm_lines(&self) -> Vec<String> {
        let parties = self
            .pending
            .as_ref()
            .map(|pending| pending.receivers.clone())
            .unwrap_or_else(|| self.receivers.clone());
        parties
            .iter()
            .filter_map(|party| confirm_profile_name(&party.profile).ok())
            .collect()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, ShareDeny> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSH1");
        push_str(&mut out, &self.owner_id)?;
        push_str(&mut out, &self.source_profile)?;
        push_str(&mut out, &self.scope)?;
        out.push(u8::from(self.approved));
        out.push(u8::from(self.live));
        out.push(u8::from(self.rules_ok));
        out.extend_from_slice(&self.clock.to_be_bytes());
        out.extend_from_slice(&self.next_row.to_be_bytes());
        out.extend_from_slice(&self.next_pending.to_be_bytes());
        push_rows(&mut out, &self.rows)?;
        push_parties(&mut out, &self.receivers)?;
        push_parties(&mut out, &self.unapproved)?;
        match &self.pending {
            None => out.push(0),
            Some(pending) => {
                out.push(1);
                out.extend_from_slice(&pending.id.to_be_bytes());
                out.push(u8::from(pending.no_answer_written));
                push_rows(&mut out, &pending.snapshot)?;
                push_parties(&mut out, &pending.receivers)?;
            }
        }
        push_u16(&mut out, self.kept.len())?;
        for kept in &self.kept {
            push_str(&mut out, &kept.receiver_profile)?;
            push_str(&mut out, &kept.receiver_owner)?;
            out.extend_from_slice(&kept.row.id.to_be_bytes());
            push_str(&mut out, &kept.row.text)?;
        }
        push_strs(&mut out, &self.indexes)?;
        push_u16(&mut out, self.audits.len())?;
        for row in &self.audits {
            push_str(&mut out, &row.owner_id)?;
            out.extend_from_slice(&row.time.to_be_bytes());
            push_str(&mut out, &row.state)?;
            out.extend_from_slice(&row.pending_id.to_be_bytes());
            push_str(&mut out, &row.source_profile)?;
            push_str(&mut out, &row.receiver_profile)?;
            push_str(&mut out, &row.scope)?;
        }
        Ok(out)
    }

    pub fn from_bytes(bytes: &[u8], audit: Box<dyn AuditPort>) -> Result<Self, ShareDeny> {
        let mut cur = Cursor::new(bytes);
        if cur.take(4) != Some(b"MSH1".to_vec()) {
            return Err(ShareDeny::RulesUnreadable);
        }
        let owner_id = cur.string()?;
        let source_profile = cur.string()?;
        let scope = cur.string()?;
        let approved = cur.flag()?;
        let live = cur.flag()?;
        let rules_ok = cur.flag()?;
        let clock = cur.u64()?;
        let next_row = cur.u64()?;
        let next_pending = cur.u64()?;
        let rows = cur.rows()?;
        let receivers = cur.parties()?;
        let unapproved = cur.parties()?;
        let pending = if cur.flag()? {
            Some(Pending {
                id: cur.u64()?,
                no_answer_written: cur.flag()?,
                snapshot: cur.rows()?,
                receivers: cur.parties()?,
            })
        } else {
            None
        };
        let kept_len = cur.u16()? as usize;
        let mut kept = Vec::with_capacity(kept_len);
        for _ in 0..kept_len {
            kept.push(Kept {
                receiver_profile: cur.string()?,
                receiver_owner: cur.string()?,
                row: Row {
                    id: cur.u64()?,
                    text: cur.string()?,
                },
            });
        }
        let indexes = cur.strs()?;
        let audit_len = cur.u16()? as usize;
        let mut audits = Vec::with_capacity(audit_len);
        for _ in 0..audit_len {
            audits.push(ShareAudit {
                owner_id: cur.string()?,
                time: cur.u64()?,
                state: cur.string()?,
                pending_id: cur.u64()?,
                source_profile: cur.string()?,
                receiver_profile: cur.string()?,
                scope: cur.string()?,
            });
        }
        if !cur.done() || !rules_ok {
            return Err(ShareDeny::RulesUnreadable);
        }
        valid_owner_id(&owner_id)?;
        checked_id(&source_profile)?;
        parse_scope_name(&scope)?;
        validate_rows(&rows)?;
        validate_parties(&receivers)?;
        validate_parties(&unapproved)?;
        if duplicate_profile(&receivers) || duplicate_profile(&unapproved) {
            return Err(ShareDeny::RulesUnreadable);
        }
        if receivers.iter().any(|party| {
            unapproved
                .iter()
                .any(|other| other.profile == party.profile)
        }) {
            return Err(ShareDeny::RulesUnreadable);
        }
        if live && !approved {
            return Err(ShareDeny::RulesUnreadable);
        }
        if live && pending.is_some() {
            return Err(ShareDeny::RulesUnreadable);
        }
        if let Some(pending) = pending.as_ref() {
            for party in &pending.receivers {
                let Some(stored) = receivers.iter().find(|row| row.profile == party.profile) else {
                    return Err(ShareDeny::RulesUnreadable);
                };
                if stored.owner_id != party.owner_id {
                    return Err(ShareDeny::RulesUnreadable);
                }
            }
        }
        if !row_ids_fit(&rows, next_row) {
            return Err(ShareDeny::RulesUnreadable);
        }
        if let Some(pending) = pending.as_ref() {
            validate_rows(&pending.snapshot)?;
            validate_parties(&pending.receivers)?;
            if pending.id == 0
                || pending.id >= next_pending
                || !row_ids_fit(&pending.snapshot, next_row)
            {
                return Err(ShareDeny::RulesUnreadable);
            }
        }
        for row in &kept {
            checked_id(&row.receiver_profile)?;
            valid_owner_id(&row.receiver_owner)?;
            sharing_text_ok(&row.row.text)?;
        }
        for row in &audits {
            valid_owner_id(&row.owner_id)?;
            if !known_state(&row.state) {
                return Err(ShareDeny::RulesUnreadable);
            }
            if !row.receiver_profile.is_empty() {
                checked_id(&row.receiver_profile)?;
            }
            checked_id(&row.source_profile)?;
            parse_scope_name(&row.scope)?;
        }
        Ok(Self {
            owner_id,
            source_profile,
            scope,
            approved,
            live,
            rules_ok,
            clock,
            next_row,
            next_pending,
            rows,
            receivers,
            unapproved,
            pending,
            kept,
            indexes,
            audits,
            audit_port: audit,
        })
    }

    fn no_answer(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if self.pending.is_none() {
            return Err(ShareDeny::AlreadyTerminal);
        }
        self.open_again(caller_owner)
    }

    fn ready(&self) -> Result<(), ShareDeny> {
        if self.rules_ok {
            Ok(())
        } else {
            Err(ShareDeny::RulesUnreadable)
        }
    }

    fn source_only(&self, caller_owner: &str) -> Result<(), ShareDeny> {
        if caller_owner == self.owner_id {
            Ok(())
        } else {
            Err(ShareDeny::NotOwner)
        }
    }

    fn profile_owner(&self, profile: &str) -> Option<&str> {
        self.receivers
            .iter()
            .chain(self.unapproved.iter())
            .find(|party| party.profile == profile)
            .map(|party| party.owner_id.as_str())
            .or_else(|| {
                self.kept
                    .iter()
                    .find(|row| row.receiver_profile == profile)
                    .map(|row| row.receiver_owner.as_str())
            })
    }

    fn receiver_matches(&self, owner: &str, profile: &str) -> bool {
        self.receivers
            .iter()
            .any(|party| party.profile == profile && party.owner_id == owner)
    }

    fn pending_id(&self) -> u64 {
        self.pending.as_ref().map(|pending| pending.id).unwrap_or(0)
    }

    fn owner_surface(&mut self, caller_owner: &str, target: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        sharing_text_ok(target)?;
        if caller_owner != self.owner_id {
            self.audit(AUDIT_DENY, self.pending_id(), "")?;
            return Err(ShareDeny::NotOwner);
        }
        Ok(())
    }

    fn audit(
        &mut self,
        state: &'static str,
        pending_id: u64,
        receiver: &str,
    ) -> Result<(), ShareDeny> {
        let outcome = if state.starts_with("share-deny") {
            Outcome::Deny
        } else {
            Outcome::Allow
        };
        self.audit_port
            .append(AuditRow::share_event(&self.owner_id, outcome, state))
            .map_err(|_| ShareDeny::AuditFailed)?;
        self.clock += 1;
        self.audits.push(ShareAudit {
            owner_id: self.owner_id.clone(),
            time: self.clock,
            state: state.to_string(),
            pending_id,
            source_profile: self.source_profile.clone(),
            receiver_profile: receiver.to_string(),
            scope: self.scope.clone(),
        });
        Ok(())
    }
}

/// 32 hex characters. The core stores this id. It does not store the raw random bytes in an audit label.
pub fn owner_id_from_bytes(bytes: &[u8; 16]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(32);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn parse_scope_name(raw: &str) -> Result<ScopeName, ShareDeny> {
    let bytes = raw.as_bytes();
    if bytes.is_empty() || bytes.len() > 128 {
        return Err(ShareDeny::BadScope);
    }
    let mut prev_sep = true;
    for byte in bytes {
        let sep = *byte == b'-' || *byte == b'_';
        let alnum = byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if !sep && !alnum {
            return Err(ShareDeny::BadScope);
        }
        if sep && prev_sep {
            return Err(ShareDeny::BadScope);
        }
        prev_sep = sep;
    }
    if prev_sep {
        return Err(ShareDeny::BadScope);
    }
    Ok(ScopeName(raw.to_string()))
}

pub fn sharing_text_ok(raw: &str) -> Result<(), ShareDeny> {
    for ch in raw.chars() {
        let n = ch as u32;
        if ch.is_control()
            || ch == '\u{2028}'
            || ch == '\u{2029}'
            || is_unicode_format(ch)
            || is_bidi_control(n)
            || is_noncharacter(n)
        {
            return Err(ShareDeny::BadText);
        }
    }
    Ok(())
}

pub fn confirm_profile_name(name: &str) -> Result<String, ShareDeny> {
    sharing_text_ok(name)?;
    Ok(name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;"))
}

fn checked_id(raw: &str) -> Result<String, ShareDeny> {
    Ok(parse_scope_name(raw)?.0)
}

fn is_bidi_control(n: u32) -> bool {
    n == 0x061C
        || (0x200E..=0x200F).contains(&n)
        || (0x202A..=0x202E).contains(&n)
        || (0x2066..=0x2069).contains(&n)
}

fn is_noncharacter(n: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&n) || n & 0xFFFF == 0xFFFE || n & 0xFFFF == 0xFFFF
}

fn push_u16(out: &mut Vec<u8>, len: usize) -> Result<(), ShareDeny> {
    let len = u16::try_from(len).map_err(|_| ShareDeny::BadText)?;
    out.extend_from_slice(&len.to_be_bytes());
    Ok(())
}

fn push_str(out: &mut Vec<u8>, text: &str) -> Result<(), ShareDeny> {
    push_u16(out, text.len())?;
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

fn push_rows(out: &mut Vec<u8>, rows: &[Row]) -> Result<(), ShareDeny> {
    push_u16(out, rows.len())?;
    for row in rows {
        out.extend_from_slice(&row.id.to_be_bytes());
        push_str(out, &row.text)?;
    }
    Ok(())
}

fn push_parties(out: &mut Vec<u8>, parties: &[Party]) -> Result<(), ShareDeny> {
    push_u16(out, parties.len())?;
    for party in parties {
        push_str(out, &party.profile)?;
        push_str(out, &party.owner_id)?;
    }
    Ok(())
}

fn push_strs(out: &mut Vec<u8>, texts: &[String]) -> Result<(), ShareDeny> {
    push_u16(out, texts.len())?;
    for text in texts {
        push_str(out, text)?;
    }
    Ok(())
}

fn row_ids_fit(rows: &[Row], next_row: u64) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        if row.id == 0 || row.id >= next_row || !seen.insert(row.id) {
            return false;
        }
    }
    true
}

fn validate_rows(rows: &[Row]) -> Result<(), ShareDeny> {
    for row in rows {
        sharing_text_ok(&row.text)?;
    }
    Ok(())
}

fn duplicate_profile(parties: &[Party]) -> bool {
    for (index, party) in parties.iter().enumerate() {
        if parties
            .iter()
            .skip(index + 1)
            .any(|other| other.profile == party.profile)
        {
            return true;
        }
    }
    false
}

fn validate_parties(parties: &[Party]) -> Result<(), ShareDeny> {
    for party in parties {
        checked_id(&party.profile)?;
        valid_owner_id(&party.owner_id)?;
    }
    Ok(())
}

pub(crate) fn valid_owner_id(raw: &str) -> Result<(), ShareDeny> {
    let bytes = raw.as_bytes();
    if bytes.len() != 32
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err(ShareDeny::BadOwner);
    }
    Ok(())
}

fn known_state(state: &str) -> bool {
    matches!(
        state,
        AUDIT_APPROVE
            | AUDIT_DENY
            | AUDIT_TURN_OFF
            | AUDIT_KEEP
            | AUDIT_DELETE
            | AUDIT_CANCEL
            | AUDIT_NO_ANSWER
            | AUDIT_SOURCE_DELETED
            | AUDIT_RECEIVER_DELETED
            | AUDIT_ADD_RECEIVER
            | AUDIT_CHANGE_SCOPE
            | "share-deny-bad-scope"
            | "share-deny-bad-text"
            | "share-deny-rules-unreadable"
            | "share-deny-not-owner"
            | "share-deny-terminal"
            | "share-deny-bad-owner"
            | "share-deny-audit-failed"
    )
}

#[cfg(test)]
struct AllowAudit;

#[cfg(test)]
impl AuditPort for AllowAudit {
    fn append(&mut self, _row: AuditRow) -> Result<(), AuditError> {
        Ok(())
    }
}

#[cfg(test)]
struct FailAudit;

#[cfg(test)]
impl AuditPort for FailAudit {
    fn append(&mut self, _row: AuditRow) -> Result<(), AuditError> {
        Err(AuditError)
    }
}

#[cfg(test)]
fn allow_audit() -> Box<dyn AuditPort> {
    Box::new(AllowAudit)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn done(&self) -> bool {
        self.at == self.bytes.len()
    }

    fn take(&mut self, len: usize) -> Option<Vec<u8>> {
        let end = self.at.checked_add(len)?;
        if end > self.bytes.len() {
            return None;
        }
        let out = self.bytes[self.at..end].to_vec();
        self.at = end;
        Some(out)
    }

    fn u16(&mut self) -> Result<u16, ShareDeny> {
        let bytes = self.take(2).ok_or(ShareDeny::RulesUnreadable)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u64(&mut self) -> Result<u64, ShareDeny> {
        let bytes = self.take(8).ok_or(ShareDeny::RulesUnreadable)?;
        let mut wide = [0u8; 8];
        wide.copy_from_slice(&bytes);
        Ok(u64::from_be_bytes(wide))
    }

    fn flag(&mut self) -> Result<bool, ShareDeny> {
        let bytes = self.take(1).ok_or(ShareDeny::RulesUnreadable)?;
        match bytes[0] {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ShareDeny::RulesUnreadable),
        }
    }

    fn string(&mut self) -> Result<String, ShareDeny> {
        let len = self.u16()? as usize;
        let bytes = self.take(len).ok_or(ShareDeny::RulesUnreadable)?;
        String::from_utf8(bytes).map_err(|_| ShareDeny::RulesUnreadable)
    }

    fn rows(&mut self) -> Result<Vec<Row>, ShareDeny> {
        let len = self.u16()? as usize;
        let mut rows = Vec::with_capacity(len);
        for _ in 0..len {
            rows.push(Row {
                id: self.u64()?,
                text: self.string()?,
            });
        }
        Ok(rows)
    }

    fn parties(&mut self) -> Result<Vec<Party>, ShareDeny> {
        let len = self.u16()? as usize;
        let mut parties = Vec::with_capacity(len);
        for _ in 0..len {
            parties.push(Party {
                profile: self.string()?,
                owner_id: self.string()?,
            });
        }
        Ok(parties)
    }

    fn strs(&mut self) -> Result<Vec<String>, ShareDeny> {
        let len = self.u16()? as usize;
        let mut texts = Vec::with_capacity(len);
        for _ in 0..len {
            texts.push(self.string()?);
        }
        Ok(texts)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        allow_audit, confirm_profile_name, owner_id_from_bytes, parse_scope_name, sharing_text_ok,
        ShareChoice, ShareDeny, ShareGate, ShareParts, AUDIT_CANCEL, AUDIT_KEEP, AUDIT_NO_ANSWER,
        AUDIT_SOURCE_DELETED, DECIDE_LATER, END_WITH_NO_COPY, GIVE_A_COPY, TURN_SHARING_BACK_ON,
    };

    fn owner() -> [u8; 16] {
        [1u8; 16]
    }
    fn recv_owner() -> [u8; 16] {
        [2u8; 16]
    }
    fn other_owner() -> [u8; 16] {
        [3u8; 16]
    }

    fn opened() -> ShareGate {
        let mut gate = ShareGate::new(
            ShareParts {
                owner: owner(),
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            allow_audit(),
        )
        .expect("gate");
        gate.approve(&oid(&owner()), "receiver", &recv_owner())
            .expect("approve");
        gate
    }

    fn oid(bytes: &[u8; 16]) -> String {
        owner_id_from_bytes(bytes)
    }

    #[test]
    fn the_gate_names_the_source_scope_and_live_state() {
        let gate = opened();
        assert_eq!(gate.source_id(), "source");
        assert_eq!(gate.shared_scope(), "notes");
        assert_eq!(gate.first_receiver_id(), "receiver");
        assert!(gate.share_is_live());
        assert!(!gate.pending_open());
        assert_eq!(gate.owner_id(), oid(&owner()));
    }

    #[test]
    fn scope_names_accept_the_ascii_rule_and_reject_the_rest() {
        for name in ["a", "a1", "a-b", "a_b", "abc-def_ghi", &"a".repeat(128)] {
            assert!(parse_scope_name(name).is_ok(), "{name}");
        }
        let long = "a".repeat(129);
        let invalid = [
            "",
            "A",
            "-a",
            "a-",
            "_a",
            "a_",
            "a--b",
            "a__b",
            "a-_b",
            "a b",
            "a/b",
            "a\\b",
            "a*",
            "a?",
            ".",
            "\n",
            "\u{0}",
            "\u{80}",
            long.as_str(),
        ];
        for name in invalid {
            assert!(parse_scope_name(name).is_err(), "{name:?}");
        }
        assert!(parse_scope_name("A").is_err());
        assert!(parse_scope_name(&"a".repeat(128)).is_ok());
    }

    #[test]
    fn sharing_text_rejects_controls_format_bidi_and_noncharacters() {
        assert!(sharing_text_ok("Hello.").is_ok());
        for byte in 0u8..=0x1F {
            assert!(sharing_text_ok(&char::from(byte).to_string()).is_err());
        }
        assert!(sharing_text_ok("\u{7F}").is_err());
        for byte in 0x80u8..=0x9F {
            let ch = char::from(byte);
            assert!(sharing_text_ok(&ch.to_string()).is_err());
        }
        for ch in [
            '\u{00AD}', '\u{061C}', '\u{200B}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202E}',
            '\u{2066}', '\u{2069}', '\u{FEFF}', '\u{2028}', '\u{2029}', '\u{FDD0}', '\u{FDEF}',
            '\u{FFFE}', '\u{FFFF}',
        ] {
            assert!(sharing_text_ok(&ch.to_string()).is_err(), "{ch:?}");
        }
        assert!(sharing_text_ok(&char::from_u32(0x1FFFE).unwrap().to_string()).is_err());
        assert!(sharing_text_ok(&char::from_u32(0x10FFFF).unwrap().to_string()).is_err());
        for name in ["\u{E0041}", "\u{FF41}", "\u{0430}", "e\u{0301}"] {
            assert!(parse_scope_name(name).is_err(), "{name:?}");
        }
        assert!(sharing_text_ok("\u{E0041}").is_err());
        assert!(sharing_text_ok("\u{FF41}").is_ok());
        assert!(sharing_text_ok("\u{0430}").is_ok());
        assert!(sharing_text_ok("e\u{0301}").is_ok());
    }

    #[test]
    fn sharing_is_denied_until_the_owner_approves() {
        let mut gate = ShareGate::new(
            ShareParts {
                owner: owner(),
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            allow_audit(),
        )
        .expect("gate");
        let err = gate
            .read_live(&oid(&recv_owner()), "receiver")
            .expect_err("deny");
        assert_eq!(err, ShareDeny::Denied);
        gate.approve(&oid(&owner()), "receiver", &recv_owner())
            .expect("approve");
        assert!(gate
            .read_live(&oid(&recv_owner()), "receiver")
            .expect("live")
            .is_empty());
    }

    #[test]
    fn test_1_cancel_restores_the_live_read_after_restart() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "live").expect("put");
        gate.turn_off(&owner).expect("off");
        assert!(gate.read_live(&recv, "receiver").is_err());
        gate.choose(&owner, ShareChoice::Cancel).expect("cancel");
        assert_eq!(
            gate.read_live(&recv, "receiver").expect("restored"),
            vec!["live".to_string()]
        );
        let mut again = ShareGate::from_bytes(&gate.to_bytes().expect("bytes"), allow_audit())
            .expect("restart");
        again.turn_off(&owner).expect("off");
        again.choose(&owner, ShareChoice::Cancel).expect("cancel");
        assert!(!again.pending_open());
        assert_eq!(
            again.read_live(&recv, "receiver").expect("again"),
            vec!["live".to_string()]
        );
    }

    #[test]
    fn test_2_no_answer_keeps_the_snapshot_and_writes_one_audit() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.put(&owner, "held").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.esc(&owner).expect("esc");
        let mut again = ShareGate::from_bytes(&gate.to_bytes().expect("bytes"), allow_audit())
            .expect("restart");
        assert!(again.pending_open());
        assert!(again.view_snapshot(&owner).expect("snap") == vec!["held".to_string()]);
        again.forget_no_answer_audit();
        again.open_again(&owner).expect("once");
        again.open_again(&owner).expect("again");
        assert_eq!(
            again
                .audits()
                .iter()
                .filter(|row| row.state() == AUDIT_NO_ANSWER)
                .count(),
            1
        );
        assert!(again.choose(&owner, ShareChoice::Delete).is_ok());
    }

    #[test]
    fn test_3_keep_hands_the_old_text_and_skips_later_writes() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        let old = gate.put(&owner, "old").expect("put");
        let dropped = gate.put(&owner, "drop-me").expect("drop");
        gate.turn_off(&owner).expect("off");
        gate.edit_row(&owner, old, "redacted").expect("edit");
        gate.put(&owner, "later").expect("later");
        gate.delete_row(&owner, dropped).expect("del");
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        let exported = gate.export_kept(&recv, "receiver").expect("export");
        assert_eq!(exported, vec!["old".to_string()]);
        assert!(!exported
            .iter()
            .any(|text| text == "redacted" || text == "later"));
        let live = gate.source_rows(&owner).expect("rows");
        assert!(live.iter().any(|text| text == "later"));
        assert!(live.iter().any(|text| text == "redacted"));
    }

    #[test]
    fn test_4_delete_during_pending_and_source_profile_deleted() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        let id = gate.put(&owner, "gone").expect("put");
        gate.put(&owner, "stay").expect("stay");
        gate.turn_off(&owner).expect("off");
        gate.delete_row(&owner, id).expect("del");
        assert!(!gate
            .view_snapshot(&owner)
            .expect("snap")
            .contains(&"gone".to_string()));
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert!(!gate
            .export_kept(&recv, "receiver")
            .expect("kept")
            .contains(&"gone".to_string()));
        let mut gate = opened();
        gate.put(&owner, "src").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.delete_source_profile(&owner).expect("src del");
        assert!(!gate.pending_open());
        assert!(gate
            .export_kept(&recv, "receiver")
            .expect("empty")
            .is_empty());
        assert!(gate
            .audits()
            .iter()
            .any(|row| row.state() == AUDIT_SOURCE_DELETED));
        assert_eq!(
            gate.source_rows(&owner).expect("rows"),
            vec!["src".to_string()]
        );
    }

    #[test]
    fn test_5_delete_purges_the_snapshot_and_leaves_source_rows() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "source-row").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.choose(&owner, ShareChoice::Delete).expect("del");
        assert!(gate
            .export_kept(&recv, "receiver")
            .expect("empty")
            .is_empty());
        assert!(gate.indexes().is_empty());
        assert_eq!(
            gate.source_rows(&owner).expect("rows"),
            vec!["source-row".to_string()]
        );
        assert!(ShareGate::residue_note().contains("not a secure erase"));
    }

    #[test]
    fn test_6_non_owner_cannot_read_or_export_or_write() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "secret").expect("put");
        gate.turn_off(&owner).expect("off");
        assert!(gate.view_snapshot(&owner).is_ok());
        assert!(gate.view_snapshot(&recv).is_err());
        assert!(gate.export_snapshot(&owner).is_err());
        assert!(gate.receiver_write(&recv, "receiver").is_err());
    }

    #[test]
    fn test_7_each_state_change_writes_one_audit_without_snapshot_text() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.put(&owner, "secret-bytes").expect("put");
        gate.turn_off(&owner).expect("off");
        let row = gate.audits().last().expect("row");
        assert_eq!(row.owner_id(), &owner);
        assert!(row.time() > 0);
        assert_eq!(row.state(), "share-turn-off");
        assert!(row.pending_id() > 0);
        assert_eq!(row.source_profile(), "source");
        assert_eq!(row.receiver_profile(), "receiver");
        assert_eq!(row.scope(), "notes");
        assert!(!row.state().contains("secret-bytes"));
        assert!(parse_scope_name("notes").is_ok());
        assert!(parse_scope_name(&"n".repeat(129)).is_err());
    }

    #[test]
    fn test_8_labels_and_escaped_profile_name() {
        assert_eq!(
            ShareGate::dialog_labels(),
            [
                GIVE_A_COPY,
                END_WITH_NO_COPY,
                TURN_SHARING_BACK_ON,
                DECIDE_LATER
            ]
        );
        assert!(!ShareGate::second_confirm());
        assert_eq!(confirm_profile_name("Ann").expect("name"), "Ann");
        assert_eq!(confirm_profile_name("a<b>").expect("esc"), "a&lt;b&gt;");
        assert!(confirm_profile_name("a\n").is_err());
    }

    #[test]
    fn test_9_a_second_turn_off_does_not_take_another_snapshot() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.put(&owner, "one").expect("put");
        gate.turn_off(&owner).expect("off");
        let first = gate.view_snapshot(&owner).expect("snap");
        gate.put(&owner, "two").expect("two");
        gate.turn_off(&owner).expect("again");
        assert_eq!(gate.view_snapshot(&owner).expect("same"), first);
    }

    #[test]
    fn test_10_pending_scope_and_opt_in_do_not_change_the_snapshot() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "fixed").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.change_scope(&owner, "other-scope").expect("scope");
        gate.add_receiver(&owner, "late", &other_owner())
            .expect("late");
        assert_eq!(
            gate.view_snapshot(&owner).expect("snap"),
            vec!["fixed".to_string()]
        );
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert!(gate
            .export_kept(&oid(&other_owner()), "late")
            .expect("not in the snapshot")
            .is_empty());
        assert_eq!(
            gate.export_kept(&recv, "receiver").expect("recv"),
            vec!["fixed".to_string()]
        );
    }

    #[test]
    fn test_11_one_choice_and_one_receiver_delete_leaves_the_snapshot() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.approve(&owner, "other", &other_owner())
            .expect("other");
        gate.put(&owner, "shared").expect("put");
        gate.turn_off(&owner).expect("off");
        assert_eq!(gate.confirm_lines().len(), 2);
        gate.delete_receiver(&owner, "other").expect("one");
        assert!(gate.pending_open());
        gate.delete_receiver(&owner, "receiver").expect("last");
        assert!(!gate.pending_open());
        assert_eq!(
            gate.source_rows(&owner).expect("rows"),
            vec!["shared".to_string()]
        );
    }

    #[test]
    fn test_12_esc_and_dialog_close_stay_pending() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.turn_off(&owner).expect("off");
        gate.esc(&owner).expect("esc");
        assert!(gate.pending_open());
        gate.dialog_close(&owner).expect("close");
        assert!(gate.pending_open());
        assert_ne!(gate.audits().last().expect("row").state(), AUDIT_CANCEL);
    }

    #[test]
    fn test_13_in_flight_read_is_refused_and_the_race_has_one_terminal_row() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.turn_off(&owner).expect("off");
        assert!(gate.in_flight_read("receiver").is_err());
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert_eq!(
            gate.choose(&owner, ShareChoice::Cancel),
            Err(ShareDeny::AlreadyTerminal)
        );
        assert_eq!(
            gate.audits()
                .iter()
                .filter(|row| row.state() == AUDIT_KEEP || row.state() == AUDIT_CANCEL)
                .count(),
            1
        );
    }

    #[test]
    fn test_14_non_owner_paths_fail_closed() {
        let mut gate = opened();
        let owner = oid(&owner());
        let other = oid(&other_owner());
        gate.turn_off(&owner).expect("off");
        assert_eq!(gate.view_snapshot(&other), Err(ShareDeny::NotOwner));
        assert_eq!(gate.export_snapshot(&other), Err(ShareDeny::NotOwner));
        assert_eq!(gate.diff_snapshot(&other, "diff"), Err(ShareDeny::NotOwner));
        assert_eq!(
            gate.search_snapshot(&other, "search"),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(
            gate.embeddings_snapshot(&other, "embed"),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(
            gate.backup_listing(&other, "backup"),
            Err(ShareDeny::NotOwner)
        );
        assert!(gate.view_snapshot(&owner).is_ok());
    }

    #[test]
    fn test_15_kept_copy_survives_source_delete_and_cancel_shows_pending_writes() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "kept").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.put(&owner, "during").expect("during");
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert_eq!(
            gate.export_kept(&recv, "receiver").expect("exp"),
            vec!["kept".to_string()]
        );
        assert_eq!(
            gate.kept_owner(&recv, "receiver").expect("owner"),
            recv.as_str()
        );
        gate.delete_row(&owner, 1).expect("src del");
        assert_eq!(
            gate.export_kept(&recv, "receiver").expect("still"),
            vec!["kept".to_string()]
        );
        let mut gate = opened();
        gate.turn_off(&owner).expect("off");
        gate.put(&owner, "during").expect("during");
        gate.choose(&owner, ShareChoice::Cancel).expect("cancel");
        assert!(gate
            .read_live(&oid(&recv_owner()), "receiver")
            .expect("live")
            .contains(&"during".to_string()));
    }

    #[test]
    fn an_unreadable_rule_state_fails_closed() {
        let mut gate = ShareGate::unreadable(allow_audit());
        assert_eq!(
            gate.turn_off(&oid(&owner())),
            Err(ShareDeny::RulesUnreadable)
        );
        assert!(ShareGate::from_bytes(b"nope", allow_audit()).is_err());
    }

    #[test]
    fn a_non_owner_is_denied_on_each_owner_method() {
        let mut gate = opened();
        let owner = oid(&owner());
        let other = oid(&other_owner());
        assert_eq!(
            gate.approve(&other, "extra", &other_owner()),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(
            gate.add_receiver(&other, "extra", &other_owner()),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(gate.change_scope(&other, "other"), Err(ShareDeny::NotOwner));
        assert_eq!(
            gate.delete_receiver(&other, "receiver"),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(gate.delete_source_profile(&other), Err(ShareDeny::NotOwner));
        gate.turn_off(&owner).expect("off");
        assert_eq!(gate.esc(&other), Err(ShareDeny::NotOwner));
        assert_eq!(gate.dialog_close(&other), Err(ShareDeny::NotOwner));
        assert_eq!(gate.open_again(&other), Err(ShareDeny::NotOwner));
    }

    #[test]
    fn an_added_receiver_can_read_only_after_approve() {
        let mut gate = ShareGate::new(
            ShareParts {
                owner: owner(),
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            allow_audit(),
        )
        .expect("gate");
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.put(&owner, "note").expect("put");
        gate.add_receiver(&owner, "receiver", &recv_owner())
            .expect("add");
        assert_eq!(gate.read_live(&recv, "receiver"), Err(ShareDeny::Denied));
        gate.approve(&owner, "receiver", &recv_owner())
            .expect("approve");
        assert_eq!(
            gate.read_live(&recv, "receiver").expect("live"),
            vec!["note".to_string()]
        );
    }

    #[test]
    fn an_unapproved_receiver_cannot_read() {
        let mut gate = ShareGate::new(
            ShareParts {
                owner: owner(),
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            allow_audit(),
        )
        .expect("gate");
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        gate.add_receiver(&owner, "receiver", &recv_owner())
            .expect("add");
        assert_eq!(gate.read_live(&recv, "receiver"), Err(ShareDeny::Denied));
        assert_eq!(
            gate.audits()
                .iter()
                .filter(|row| row.state() == "share-add-receiver")
                .count(),
            1
        );
    }

    #[test]
    fn a_different_owner_with_the_same_profile_is_denied() {
        let mut gate = opened();
        let owner = oid(&owner());
        let recv = oid(&recv_owner());
        let other = oid(&other_owner());
        gate.put(&owner, "kept").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert_eq!(
            gate.export_kept(&other, "receiver"),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(
            gate.kept_owner(&other, "receiver"),
            Err(ShareDeny::NotOwner)
        );
        assert!(gate.receiver_write(&other, "receiver").is_err());
        assert_eq!(gate.source_rows(&other), Err(ShareDeny::NotOwner));
        assert!(gate.export_kept(&recv, "receiver").is_ok());
    }

    #[test]
    fn oversized_text_and_a_tampered_record_fail_closed() {
        let mut gate = opened();
        let owner = oid(&owner());
        let huge = "a".repeat((u16::MAX as usize) + 1);
        assert_eq!(gate.put(&owner, &huge), Err(ShareDeny::BadText));
        gate.put(&owner, "held").expect("put");
        let mut bytes = gate.to_bytes().expect("bytes");
        let notes = bytes
            .windows(5)
            .position(|window| window == b"notes")
            .expect("scope");
        bytes[notes] = b'N';
        assert!(ShareGate::from_bytes(&bytes, allow_audit()).is_err());
        let mut bytes = gate.to_bytes().expect("bytes");
        let text = bytes
            .windows(4)
            .position(|window| window == b"held")
            .expect("text");
        bytes[text] = 0x0A;
        assert!(ShareGate::from_bytes(&bytes, allow_audit()).is_err());
        bytes = gate.to_bytes().expect("bytes");
        bytes.push(0);
        assert!(matches!(
            ShareGate::from_bytes(&bytes, allow_audit()),
            Err(ShareDeny::RulesUnreadable)
        ));
    }

    #[test]
    fn an_audit_append_failure_fails_closed() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.fail_audit();
        assert_eq!(gate.turn_off(&owner), Err(ShareDeny::AuditFailed));
        assert!(!gate.pending_open());
    }

    #[test]
    fn approve_during_pending_stays_loadable_and_rejects_an_owner_swap() {
        let mut gate = opened();
        let source = oid(&owner());
        gate.put(&source, "fixed").expect("put");
        gate.add_receiver(&source, "receiver", &recv_owner())
            .expect("add");
        gate.approve(&source, "receiver", &recv_owner())
            .expect("approve");
        gate.turn_off(&source).expect("off");
        assert_eq!(
            gate.approve(&source, "receiver", &other_owner()),
            Err(ShareDeny::NotOwner)
        );
        gate.approve(&source, "receiver", &recv_owner())
            .expect("same owner");
        let loaded =
            ShareGate::from_bytes(&gate.to_bytes().expect("bytes"), allow_audit()).expect("load");
        assert!(loaded.pending_open());
        assert!(ShareGate::from_bytes(&forged_row(1, 5), allow_audit()).is_err());
        assert!(ShareGate::from_bytes(&forged_pending_id(1, 1), allow_audit()).is_err());
    }

    fn forged_row(next_row: u64, row_id: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSH1");
        super::push_str(&mut out, &oid(&owner())).unwrap();
        super::push_str(&mut out, "source").unwrap();
        super::push_str(&mut out, "notes").unwrap();
        out.push(1);
        out.push(0);
        out.push(1);
        out.extend_from_slice(&0u64.to_be_bytes());
        out.extend_from_slice(&next_row.to_be_bytes());
        out.extend_from_slice(&1u64.to_be_bytes());
        super::push_u16(&mut out, 1).unwrap();
        out.extend_from_slice(&row_id.to_be_bytes());
        super::push_str(&mut out, "fixed").unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        out.push(0);
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        out
    }

    fn forged_pending_id(next_pending: u64, pending_id: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSH1");
        super::push_str(&mut out, &oid(&owner())).unwrap();
        super::push_str(&mut out, "source").unwrap();
        super::push_str(&mut out, "notes").unwrap();
        out.push(1);
        out.push(0);
        out.push(1);
        out.extend_from_slice(&0u64.to_be_bytes());
        out.extend_from_slice(&1u64.to_be_bytes());
        out.extend_from_slice(&next_pending.to_be_bytes());
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        out.push(1);
        out.extend_from_slice(&pending_id.to_be_bytes());
        out.push(0);
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        out
    }

    #[test]
    fn owner_id_is_32_hex_characters() {
        let id = owner_id_from_bytes(&owner());
        assert_eq!(id.len(), 32);
        assert!(id.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn approve_rejects_a_different_unapproved_owner_and_replaces_a_stored_owner() {
        let mut gate = ShareGate::new(
            ShareParts {
                owner: owner(),
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            allow_audit(),
        )
        .expect("gate");
        let source = oid(&owner());
        let first = oid(&recv_owner());
        let second = oid(&other_owner());
        gate.put(&source, "note").expect("put");
        gate.add_receiver(&source, "receiver", &recv_owner())
            .expect("add");
        assert_eq!(
            gate.approve(&source, "receiver", &other_owner()),
            Err(ShareDeny::NotOwner)
        );
        assert_eq!(gate.read_live(&first, "receiver"), Err(ShareDeny::Denied));
        assert_eq!(gate.read_live(&second, "receiver"), Err(ShareDeny::Denied));
        gate.approve(&source, "receiver", &recv_owner())
            .expect("approve");
        assert!(gate.read_live(&first, "receiver").is_ok());
        gate.approve(&source, "receiver", &other_owner())
            .expect("replace");
        assert_eq!(gate.read_live(&first, "receiver"), Err(ShareDeny::Denied));
        assert!(gate.read_live(&second, "receiver").is_ok());
    }

    #[test]
    fn from_bytes_rejects_duplicate_and_overlapping_profiles() {
        let first = oid(&recv_owner());
        let second = oid(&other_owner());
        assert!(ShareGate::from_bytes(
            &forged_record(1, 0, &[("receiver", &first), ("receiver", &second)], &[]),
            allow_audit()
        )
        .is_err());
        assert!(ShareGate::from_bytes(
            &forged_record(1, 0, &[("receiver", &first)], &[("receiver", &second)]),
            allow_audit()
        )
        .is_err());
        assert!(ShareGate::from_bytes(
            &forged_record(0, 1, &[("receiver", &first)], &[]),
            allow_audit()
        )
        .is_err());
    }

    #[test]
    fn an_added_receiver_during_pending_survives_reload_outside_the_snapshot() {
        let mut gate = opened();
        let source = oid(&owner());
        let late = oid(&other_owner());
        gate.put(&source, "fixed").expect("put");
        gate.turn_off(&source).expect("off");
        gate.add_receiver(&source, "late", &other_owner())
            .expect("add");
        assert!(!gate.confirm_lines().iter().any(|line| line == "late"));
        let mut again =
            ShareGate::from_bytes(&gate.to_bytes().expect("bytes"), allow_audit()).expect("load");
        assert!(!again.confirm_lines().iter().any(|line| line == "late"));
        assert_eq!(again.read_live(&late, "late"), Err(ShareDeny::Denied));
        again
            .approve(&source, "late", &other_owner())
            .expect("approve");
        assert!(!again.confirm_lines().iter().any(|line| line == "late"));
        again.choose(&source, ShareChoice::Cancel).expect("cancel");
        assert!(again.read_live(&late, "late").is_ok());
    }

    fn forged_record(
        approved: u8,
        live: u8,
        receivers: &[(&str, &str)],
        unapproved: &[(&str, &str)],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSH1");
        super::push_str(&mut out, &oid(&owner())).unwrap();
        super::push_str(&mut out, "source").unwrap();
        super::push_str(&mut out, "notes").unwrap();
        out.push(approved);
        out.push(live);
        out.push(1);
        out.extend_from_slice(&0u64.to_be_bytes());
        out.extend_from_slice(&1u64.to_be_bytes());
        out.extend_from_slice(&1u64.to_be_bytes());
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, receivers.len()).unwrap();
        for (profile, owner_id) in receivers {
            super::push_str(&mut out, profile).unwrap();
            super::push_str(&mut out, owner_id).unwrap();
        }
        super::push_u16(&mut out, unapproved.len()).unwrap();
        for (profile, owner_id) in unapproved {
            super::push_str(&mut out, profile).unwrap();
            super::push_str(&mut out, owner_id).unwrap();
        }
        out.push(0);
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        super::push_u16(&mut out, 0).unwrap();
        out
    }
}
