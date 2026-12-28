// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local model URL. Profile import does not write this file.
//! The file is `<owner_dir>/config/local-model.json`.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::private_file;

const FILE_NAME: &str = "local-model.json";
const CONFIG_CAP: usize = 8 * 1024;

/// Default ports the owner allows.
pub const DEFAULT_PORTS: [u16; 2] = [11434, 8080];

/// One checked loopback URL. The scheme is http. The host is 127.0.0.1.
#[derive(Clone, PartialEq, Eq)]
pub struct LocalEndpointConfig {
    url: String,
    port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointError {
    Io,
    Url,
}

impl LocalEndpointConfig {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn path(owner_dir: &Path) -> PathBuf {
        owner_dir.join("config").join(FILE_NAME)
    }

    /// Read the owner file. This function does not create a profile.
    pub fn open(owner_dir: &Path) -> Result<Self, EndpointError> {
        let path = Self::path(owner_dir);
        let parent = path.parent().ok_or(EndpointError::Io)?;
        private_file::ensure_private_dir(parent).map_err(|_| EndpointError::Io)?;
        let text = read_capped(&path)?;
        let url = parse_file(&text).ok_or(EndpointError::Url)?;
        Self::parse(&url, &DEFAULT_PORTS)
    }

    /// Read with a caller port list. Product code uses `open`.
    /// A test may pass one ephemeral port. The default list stays 11434 and 8080.
    #[cfg(test)]
    pub(crate) fn open_with_ports(owner_dir: &Path, ports: &[u16]) -> Result<Self, EndpointError> {
        let path = Self::path(owner_dir);
        let parent = path.parent().ok_or(EndpointError::Io)?;
        private_file::ensure_private_dir(parent).map_err(|_| EndpointError::Io)?;
        let text = read_capped(&path)?;
        let url = parse_file(&text).ok_or(EndpointError::Url)?;
        Self::parse(&url, ports)
    }

    /// Write the owner file. Profile import does not call this function.
    pub fn write(owner_dir: &Path, url: &str) -> Result<Self, EndpointError> {
        Self::write_with_ports(owner_dir, url, &DEFAULT_PORTS)
    }

    /// Write with a caller port list. Product code uses `write`.
    pub(crate) fn write_with_ports(
        owner_dir: &Path,
        url: &str,
        ports: &[u16],
    ) -> Result<Self, EndpointError> {
        let checked = Self::parse(url, ports)?;
        let path = Self::path(owner_dir);
        let parent = path.parent().ok_or(EndpointError::Io)?;
        private_file::ensure_private_dir(parent).map_err(|_| EndpointError::Io)?;
        if path.exists() {
            return Err(EndpointError::Io);
        }
        let body = format!("{{\"url\":\"{}\"}}", checked.url);
        private_file::write_new_private(&path, body.as_bytes()).map_err(|_| EndpointError::Io)?;
        Ok(checked)
    }

    /// Write or replace the owner file. The parse rule stays the same.
    pub fn rewrite(owner_dir: &Path, url: &str) -> Result<Self, EndpointError> {
        Self::rewrite_with_ports(owner_dir, url, &DEFAULT_PORTS)
    }

    pub(crate) fn rewrite_with_ports(
        owner_dir: &Path,
        url: &str,
        ports: &[u16],
    ) -> Result<Self, EndpointError> {
        let checked = Self::parse(url, ports)?;
        let path = Self::path(owner_dir);
        let parent = path.parent().ok_or(EndpointError::Io)?;
        private_file::ensure_private_dir(parent).map_err(|_| EndpointError::Io)?;
        let body = format!("{{\"url\":\"{}\"}}", checked.url);
        private_file::replace_private(&path, body.as_bytes()).map_err(|_| EndpointError::Io)?;
        Ok(checked)
    }

    pub fn parse(url: &str, ports: &[u16]) -> Result<Self, EndpointError> {
        let Some(rest) = url.strip_prefix("http://127.0.0.1:") else {
            return Err(EndpointError::Url);
        };
        if rest.contains('@') || rest.contains('?') || rest.contains('#') || rest.contains('\\') {
            return Err(EndpointError::Url);
        }
        let (port_text, path) = match rest.split_once('/') {
            Some((port, path)) => (port, path),
            None => (rest, ""),
        };
        if !path.is_empty() {
            return Err(EndpointError::Url);
        }
        if port_text.is_empty()
            || !port_text.bytes().all(|byte| byte.is_ascii_digit())
            || (port_text.len() > 1 && port_text.starts_with('0'))
        {
            return Err(EndpointError::Url);
        }
        let port: u16 = port_text.parse().map_err(|_| EndpointError::Url)?;
        if !(1024..=65535).contains(&port) || !ports.contains(&port) {
            return Err(EndpointError::Url);
        }
        let stored = if url.ends_with('/') {
            url.to_string()
        } else {
            format!("{url}/")
        };
        Ok(Self { url: stored, port })
    }
}

fn read_capped(path: &Path) -> Result<String, EndpointError> {
    let mut file = private_file::open_private_read(path).map_err(|_| EndpointError::Io)?;
    let mut buf = [0u8; CONFIG_CAP + 1];
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(EndpointError::Io),
        }
    }
    if filled > CONFIG_CAP {
        return Err(EndpointError::Io);
    }
    let text = std::str::from_utf8(&buf[..filled]).map_err(|_| EndpointError::Url)?;
    Ok(text.to_string())
}

