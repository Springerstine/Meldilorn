// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In-process contract suite. This file builds only with the `testkit` feature.
//! It does not start a process and it does not check trust.

use crate::contract::{check_contract, ContractFailure, ContractSubject};

/// Run the contract checks for one subject.
pub fn run_contract_suite(subject: &dyn ContractSubject) -> Vec<ContractFailure> {
    check_contract(subject)
}

#[cfg(test)]
mod tests {
    use super::run_contract_suite;
    use crate::contract::{ContractSubject, ModuleContract, PermissionManifest};

    struct FakeModule {
        version: &'static str,
    }

    impl ContractSubject for FakeModule {
        fn contract(&self) -> ModuleContract {
            ModuleContract {
                module_type: "tool".to_string(),
                version: self.version.to_string(),
                config_schema: "tool.schema.json".to_string(),
                manifest: Some(empty_manifest()),
            }
        }

        fn call(&self) -> Result<&'static str, &'static str> {
            Ok("ready")
        }
    }

    /// A stored record. It is not a module type and it is not a transport.
    struct StoredRecord {
        version: &'static str,
        answer: Result<&'static str, &'static str>,
    }

    impl ContractSubject for StoredRecord {
        fn contract(&self) -> ModuleContract {
            ModuleContract {
                module_type: "memory-store".to_string(),
                version: self.version.to_string(),
                config_schema: "record.schema.json".to_string(),
                manifest: Some(empty_manifest()),
            }
        }

        fn call(&self) -> Result<&'static str, &'static str> {
            self.answer
        }
    }

    fn empty_manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            sandbox_backends: Vec::new(),
        }
    }

    #[test]
    fn a_passing_fake_has_zero_failures() {
        let subject = FakeModule { version: "1.0.0" };
        assert!(run_contract_suite(&subject).is_empty());
    }

    #[test]
    fn a_rejected_major_is_named() {
        let subject = FakeModule { version: "2.0.0" };
        let failures = run_contract_suite(&subject);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].name, "major-version");
    }

    #[test]
    fn a_stored_record_uses_the_same_suite() {
        let pass = StoredRecord {
            version: "1.4.0-beta.1",
            answer: Err("the record is closed"),
        };
        assert!(run_contract_suite(&pass).is_empty());
        let fail = StoredRecord {
            version: "9.0.0",
            answer: Ok("row"),
        };
        let failures = run_contract_suite(&fail);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].name, "major-version");
    }
}
