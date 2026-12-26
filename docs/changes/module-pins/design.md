# Design: Module pins on the page

The lockfile holds the pins. An empty lock `{}` means no pins. A pin lock is `{"pins":[...]}`. Each pin has an id, a version, and a SHA-384 digest.

The page reads `modules/<module id>` under the owner directory. The file must be a regular file. A symlink is refused. The shell hashes the bytes and writes a new profile version.

Export writes the stored pins. Import saves the pins. A secret name is still refused, because the shell does not store secret names.

`saved_profile_id_ok` is the one save and bundle check. It keeps `valid_profile_id` for list, load, and run. A profile already on disk with an older id still lists, loads, and runs. WHEN the owner saves an edit to that profile, THE SYSTEM refuses the save with `the profile id is not allowed`. The stored bytes stay unchanged.

The shell checks a bundle with `check_imported_profile`. That check writes no audit row. A late refusal writes one Deny row. A successful save writes one Allow row. An audit write failure fails closed.

This slice does not add an ADR. ADR-0002 stays ACCEPTED.
