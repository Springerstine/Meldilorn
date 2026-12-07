# Spec Delta: ui-spike

## Purpose

Show one tiny screen in Leptos and in Dioxus, and keep that screen text in one crate.

## ADDED Requirements

### Requirement: Same screen text

WHEN either spike app renders the spike screen, THE SYSTEM SHALL show the shared title and the shared status line.

#### Scenario: Shared spec

- WHEN a host test reads the app's title and status line
- THEN they equal `spike-s2-screen` line 0 and line 1

### Requirement: No network client in the spike UI crates

WHEN the spike UI crate is tested on the host, THE SYSTEM SHALL not name a network client in its manifest.

#### Scenario: Manifest check

- WHEN the test reads the crate manifest
- THEN the text does not contain `reqwest`

### Requirement: Offline screen copy

THE SYSTEM SHALL keep the shared screen lines free of web URLs.

#### Scenario: Lines

- WHEN a test reads the two shared lines
- THEN neither line contains `http://` or `https://`
- AND the status line says the profile is offline ready

## MODIFIED Requirements

None.

## REMOVED Requirements

None.
