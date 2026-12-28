// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Loop depth field for the advanced settings view.
//! Empty text is the runtime default. The page does not clamp a bad value.

use meldi_core::LoopDepth;

pub const LOOP_DEPTH_UNSUPPORTED: &str =
    "this local runtime does not support per-request loop depth";

pub fn parse_loop_field(text: &str) -> Result<Option<LoopDepth>, &'static str> {
    LoopDepth::parse_field(text)
}

pub fn depth_text(depth: Option<LoopDepth>) -> String {
    match depth {
        Some(depth) => depth.get().to_string(),
        None => String::new(),
    }
}

pub fn status_label(status: &str) -> &'static str {
    match status {
        "runtime-default" => "Runtime default",
        "applied" => "Applied depth",
        "failed" => "Failed",
        "unsupported" => "Unsupported",
        _ => "Unknown",
    }
}

/// Show the shell's loop-depth error as itself.
/// Any other shell text stays off the page, so a path cannot leak.
pub const WORKFLOW_PAUSED: &str = "the workflow is paused";

/// Map a shell run error to the page text. A pin failure stays visible.
pub fn display_run_error(raw: &str) -> String {
    if raw.contains(LOOP_DEPTH_UNSUPPORTED) {
        LOOP_DEPTH_UNSUPPORTED.to_string()
    } else if raw.contains(WORKFLOW_PAUSED) {
        WORKFLOW_PAUSED.to_string()
    } else if raw.contains("the module pin does not match") {
        "A pinned module is missing or changed.".to_string()
    } else if raw.contains("the profile lock is not allowed") {
        "The profile lock is not allowed.".to_string()
    } else if raw.contains("this profile stays on this computer") {
        "This profile stays on this computer.".to_string()
    } else {
        "The model did not answer.".to_string()
    }
}

/// Flag and readiness for a typed name.
/// A saved row returns that row's flag and readiness.
/// A new name shows the hand-set value when the owner set one, else off.
/// Passing through a saved name does not clear the hand-set value.
/// The readiness list for a new name appears after a save.
pub fn offline_view_for_name(
    name: &str,
    rows: &[ListedProfile],
    hand: Option<bool>,
) -> (bool, String) {
    if let Some(row) = rows.iter().find(|row| row.id == name) {
        (row.offline_only, readiness_text(&row.needs_network))
    } else {
        (hand.unwrap_or(false), unsaved_readiness())
    }
}

/// Opening a profile from the list clears the hand-set value.
pub fn clear_hand_flag() -> Option<bool> {
    None
}

/// Readiness text before the profile is saved.
pub fn unsaved_readiness() -> String {
    "The network list appears after a save.".to_string()
}

