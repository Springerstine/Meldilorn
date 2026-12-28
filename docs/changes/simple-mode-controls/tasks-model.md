# Tasks: Local model picker

Wave 1 worker W1-C fills the local model picker. Hosted models stay design only.

- [x] 1. Build `ModelPickerView` from the saved `ModelRef` and the owner endpoint URL (covers R-MDL-1, R-UI-4).
- [x] 2. Parse only `ollama` and `llama_cpp`. Refuse a hosted kind (covers R-MDL-1, R-MDL-2).
- [x] 3. Write `ModelRef` on the profile. Keep prompt, persona, policy, and `offline_only` (covers R-MDL-4).
- [x] 4. Rewrite `config/local-model.json` only through `LocalEndpointConfig::rewrite` (covers R-MDL-1, R-MDL-4).
- [x] 5. Keep the store rule: `http://127.0.0.1` and ports 11434 and 8080 (covers R-MDL-1).
- [x] 6. Keep the PR 50 `url_is_loopback` parser and the `offline_only` model rule (covers R-OFF-5).
- [x] 7. Read the picker through `UiPort::model_picker`. Saves stay shell commands (covers R-UI-4).
- [x] 8. Show no hosted model and ask for no API key. ADR-0023 is ACCEPTED. This wave still adds no key-store crate (covers R-MDL-2, R-OFF-3).
- [x] 9. Tests for each model-picker EARS criterion in this change.
- [ ] 10. Later merge wires `lib.rs`, `demo.rs`, shell `main.rs`, UI `main.rs`, and `bind.rs`.
