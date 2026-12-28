# Design: Offline only and readiness on the page

The profile file holds `offline_only`. The codec sits behind the port. ADR-0012 stays ACCEPTED. This slice does not add an ADR.

`schema_version` stays 0. ADR-0022 already keeps that version when an optional key is added. The codec accepts the five old keys, or those keys plus `offline_only`. It rejects any other key. A missing `offline_only` loads as false. The illustration in `profile-model.md` uses false. An old file never stored this protection, so false does not lower a protection the owner set. A present value must be a JSON boolean. Any other type is refused. The encoder always writes the boolean, so a later save cannot drop a stored true.

Copy, Save as copy, and export copy the flag from the loaded profile. Keep theirs writes the outside file after the codec accepts it. Keep mine writes the page value.

Rollback restores the earlier version in the core. WHEN the current flag is true AND the old flag is false or missing, the new version writes `offline_only` true. Every other restored field stays as in the old version. The lock bytes stay exact. In every other case the restored tree stays byte-equal to the old one. WHEN the current flag cannot be read, the rollback stops. Only the owner turns the flag off, by clearing the checkbox and saving. WHEN this rule keeps the flag on, the page says `Offline only stayed on.`

After a save, a rollback, a copy, or an import, the page reads the saved list again and shows the flag and the readiness of the open name. WHEN the owner types a name that matches a saved row, the page shows that row's saved flag and readiness. The page remembers the hand-set value separately. Passing through a saved name while typing does not clear that value. WHEN the typed name is not a saved row AND the owner set the box by hand, the page shows that hand-set value. WHEN the typed name is not a saved row AND the owner did not set the box by hand, the page shows the flag off. Opening a profile from the list clears the hand-set value. A name that is not saved shows `The network list appears after a save.` The first readiness text on page load uses that same unsaved text.

Loopback calls to Ollama and llama-server are local model calls. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp. R-OFF-1 and R-NFR-1 require those calls to work with no internet. `url_is_loopback` allows lowercase `http://` or `https://`, host `127.0.0.1` or `[::1]`, and a canonical port from 1 to 65535. It rejects `@`, `\`, `?`, `#`, whitespace, and control characters. It is stricter than `meldi-local::host_is_loopback`. The product endpoint file already allows only a canonical `http://127.0.0.1` URL. WHILE a profile is offline only, a local loopback call still runs. A host that is not loopback is refused on run and on resume. A save or a rollback clears a pause for that profile. A resume checks the paused tool and the held safety set against the latest tools.

The enforced checks are in the shell. `run_loaded` and `load_resume_target` call `allow_model_call` and `allow_profile_run`. Those functions live in the core. `check_network_grant` is a hook for a later module network grant. The manifest has file rules only. `Core` does not call that hook in its approval path. No module network grant exists today.

The current tree has no hosted model client and no third-party module load. Those paths cannot run. The sandbox adapters are not shipped. This slice does not claim a container network block.

Readiness is derived. It is not stored. A local model does not need the network. `read_note` and `list_notes` do not need the network. Any other tool name needs the network. The page shows that list in plain words before a run.

A refused run or resume writes one Deny audit row. The action is `offline-network`. The row holds no host and no URL.
