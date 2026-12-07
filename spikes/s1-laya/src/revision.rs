// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The runner accepts one revision id and one weight hash. A shorter prefix is not enough.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

/// Short pin from the spike request. The runner does not accept this prefix alone.
pub const PIN_PREFIX: &str = "ad9acb97";
pub const PIN_FULL: &str = "ad9acb9735027bc4eabc1dfb2a15d58bfec0c772";
/// SHA-256 of `model.safetensors` at that revision. Measured on the fetched file.
pub const WEIGHT_SHA256: &str = "891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c";

pub fn check_revision_text(text: &str) -> Result<(), String> {
    let line = text.lines().next().unwrap_or("").trim();
    if line == PIN_FULL {
        Ok(())
    } else {
        Err(format!("revision {line:?} is not the pinned id {PIN_FULL}"))
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|err| format!("local weight file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 1024 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| format!("read weight file: {err}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn check_sha256_file(path: &Path, expected_hex: &str) -> Result<(), String> {
    let got = sha256_file(path)?;
    if got.eq_ignore_ascii_case(expected_hex) {
        Ok(())
    } else {
        Err(format!(
            "weight sha256 mismatch for {}: got {got}, expected {expected_hex}",
            path.display()
        ))
    }
}

/// Fail closed. A missing file is a mismatch.
pub fn check_weight_file(path: &Path) -> Result<(), String> {
    check_sha256_file(path, WEIGHT_SHA256)
}
