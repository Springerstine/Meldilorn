# ADR-0023: Hosted model key store and client

- Status: ACCEPTED (2026-12-28)
- Date: 2026-12-28
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking, Dev AI Harness.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0003, ADR-0015, ADR-0020. PRD R-MDL-2, R-MDL-6, R-OFF-3, R-OFF-4, R-OFF-5, R-SAFE-5.
- Zachary's pick: Option A

## Context and problem

R-MDL-2 asks for hosted APIs from OpenAI and Anthropic. Amazon Bedrock is P1. The owner chose to connect API keys for cloud access to frontier models. Keys must live in the operating system's password store, such as macOS Keychain. The profile file and logs hold only the key's name, never the key (R-SAFE-5). An offline-only profile must refuse hosted calls (R-OFF-5).

Springerstine accepted this ADR on 2026-12-28. This change records the accepted option and the settled picks. It adds no crate and no hosted code.

## Decision drivers

- Keys stay in the OS password store.
- Profile files and logs hold key names only.
- Offline-only profiles refuse hosted calls.
- TLS for a path we control follows the post-quantum rule.
- One new crate is allowed for the password store only.
- The core stays free of the password-store crate (ADR-0020).

## Options

### Option A: OS password store behind a new adapter crate

**Plain summary:** A new crate reads and writes key names in the OS password store. The hosted client lives in an adapter crate. The core sees a port. The profile stores the key name.
- Pros: Matches the owner pick. The page does not link the password store. One crate covers the store.
- Cons: Each OS needs a backend. Linux has more than one store.

### Option B: Keep keys in a private file

**Plain summary:** Store each key in a mode `0600` file under the owner directory.
- Pros: No new crate.
- Cons: The owner asked for the OS password store. A file is easier to copy by mistake.

### Option C: Ask for the key on each run

**Plain summary:** Do not store the key. Ask the owner each time.
- Pros: No stored secret.
- Cons: The owner asked to connect API keys. A run would need a prompt every time.

## Decision outcome

**Option A.**

**Zachary's pick:** Option A. The password-store crate is `meldi-keystore`. Linux uses Secret Service. Windows uses Credential Manager. macOS uses Keychain. The key name is the provider and the profile, such as `openai/home`. A hosted model is a new model kind. Bedrock stays later. It is not in the first hosted slice. WHEN the provider lacks `X25519MLKEM768`, THE SYSTEM SHALL refuse the hosted call.

This record does not add the crate. It does not add hosted code.

## Post-quantum TLS

A hosted HTTPS client is a TLS path. WHEN this project controls the client, THE SYSTEM SHALL use TLS 1.3 only. THE SYSTEM SHALL offer `X25519MLKEM768` (IANA `0x11EC`, RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). Clients offer `X25519MLKEM768` first. There is no silent classical fallback. `X25519MLKEM768` is a key exchange. It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65 (ADR-0015). The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3.

WHEN a hosted provider lacks `X25519MLKEM768`, THE SYSTEM SHALL refuse the hosted call. The client does not fall back to a classical group.

## Providers

- OpenAI (R-MDL-2, P0). Source in the PRD: hosted APIs from OpenAI.
- Anthropic (R-MDL-2, P0).
- Amazon Bedrock (R-MDL-2, P1). Bedrock ships later. It is not in the first hosted slice. The official AWS SDK is the named path in AGENTS.md. This ADR does not add that SDK.

## Offline only

WHILE a profile is offline only, THE SYSTEM SHALL refuse a hosted model call. WHILE the network is unavailable, THE SYSTEM SHALL mark each hosted-API module as offline (R-OFF-3).

## Settled picks

1. Password-store crate name: `meldi-keystore`.
2. Linux backend: Secret Service.
3. Windows backend: Credential Manager.
4. Key-name format: provider and profile, such as `openai/home`.
5. Hosted model store: a new model kind. `LocalKind` stays `ollama` and `llama_cpp`.
6. Bedrock: later. Not in the first hosted slice.
7. Hosted TLS: refuse the call when the provider lacks `X25519MLKEM768`.

## Architecture lesson

Keep the secret in the OS store. Keep only the name in the profile. Name that store crate `meldi-keystore`. Refuse a hosted call that cannot use `X25519MLKEM768`.
