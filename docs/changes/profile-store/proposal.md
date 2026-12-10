# Proposal: Profile store

## Why

The core can check one grant. It cannot save a profile yet. Phase 3 slice P3-2 is the profile store. ADR-0012 accepts strict JSON. The codec sits behind a port.

## What changes

The core saves a profile, diffs two versions, rolls back, and copies. A save writes `profile.json` and `profile.lock.json`. A port encodes and decodes strict JSON. An outside edit stops the save. The labels are "Keep mine", "Keep theirs", and "Save as copy". The core does not auto-merge.

## Capabilities

- New: `profile-store`: save, diff, rollback, and copy for R-PROF-1, R-PROF-2, R-PROF-3, R-PROF-4, and R-PROF-8.
- Modified: none. The living spec stays empty until a change is archived.

## Appetite

One product slice. Tests land with the store.

## No-gos

- No plain-language word list. Phase 3 Q22 is not written.
- No memory store and no SQLite.
- No safety policy, no signing, and no crypto.
- No endpoint, no listener, and no socket.
- No fd handoff, no container run, and no seccomp.
- No harness comparison spike.
- No diff-view virtualization.
- No Git process. The crate does not spawn.
- No new dependency.
- No industry field in the core.

## Impact

Profile files on the owner machine. The container tier still returns `NoHandoff`. This slice does not change permissions, sandbox mounts, network exposure, or secrets. Dev Security does not review a new grant path. The slice adds no endpoint, no listener, and no crypto.
