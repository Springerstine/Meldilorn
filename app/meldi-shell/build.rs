// SPDX-License-Identifier: Apache-2.0 OR MIT

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=capabilities");
    println!("cargo:rerun-if-changed=../dist");
    #[cfg(feature = "shell")]
    {
        let manifest = tauri_build::AppManifest::new().commands(&[
            "app_version",
            "list_profiles",
            "list_templates",
            "start_from_template",
            "save_profile",
            "run_profile",
            "resume_profile",
            "deny_profile",
            "export_profile",
            "import_profile",
            "pin_module",
            "list_versions",
            "diff_versions",
            "rollback_profile",
            "copy_profile",
            "memory_mode",
            "set_memory_mode",
            "share_status",
            "start_share",
            "turn_off_share",
            "choose_share",
            "list_memory",
            "export_memory",
            "delete_memory",
            "list_tool_catalog",
            "list_policy_rules",
            "save_tool_enabled",
            "save_policy_rule",
            "load_view",
            "save_persona",
            "read_model_picker",
            "save_model_picker",
            "read_hosted_picker",
            "save_hosted_picker",
        ]);
        let attrs = tauri_build::Attributes::new().app_manifest(manifest);
        if let Err(error) = tauri_build::try_build(attrs) {
            println!("{error:#}");
            std::process::exit(1);
        }
    }
}
