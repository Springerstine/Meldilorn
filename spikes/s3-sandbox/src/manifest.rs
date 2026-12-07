// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One manifest for every sandbox tier.

use serde::Deserialize;

use crate::core::CoreDeny;

pub const FIXTURE_JSON: &str = include_str!("../fixtures/manifest.json");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRule {
    pub path: String,
    pub read: bool,
    pub write: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Network {
    None,
    Hosts(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub files: Vec<FileRule>,
    pub network: Network,
    pub shell: bool,
    pub secrets: Vec<String>,
    pub backends: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    files: Vec<FileFile>,
    network: NetworkSer,
    shell: bool,
    secrets: Vec<String>,
    backends: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FileFile {
    path: String,
    read: bool,
    write: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum NetworkSer {
    Name(String),
    Hosts(Vec<String>),
}

/// Normalize an absolute virtual path. `..` is a bad path.
pub fn normalize_path(path: &str) -> Result<String, CoreDeny> {
    if !path.starts_with('/') || path.contains('\0') || path.contains('\\') {
        return Err(CoreDeny::BadPath);
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(CoreDeny::BadPath);
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return Err(CoreDeny::BadPath);
    }
    Ok(format!("/{}", parts.join("/")))
}

pub fn load_manifest(text: &str) -> Result<Manifest, String> {
    let raw: ManifestFile = serde_json::from_str(text).map_err(|err| err.to_string())?;
    let mut files = Vec::new();
    for file in raw.files {
        let path = normalize_path(&file.path).map_err(|_| format!("bad path {}", file.path))?;
        if files.iter().any(|seen: &FileRule| seen.path == path) {
            return Err(format!("duplicate path {path}"));
        }
        files.push(FileRule {
            path,
            read: file.read,
            write: file.write,
        });
    }
    let network = match raw.network {
        NetworkSer::Name(name) if name == "none" => Network::None,
        NetworkSer::Name(name) => return Err(format!("bad network {name}")),
        NetworkSer::Hosts(hosts) => {
            if hosts.is_empty() {
                return Err("host list is empty".to_string());
            }
            Network::Hosts(hosts)
        }
    };
    for name in &raw.secrets {
        check_secret_name(name).map_err(|err| format!("bad secret name: {err:?}"))?;
    }
    if raw.backends.is_empty() {
        return Err("backends list is empty".to_string());
    }
    Ok(Manifest {
        files,
        network,
        shell: raw.shell,
        secrets: raw.secrets,
        backends: raw.backends,
    })
}

pub fn fixture_manifest() -> Manifest {
    load_manifest(FIXTURE_JSON).expect("built-in manifest")
}

/// A secret grant carries a name. It does not carry a secret value.
pub fn check_secret_name(name: &str) -> Result<(), CoreDeny> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return Err(CoreDeny::BadSecretName);
    }
    let [first, rest @ ..] = bytes else {
        return Err(CoreDeny::BadSecretName);
    };
    if !first.is_ascii_alphanumeric() {
        return Err(CoreDeny::BadSecretName);
    }
    if !rest
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(CoreDeny::BadSecretName);
    }
    Ok(())
}
