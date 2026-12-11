# Tasks: Local model clients

- [x] 1. Call Ollama and llama.cpp on loopback with ureq 3 (covers R-MDL-1, R-NFR-2).
- [x] 2. Block every host that is not `127.0.0.1` or `::1` (covers R-NFR-2).
- [x] 3. Use a named fallback only. A missing fallback is an error (covers R-MDL-6).
- [x] 4. Offer only `X25519MLKEM768` and TLS 1.3 (covers R-MDL-1).
- [x] 5. `LocalClient::new` does not take a URL and does not call the network (covers R-OFF-1, R-NFR-1).
- [x] 6. Tests for each EARS criterion in `specs/local-model-clients/spec.md`.
- [ ] 7. After merge, archive the delta into `docs/specs/local-model-clients/spec.md`.
