# Design: Module pins on the page

The lockfile holds the pins. An empty lock `{}` means no pins. A pin lock is `{"pins":[...]}`. Each pin has an id, a version, and a SHA-384 digest. A save refuses two pins with the same id. "Keep theirs" accepts only those two lock shapes. Any other strict JSON lock is refused. A profile that already holds another strict lock cannot run or save. The error is `the profile lock is not allowed`. A save with no choice still refuses. An explicit "Keep mine" writes an empty lock and recovers that profile, including when the foreign lock is already in the latest version. The page has no "Keep mine" control yet. This recovery is only available through the core API.

The page reads `modules/<module id>` under the owner directory. The `modules` directory must not be a symlink. The open uses `O_NOFOLLOW` and `O_NONBLOCK`. The handle must be a regular file. The read stops at the payload cap plus one byte. The shell hashes the bytes and writes a new profile version. The pin writes one `module-pin` Allow row before the save. A failed save writes one Deny row. The row has no path and no digest.

Export writes the stored pins. Import saves the pins. A secret name is still refused, because the shell does not store secret names.

`saved_profile_id_ok` is the one save and bundle check. It keeps `valid_profile_id` for list, load, and run. A profile already on disk with an older id still lists, loads, and runs. WHEN the owner saves an edit to that profile, THE SYSTEM refuses the save with `the profile id is not allowed`. The stored bytes stay unchanged.

The shell checks a bundle with `check_imported_profile`. A failed check writes one Deny `profile-import` row. The row uses the local owner id. It holds no bundle text. Every later refusal before the save also writes one Deny row. After those checks, the shell writes one Allow row and then saves. If the save fails, the shell writes one Deny row. An audit write failure before the save saves nothing.

A run checks each pin before the model call. A missing or changed module refuses the run. The page says `A pinned module is missing or changed.` On resume, a pin failure keeps the held pause.

An imported profile whose module file is not on this machine will not run until that file is present and matches the pin.

This slice does not add an ADR. ADR-0002 stays ACCEPTED.
