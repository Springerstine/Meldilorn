// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrtStatus {
    FileMissing,
    FilePresent,
    #[cfg(feature = "ort-backend")]
    SessionError(String),
    #[cfg(feature = "ort-backend")]
    SessionOpened,
}

impl std::fmt::Display for OrtStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrtStatus::FileMissing => {
                f.write_str("model.onnx is not in the local directory. ort was not started.")
            }
            OrtStatus::FilePresent => f.write_str("model.onnx is present."),
            #[cfg(feature = "ort-backend")]
            OrtStatus::SessionError(err) => {
                write!(f, "ort session failed: {err}")
            }
            #[cfg(feature = "ort-backend")]
            OrtStatus::SessionOpened => f.write_str("ort session opened."),
        }
    }
}

pub fn onnx_path(dir: &Path) -> PathBuf {
    dir.join("model.onnx")
}

pub fn onnx_present(dir: &Path) -> bool {
    onnx_path(dir).is_file()
}

pub fn ort_saw_file(status: &OrtStatus) -> bool {
    !matches!(status, OrtStatus::FileMissing)
}

/// Report the ONNX path. This does not start Python.
pub fn ort_status(dir: &Path) -> OrtStatus {
    let path = onnx_path(dir);
    if !path.is_file() {
        return OrtStatus::FileMissing;
    }
    #[cfg(feature = "ort-backend")]
    {
        return match open_session(&path) {
            Ok(()) => OrtStatus::SessionOpened,
            Err(err) => OrtStatus::SessionError(err),
        };
    }
    #[cfg(not(feature = "ort-backend"))]
    {
        let _ = path;
        OrtStatus::FilePresent
    }
}

#[cfg(feature = "ort-backend")]
fn open_session(path: &Path) -> Result<(), String> {
    let env = ort::init().build().map_err(|err| err.to_string())?;
    let mut builder = ort::session::Session::builder(&env).map_err(|err| err.to_string())?;
    builder
        .commit_from_file(path)
        .map(|_| ())
        .map_err(|err| err.to_string())
}
