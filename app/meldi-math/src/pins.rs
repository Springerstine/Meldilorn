// SPDX-License-Identifier: Apache-2.0 OR MIT

//! B1 pins. This run obtained no Lean toolchain and no Mathlib commit.
//! Blank pins fail closed. The checker refuses a blank pin.

use std::io::Read;
use std::path::Path;

use meldi_core::CheckPins;

/// Marker written when no Lean pin was obtained.
pub const LEAN_TOOLCHAIN_UNOBTAINED: &str = "";

/// Marker written when no Mathlib commit was obtained.
pub const MATHLIB_COMMIT_UNOBTAINED: &str = "";

/// Why a pin file cannot arm a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinError {
    Missing,
    Blank,
    DigestMismatch,
    Malformed,
}

/// One pin file may hold this many bytes.
const PIN_MAX: usize = 4096;

/// Load pins from the work folder. A missing or blank pin fails closed.
/// The image digest is the digest the host started. A work-folder file is not trusted.
pub fn load_pins(root: &Path, image_digest: &str) -> Result<CheckPins, PinError> {
    let lean = read_trim(&root.join("lean-toolchain"))?;
    let mathlib = read_trim(&root.join("mathlib-commit"))?;
    if lean.trim().is_empty() || mathlib.trim().is_empty() || image_digest.trim().is_empty() {
        return Err(PinError::Blank);
    }
    if pin_malformed(&lean) || pin_malformed(&mathlib) || !image_digest_ok(image_digest) {
        return Err(PinError::Malformed);
    }
    Ok(CheckPins {
        lean_toolchain: lean,
        mathlib_commit: mathlib,
        image_digest: image_digest.to_string(),
    })
}

fn pin_malformed(value: &str) -> bool {
    value
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
}

fn image_digest_ok(digest: &str) -> bool {
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn read_trim(path: &Path) -> Result<String, PinError> {
    let mut file = crate::fs_priv::open_read(path).map_err(|_| PinError::Missing)?;
    let mut buf = Vec::new();
    let mut chunk = [0_u8; 512];
    loop {
        let n = file.read(&mut chunk).map_err(|_| PinError::Missing)?;
        if n == 0 {
            break;
        }
        if buf.len().saturating_add(n) > PIN_MAX {
            return Err(PinError::Blank);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8(buf).map_err(|_| PinError::Missing)?;
    Ok(text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn blank_pins_fail_closed() {
        let dir = std::env::temp_dir().join(format!("meldi-math-pins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("lean-toolchain"), "\n").expect("lean");
        fs::write(dir.join("mathlib-commit"), "\n").expect("mathlib");
        assert_eq!(load_pins(&dir, "sha256:00"), Err(PinError::Blank));
        fs::write(dir.join("lean-toolchain"), "leanprover/lean4:pinned\n").expect("lean");
        fs::write(dir.join("mathlib-commit"), "pinned\n").expect("mathlib");
        assert_eq!(load_pins(&dir, "sha256:aa"), Err(PinError::Malformed));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_started_digest_is_the_pin() {
        let dir =
            std::env::temp_dir().join(format!("meldi-math-pins-digest-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("lean-toolchain"), "leanprover/lean4:pinned\n").expect("lean");
        fs::write(dir.join("mathlib-commit"), "pinned\n").expect("mathlib");
        fs::write(dir.join("image-digest"), "sha256:spoof\n").expect("digest");
        assert_eq!(load_pins(&dir, ""), Err(PinError::Blank));
        let digest = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let pins = load_pins(&dir, digest).expect("pins");
        assert_eq!(pins.image_digest, digest);
        let _ = fs::remove_dir_all(&dir);
    }
}
