# Proposal: Memory modes

## Why

A profile can be saved. It cannot choose memory yet. Phase 3 slice P3-3 is the memory store. ADR-0012 accepts SQLite. One file per profile.

## What changes

The core stores none, session, and long-term memory. Each row has an owner id. A query without a profile id fails. The product store is SQLite. A fake adapter backs tests only. Session notes are not saved. The core makes a random 128-bit owner id at first run. The id is not UUID version 4.

Keep theirs also returns Codec before any write when the decoded profile id differs from the directory id.

## Capabilities

- New: `memory-modes`: none, session, and long-term memory for R-MEM-1, R-MEM-3, R-AUTH-2, and R-OFF-1.
- Modified: `profile-store`: Keep theirs checks the decoded profile id against the directory.

## Appetite

One product slice. Tests land with the store.

## No-gos

- No safety policy and no signing.
- No endpoint, no listener, and no crypto.
- No fd handoff, no container run, and no seccomp.
- No harness comparison spike.
- No diff-view virtualization.
- No staging-copy slice. That work is already on main.
- No industry logic.
- No share, export, or delete flow from later memory rows.
- `libc` is not a direct dependency.

## Impact

Memory files on the owner machine. One SQLite file per profile. The container tier still returns `NoHandoff`. This slice adds no endpoint, no listener, and no crypto. Dev Security does not review a new grant path.