fn parse_file(text: &str) -> Option<String> {
    let rest = text.strip_prefix("{\"url\":\"")?;
    let (url, tail) = rest.split_once("\"}")?;
    if !tail.is_empty() || url.contains('"') || url.contains('\\') {
        return None;
    }
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::{LocalEndpointConfig, DEFAULT_PORTS};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch() -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-endpoint-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("dir");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    #[test]
    fn a_loopback_url_is_stored_and_a_bad_url_is_rejected() {
        let root = scratch();
        let saved = LocalEndpointConfig::write(&root, "http://127.0.0.1:11434").expect("write");
        assert_eq!(saved.url(), "http://127.0.0.1:11434/");
        let loaded = LocalEndpointConfig::open(&root).expect("open");
        assert_eq!(loaded.port(), 11434);
        assert!(LocalEndpointConfig::parse("http://10.0.0.1:11434/", &DEFAULT_PORTS).is_err());
        assert!(LocalEndpointConfig::parse("https://127.0.0.1:11434/", &DEFAULT_PORTS).is_err());
        assert!(LocalEndpointConfig::parse("http://127.0.0.1:9/", &DEFAULT_PORTS).is_err());
        assert!(LocalEndpointConfig::parse("http://127.0.0.1:8081/", &DEFAULT_PORTS).is_err());
        assert!(LocalEndpointConfig::parse("http://127.0.0.1:11434/api", &DEFAULT_PORTS).is_err());
        assert!(LocalEndpointConfig::write(&root, "http://127.0.0.1:11434").is_err());
        let rewritten =
            LocalEndpointConfig::rewrite(&root, "http://127.0.0.1:8080").expect("rewrite");
        assert_eq!(rewritten.port(), 8080);
        assert_eq!(
            LocalEndpointConfig::open(&root).expect("open").url(),
            "http://127.0.0.1:8080/"
        );
        assert!(LocalEndpointConfig::rewrite(&root, "http://127.0.0.1:9/").is_err());
        assert!(LocalEndpointConfig::rewrite(&root, "https://127.0.0.1:11434/").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_symlink_and_a_wide_file_are_rejected() {
        let root = scratch();
        let path = LocalEndpointConfig::path(&root);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("config");
        let mut perms = std::fs::metadata(path.parent().expect("parent"))
            .expect("meta")
            .permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(path.parent().expect("parent"), perms).expect("dir");
        std::os::unix::fs::symlink("elsewhere", &path).expect("link");
        assert!(LocalEndpointConfig::open(&root).is_err());
        std::fs::remove_file(&path).expect("unlink");
        LocalEndpointConfig::write(&root, "http://127.0.0.1:8080/").expect("write");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o644);
        std::fs::set_permissions(&path, perms).expect("chmod");
        assert!(LocalEndpointConfig::open(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn profile_import_does_not_write_the_endpoint_file() {
        let root = scratch();
        let local = [1u8; 16];
        let owner = meldi_core::owner_id_from_bytes(&local);
        let profile = meldi_core::Profile::new("home", &owner, "Home", vec!["search".to_string()])
            .expect("profile");
        let bytes = meldi_core::export_profile(&profile, &[], &[], &[]).expect("export");
        struct Rec;
        impl meldi_core::AuditPort for Rec {
            fn append(&mut self, _row: meldi_core::AuditRow) -> Result<(), meldi_core::AuditError> {
                Ok(())
            }
        }
        meldi_core::import_profile(&bytes, &[2u8; 16], &[], &mut Rec).expect("import");
        assert!(!LocalEndpointConfig::path(&root).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_long_config_file_is_rejected() {
        let root = scratch();
        LocalEndpointConfig::write(&root, "http://127.0.0.1:11434/").expect("write");
        let path = LocalEndpointConfig::path(&root);
        let mut big = std::fs::read(&path).expect("read");
        big.extend(std::iter::repeat_n(b' ', 9000));
        std::fs::write(&path, big).expect("grow");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&path, perms).expect("mode");
        assert!(LocalEndpointConfig::open(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_test_may_pass_one_ephemeral_port() {
        let root = scratch();
        let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = probe.local_addr().expect("addr").port();
        let url = format!("http://127.0.0.1:{port}");
        let saved = LocalEndpointConfig::write_with_ports(&root, &url, &[port]).expect("write");
        assert_eq!(saved.port(), port);
        let loaded = LocalEndpointConfig::open_with_ports(&root, &[port]).expect("open");
        assert_eq!(loaded.url(), saved.url());
        assert!(LocalEndpointConfig::open(&root).is_err());
        drop(probe);
        let _ = std::fs::remove_dir_all(&root);
    }
}
