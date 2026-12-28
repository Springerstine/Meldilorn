# Tasks: Tool catalog and policy

Wave 1 fills the tool catalog, the policy rows, the shell save commands, and the page panel.

- [x] 1. List `read_note` and `list_notes` on the catalog. Each row says `This tool stays on this computer.` Any other tool name needs the network (covers R-TOOL-1, R-OFF-3).
- [x] 2. Keep the policy map. A stored rule wins. Else a declared tool is Ask. Any other tool is Deny. A missing rule never becomes Allow (covers R-SAFE-1).
- [x] 3. Read the catalog and the policy rows through `UiPort`. Keep saves as shell commands (covers R-UI-4).
- [x] 4. Keep `offline_only` and the saved prompt, persona, and policy on a catalog or policy save (covers R-OFF-5).
- [x] 5. Tests for each tool and policy EARS criterion.
- [ ] 6. The later merge wires `lib.rs`, the shell handler, the page mount, and the capability list.
- [ ] 7. Update docs; archive delta into specs/.
