# Design: Offline only and readiness on the page

The profile file holds `offline_only`. The codec sits behind the port. ADR-0012 stays ACCEPTED. This slice does not add an ADR.

`schema_version` stays 0. ADR-0022 already keeps that version when an optional key is added. The codec accepts the five old keys, or those keys plus `offline_only`. It rejects any other key. A missing `offline_only` loads as false. The illustration in `profile-model.md` uses false. An old file never stored this protection, so false does not lower a protection the owner set. A present value must be a JSON boolean. Any other type is refused. The encoder always writes the boolean, so a later save cannot drop a stored true.

Copy, Save as copy, and export copy the flag from the loaded profile. Keep theirs writes the outside file after the codec accepts it. Keep mine writes the page value.

Rollback restores the bytes of the earlier version. If that version has `offline_only` false, or has no field, the restored profile is not offline only. A current true does not stay on. This fix does not change that rollback rule.

After a save, a rollback, a copy, or an import, the page reads the saved list again and shows the flag and the readiness of the open name. WHEN the owner types a name that matches a saved row, the page shows that row's saved flag and readiness. WHEN the typed name is not a saved row, the page sets the flag off and shows the empty readiness text. A new name does not keep the flag of the last opened profile.

Loopback calls to Ollama and llama-server are local model calls. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp. R-OFF-1 and R-NFR-1 require those calls to work with no internet. The local client already allows only `127.0.0.1` and `::1`. WHILE a profile is offline only, a local loopback call still runs. A host that is not loopback is refused on run and on resume.

The enforced checks are in the shell. `run_loaded` and `load_resume_target` call `allow_model_call` and `allow_profile_run`. Those functions live in the core. `check_network_grant` is a hook for a later module network grant. The manifest has file rules only. `Core` does not call that hook in its approval path. No module network grant exists today.

The current tree has no hosted model client and no third-party module load. Those paths cannot run. The sandbox adapters are not shipped. This slice does not claim a container network block.

Readiness is derived. It is not stored. A local model does not need the network. `read_note` and `list_notes` do not need the network. Any other tool name needs the network. The page shows that list in plain words before a run.

A refused run or resume writes one Deny audit row. The action is `offline-network`. The row holds no host and no URL.
