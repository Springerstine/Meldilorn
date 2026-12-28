# Spec Delta: hosted-model-keystore

## Purpose

Wave 0 freezes the hosted model key store, the hosted model kind, and the hosted TLS check.

## ADDED Requirements

### Requirement: Key name is provider and profile
WHEN the owner names a hosted key, THE SYSTEM SHALL store the name `provider/profile`, such as `openai/home`.

#### Scenario: OpenAI home
- WHEN the name is `openai/home`
- THEN `KeyName::parse` accepts it

### Requirement: Profile and logs hold the key name only
WHEN a profile or a log records a hosted key, THE SYSTEM SHALL write the key name AND SHALL NOT write the key value.

#### Scenario: Debug redacts the secret
- WHEN Debug prints `SecretBytes`
- THEN the output contains `<redacted>`
- AND the output does not contain the secret bytes

### Requirement: Hosted model is a new kind
WHEN a profile names a hosted model, THE SYSTEM SHALL use kind `openai` or `anthropic`. `LocalKind` SHALL stay `ollama` and `llama_cpp`.

#### Scenario: Bedrock stays later
- WHEN the kind is `bedrock`
- THEN `HostedKind::parse` returns none

### Requirement: Offline only blocks hosted calls
WHILE a profile is offline only, THE SYSTEM SHALL refuse a hosted model call.

#### Scenario: Offline profile
- WHEN `offline_only` is true
- THEN `allow_hosted_call` returns `OfflineOnly`

### Requirement: Hosted TLS fails closed
WHEN a hosted provider lacks `X25519MLKEM768`, THE SYSTEM SHALL refuse the hosted call. THE SYSTEM SHALL use TLS 1.3 only.

#### Scenario: Classical group
- WHEN the negotiated group is `X25519`
- THEN `require_hosted_tls` returns `ClassicalFallback`

## MODIFIED Requirements

## REMOVED Requirements
