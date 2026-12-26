# Design: Starter templates on the page

The core owns the three starters. The shell lists them and saves one. The page shows the name and the help. The page does not open a file.

`list_templates` returns the fixed id, name, and help. `start_from_template` instantiates one starter and saves it. The profile id is the template id. The audit row uses the fixed label `template-start`. The row has no prompt and no help text.

The new commands stay on the capability allow list. The page calls only those command names.

Resume checks that a pause is waiting. Then `resume_held` loads the profile and opens the audit file. Only then does it take the pause. A setup error leaves the pause in the slot. A later approve can finish the loop.

This slice does not add an ADR. ADR-0002 and ADR-0007 stay ACCEPTED.
