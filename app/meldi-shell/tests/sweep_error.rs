// SPDX-License-Identifier: Apache-2.0 OR MIT

#[cfg(unix)]
#[test]
fn sweep_error_stops_startup() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let scratch = std::env::temp_dir().join(format!("meldi-shell-bin-{nanos}"));
    std::fs::create_dir(&scratch).expect("scratch");
    let home = scratch.join("home");
    let share = home.join(".local/share");
    std::fs::create_dir_all(&share).expect("share");
    let data = share.join("meldilorn");
    std::fs::create_dir(&data).expect("data");
    let real = scratch.join("real");
    std::fs::create_dir(&real).expect("real");
    std::os::unix::fs::symlink(&real, data.join("staging")).expect("staging");
    let exe = option_env!("CARGO_BIN_EXE_meldi_shell").unwrap_or(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../target/debug/meldi-shell"
    ));
    let output = std::process::Command::new(exe)
        .env("HOME", &home)
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("staging check failed"));
    assert!(!stderr.contains(&scratch.display().to_string()));
    let _ = std::fs::remove_dir_all(&scratch);
}
