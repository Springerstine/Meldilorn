# Spec Delta: module-host-container

## Purpose

Freeze the Wave 3 contracts for container start, JSON-RPC stdio, and native certificate roots.

## ADDED Requirements

### Requirement: Core check before adapter start

WHEN the core starts a third-party module THE SYSTEM SHALL check the permission list and the owner approval AND SHALL call `SandboxPort` only after that check passes.

#### Scenario: Deny leaves the adapter uncalled

- WHEN the owner approval is not allow
- THEN the adapter start count stays 0

### Requirement: Two container adapters

WHEN a module needs a container THE SYSTEM SHALL support a Podman adapter and a Docker adapter.

#### Scenario: Local digest pin

- WHEN the image reference has no `sha256` digest
- THEN the start plan fails closed

### Requirement: JSON-RPC newline frames

WHEN a non-MCP module speaks on stdio THE SYSTEM SHALL use JSON-RPC 2.0 with one object per line.

#### Scenario: A second line fails closed

- WHEN the host reads two JSON objects in one buffer
- THEN the parser refuses the frame

### Requirement: Native roots fail closed

WHEN the hosted client runs on Windows or macOS THE SYSTEM SHALL load the OS trust store AND SHALL fail closed when that load fails.

#### Scenario: Native roots load or fail closed

- WHEN the hosted client loads Windows or macOS roots
- THEN a failed load returns `TlsFailed`

## MODIFIED Requirements

## REMOVED Requirements
