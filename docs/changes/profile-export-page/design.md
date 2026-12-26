# Design: Profile export and import on the page

The core owns export and import. The shell loads the saved profile and calls those functions. The page shows the export text and sends the import text. The page does not open a file.

`export_profile` returns the strict JSON text. The shell writes the local 128-bit owner id into that text, because a saved shell profile still carries `local-owner` and the core export refuses that name. `import_profile` checks the text, rewrites the owner id, and saves the profile. If that profile id already exists, the shell refuses with `the profile is already saved`. The stored profile stays unchanged. A failed save writes a Deny `profile-import` row.

The store accepts a profile id that is one path segment. The bundle uses a tighter rule. The id is one path segment and at most 64 bytes. It has no control, bidi, or zero-width character. It has no `/`, `\`, or `:`. It does not start with a dot. `sharing_text_ok` already refuses the control, bidi, and format characters. The bundle reuses that check. `Home` and `My profile` pass. A refused id returns fixed text. The text does not echo the id. `valid_profile_id` stays unchanged.

A lookup error other than a missing profile refuses the import and leaves the stored bytes unchanged. A store-open failure writes a Deny `profile-import` row. A starter whose saved profile cannot be read is not treated as missing.

The shell cannot store module pins or secret names yet. If either list is not empty, the shell refuses with `the profile carries pins or secret names`, writes a Deny `profile-import` row, and saves nothing. The page says `This profile carries pins or secret names.`

An imported profile carries the 128-bit owner id. A profile saved on the page carries `local-owner`. Run, pause, and approve use the owner id from the saved profile. The difference changes the owner label in the audit rows. It does not block the run.

The page sends camelCase keys. `id` and `bundle` are the same in camelCase and snake_case.

The IPC test sets the owner directory to mode 0700 before `Demo::start_at`. A directory made by `create_dir_all` is mode 0755 under the usual umask, and the owner-dir check refuses it. The snake_case call uses a starter that is not saved yet. The error names the missing `templateId` argument.

Resume loads the profile before it takes the pause. If the profile store cannot open, the pause stays. A later approve can finish the loop.

This slice does not add an ADR. ADR-0002 stays ACCEPTED.
