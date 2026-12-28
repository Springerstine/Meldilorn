// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Module pins, profile export, and profile import.
//! This slice caps a payload at 65536 bytes. That cap is a slice limit.

use super::codec::{decode, encode, JsonValue};
use super::sha384::sha384_hex;
use super::{saved_profile_id_ok, Profile};
use crate::model::ModelRef;
use crate::safety::{AuditPort, AuditRow, Outcome};
use crate::share::{owner_id_from_bytes, parse_scope_name, sharing_text_ok};

pub const PAYLOAD_CAP: usize = 65_536;

/// One pinned module. The digest is SHA-384 in lowercase hex.
#[derive(Clone, PartialEq, Eq)]
pub struct ModulePin {
    id: String,
    version: String,
    digest: String,
}

impl ModulePin {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleError {
    BadName,
    BadPath,
    TooLarge,
    Codec,
    Secret,
    Unpinned,
    Mismatch,
    AuditFailed,
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::BadName => "the profile name is not allowed",
            Self::BadPath => "the profile path is not allowed",
            Self::TooLarge => "the profile payload is above the slice limit",
            Self::Codec => "the profile bytes are not strict JSON",
            Self::Secret => "the profile holds a secret value",
            Self::Unpinned => "the module is not pinned",
            Self::Mismatch => "the module pin does not match",
            Self::AuditFailed => "the profile audit row was not written",
        };
        formatter.write_str(text)
    }
}

/// Pin one module by id, version, and the SHA-384 digest of its bytes.
pub fn pin_module(id: &str, version: &str, bytes: &[u8]) -> Result<ModulePin, BundleError> {
    if bytes.len() > PAYLOAD_CAP {
        return Err(BundleError::TooLarge);
    }
    checked_id(id)?;
    checked_version(version)?;
    Ok(ModulePin {
        id: id.to_string(),
        version: version.to_string(),
        digest: sha384_hex(bytes),
    })
}

/// Fail closed when the module is missing or the digest does not match.
/// This slice rejects module bytes above 65536 bytes.
pub fn check_pin(
    pins: &[ModulePin],
    id: &str,
    version: &str,
    bytes: &[u8],
) -> Result<(), BundleError> {
    if bytes.len() > PAYLOAD_CAP {
        return Err(BundleError::TooLarge);
    }
    let Some(pin) = pins.iter().find(|pin| pin.id == id) else {
        return Err(BundleError::Unpinned);
    };
    if pin.version != version || pin.digest != sha384_hex(bytes) {
        return Err(BundleError::Mismatch);
    }
    Ok(())
}

/// Export the profile and its pins. Secret names may appear. Secret values may not.
pub fn export_profile(
    profile: &Profile,
    pins: &[ModulePin],
    secret_names: &[&str],
    secret_values: &[&str],
) -> Result<Vec<u8>, BundleError> {
    checked_profile(profile)?;
    for name in secret_names {
        if parse_scope_name(name).is_err() {
            return Err(BundleError::BadName);
        }
        if secret_values.contains(name) {
            return Err(BundleError::Secret);
        }
    }
    for pin in pins {
        checked_id(&pin.id)?;
        checked_version(&pin.version)?;
        if !is_sha384_hex(&pin.digest) {
            return Err(BundleError::Mismatch);
        }
    }
    let value = bundle_value(profile, pins, secret_names);
    let bytes = encode(&value);
    reject_secrets(&bytes, secret_values)?;
    if bytes.len() > PAYLOAD_CAP {
        return Err(BundleError::TooLarge);
    }
    Ok(bytes)
}

/// A checked import. The owner id on `profile` is the local owner id.
#[derive(Clone, PartialEq, Eq)]
pub struct ImportedProfile {
    pub profile: Profile,
    pub modules: Vec<ModulePin>,
    pub secret_names: Vec<String>,
}

