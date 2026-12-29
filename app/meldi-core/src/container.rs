// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container hold for one granted file.
//! No checked-fd handoff exists. This adapter emits no mount.
//! Podman and Docker spawn live in `meldi-sandbox`.
//! Scratch lives under one Meldilorn-owned root, per profile and module.
//! This file does not listen. It does not open a socket.
//! It does not implement crypto.

use std::fs;
use std::path::{Path, PathBuf};

use crate::hold::{HoldError, PathHoldPlan};
use crate::module_gate::ModuleStartPlan;
use crate::port::{ModuleStdioPipes, SandboxPort};

pub(crate) struct ContainerAdapter;

impl SandboxPort for ContainerAdapter {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        let _ = (plan, container_runtime_argv());
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, _plan: &ModuleStartPlan) -> Result<(), String> {
        Err("adapter missing".to_string())
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        Err("no stdio".to_string())
    }

    fn stop_module(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Build container runtime argv.
/// No handoff exists, so this function returns no argv and no mount.
/// This function does not stop a running adapter.
pub(crate) fn container_runtime_argv() -> Result<Vec<String>, HoldError> {
    Err(HoldError::NoHandoff)
}

/// One Meldilorn-owned scratch root. Each profile and module gets one directory.
pub fn module_scratch_root() -> Result<PathBuf, String> {
    let root = crate::stage::owner_data_dir().map_err(|_| "bad scratch".to_string())?;
    Ok(root.join("module-scratch"))
}

/// Create, check, and canonicalize one module scratch directory.
/// The returned path is the only path the adapter mounts.
pub fn prepare_module_scratch(profile_id: &str, module_id: &str) -> Result<String, String> {
    let root = module_scratch_root()?;
    fs::create_dir_all(&root).map_err(|_| "bad scratch".to_string())?;
    reject_symlink_parents(&root)?;
    let path = root.join(profile_id).join(module_id);
    prepare_scratch_path(&path)
}

pub fn prepare_scratch_path(path: &Path) -> Result<String, String> {
    let text = path.to_str().ok_or_else(|| "bad scratch".to_string())?;
    check_scratch_host(text)?;
    reject_symlink_parents(path)?;
    if path.exists() {
        let meta = fs::symlink_metadata(path).map_err(|_| "bad scratch".to_string())?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err("bad scratch".to_string());
        }
    } else {
        fs::create_dir_all(path).map_err(|_| "bad scratch".to_string())?;
    }
    reject_symlink_parents(path)?;
    let canon = fs::canonicalize(path).map_err(|_| "bad scratch".to_string())?;
    let canon_text = canon
        .to_str()
        .ok_or_else(|| "bad scratch".to_string())?
        .to_string();
    check_scratch_host(&canon_text)?;
    let root = module_scratch_root()?;
    fs::create_dir_all(&root).map_err(|_| "bad scratch".to_string())?;
    let root_canon = fs::canonicalize(&root).map_err(|_| "bad scratch".to_string())?;
    if !canon.starts_with(&root_canon) {
        return Err("bad scratch".to_string());
    }
    Ok(canon_text)
}

/// Recheck the stored canonical path just before mount. A swapped path fails closed.
pub fn confirm_scratch_mount(path: &str) -> Result<(), String> {
    check_scratch_host(path)?;
    let dir = Path::new(path);
    let meta = fs::symlink_metadata(dir).map_err(|_| "bad scratch".to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("bad scratch".to_string());
    }
    reject_symlink_parents(dir)?;
    let canon = fs::canonicalize(dir).map_err(|_| "bad scratch".to_string())?;
    let canon_text = canon.to_str().ok_or_else(|| "bad scratch".to_string())?;
    if canon_text != path {
        return Err("bad scratch".to_string());
    }
    Ok(())
}

fn reject_symlink_parents(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if !current.exists() {
            continue;
        }
        let meta = fs::symlink_metadata(&current).map_err(|_| "bad scratch".to_string())?;
        if meta.file_type().is_symlink() {
            return Err("bad scratch".to_string());
        }
    }
    Ok(())
}

pub fn check_scratch_host(path: &str) -> Result<(), String> {
    if path.is_empty() || !path.starts_with('/') || path.contains("..") {
        return Err("bad scratch".to_string());
    }
    if path.chars().any(|ch| {
        ch == '\0' || ch == ',' || ch == ':' || ch == '\\' || ch.is_whitespace() || ch.is_control()
    }) {
        return Err("bad scratch".to_string());
    }
    if forbidden_scratch(path) {
        return Err("bad scratch".to_string());
    }
    if under_owned_scratch(path)? {
        return Ok(());
    }
    if path == "/root"
        || path.starts_with("/root/")
        || path == "/home"
        || path.starts_with("/home/")
    {
        return Err("host home".to_string());
    }
    Err("bad scratch".to_string())
}

fn under_owned_scratch(path: &str) -> Result<bool, String> {
    let root = module_scratch_root()?;
    let root_text = root.to_str().ok_or_else(|| "bad scratch".to_string())?;
    if path == root_text || path.starts_with(&format!("{root_text}/")) {
        return Ok(true);
    }
    let root_canon = fs::canonicalize(&root).ok();
    let path_canon = fs::canonicalize(path).ok();
    Ok(matches!(
        (root_canon, path_canon),
        (Some(root_canon), Some(path_canon)) if path_canon.starts_with(&root_canon)
    ))
}

fn forbidden_scratch(path: &str) -> bool {
    path == "/"
        || path == "/etc"
        || path.starts_with("/etc/")
        || path == "/run"
        || path.starts_with("/run/")
        || path == "/proc"
        || path.starts_with("/proc/")
        || path == "/sys"
        || path.starts_with("/sys/")
        || path == "/var/run"
        || path.starts_with("/var/run/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_home_scratch_fails_closed() {
        assert_eq!(
            check_scratch_host("/home/owner").expect_err("home"),
            "host home"
        );
        assert_eq!(check_scratch_host("/root").expect_err("root"), "host home");
    }

    #[test]
    fn forbidden_scratch_paths_fail_closed() {
        for path in ["/", "/etc", "/run", "/proc", "/sys", "/var/run"] {
            assert_eq!(
                check_scratch_host(path).expect_err(path),
                "bad scratch",
                "{path}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_parent_fails_closed() {
        let root = module_scratch_root().expect("root");
        fs::create_dir_all(&root).expect("root dir");
        let parent = root.join("symlink-parent");
        let _ = fs::remove_dir_all(&parent);
        let target = root.join("symlink-target");
        fs::create_dir_all(&target).expect("target");
        std::os::unix::fs::symlink(&target, &parent).expect("symlink");
        let nested = parent.join("echo");
        assert_eq!(
            prepare_scratch_path(&nested).expect_err("symlink"),
            "bad scratch"
        );
        let _ = fs::remove_file(&parent);
        let _ = fs::remove_dir_all(&target);
    }

    #[test]
    fn apply_granted_path_still_emits_no_mount() {
        let path = crate::hold::plan_granted_path(
            crate::hold::SandboxTier::Container,
            "/granted/ok.txt",
            "/granted/ok.txt",
        )
        .expect("path");
        let mut adapter = ContainerAdapter;
        assert_eq!(
            adapter.apply_granted_path(&path).expect_err("handoff"),
            "no handoff"
        );
        assert_eq!(
            container_runtime_argv().expect_err("argv"),
            HoldError::NoHandoff
        );
    }
}
