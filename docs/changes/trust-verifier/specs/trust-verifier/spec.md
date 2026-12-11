# Spec Delta: trust-verifier

## Purpose

The core parses a trust envelope. The local adapter verifies both signatures offline.

## ADDED Requirements

### Requirement: The envelope is exact

WHEN the bytes are not 3484 bytes, THE SYSTEM SHALL deny the envelope.

#### Scenario: Length

- WHEN the buffer is short or has a trailing byte
- THEN `a_short_envelope_fails_closed` passes
- AND `a_trailing_byte_fails_closed` passes
- AND `a_trailing_byte_is_deny` passes
- AND `a_short_signature_is_deny` passes

### Requirement: Both signatures must pass

WHEN an artifact is checked, THE SYSTEM SHALL accept it only when Ed25519 and ML-DSA-65 both verify the same message.

#### Scenario: Round trip

- WHEN both signatures are valid
- THEN `a_real_pair_round_trip_verifies` passes

#### Scenario: One signature

- WHEN one signature is missing
- THEN `no_signature_is_deny` passes
- AND `ed25519_only_is_deny` passes
- AND `mldsa_only_is_deny` passes
- AND the result is Deny
- AND one audit row is written

### Requirement: Trust state fails closed

WHEN the key is unknown, revoked, or too old, or the revocation list cannot be read, THE SYSTEM SHALL deny the call.

#### Scenario: State

- WHEN the key id is not pinned
- THEN `an_unknown_key_is_deny` passes
- WHEN the key id is revoked
- THEN `a_revoked_key_is_deny` passes
- WHEN the generation is lower than the stored generation
- THEN `a_lower_generation_is_deny` passes
- WHEN the revocation path is not a file
- THEN `an_unreadable_revocation_file_is_deny` passes
- WHEN the kind or the digest is changed
- THEN `a_swapped_kind_is_deny` passes
- AND `a_flipped_digest_bit_is_deny` passes
- WHEN a revoked key signs a revocation list, or the expected kind does not match
- THEN `a_revoked_key_signing_revocation_is_deny` passes
- WHEN the revocation file is missing after a revoke, or its generation is lower
- THEN `a_missing_revocation_file_after_revoke_is_deny` passes
- AND `a_lower_revocation_generation_is_deny` passes
- WHEN the revocation signer is not the root, or the signer is in the list
- THEN `a_non_owner_revocation_signer_is_deny` passes
- AND `a_revoked_signer_on_the_revocation_list_is_deny` passes

## MODIFIED Requirements

## REMOVED Requirements