/// Check a profile bundle. The owner id becomes the local 128-bit owner id.
/// This function writes no audit row.
pub fn check_imported_profile(
    bytes: &[u8],
    local_owner: &[u8; 16],
    secret_values: &[&str],
) -> Result<ImportedProfile, BundleError> {
    if bytes.len() > PAYLOAD_CAP {
        return Err(BundleError::TooLarge);
    }
    reject_secrets(bytes, secret_values)?;
    let value = decode(bytes).map_err(|_| BundleError::Codec)?;
    reject_secret_tree(&value, secret_values)?;
    let fields = value.object().map_err(|_| BundleError::Codec)?;
    let has_model = bundle_has_model(fields)?;
    let schema = required(fields, "schema_version")?
        .canonical_u64()
        .map_err(|_| BundleError::Codec)?;
    if schema != 0 {
        return Err(BundleError::Codec);
    }
    let profile_id = required(fields, "profile_id")?
        .string()
        .map_err(|_| BundleError::Codec)?;
    let name = required(fields, "name")?
        .string()
        .map_err(|_| BundleError::Codec)?;
    let owner = required(fields, "owner_id")?
        .string()
        .map_err(|_| BundleError::Codec)?;
    if crate::share::valid_owner_id(owner).is_err() {
        return Err(BundleError::BadName);
    }
    if !saved_profile_id_ok(profile_id) {
        return Err(BundleError::BadPath);
    }
    if sharing_text_ok(name).is_err() || name.is_empty() {
        return Err(BundleError::BadName);
    }
    let tools = string_list(required(fields, "tools")?)?;
    for tool in &tools {
        checked_tool(tool)?;
    }
    let modules = pin_list(required(fields, "modules")?)?;
    let secret_names = string_list(required(fields, "secret_names")?)?;
    for name in &secret_names {
        if parse_scope_name(name).is_err() {
            return Err(BundleError::BadName);
        }
    }
    let stored = if has_model {
        Some(read_bundle_model(required(fields, "model")?)?)
    } else {
        None
    };
    let local = owner_id_from_bytes(local_owner);
    let offline_only = read_bundle_offline_only(fields)?;
    let prompt = read_bundle_text(fields, "prompt")?;
    let persona = read_bundle_text(fields, "persona")?;
    if !crate::persona::text_ok(&prompt) || !crate::persona::text_ok(&persona) {
        return Err(BundleError::Codec);
    }
    let mut policy = read_bundle_policy(fields)?;
    policy.retain(|tool, rule| {
        *rule != crate::safety::Rule::Allow || tools.iter().any(|name| name == tool)
    });
    let (model, hosted) = match stored {
        Some(BundleModel::Local(model)) => (Some(model), None),
        Some(BundleModel::Hosted(hosted)) => (None, Some(hosted)),
        None => (None, None),
    };
    if hosted.is_some() && offline_only {
        return Err(BundleError::BadName);
    }
    let profile = Profile::new_with_model(profile_id, &local, name, tools, model)
        .map_err(|_| BundleError::BadName)?
        .with_offline_only(offline_only)
        .with_hosted_model(hosted)
        .map_err(|_| BundleError::BadName)?
        .with_prompt(&prompt)
        .with_persona(&persona)
        .with_policy(policy);
    Ok(ImportedProfile {
        profile,
        modules,
        secret_names,
    })
}

/// Import a profile. The owner id becomes the local 128-bit owner id.
/// One audit row is written after the checks pass.
pub fn import_profile(
    bytes: &[u8],
    local_owner: &[u8; 16],
    secret_values: &[&str],
    audit: &mut dyn AuditPort,
) -> Result<ImportedProfile, BundleError> {
    let imported = check_imported_profile(bytes, local_owner, secret_values)?;
    let row = AuditRow::profile_import(imported.profile.owner_id(), Outcome::Allow);
    audit.append(row).map_err(|_| BundleError::AuditFailed)?;
    Ok(imported)
}

