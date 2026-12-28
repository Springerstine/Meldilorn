# Design: Profile store

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: ADR-0002, ADR-0012, R-PROF-1, R-PROF-2, R-PROF-3, R-PROF-4, R-PROF-8. `docs/design/profile-model.md` section 6.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  SAVE["Owner saves"] --> PORT["Profile codec port"]
  PORT --> FILES["profile.json and profile.lock.json"]
  FILES --> CHECK{"Head matches the latest version"}
  CHECK -->|Yes| VERSION["Append one version"]
  CHECK -->|No| STOP["Stop. Three labels. No auto-merge"]
```

### 4.2 Components and responsibilities

`meldi-core` owns the profile store. `ProfileCodec` is the port. `StrictJson` is the only adapter in this slice. The store calls the port. The store does not parse JSON text. Callers pass a `Profile` value. They do not pass JSON text.

The profile file and the lockfile use the same codec. ADR-0012 accepts that split. YAML is not an encoding in this slice.

### 4.3 Interfaces and contracts

`ProfileStore::save` writes one new version. The version has a timestamp. The note is stored only when the caller sets it.

`ProfileStore::diff` compares two versions. The result names each tool that is not in both lists. This slice does not add words from a dictionary. Phase 3 Q22 does not list the words. The result is not a raw patch.

`ProfileStore::rollback` appends a new version. The new tree bytes equal the chosen version. Later versions stay. A dirty head stops the rollback. The store writes nothing in that case. One exception: WHEN the current profile is offline only AND the chosen version has `offline_only` false or no `offline_only` field, THE SYSTEM writes `offline_only` true. Every other restored field stays as in the chosen version. The lock bytes stay exact. In every other case the restored tree stays byte-equal to the chosen version. If the current flag cannot be read, the rollback stops and writes nothing.

`ProfileStore::copy` writes a new profile id and one version. The new history does not keep the source history. The same id is refused. An id that is already in the store returns `ProfileExists`.

An outside edit is a head that does not match the latest version bytes. The save stops. The labels are exactly "Keep mine", "Keep theirs", and "Save as copy". "Keep mine" writes the caller profile. "Keep theirs" decodes the outside profile bytes through the port. The decode uses the full profile schema. Unknown keys, a schema version other than 0, and a bad profile id fail. A decoded profile id that differs from the directory id fails the same way. The store returns Codec before any write. A passed decode whose profile id matches the directory writes the outside bytes. "Save as copy" writes a new profile and leaves the original bytes in place. No path combines the two trees.

File names `profile.json` and `profile.lock.json` are the PROPOSED names in `profile-model.md` section 4.1. This slice uses those names. Schema version 0 is the start named in section 7 of that design. The JSON object shape in section 4.3 is an illustration. This slice writes `schema_version`, `profile_id`, `owner_id`, `name`, and `modules.tools`. It writes no other profile keys.

### 4.4 Data and state

Each profile is a directory under the store root. The head files are the two JSON files. `versions/<id>/` holds the profile bytes, the lock bytes, and `version.json`. `version.json` holds the timestamp and the note when the note is set. The version id text has no leading zero.

The lockfile this slice writes is `{}`. A later pin slice stores pins in that file. "Keep theirs" accepts `{}` or a valid pin lock. Any other strict JSON lock is refused.

The core has no domain field. A tool is a string on the profile. The string is data.

### 4.5 Error handling

`StoreError` carries no path and no file text. `ProfileStore` does not implement `Debug`. A symlink at the store root, the profile directory, the versions directory, or a profile file is an error. The store does not follow that symlink. A FIFO is not a profile file. The read does not block on it.

Duplicate keys, comments, trailing commas, and leading zeros fail in the codec. ADR-0012 says the codec rejects duplicate keys. This slice does not add a second reject policy.

### 4.6 Security and privacy

This slice adds no endpoint, no listener, and no crypto. It does not open a socket. It does not spawn a process. Container binding stays `NoHandoff`.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. Clients offer `X25519MLKEM768` first. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305.

The profile files hold the owner id, the name, the note, and the tool names the caller stored. The store does not write a secret value.

## 5. Alternatives considered

### Call Git for the version list

Plain summary: ADR-0002 stores history in local Git. The core runs Git for each save.

- Pros: the accepted history store is Git.
- Cons: the crate does not spawn a process. Git is not a crate in this workspace. A new dependency is not needed for strict JSON.
- Why not: this slice does not spawn. The UI commit named in `profile-model.md` section 4.1 is not this slice. The version directories meet the exit tests.

### Parse JSON in the store

Plain summary: the store reads keys from text.

- Pros: one less type.
- Cons: ADR-0012 puts the codec behind a port. A codec change would touch the store.
- Why not: the store calls the port.

### Invent the plain-language word list

Plain summary: map each change to a fixed sentence.

- Pros: the simple UI could show sentences now.
- Cons: phase 3 Q22 does not list the words. This slice must not invent them.
- Why not: the diff names the tool and adds no other words.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| Two saves, timestamp, optional note | `save_twice_records_a_timestamp_and_an_optional_note` |
| Plain diff names the tool | `plain_diff_names_the_one_tool` |
| Rollback keeps the later version | `rollback_restores_the_old_tree_and_keeps_the_later_version` |
| Dirty head blocks rollback | `rollback_stops_when_an_outside_edit_is_present` |
| Copy writes a new id | `copy_writes_a_new_id_and_one_version` |
| No domain name in the kernel | `kernel_has_no_hard_coded_domain_name` |
| Outside edit does not auto-merge | `outside_edit_stops_and_does_not_auto_merge` |
| Keep mine | `keep_mine_writes_the_caller_profile` |
| Keep theirs | `keep_theirs_writes_the_outside_bytes` |
| Keep theirs rejects a bad profile | `keep_theirs_rejects_non_strict_bytes`, `keep_theirs_rejects_schema_invalid_bytes` |
| Save as copy | `save_as_copy_leaves_the_original_profile` |
| Existing id | `copy_rejects_an_existing_id`, `save_as_copy_rejects_the_same_id_and_an_existing_id` |
| Strict JSON failures and the port | the `codec_*` tests and `store_encodes_through_the_codec_port` |

## 7. Rollout

The store root is a directory the caller passes. This slice does not choose a home path. A later archive merges this delta into `docs/specs/profile-store/spec.md`.

## 8. Risks and open questions

- Phase 3 Q22 still has no word list. The diff names tools only.
- ADR-0002 still names local Git. This slice does not run Git. A later slice maps `versions/` to Git, or an ADR change records the choice.
- The profile JSON keys are the keys this slice needs for the exit tests. Section 4.3 of the profile model is still an illustration.
- R-PROF-5, R-PROF-6, and R-PROF-7 stay out of this slice.

## 9. Architecture lesson

Put the file syntax behind a port. Keep the profile text as the source of the saved tree. Stop a dirty save instead of combining two trees.
