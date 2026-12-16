// SPDX-License-Identifier: Apache-2.0 OR MIT

use meldi_core::testkit::{run_contract_suite, ContractSubject};
use meldi_core::{ModuleContract, PermissionManifest};

struct OwnTool;

impl ContractSubject for OwnTool {
    fn contract(&self) -> ModuleContract {
        ModuleContract {
            module_type: "tool".to_string(),
            version: "1.0.0".to_string(),
            config_schema: "tool.schema.json".to_string(),
            manifest: Some(PermissionManifest {
                files: Vec::new(),
                network: false,
                shell: false,
                secrets: Vec::new(),
                sandbox_backends: Vec::new(),
            }),
        }
    }

    fn call(&self) -> Result<String, String> {
        Ok("ready".to_string())
    }
}

#[test]
fn the_developer_example_has_no_failures() {
    assert!(run_contract_suite(&OwnTool).is_empty());
}