fn bundle_value(profile: &Profile, pins: &[ModulePin], secret_names: &[&str]) -> JsonValue {
    let tools = profile
        .tools()
        .iter()
        .map(|tool| JsonValue::String(tool.clone()))
        .collect();
    let names = secret_names
        .iter()
        .map(|name| JsonValue::String((*name).to_string()))
        .collect();
    let modules = pins
        .iter()
        .map(|pin| {
            JsonValue::Object(vec![
                ("id".to_string(), JsonValue::String(pin.id.clone())),
                (
                    "version".to_string(),
                    JsonValue::String(pin.version.clone()),
                ),
                ("digest".to_string(), JsonValue::String(pin.digest.clone())),
            ])
        })
        .collect();
    let mut fields = vec![
        ("schema_version".to_string(), JsonValue::number_u64(0)),
        (
            "profile_id".to_string(),
            JsonValue::String(profile.id().to_string()),
        ),
        (
            "owner_id".to_string(),
            JsonValue::String(profile.owner_id().to_string()),
        ),
        (
            "name".to_string(),
            JsonValue::String(profile.name().to_string()),
        ),
        ("tools".to_string(), JsonValue::Array(tools)),
        ("secret_names".to_string(), JsonValue::Array(names)),
        ("modules".to_string(), JsonValue::Array(modules)),
        (
            "offline_only".to_string(),
            JsonValue::Bool(profile.offline_only()),
        ),
        (
            "prompt".to_string(),
            JsonValue::String(profile.prompt().to_string()),
        ),
        (
            "persona".to_string(),
            JsonValue::String(profile.persona().to_string()),
        ),
        (
            "policy".to_string(),
            JsonValue::Object(
                profile
                    .policy()
                    .iter()
                    .map(|(tool, rule)| {
                        (tool.clone(), JsonValue::String(rule.as_str().to_string()))
                    })
                    .collect(),
            ),
        ),
    ];
    if let Some(hosted) = profile.hosted_model() {
        fields.push(("model".to_string(), super::codec::hosted_model_json(hosted)));
    } else if let Some(model) = profile.model() {
        fields.push(("model".to_string(), super::codec::model_value(model)));
    }
    JsonValue::Object(fields)
}

fn bundle_has_model(fields: &[(String, JsonValue)]) -> Result<bool, BundleError> {
    let base = [
        "schema_version",
        "profile_id",
        "owner_id",
        "name",
        "tools",
        "secret_names",
        "modules",
    ];
    if keys_match(fields, &base) {
        return Ok(false);
    }
    let mut with_model = base.to_vec();
    with_model.push("model");
    if keys_match(fields, &with_model) {
        return Ok(true);
    }
    Err(BundleError::Codec)
}

fn keys_match(fields: &[(String, JsonValue)], base: &[&str]) -> bool {
    super::codec::keys_are_allowed(
        fields,
        base,
        &["offline_only", "prompt", "persona", "policy"],
    )
    .is_ok()
}

fn read_bundle_text(fields: &[(String, JsonValue)], key: &str) -> Result<String, BundleError> {
    match fields.iter().find(|(name, _)| name == key) {
        Some((_, value)) => value
            .string()
            .map(str::to_string)
            .map_err(|_| BundleError::Codec),
        None => Ok(String::new()),
    }
}

fn read_bundle_policy(
    fields: &[(String, JsonValue)],
) -> Result<std::collections::BTreeMap<String, crate::safety::Rule>, BundleError> {
    let Some((_, value)) = fields.iter().find(|(name, _)| name == "policy") else {
        return Ok(std::collections::BTreeMap::new());
    };
    let object = value.object().map_err(|_| BundleError::Codec)?;
    let mut policy = std::collections::BTreeMap::new();
    for (tool, rule_value) in object {
        if tool.is_empty() {
            return Err(BundleError::Codec);
        }
        let rule = crate::safety::Rule::parse(rule_value.string().map_err(|_| BundleError::Codec)?)
            .ok_or(BundleError::Codec)?;
        policy.insert(tool.clone(), rule);
    }
    Ok(policy)
}

fn read_bundle_offline_only(fields: &[(String, JsonValue)]) -> Result<bool, BundleError> {
    if fields.iter().all(|(key, _)| key != "offline_only") {
        return Ok(false);
    }
    required(fields, "offline_only")?
        .boolean()
        .map_err(|_| BundleError::Codec)
}

enum BundleModel {
    Local(ModelRef),
    Hosted(crate::hosted_profile::HostedModelRef),
}

fn read_bundle_model(value: &JsonValue) -> Result<BundleModel, BundleError> {
    let fields = value.object().map_err(|_| BundleError::Codec)?;
    let kind = fields
        .iter()
        .find(|(name, _)| name == "kind")
        .ok_or(BundleError::Codec)?
        .1
        .string()
        .map_err(|_| BundleError::Codec)?;
    if crate::hosted_profile::HostedKind::parse(kind).is_some() {
        return hosted_bundle_model(fields).map(BundleModel::Hosted);
    }
    match super::codec::model_from_fields(fields) {
        Ok(model) => Ok(BundleModel::Local(model)),
        Err(super::codec::ModelFieldError::BadName) => Err(BundleError::BadName),
        Err(super::codec::ModelFieldError::Codec) => Err(BundleError::Codec),
    }
}