/// Plain readiness text. An empty list means no module needs the network.
pub fn readiness_text(needs_network: &[String]) -> String {
    if needs_network.is_empty() {
        "No module in this profile needs the network.".to_string()
    } else {
        needs_network
            .iter()
            .map(|name| format!("{name} needs the network."))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

pub fn profile_depth_label(name: &str, depth: Option<u8>) -> String {
    match depth.and_then(LoopDepth::new) {
        Some(depth) => format!("{name} (loop {})", depth.get()),
        None => format!("{name} (runtime default)"),
    }
}

/// The depth field after a save. A new edit starts empty.
pub fn depth_after_save_or_switch() -> String {
    depth_text(None)
}

/// The depth field for a selected saved row. None is empty. Some is "1" through "8".
pub fn depth_for_selected_row(depth: Option<u8>) -> String {
    depth_text(depth.and_then(LoopDepth::new))
}

/// One saved profile. The label is display text. The id selects the profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedProfile {
    pub id: String,
    pub label: String,
    pub loop_depth: Option<u8>,
    pub offline_only: bool,
    pub needs_network: Vec<String>,
}

/// Parse the shell profile list with the core JSON parser.
pub fn listed_profiles(json: &str) -> Vec<ListedProfile> {
    meldi_core::profile_list_rows(json)
        .into_iter()
        .map(|row| ListedProfile {
            id: row.id,
            label: profile_depth_label(&row.name, row.loop_depth),
            loop_depth: row
                .loop_depth
                .and_then(LoopDepth::new)
                .map(|depth| depth.get()),
            offline_only: row.offline_only,
            needs_network: row.needs_network,
        })
        .collect()
}

pub fn labels_from_profile_list(json: &str) -> Vec<String> {
    listed_profiles(json)
        .into_iter()
        .map(|row| row.label)
        .collect()
}

#[derive(Clone)]
pub struct ListedStarter {
    pub id: String,
    pub name: String,
    pub help: String,
}

/// Read the starter list the shell returns. A bad list is empty.
pub fn starters_from_list(json: &str) -> Vec<ListedStarter> {
    let mut rows = Vec::new();
    let mut rest = json;
    while let Some(start) = rest.find("{\"id\":\"") {
        rest = &rest[start + 7..];
        let Some(id_end) = rest.find('"') else {
            return Vec::new();
        };
        let id = rest[..id_end].to_string();
        rest = &rest[id_end..];
        let Some(name_at) = rest.find("\"name\":\"") else {
            return Vec::new();
        };
        rest = &rest[name_at + 8..];
        let Some(name_end) = rest.find('"') else {
            return Vec::new();
        };
        let name = rest[..name_end].to_string();
        rest = &rest[name_end..];
        let Some(help_at) = rest.find("\"help\":\"") else {
            return Vec::new();
        };
        rest = &rest[help_at + 8..];
        let Some(help_end) = rest.find('"') else {
            return Vec::new();
        };
        let help = rest[..help_end].to_string();
        rest = &rest[help_end..];
        if id.is_empty() || name.is_empty() || !help.ends_with('.') {
            return Vec::new();
        }
        rows.push(ListedStarter { id, name, help });
    }
    rows
}

/// Rows for the page. A length mismatch drops the list.
pub fn rows_from_list(json: &str) -> Vec<ListedProfile> {
    let rows = listed_profiles(json);
    if rows.len() != labels_from_profile_list(json).len() {
        return Vec::new();
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{
        clear_hand_flag, depth_after_save_or_switch, depth_for_selected_row, depth_text,
        display_run_error, labels_from_profile_list, listed_profiles, offline_view_for_name,
        parse_loop_field, readiness_text, rows_from_list, starters_from_list, status_label,
        unsaved_readiness, LOOP_DEPTH_UNSUPPORTED,
    };
    use meldi_core::{decode_run_view, encode_run_view, LoopDepth};

    #[test]
    fn the_starter_list_keeps_the_three_names() {
        let json = r#"[{"id":"software-development","name":"Software development","help":"This profile starts a software task on this computer."},{"id":"research","name":"Research","help":"This profile starts a research task on this computer."},{"id":"cad-simulation","name":"CAD and simulation","help":"This profile starts a design task on this computer."}]"#;
        let rows = starters_from_list(json);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].id, "research");
        assert_eq!(rows[1].name, "Research");
        assert!(rows[1].help.ends_with('.'));
        assert!(starters_from_list("[]").is_empty());
    }

    #[test]
    fn the_field_accepts_only_one_through_eight() {
        assert_eq!(parse_loop_field("").unwrap(), None);
        assert_eq!(parse_loop_field("  ").unwrap(), None);
        assert_eq!(parse_loop_field("1").unwrap().unwrap().get(), 1);
        assert_eq!(parse_loop_field("8").unwrap().unwrap().get(), 8);
        assert_eq!(depth_text(None), "");
        assert_eq!(depth_text(LoopDepth::new(4)), "4");
        for bad in ["0", "9", "4.0", "04", "no", "-1"] {
            let err = parse_loop_field(bad).expect_err(bad);
            assert_eq!(
                err,
                "Enter a whole number from 1 to 8, or leave the field empty."
            );
            assert!(!err.contains(bad));
        }
    }

    #[test]
    fn a_foreign_lock_has_its_own_page_text() {
        assert_eq!(
            display_run_error("the profile lock is not allowed"),
            "The profile lock is not allowed."
        );
        assert_ne!(
            display_run_error("the profile lock is not allowed"),
            "The model did not answer."
        );
        assert!(!display_run_error("the profile lock is not allowed").contains("lockfile"));
    }

    #[test]
    fn the_unsupported_message_stays_distinct() {
        let wrapped = format!("invoke failed: {LOOP_DEPTH_UNSUPPORTED}");
        assert_eq!(display_run_error(&wrapped), LOOP_DEPTH_UNSUPPORTED);
        assert_eq!(
            display_run_error("the model did not answer"),
            "The model did not answer."
        );
        assert_eq!(
            display_run_error("the module pin does not match"),
            "A pinned module is missing or changed."
        );
        assert_eq!(
            display_run_error("the profile lock is not allowed"),
            "The profile lock is not allowed."
        );
        assert_ne!(
            display_run_error("the profile lock is not allowed"),
            "The model did not answer."
        );
        assert!(!display_run_error("http://127.0.0.1:9/secret").contains("127.0.0.1"));
        assert!(!display_run_error("prompt-secret").contains("prompt-secret"));
    }

    #[test]
    fn a_saved_list_shows_the_depth_and_a_run_shows_the_status() {
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":4},{"id":"plain","name":"Plain","kind":"ollama","model":"llama3","version":1,"loop_depth":null}]"#;
        let labels = labels_from_profile_list(list);
        assert_eq!(labels, vec!["Home (loop 4)", "Plain (runtime default)"]);
        let old = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1}]"#;
        assert_eq!(
            labels_from_profile_list(old),
            vec!["Home (runtime default)"]
        );
        let payload = encode_run_view("answer", "runtime-default");
        let (text, status) = decode_run_view(&payload).expect("view");
        assert_eq!(text, "answer");
        assert_eq!(status_label(&status), "Runtime default");
        assert_eq!(status_label("applied"), "Applied depth");
        assert_eq!(status_label("failed"), "Failed");
        assert_eq!(status_label("unsupported"), "Unsupported");
    }

    #[test]
    fn a_profile_name_keeps_comma_brace_quote_and_newline() {
        let list = concat!(
            r#"[{"id":"comma","name":"x},{y","kind":"ollama","model":"llama3","version":1,"loop_depth":null},"#,
            r#"{"id":"quote","name":"say \"hi\"","kind":"ollama","model":"llama3","version":1,"loop_depth":3},"#,
            r#"{"id":"line","name":"line\nnext","kind":"ollama","model":"llama3","version":1,"loop_depth":null}]"#,
        );
        let rows = listed_profiles(list);
        assert_eq!(rows[0].id, "comma");
        assert_eq!(rows[0].label, "x},{y (runtime default)");
        assert_eq!(rows[1].id, "quote");
        assert_eq!(rows[1].label, "say \"hi\" (loop 3)");
        assert_eq!(rows[2].id, "line");
        assert_eq!(rows[2].label, "line\nnext (runtime default)");
        assert!(rows[0].label.contains(','));
        assert!(rows[0].label.contains('}'));
        assert!(rows[0].label.contains('{'));
    }

    #[test]
    fn an_unknown_status_is_not_the_runtime_default() {
        assert_eq!(status_label("nope"), "Unknown");
        assert_eq!(status_label(""), "Unknown");
        assert_eq!(status_label("Runtime default"), "Unknown");
        assert_eq!(status_label("runtime-default"), "Runtime default");
    }

    #[test]
    fn a_save_or_a_switch_clears_the_depth_field() {
        assert_eq!(depth_after_save_or_switch(), "");
        assert_eq!(depth_after_save_or_switch(), depth_text(None));
    }

    #[test]
    fn selecting_a_saved_row_loads_its_depth() {
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":4},{"id":"plain","name":"Plain","kind":"ollama","model":"llama3","version":1,"loop_depth":null}]"#;
        let rows = rows_from_list(list);
        assert_eq!(rows[0].loop_depth, Some(4));
        assert_eq!(depth_for_selected_row(rows[0].loop_depth), "4");
        assert_eq!(rows[1].loop_depth, None);
        assert_eq!(depth_for_selected_row(rows[1].loop_depth), "");
        assert_eq!(depth_after_save_or_switch(), "");
        assert_ne!(
            depth_for_selected_row(rows[0].loop_depth),
            depth_after_save_or_switch()
        );
    }

    #[test]
    fn readiness_names_each_module_that_needs_the_network() {
        assert_eq!(
            readiness_text(&[]),
            "No module in this profile needs the network."
        );
        assert_eq!(
            readiness_text(&["fetch_page".to_string()]),
            "fetch_page needs the network."
        );
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":null,"offline_only":true,"needs_network":["fetch_page"]}]"#;
        let rows = rows_from_list(list);
        assert!(rows[0].offline_only);
        assert_eq!(rows[0].needs_network, vec!["fetch_page".to_string()]);
        assert_eq!(
            display_run_error("this profile stays on this computer"),
            "This profile stays on this computer."
        );
    }

    #[test]
    fn a_typed_saved_name_shows_that_row_and_a_new_name_starts_off() {
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":null,"offline_only":true,"needs_network":["fetch_page"]}]"#;
        let rows = rows_from_list(list);
        let (flag, text) = offline_view_for_name("home", &rows, None);
        assert!(flag);
        assert_eq!(text, "fetch_page needs the network.");
        let (kept, kept_text) = offline_view_for_name("away", &rows, Some(true));
        assert!(kept);
        assert_eq!(kept_text, "The network list appears after a save.");
        let (off, off_text) = offline_view_for_name("away", &rows, None);
        assert!(!off);
        assert_eq!(off_text, "The network list appears after a save.");
    }

    #[test]
    fn a_hand_tick_survives_typing_through_a_saved_name() {
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":null,"offline_only":false,"needs_network":[]}]"#;
        let rows = rows_from_list(list);
        let hand = Some(true);
        let mut shown = false;
        for name in ["h", "ho", "hom", "home", "home2"] {
            let (flag, _) = offline_view_for_name(name, &rows, hand);
            shown = flag;
            if name == "home" {
                assert!(!flag);
            }
        }
        assert!(shown);
    }

    #[test]
    fn typing_after_opening_an_offline_profile_ends_off() {
        let list = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":1,"loop_depth":null,"offline_only":true,"needs_network":[]}]"#;
        let rows = rows_from_list(list);
        let hand = clear_hand_flag();
        let mut shown = true;
        for name in ["h", "ho", "hom", "home", "home2"] {
            let (flag, _) = offline_view_for_name(name, &rows, hand);
            shown = flag;
            if name == "home" {
                assert!(flag);
            }
        }
        assert!(!shown);
    }

    #[test]
    fn opening_a_profile_clears_a_hand_tick() {
        let hand = Some(true);
        assert_eq!(hand, Some(true));
        assert_eq!(clear_hand_flag(), None);
        let (flag, text) = offline_view_for_name("home2", &[], clear_hand_flag());
        assert!(!flag);
        assert_eq!(text, unsaved_readiness());
    }

    #[test]
    fn a_restored_row_replaces_the_shown_flag() {
        let before = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":2,"loop_depth":null,"offline_only":true,"needs_network":[]}]"#;
        let after = r#"[{"id":"home","name":"Home","kind":"ollama","model":"llama3","version":3,"loop_depth":null,"offline_only":false,"needs_network":[]}]"#;
        let (shown, _) = offline_view_for_name("home", &rows_from_list(before), None);
        assert!(shown);
        let (restored, text) = offline_view_for_name("home", &rows_from_list(after), None);
        assert!(!restored);
        assert_eq!(text, "No module in this profile needs the network.");
    }
}
