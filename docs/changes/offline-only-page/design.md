# Design: Offline only and readiness on the page

The profile file holds `offline_only`. The codec sits behind the port. ADR-0012 stays ACCEPTED. This slice does not add an ADR.

`schema_version` stays 0. ADR-0022 already keeps that version when an optional key is added. The codec accepts the five old keys, or those keys plus `offline_only`. It rejects any other key. A missing `offline_only` loads as false. The illustration in `profile-model.md` uses false. An old file never stored this protection, so false does not lower a protection the owner set. A present value must be a JSON boolean. Any other type is refused. The encoder always writes the boolean, so a later save cannot drop a stored true.

Copy, Save as copy, and export copy the flag from the loaded profile. Rollback restores the bytes of the earlier version. Keep theirs writes the outside file after the codec accepts it. Keep mine writes the page value.

Loopback calls to Ollama and llama-server are local model calls. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp. R-OFF-1 and R-NFR-1 require those calls to work with no internet. The local client already allows only `127.0.0.1` and `::1`. WHILE a profile is offline only, a local loopback call still runs. A host that is not loopback is refused. A module network grant is refused.

The current tree has no hosted model client and no third-party module load. Those paths cannot run. The core still denies a network grant when the flag is true, so a later path fails closed. The sandbox adapters are not shipped. This slice does not claim a container network block.

Readiness is derived. It is not stored. A local model does not need the network. `read_note` and `list_notes` do not need the network. Any other tool name needs the network. The page shows that list in plain words before a run.

A refused network grant writes one Deny audit row. The action is `offline-network`. The row holds no host and no URL.