fn hosted_bundle_model(
    fields: &[(String, JsonValue)],
) -> Result<crate::hosted_profile::HostedModelRef, BundleError> {
    super::codec::exact_keys(fields, &crate::hosted_profile::HOSTED_MODEL_KEYS)
        .map_err(|_| BundleError::Codec)?;
    let kind = required_text(fields, "kind")?;
    let name = required_text(fields, "name")?;
    let key_name = required_text(fields, "key_name")?;
    crate::hosted_profile::parse_hosted_model(&kind, &name, &key_name).ok_or(BundleError::BadName)
}

fn required_text(fields: &[(String, JsonValue)], key: &str) -> Result<String, BundleError> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .ok_or(BundleError::Codec)?
        .1
        .string()
        .map(str::to_string)
        .map_err(|_| BundleError::Codec)
}

fn checked_profile(profile: &Profile) -> Result<(), BundleError> {
    if !saved_profile_id_ok(profile.id()) {
        return Err(BundleError::BadPath);
    }
    if sharing_text_ok(profile.name()).is_err() {
        return Err(BundleError::BadName);
    }
    if crate::share::valid_owner_id(profile.owner_id()).is_err() {
        return Err(BundleError::BadName);
    }
    for tool in profile.tools() {
        checked_tool(tool)?;
    }
    if let Some(model) = profile.model() {
        if ModelRef::new(model.kind, &model.name).is_none() {
            return Err(BundleError::BadName);
        }
    }
    if let Some(hosted) = profile.hosted_model() {
        if crate::hosted_profile::HostedModelRef::new(
            hosted.kind,
            &hosted.name,
            hosted.key_name.as_str(),
        )
        .is_none()
        {
            return Err(BundleError::BadName);
        }
        if profile.offline_only() {
            return Err(BundleError::BadName);
        }
    }
    Ok(())
}

fn checked_tool(tool: &str) -> Result<(), BundleError> {
    if tool.is_empty() || sharing_text_ok(tool).is_err() {
        return Err(BundleError::BadName);
    }
    if tool.contains("..") || tool.contains('\\') || tool.starts_with('/') {
        return Err(BundleError::BadPath);
    }
    Ok(())
}

fn checked_id(id: &str) -> Result<(), BundleError> {
    if parse_scope_name(id).is_err() {
        Err(BundleError::BadName)
    } else {
        Ok(())
    }
}

fn checked_version(version: &str) -> Result<(), BundleError> {
    let mut parts = version.split('.');
    let mut seen = false;
    for part in parts.by_ref() {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(BundleError::BadName);
        }
        if part.len() > 1 && part.starts_with('0') {
            return Err(BundleError::BadName);
        }
        seen = true;
    }
    if seen {
        Ok(())
    } else {
        Err(BundleError::BadName)
    }
}

fn is_sha384_hex(text: &str) -> bool {
    text.len() == 96
        && text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn reject_secrets(bytes: &[u8], secret_values: &[&str]) -> Result<(), BundleError> {
    let text = std::str::from_utf8(bytes).map_err(|_| BundleError::Codec)?;
    secret_text(text, secret_values)
}

fn reject_secret_tree(value: &JsonValue, secret_values: &[&str]) -> Result<(), BundleError> {
    match value {
        JsonValue::String(text) => secret_text(text, secret_values),
        JsonValue::Array(items) => {
            for item in items {
                reject_secret_tree(item, secret_values)?;
            }
            Ok(())
        }
        JsonValue::Object(fields) => {
            for (_, item) in fields {
                reject_secret_tree(item, secret_values)?;
            }
            Ok(())
        }
        JsonValue::Null | JsonValue::Bool(_) | JsonValue::Number(_) => Ok(()),
    }
}

fn secret_text(text: &str, secret_values: &[&str]) -> Result<(), BundleError> {
    if text.contains("-----BEGIN") {
        return Err(BundleError::Secret);
    }
    for value in secret_values {
        if !value.is_empty() && text.contains(value) {
            return Err(BundleError::Secret);
        }
    }
    Ok(())
}

fn required<'a>(
    fields: &'a [(String, JsonValue)],
    key: &str,
) -> Result<&'a JsonValue, BundleError> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .ok_or(BundleError::Codec)
}

fn string_list(value: &JsonValue) -> Result<Vec<String>, BundleError> {
    let items = value.array().map_err(|_| BundleError::Codec)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(item.string().map_err(|_| BundleError::Codec)?.to_string());
    }
    Ok(out)
}

