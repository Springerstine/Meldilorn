// SPDX-License-Identifier: Apache-2.0 OR MIT

//! B1 pins. This run obtained no Lean toolchain and no Mathlib commit.
//! Blank pins fail closed. The checker refuses a blank pin.

use std::fs::File;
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
}

/// One pin file may hold this many bytes.
const PIN_MAX: usize = 4096;

/// Load pins from the work folder. A missing or blank pin fails closed.
/// The env image digest must match the recorded `image-digest` file.
pub fn load_pins(root: &Path, image_digest: &str) -> Result<CheckPins, PinError> {
    let lean = read_trim(&root.join("lean-toolchain"))?;
    let mathlib = read_trim(&root.join("mathlib-commit"))?;
    let recorded = read_trim(&root.join("image-digest"))?;
    if lean.trim().is_empty()
        || mathlib.trim().is_empty()
        || image_digest.trim().is_empty()
        || recorded.trim().is_empty()
    {
        return Err(PinError::Blank);
    }
    if recorded != image_digest {
        return Err(PinError::DigestMismatch);
    }
    Ok(CheckPins {
        lean_toolchain: lean,
        mathlib_commit: mathlib,
        image_digest: image_digest.to_string(),
    })
}

fn read_trim(path: &Path) -> Result<String, PinError> {
    crate::fs_priv::refuse_symlink(path).map_err(|_| PinError::Missing)?;
    let mut file = File::open(path).map_err(|_| PinError::Missing)?;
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
        fs::write(dir.join("image-digest"), "\n").expect("digest");
        assert_eq!(load_pins(&dir, "sha256:00"), Err(PinError::Blank));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn env_digest_must_match_the_recorded_digest() {
        let dir =
            std::env::temp_dir().join(format!("meldi-math-pins-digest-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("lean-toolchain"), "leanprover/lean4:pinned\n").expect("lean");
        fs::write(dir.join("mathlib-commit"), "pinned\n").expect("mathlib");
        fs::write(dir.join("image-digest"), "sha256:aa\n").expect("digest");
        assert_eq!(load_pins(&dir, "sha256:bb"), Err(PinError::DigestMismatch));
        assert_eq!(load_pins(&dir, ""), Err(PinError::Blank));
        let pins = load_pins(&dir, "sha256:aa").expect("pins");
        assert_eq!(pins.image_digest, "sha256:aa");
        let _ = fs::remove_dir_all(&dir);
    }
}
