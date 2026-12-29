// SPDX-License-Identifier: Apache-2.0 OR MIT

//! B1 pins. This run obtained no Lean toolchain and no Mathlib commit.
//! Blank pins fail closed. The checker refuses a blank pin.

use std::fs;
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
}

/// Load pins from the work folder. A missing or blank pin fails closed.
pub fn load_pins(root: &Path, image_digest: &str) -> Result<CheckPins, PinError> {
    let lean = read_trim(&root.join("lean-toolchain"))?;
    let mathlib = read_trim(&root.join("mathlib-commit"))?;
    if lean.is_empty() || mathlib.is_empty() || image_digest.is_empty() {
        return Err(PinError::Blank);
    }
    Ok(CheckPins {
        lean_toolchain: lean,
        mathlib_commit: mathlib,
        image_digest: image_digest.to_string(),
    })
}

fn read_trim(path: &Path) -> Result<String, PinError> {
    let text = fs::read_to_string(path).map_err(|_| PinError::Missing)?;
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
        let _ = fs::remove_dir_all(&dir);
    }
}