/// Empty lock `{}` means no pins. A pin lock is `{"pins":[...]}`.
pub(crate) fn encode_lock_pins(pins: &[ModulePin]) -> Vec<u8> {
    if pins.is_empty() {
        return encode(&JsonValue::Object(Vec::new()));
    }
    let items = pins
        .iter()
        .map(|pin| {
            JsonValue::Object(vec![
                ("digest".to_string(), JsonValue::String(pin.digest.clone())),
                ("id".to_string(), JsonValue::String(pin.id.clone())),
                (
                    "version".to_string(),
                    JsonValue::String(pin.version.clone()),
                ),
            ])
        })
        .collect();
    encode(&JsonValue::Object(vec![(
        "pins".to_string(),
        JsonValue::Array(items),
    )]))
}

pub(crate) fn decode_lock_pins(bytes: &[u8]) -> Result<Vec<ModulePin>, BundleError> {
    let value = decode(bytes).map_err(|_| BundleError::Codec)?;
    let fields = value.object().map_err(|_| BundleError::Codec)?;
    if fields.is_empty() {
        return Ok(Vec::new());
    }
    super::codec::exact_keys(fields, &["pins"]).map_err(|_| BundleError::Codec)?;
    pin_list(required(fields, "pins")?)
}

fn pin_list(value: &JsonValue) -> Result<Vec<ModulePin>, BundleError> {
    let items = value.array().map_err(|_| BundleError::Codec)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let fields = item.object().map_err(|_| BundleError::Codec)?;
        super::codec::exact_keys(fields, &["id", "version", "digest"])
            .map_err(|_| BundleError::Codec)?;
        let id = required(fields, "id")?
            .string()
            .map_err(|_| BundleError::Codec)?;
        let version = required(fields, "version")?
            .string()
            .map_err(|_| BundleError::Codec)?;
        let digest = required(fields, "digest")?
            .string()
            .map_err(|_| BundleError::Codec)?;
        checked_id(id)?;
        checked_version(version)?;
        if !is_sha384_hex(digest) {
            return Err(BundleError::Mismatch);
        }
        if out.iter().any(|pin: &ModulePin| pin.id == id) {
            return Err(BundleError::Codec);
        }
        out.push(ModulePin {
            id: id.to_string(),
            version: version.to_string(),
            digest: digest.to_string(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{
        check_imported_profile, check_pin, export_profile, import_profile, pin_module, BundleError,
    };
    use crate::model::{LocalKind, LoopDepth, ModelRef};
    use crate::profile::Profile;
    use crate::safety::{AuditError, AuditPort, AuditRow};
    use crate::share::owner_id_from_bytes;

    struct Rec(Vec<String>);

    impl AuditPort for Rec {
        fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
            self.0.push(row.action().to_string());
            Ok(())
        }
    }

    fn owner() -> [u8; 16] {
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    }

    #[test]
    fn a_pin_matches_the_bytes_and_rejects_a_change() {
        let pin = pin_module("search", "1.2.3", b"module-bytes").expect("pin");
        assert_eq!(pin.digest().len(), 96);
        check_pin(
            std::slice::from_ref(&pin),
            "search",
            "1.2.3",
            b"module-bytes",
        )
        .expect("match");
        assert_eq!(
            check_pin(
                std::slice::from_ref(&pin),
                "other",
                "1.2.3",
                b"module-bytes"
            ),
            Err(BundleError::Unpinned)
        );
        assert_eq!(
            check_pin(
                std::slice::from_ref(&pin),
                "search",
                "1.2.3",
                b"other-bytes"
            ),
            Err(BundleError::Mismatch)
        );
        let big = vec![0u8; 65_537];
        assert_eq!(
            check_pin(std::slice::from_ref(&pin), "search", "1.2.3", &big),
            Err(BundleError::TooLarge)
        );
    }

    #[test]
    fn import_rewrites_the_owner_and_rejects_a_secret_value() {
        let local = owner_id_from_bytes(&owner());
        let profile =
            Profile::new("home", &local, "Home", vec!["search".to_string()]).expect("profile");
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        let bytes =
            export_profile(&profile, &[pin], &["api_token"], &["raw-secret"]).expect("export");
        let text = std::str::from_utf8(&bytes).expect("utf8");
        assert!(text.contains("api_token"));
        assert!(!text.contains("raw-secret"));
        assert!(export_profile(&profile, &[], &[], &["Home"]).is_err());
        let other = [9u8; 16];
        let mut audit = Rec(Vec::new());
        let loaded = import_profile(&bytes, &other, &["raw-secret"], &mut audit).expect("import");
        assert_eq!(loaded.profile.owner_id(), &owner_id_from_bytes(&other));
        assert_ne!(loaded.profile.owner_id(), profile.owner_id());
        assert_eq!(loaded.secret_names, vec!["api_token".to_string()]);
        assert_eq!(loaded.modules.len(), 1);
        assert_eq!(audit.0, vec!["profile-import".to_string()]);
        let escaped = text.replace("Home", "\\u0048ome");
        assert!(import_profile(escaped.as_bytes(), &other, &["Home"], &mut audit).is_err());
        let mut dirty = bytes.clone();
        dirty.extend_from_slice(b"-----BEGIN");
        assert!(import_profile(&dirty, &other, &[], &mut audit).is_err());
        let extra = text.replace("\"modules\"", "\"extra\":1,\"modules\"");
        assert!(import_profile(extra.as_bytes(), &other, &[], &mut audit).is_err());
        let model = ModelRef::new(LocalKind::Ollama, "llama3").expect("name");
        let with_model = Profile::new_with_model(
            "home",
            &local,
            "Home",
            vec!["search".to_string()],
            Some(model.clone()),
        )
        .expect("profile");
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        let exported =
            export_profile(&with_model, &[pin], &["api_token"], &["raw-secret"]).expect("export");
        let loaded =
            import_profile(&exported, &other, &["raw-secret"], &mut audit).expect("import");
        assert_eq!(loaded.profile.model(), Some(&model));
        let bad = std::str::from_utf8(&exported)
            .expect("utf8")
            .replace("llama3", "a..b");
        assert!(import_profile(bad.as_bytes(), &other, &[], &mut audit).is_err());
        assert!(!std::str::from_utf8(&exported)
            .expect("utf8")
            .contains("local-model.json"));
    }

    #[test]
    fn bundle_loop_depth_round_trips_and_rejects_bad_values() {
        let local = owner_id_from_bytes(&owner());
        let other = [9u8; 16];
        let mut audit = Rec(Vec::new());
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        let digest = pin.digest().to_string();
        let plain = ModelRef::new(LocalKind::Ollama, "llama3").expect("name");
        let profile = Profile::new_with_model(
            "home",
            &local,
            "Home",
            vec!["search".to_string()],
            Some(plain.clone()),
        )
        .expect("profile");
        let exported =
            export_profile(&profile, &[pin], &["api_token"], &["raw-secret"]).expect("export");
        let text = std::str::from_utf8(&exported).expect("utf8");
        assert!(!text.contains("loop_depth"));
        assert!(!text.contains("local-model.json"));
        let loaded = import_profile(&exported, &other, &["raw-secret"], &mut audit).expect("old");
        assert_eq!(loaded.profile.model(), Some(&plain));
        let depth = LoopDepth::new(4).expect("depth");
        let deep = plain.clone().with_loop_depth(Some(depth));
        let with_depth = Profile::new_with_model(
            "home",
            &local,
            "Home",
            vec!["search".to_string()],
            Some(deep.clone()),
        )
        .expect("profile");
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        assert_eq!(pin.digest(), digest);
        let exported =
            export_profile(&with_depth, &[pin], &["api_token"], &["raw-secret"]).expect("export");
        let text = std::str::from_utf8(&exported).expect("utf8");
        assert!(text.contains("\"loop_depth\":4"));
        let loaded = import_profile(&exported, &other, &["raw-secret"], &mut audit).expect("round");
        assert_eq!(loaded.profile.model(), Some(&deep));
        let old = text.replace(",\"loop_depth\":4", "");
        let loaded =
            import_profile(old.as_bytes(), &other, &["raw-secret"], &mut audit).expect("omit");
        assert_eq!(loaded.profile.model(), Some(&plain));
        let model = r#"{"kind":"ollama","loop_depth":4,"name":"llama3"}"#;
        for bad in [
            r#"{"kind":"ollama","loop_depth":0,"name":"llama3"}"#,
            r#"{"kind":"ollama","loop_depth":9,"name":"llama3"}"#,
            r#"{"kind":"ollama","loop_depth":"4","name":"llama3"}"#,
            r#"{"kind":"ollama","loop_depth":4.0,"name":"llama3"}"#,
            r#"{"kind":"ollama","name":"llama3","extra":1}"#,
        ] {
            let replaced = text.replace(model, bad);
            assert!(
                import_profile(replaced.as_bytes(), &other, &["raw-secret"], &mut audit).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn bundle_rejects_a_duplicate_loop_depth_key() {
        let local = owner_id_from_bytes(&owner());
        let other = [9u8; 16];
        let mut audit = Rec(Vec::new());
        let depth = LoopDepth::new(4).expect("depth");
        let model = ModelRef::new(LocalKind::Ollama, "llama3")
            .expect("name")
            .with_loop_depth(Some(depth));
        let profile = Profile::new_with_model(
            "home",
            &local,
            "Home",
            vec!["search".to_string()],
            Some(model),
        )
        .expect("profile");
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        let exported = export_profile(&profile, &[pin], &[], &[]).expect("export");
        let text = std::str::from_utf8(&exported).expect("utf8");
        let dup = text.replace("\"loop_depth\":4", "\"loop_depth\":4,\"loop_depth\":1");
        assert_ne!(dup, text);
        assert!(import_profile(dup.as_bytes(), &other, &[], &mut audit).is_err());
        assert!(!text.contains("local-model.json"));
    }

    #[test]
    fn export_then_import_keeps_the_pin_digest() {
        let local = owner_id_from_bytes(&owner());
        let other = [9u8; 16];
        let mut audit = Rec(Vec::new());
        let profile = Profile::new_with_model(
            "home",
            &local,
            "Home",
            vec!["search".to_string()],
            Some(ModelRef::new(LocalKind::Ollama, "llama3").expect("model")),
        )
        .expect("profile");
        let pin = pin_module("search", "1", b"bytes").expect("pin");
        let digest = pin.digest().to_string();
        let exported =
            export_profile(&profile, std::slice::from_ref(&pin), &[], &[]).expect("export");
        let loaded = import_profile(&exported, &other, &[], &mut audit).expect("import");
        assert_eq!(loaded.modules.len(), 1);
        assert_eq!(loaded.modules[0].digest(), digest);
        check_pin(&loaded.modules, "search", "1", b"bytes").expect("digest check");
        assert!(check_pin(&loaded.modules, "search", "1", b"changed").is_err());
    }

    fn json_escape(id: &str) -> String {
        let mut out = String::new();
        for ch in id.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out
    }

    #[test]
    fn bundle_ids_keep_page_names_and_refuse_unsafe_ids() {
        let local = owner_id_from_bytes(&owner());
        for id in ["Home", "My profile"] {
            let profile =
                Profile::new(id, &local, "Home", vec!["search".to_string()]).expect("profile");
            let bytes = export_profile(&profile, &[], &[], &[]).expect("export");
            let mut audit = Rec(Vec::new());
            let loaded = import_profile(&bytes, &owner(), &[], &mut audit).expect("import");
            assert_eq!(loaded.profile.id(), id);
        }
        let home = Profile::new("home", &local, "Home", vec!["search".to_string()]).expect("home");
        let text =
            String::from_utf8(export_profile(&home, &[], &[], &[]).expect("export")).expect("utf8");
        let long = "a".repeat(65);
        let bad = [
            "ho\nme",
            "ho\u{0001}me",
            "ho\u{202e}me",
            "ho\u{200b}me",
            long.as_str(),
            "ho\\me",
            "ho:me",
            "ho/me",
            ".home",
        ];
        for id in bad {
            let dirty = text.replace(
                "\"profile_id\":\"home\"",
                &format!("\"profile_id\":\"{}\"", json_escape(id)),
            );
            assert_ne!(dirty, text);
            let mut audit = Rec(Vec::new());
            match import_profile(dirty.as_bytes(), &owner(), &[], &mut audit) {
                Err(err) => {
                    assert_eq!(err, BundleError::BadPath);
                    assert!(!err.to_string().contains(id));
                }
                Ok(_) => panic!("bad id"),
            }
            assert!(audit.0.is_empty());
            if let Ok(profile) = Profile::new(id, &local, "Home", vec!["search".to_string()]) {
                assert!(export_profile(&profile, &[], &[], &[]).is_err());
            }
        }
    }

    #[test]
    fn bundle_offline_only_round_trips_and_old_text_loads_as_false() {
        let local = owner_id_from_bytes(&owner());
        let other = [9u8; 16];
        let mut audit = Rec(Vec::new());
        let profile = Profile::new("home", &local, "Home", vec!["search".to_string()])
            .expect("profile")
            .with_offline_only(true);
        let bytes = export_profile(&profile, &[], &[], &[]).expect("export");
        let text = std::str::from_utf8(&bytes).expect("utf8");
        assert!(text.contains("\"offline_only\":true"));
        let loaded = import_profile(&bytes, &other, &[], &mut audit).expect("import");
        assert!(loaded.profile.offline_only());
        let old = br#"{"schema_version":0,"profile_id":"home","owner_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Home","tools":["search"],"secret_names":[],"modules":[]}"#;
        let old_loaded = check_imported_profile(old, &other, &[]).expect("old");
        assert!(!old_loaded.profile.offline_only());
        assert_eq!(old_loaded.profile.prompt(), "");
        assert_eq!(old_loaded.profile.persona(), "");
        assert!(old_loaded.profile.policy().is_empty());
        let bad = text.replace("\"offline_only\":true", "\"offline_only\":\"true\"");
        assert!(check_imported_profile(bad.as_bytes(), &other, &[]).is_err());
    }

    #[test]
    fn bundle_prompt_persona_and_policy_round_trip() {
        let local = owner_id_from_bytes(&owner());
        let other = [9u8; 16];
        let mut policy = std::collections::BTreeMap::new();
        policy.insert("search".to_string(), crate::safety::Rule::Deny);
        let profile = Profile::new("home", &local, "Home", vec!["search".to_string()])
            .expect("profile")
            .with_prompt("Ask first.")
            .with_persona("Careful.")
            .with_policy(policy);
        let bytes = export_profile(&profile, &[], &[], &[]).expect("export");
        let mut audit = Rec(Vec::new());
        let loaded = import_profile(&bytes, &other, &[], &mut audit).expect("import");
        assert_eq!(loaded.profile.prompt(), "Ask first.");
        assert_eq!(loaded.profile.persona(), "Careful.");
        assert_eq!(
            loaded.profile.policy().get("search"),
            Some(&crate::safety::Rule::Deny)
        );
    }

    #[test]
    fn import_strips_an_undeclared_allow_key() {
        let other = [9u8; 16];
        let raw = br#"{"schema_version":0,"profile_id":"home","owner_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Home","tools":["read_note"],"secret_names":[],"modules":[],"policy":{"list_notes":"allow","read_note":"deny"}}"#;
        let loaded = check_imported_profile(raw, &other, &[]).expect("import");
        assert_eq!(loaded.profile.policy().get("list_notes"), None);
        assert_eq!(
            loaded.profile.policy().get("read_note"),
            Some(&crate::safety::Rule::Deny)
        );
        assert_eq!(
            loaded.profile.loop_rule("list_notes"),
            crate::safety::Rule::Deny
        );
    }

    #[test]
    fn a_hosted_bundle_round_trips_the_key_name_only() {
        let local = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let other = [9u8; 16];
        let hosted = crate::hosted_profile::parse_hosted_model("openai", "gpt-test", "openai/home")
            .expect("hosted");
        let profile = Profile::new("home", local, "Home", vec!["read_note".to_string()])
            .expect("profile")
            .with_hosted_model(Some(hosted.clone()))
            .expect("hosted");
        let exported = export_profile(&profile, &[], &[], &[]).expect("export");
        let text = std::str::from_utf8(&exported).expect("utf8");
        assert!(text.contains("\"key_name\":\"openai/home\""));
        assert!(!text.contains("api_key"));
        let loaded = check_imported_profile(&exported, &other, &[]).expect("import");
        assert_eq!(loaded.profile.hosted_model(), Some(&hosted));
        assert!(loaded.profile.hosted_ready());
        let offline = br#"{"schema_version":0,"profile_id":"home","owner_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Home","tools":["read_note"],"secret_names":[],"modules":[],"model":{"kind":"openai","name":"gpt-test","key_name":"openai/home"},"offline_only":true}"#;
        assert!(check_imported_profile(offline, &other, &[]).is_err());
        let bedrock = br#"{"schema_version":0,"profile_id":"home","owner_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Home","tools":["read_note"],"secret_names":[],"modules":[],"model":{"kind":"bedrock","name":"bedrock-test","key_name":"openai/home"}}"#;
        assert!(check_imported_profile(bedrock, &other, &[]).is_err());
    }
}
