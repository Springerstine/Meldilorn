// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sharing gate. Default deny. The owner approves a scope before a receiver can read it.
//! This module does not open a file and it does not listen.

use crate::safety::is_unicode_format;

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
    pending: Option<Pending>,
    kept: Vec<Kept>,
    indexes: Vec<String>,
    audits: Vec<ShareAudit>,
}

impl ShareGate {
    pub fn new(parts: ShareParts) -> Result<Self, ShareDeny> {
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
            pending: None,
            kept: Vec::new(),
            indexes: Vec::new(),
            audits: Vec::new(),
        })
    }

    pub fn unreadable() -> Self {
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
            pending: None,
            kept: Vec::new(),
            indexes: Vec::new(),
            audits: Vec::new(),
        }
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

    pub fn approve(&mut self, profile: &str, owner: &[u8; 16]) -> Result<(), ShareDeny> {
        self.ready()?;
        let profile = checked_id(profile)?;
        let owner_id = owner_id_from_bytes(owner);
        if !self.receivers.iter().any(|party| party.profile == profile) {
            self.receivers.push(Party { profile, owner_id });
        }
        self.approved = true;
        self.live = true;
        self.audit(AUDIT_APPROVE, 0, "");
        Ok(())
    }

    pub fn put(&mut self, caller_owner: &str, text: &str) -> Result<u64, ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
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
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile);
            return Err(ShareDeny::Denied);
        }
        if !self.receiver_matches(caller_owner, caller_profile) {
            self.audit(AUDIT_DENY, 0, caller_profile);
            return Err(ShareDeny::Denied);
        }
        Ok(self.rows.iter().map(|row| row.text.clone()).collect())
    }

    pub fn in_flight_read(&mut self, caller_profile: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        if self.pending.is_some() || !self.live {
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile);
            return Err(ShareDeny::Denied);
        }
        Ok(())
    }

    pub fn turn_off(&mut self, caller_owner: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if !self.approved {
            self.audit(AUDIT_DENY, 0, "");
            return Err(ShareDeny::Denied);
        }
        if self.pending.is_some() {
            return Ok(());
        }
        let id = self.next_pending;
        self.next_pending += 1;
        let receiver = self
            .receivers
            .first()
            .map(|party| party.profile.clone())
            .unwrap_or_default();
        self.pending = Some(Pending {
            id,
            snapshot: self.rows.clone(),
            receivers: self.receivers.clone(),
            no_answer_written: false,
        });
        self.live = false;
        self.indexes = vec!["cache".to_string(), "embedding".to_string()];
        self.audit(AUDIT_TURN_OFF, id, &receiver);
        Ok(())
    }

    pub fn choose(&mut self, caller_owner: &str, choice: ShareChoice) -> Result<(), ShareDeny> {
        self.ready()?;
        self.source_only(caller_owner)?;
        if choice == ShareChoice::NoAnswer {
            return self.no_answer();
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
                self.audit(AUDIT_KEEP, pending.id, &receiver);
            }
            ShareChoice::Delete => {
                self.pending = None;
                self.kept.clear();
                self.indexes.clear();
                self.live = false;
                self.audit(AUDIT_DELETE, pending.id, &receiver);
            }
            ShareChoice::Cancel => {
                self.pending = None;
                self.indexes.clear();
                self.live = true;
                self.audit(AUDIT_CANCEL, pending.id, &receiver);
            }
            ShareChoice::NoAnswer => {}
        }
        Ok(())
    }

    pub fn esc(&mut self) -> Result<(), ShareDeny> {
        self.no_answer()
    }

    pub fn dialog_close(&mut self) -> Result<(), ShareDeny> {
        self.no_answer()
    }

    pub fn open_again(&mut self) -> Result<(), ShareDeny> {
        self.ready()?;
        let Some(pending) = self.pending.as_mut() else {
            return Ok(());
        };
        if pending.no_answer_written {
            return Ok(());
        }
        pending.no_answer_written = true;
        let id = pending.id;
        let receiver = pending
            .receivers
            .first()
            .map(|party| party.profile.clone())
            .unwrap_or_default();
        self.audit(AUDIT_NO_ANSWER, id, &receiver);
        Ok(())
    }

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

    pub fn export_snapshot(&mut self, _caller_owner: &str) -> Result<Vec<String>, ShareDeny> {
        self.ready()?;
        self.audit(AUDIT_DENY, self.pending_id(), "");
        Err(ShareDeny::Denied)
    }

    pub fn non_owner_path(&mut self, caller_owner: &str, path: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        if caller_owner == self.owner_id {
            return Ok(());
        }
        let _ = path;
        self.audit(AUDIT_DENY, self.pending_id(), "");
        Err(ShareDeny::NotOwner)
    }

    pub fn export_kept(&self, receiver_profile: &str) -> Result<Vec<String>, ShareDeny> {
        if !self.rules_ok {
            return Err(ShareDeny::RulesUnreadable);
        }
        Ok(self
            .kept
            .iter()
            .filter(|row| row.receiver_profile == receiver_profile)
            .map(|row| row.row.text.clone())
            .collect())
    }

    pub fn kept_owner(&self, receiver_profile: &str) -> Option<&str> {
        self.kept
            .iter()
            .find(|row| row.receiver_profile == receiver_profile)
            .map(|row| row.receiver_owner.as_str())
    }

    pub fn receiver_write(&mut self, caller_profile: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        if self.pending.is_some() || caller_profile != self.source_profile {
            self.audit(AUDIT_DENY, self.pending_id(), caller_profile);
            return Err(ShareDeny::Denied);
        }
        Ok(())
    }

    pub fn change_scope(&mut self, scope: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        let _ = parse_scope_name(scope)?;
        if self.pending.is_some() {
            return Ok(());
        }
        self.scope = scope.to_string();
        Ok(())
    }

    pub fn add_receiver(&mut self, profile: &str, owner: &[u8; 16]) -> Result<(), ShareDeny> {
        self.ready()?;
        let profile = checked_id(profile)?;
        if self.pending.is_some() {
            return Ok(());
        }
        let owner_id = owner_id_from_bytes(owner);
        self.receivers.push(Party { profile, owner_id });
        Ok(())
    }

    pub fn delete_receiver(&mut self, profile: &str) -> Result<(), ShareDeny> {
        self.ready()?;
        let profile = checked_id(profile)?;
        self.receivers.retain(|party| party.profile != profile);
        let Some(pending) = self.pending.as_mut() else {
            return Ok(());
        };
        pending.receivers.retain(|party| party.profile != profile);
        let id = pending.id;
        let empty = pending.receivers.is_empty();
        if empty {
            self.pending = None;
            self.indexes.clear();
        }
        self.audit(AUDIT_RECEIVER_DELETED, id, &profile);
        Ok(())
    }

    pub fn delete_source_profile(&mut self) -> Result<(), ShareDeny> {
        self.ready()?;
        let id = self.pending_id();
        self.pending = None;
        self.indexes.clear();
        self.live = false;
        self.audit(AUDIT_SOURCE_DELETED, id, "");
        Ok(())
    }

    pub fn source_rows(&self) -> Vec<String> {
        self.rows.iter().map(|row| row.text.clone()).collect()
    }

    pub fn indexes(&self) -> &[String] {
        &self.indexes
    }

    pub fn pending_open(&self) -> bool {
        self.pending.is_some()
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

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSH1");
        push_str(&mut out, &self.owner_id);
        push_str(&mut out, &self.source_profile);
        push_str(&mut out, &self.scope);
        out.push(u8::from(self.approved));
        out.push(u8::from(self.live));
        out.push(u8::from(self.rules_ok));
        out.extend_from_slice(&self.clock.to_be_bytes());
        out.extend_from_slice(&self.next_row.to_be_bytes());
        out.extend_from_slice(&self.next_pending.to_be_bytes());
        push_rows(&mut out, &self.rows);
        push_parties(&mut out, &self.receivers);
        match &self.pending {
            None => out.push(0),
            Some(pending) => {
                out.push(1);
                out.extend_from_slice(&pending.id.to_be_bytes());
                out.push(u8::from(pending.no_answer_written));
                push_rows(&mut out, &pending.snapshot);
                push_parties(&mut out, &pending.receivers);
            }
        }
        push_u16(&mut out, self.kept.len());
        for kept in &self.kept {
            push_str(&mut out, &kept.receiver_profile);
            push_str(&mut out, &kept.receiver_owner);
            out.extend_from_slice(&kept.row.id.to_be_bytes());
            push_str(&mut out, &kept.row.text);
        }
        push_strs(&mut out, &self.indexes);
        push_u16(&mut out, self.audits.len());
        for row in &self.audits {
            push_str(&mut out, &row.owner_id);
            out.extend_from_slice(&row.time.to_be_bytes());
            push_str(&mut out, &row.state);
            out.extend_from_slice(&row.pending_id.to_be_bytes());
            push_str(&mut out, &row.source_profile);
            push_str(&mut out, &row.receiver_profile);
            push_str(&mut out, &row.scope);
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ShareDeny> {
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
            pending,
            kept,
            indexes,
            audits,
        })
    }

    fn no_answer(&mut self) -> Result<(), ShareDeny> {
        self.ready()?;
        if self.pending.is_none() {
            return Err(ShareDeny::AlreadyTerminal);
        }
        self.open_again()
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

    fn receiver_matches(&self, owner: &str, profile: &str) -> bool {
        self.receivers
            .iter()
            .any(|party| party.profile == profile && party.owner_id == owner)
    }

    fn pending_id(&self) -> u64 {
        self.pending.as_ref().map(|pending| pending.id).unwrap_or(0)
    }

    fn audit(&mut self, state: &str, pending_id: u64, receiver: &str) {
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

fn push_u16(out: &mut Vec<u8>, len: usize) {
    out.extend_from_slice(&(len as u16).to_be_bytes());
}

fn push_str(out: &mut Vec<u8>, text: &str) {
    push_u16(out, text.len());
    out.extend_from_slice(text.as_bytes());
}

fn push_rows(out: &mut Vec<u8>, rows: &[Row]) {
    push_u16(out, rows.len());
    for row in rows {
        out.extend_from_slice(&row.id.to_be_bytes());
        push_str(out, &row.text);
    }
}

fn push_parties(out: &mut Vec<u8>, parties: &[Party]) {
    push_u16(out, parties.len());
    for party in parties {
        push_str(out, &party.profile);
        push_str(out, &party.owner_id);
    }
}

fn push_strs(out: &mut Vec<u8>, texts: &[String]) {
    push_u16(out, texts.len());
    for text in texts {
        push_str(out, text);
    }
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
        confirm_profile_name, owner_id_from_bytes, parse_scope_name, sharing_text_ok, ShareChoice,
        ShareDeny, ShareGate, ShareParts, AUDIT_CANCEL, AUDIT_KEEP, AUDIT_NO_ANSWER,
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
        let mut gate = ShareGate::new(ShareParts {
            owner: owner(),
            source_profile: "source".to_string(),
            scope: "notes".to_string(),
        })
        .expect("gate");
        gate.approve("receiver", &recv_owner()).expect("approve");
        gate
    }

    fn oid(bytes: &[u8; 16]) -> String {
        owner_id_from_bytes(bytes)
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
    }

    #[test]
    fn sharing_is_denied_until_the_owner_approves() {
        let mut gate = ShareGate::new(ShareParts {
            owner: owner(),
            source_profile: "source".to_string(),
            scope: "notes".to_string(),
        })
        .expect("gate");
        let err = gate
            .read_live(&oid(&recv_owner()), "receiver")
            .expect_err("deny");
        assert_eq!(err, ShareDeny::Denied);
        gate.approve("receiver", &recv_owner()).expect("approve");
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
        let mut again = ShareGate::from_bytes(&gate.to_bytes()).expect("restart");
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
        gate.esc().expect("esc");
        let mut again = ShareGate::from_bytes(&gate.to_bytes()).expect("restart");
        assert!(again.pending_open());
        assert!(again.view_snapshot(&owner).expect("snap") == vec!["held".to_string()]);
        again.forget_no_answer_audit();
        again.open_again().expect("once");
        again.open_again().expect("again");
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
        let old = gate.put(&owner, "old").expect("put");
        let dropped = gate.put(&owner, "drop-me").expect("drop");
        gate.turn_off(&owner).expect("off");
        gate.edit_row(&owner, old, "redacted").expect("edit");
        gate.put(&owner, "later").expect("later");
        gate.delete_row(&owner, dropped).expect("del");
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        let exported = gate.export_kept("receiver").expect("export");
        assert_eq!(exported, vec!["old".to_string()]);
        assert!(!exported
            .iter()
            .any(|text| text == "redacted" || text == "later"));
        assert!(gate.source_rows().iter().any(|text| text == "later"));
        assert!(gate.source_rows().iter().any(|text| text == "redacted"));
    }

    #[test]
    fn test_4_delete_during_pending_and_source_profile_deleted() {
        let mut gate = opened();
        let owner = oid(&owner());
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
            .export_kept("receiver")
            .expect("kept")
            .contains(&"gone".to_string()));
        let mut gate = opened();
        gate.put(&owner, "src").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.delete_source_profile().expect("src del");
        assert!(!gate.pending_open());
        assert!(gate.export_kept("receiver").expect("none").is_empty());
        assert!(gate
            .audits()
            .iter()
            .any(|row| row.state() == AUDIT_SOURCE_DELETED));
        assert_eq!(gate.source_rows(), vec!["src".to_string()]);
    }

    #[test]
    fn test_5_delete_purges_the_snapshot_and_leaves_source_rows() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.put(&owner, "source-row").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.choose(&owner, ShareChoice::Delete).expect("del");
        assert!(gate.export_kept("receiver").expect("none").is_empty());
        assert!(gate.indexes().is_empty());
        assert_eq!(gate.source_rows(), vec!["source-row".to_string()]);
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
        assert!(gate.receiver_write("receiver").is_err());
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
        gate.put(&owner, "fixed").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.change_scope("other-scope").expect("scope");
        gate.add_receiver("late", &other_owner()).expect("late");
        assert_eq!(
            gate.view_snapshot(&owner).expect("snap"),
            vec!["fixed".to_string()]
        );
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert!(gate.export_kept("late").expect("late").is_empty());
        assert_eq!(
            gate.export_kept("receiver").expect("recv"),
            vec!["fixed".to_string()]
        );
    }

    #[test]
    fn test_11_one_choice_and_one_receiver_delete_leaves_the_snapshot() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.approve("other", &other_owner()).expect("other");
        gate.put(&owner, "shared").expect("put");
        gate.turn_off(&owner).expect("off");
        assert_eq!(gate.confirm_lines().len(), 2);
        gate.delete_receiver("other").expect("one");
        assert!(gate.pending_open());
        gate.delete_receiver("receiver").expect("last");
        assert!(!gate.pending_open());
        assert_eq!(gate.source_rows(), vec!["shared".to_string()]);
    }

    #[test]
    fn test_12_esc_and_dialog_close_stay_pending() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.turn_off(&owner).expect("off");
        gate.esc().expect("esc");
        assert!(gate.pending_open());
        gate.dialog_close().expect("close");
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
        for path in ["export", "diff", "search", "embedding", "backup"] {
            assert_eq!(
                gate.non_owner_path(&other, path),
                Err(ShareDeny::NotOwner),
                "{path}"
            );
        }
        assert!(gate.non_owner_path(&owner, "export").is_ok());
    }

    #[test]
    fn test_15_kept_copy_survives_source_delete_and_cancel_shows_pending_writes() {
        let mut gate = opened();
        let owner = oid(&owner());
        gate.put(&owner, "kept").expect("put");
        gate.turn_off(&owner).expect("off");
        gate.put(&owner, "during").expect("during");
        gate.choose(&owner, ShareChoice::Keep).expect("keep");
        assert_eq!(
            gate.export_kept("receiver").expect("exp"),
            vec!["kept".to_string()]
        );
        assert_eq!(
            gate.kept_owner("receiver"),
            Some(oid(&recv_owner()).as_str())
        );
        gate.delete_row(&owner, 1).expect("src del");
        assert_eq!(
            gate.export_kept("receiver").expect("still"),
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
        let mut gate = ShareGate::unreadable();
        assert_eq!(
            gate.turn_off(&oid(&owner())),
            Err(ShareDeny::RulesUnreadable)
        );
        assert!(ShareGate::from_bytes(b"nope").is_err());
    }

    #[test]
    fn owner_id_is_32_hex_characters() {
        let id = owner_id_from_bytes(&owner());
        assert_eq!(id.len(), 32);
        assert!(id.chars().all(|ch| ch.is_ascii_hexdigit()));
    }
}
