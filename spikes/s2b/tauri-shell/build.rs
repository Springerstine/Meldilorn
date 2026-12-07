// SPDX-License-Identifier: Apache-2.0 OR MIT

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=capabilities");
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=../shell-dist");
    #[cfg(feature = "shell")]
    tauri_build::build();
}
