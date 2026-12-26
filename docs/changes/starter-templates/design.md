# Design: Starter templates on the page

The core owns the three starters. The shell lists them and saves one. The page shows the name and the help. The page does not open a file.

`list_templates` returns the fixed id, name, and help. `start_from_template` saves one starter. The profile id is the template id. If that profile already exists, the shell refuses with `the starter is already saved` and leaves the stored profile unchanged. The page shows that the starter is already saved.

A starter has no model. After a successful start, the page puts the profile id in the Name field and says `Add a model and save.` The owner adds a model and saves. Then Run can call the model.

The page sends the argument names that Tauri 2 expects. `tauri-macros` 2.8.0 defaults to camelCase. The page sends `templateId`, `modelName`, and `loopDepth`.

The audit row uses the fixed label `template-start`. The shell writes Allow before the save. If the store write fails, it writes Deny. The row has no prompt and no help text.

The new commands stay on the capability allow list. The page calls only those command names.

Resume checks that a pause is waiting. Then `resume_held` loads the profile and opens the audit file. Only then does it take the pause. A setup error leaves the pause in the slot. A later approve can finish the loop.

This slice does not add an ADR. ADR-0002 and ADR-0007 stay ACCEPTED.
