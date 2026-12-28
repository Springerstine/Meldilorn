// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::codec::{ProfileCodec, StrictJson};
use super::{save_conflict_labels, Profile, ProfileStore, SaveChoice, StoreError};
use crate::model::{LocalKind, LoopDepth, ModelRef};

fn err_only<T, E>(result: Result<T, E>, label: &str) -> E {
    match result {
        Err(err) => err,
        Ok(_) => panic!("{label}"),
    }
}

struct Scratch {
    root: PathBuf,
    store: ProfileStore,
}

impl Scratch {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::fs::canonicalize(std::env::temp_dir()).expect("temp");
        let root = base.join(format!("meldi-profile-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("scratch");
        let store = ProfileStore::open(&root).expect("store");
        Self { root, store }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn sample(id: &str, tools: &[&str]) -> Profile {
    Profile::new(
        id,
        "owner",
        "work",
        tools.iter().map(|tool| (*tool).to_string()).collect(),
    )
    .expect("profile")
}

fn profile_json(id: &str, tool: &str) -> String {
    format!(
        r#"{{"schema_version":0,"profile_id":"{id}","owner_id":"owner","name":"work","modules":{{"tools":["{tool}"]}}}}"#
    )
}

fn write_outside(root: &Path, id: &str, profile: &str, lock: &str) {
    let dir = root.join(id);
    std::fs::write(dir.join("profile.json"), profile).expect("profile");
    std::fs::write(dir.join("profile.lock.json"), lock).expect("lock");
}

#[test]
fn save_twice_records_a_timestamp_and_an_optional_note() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("first");
    scratch
        .store
        .save(&profile, Some("kept"), None)
        .expect("second");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history.len(), 2);
    assert!(history[1].timestamp() > 0);
    assert!(history[1].timestamp() >= history[0].timestamp());
    assert_eq!(history[0].note(), None);
    assert_eq!(history[1].note(), Some("kept"));
    let first = std::fs::read(scratch.root.join("p/versions/1/version.json")).expect("meta");
    let second = std::fs::read(scratch.root.join("p/versions/2/version.json")).expect("meta");
    let first_text = std::str::from_utf8(&first).expect("utf8");
    let second_text = std::str::from_utf8(&second).expect("utf8");
    assert!(!first_text.contains("note"));
    assert!(second_text.contains("\"note\""));
}

#[test]
fn plain_diff_names_the_one_tool() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["planner", "calendar"]);
    scratch.store.save(&second, None, None).expect("second");
    let diff = scratch.store.diff("p", 1, 2).expect("diff");
    assert_eq!(diff.to_string(), "calendar");
    assert_eq!(diff.tool_names(), &["calendar".to_string()]);
    assert!(!diff.to_string().contains("@@"));
    assert!(!diff.to_string().contains("diff --git"));
}

#[test]
fn rollback_restores_the_old_tree_and_keeps_the_later_version() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["planner", "calendar"]);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history.len(), 3);
    assert_eq!(history[2].profile_bytes(), history[0].profile_bytes());
    assert_eq!(history[2].lock_bytes(), history[0].lock_bytes());
    assert_eq!(history[1].id(), 2);
    assert_ne!(history[1].profile_bytes(), history[0].profile_bytes());
    assert!(history[2].timestamp() > 0);
}

#[test]
fn rollback_stops_when_an_outside_edit_is_present() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let path = scratch.root.join("p/profile.json");
    let mut bytes = std::fs::read(&path).expect("read");
    bytes.push(b'\n');
    std::fs::write(&path, &bytes).expect("edit");
    let err = err_only(scratch.store.rollback("p", 1, None), "rollback");
    assert_eq!(err, StoreError::OutsideEdit);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert_eq!(std::fs::read(&path).expect("still"), bytes);
}

#[test]
fn copy_writes_a_new_id_and_one_version() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch
        .store
        .save(&profile, Some("kept"), None)
        .expect("first");
    scratch.store.save(&profile, None, None).expect("second");
    scratch.store.copy("p", "q").expect("copy");
    let copied = scratch.store.history("q").expect("copied");
    assert_eq!(copied.len(), 1);
    assert_eq!(scratch.store.profile_at("q", 1).expect("load").id(), "q");
    assert_ne!(
        scratch.store.profile_at("q", 1).expect("load").id(),
        scratch.store.profile_at("p", 2).expect("source").id()
    );
    assert_eq!(scratch.store.history("p").expect("source").len(), 2);
    assert_eq!(copied[0].note(), None);
    assert_eq!(
        scratch.store.profile_at("q", 1).expect("load").tools(),
        &["planner".to_string()]
    );
    let err = err_only(scratch.store.copy("p", "p"), "same");
    assert_eq!(err, StoreError::SameId);
}

#[test]
fn kernel_has_no_hard_coded_domain_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rust_files(&root, &mut files);
    let names = ["software development", "research", "cad and simulation"];
    assert!(!files.is_empty());
    for path in files {
        let relative = path.strip_prefix(&root).expect("prefix");
        if relative
            .components()
            .any(|part| part.as_os_str() == "templates")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read").to_lowercase();
        for name in names {
            assert!(!text.contains(name), "{name} in {}", path.display());
        }
    }
}

fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().is_some_and(|name| name != "tests.rs")
        {
            files.push(path);
        }
    }
}

#[test]
fn outside_edit_stops_and_does_not_auto_merge() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let outside = profile_json("p", "theirs");
    write_outside(&scratch.root, "p", &outside, r#"{"kept":true}"#);
    let caller = sample("p", &["caller"]);
    let err = err_only(scratch.store.save(&caller, Some("nope"), None), "save");
    assert_eq!(err, StoreError::OutsideEdit);
    assert_eq!(
        save_conflict_labels(),
        ["Keep mine", "Keep theirs", "Save as copy"]
    );
    assert_eq!(SaveChoice::KeepMine.label(), "Keep mine");
    assert_eq!(SaveChoice::KeepTheirs.label(), "Keep theirs");
    assert_eq!(
        SaveChoice::SaveAsCopy { new_id: "q" }.label(),
        "Save as copy"
    );
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    let head = std::fs::read(scratch.root.join("p/profile.json")).expect("head");
    assert_eq!(head, outside.as_bytes());
    assert_eq!(
        scratch.store.profile_at("p", 1).expect("old").tools(),
        &["planner".to_string()]
    );
}

#[test]
fn keep_mine_writes_the_caller_profile() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    write_outside(
        &scratch.root,
        "p",
        &profile_json("p", "theirs"),
        r#"{"kept":true}"#,
    );
    let caller = sample("p", &["kept-mine"]);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::KeepMine))
        .expect("keep mine");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history.len(), 2);
    assert_eq!(
        scratch.store.profile_at("p", 2).expect("new").tools(),
        &["kept-mine".to_string()]
    );
    assert_eq!(
        scratch.store.profile_at("p", 1).expect("old").tools(),
        &["planner".to_string()]
    );
}

#[test]
fn keep_theirs_writes_the_outside_bytes() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let outside = profile_json("p", "theirs");
    let lock = "{}";
    write_outside(&scratch.root, "p", &outside, lock);
    let caller = sample("p", &["caller"]);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::KeepTheirs))
        .expect("keep theirs");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].profile_bytes(), outside.as_bytes());
    assert_eq!(history[1].lock_bytes(), lock.as_bytes());
    assert_eq!(
        scratch.store.profile_at("p", 2).expect("new").tools(),
        &["theirs".to_string()]
    );
}

#[test]
fn a_save_choice_without_an_outside_edit_is_refused() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let caller = sample("p", &["caller"]);
    for choice in [
        SaveChoice::KeepMine,
        SaveChoice::KeepTheirs,
        SaveChoice::SaveAsCopy { new_id: "q" },
    ] {
        let err = err_only(scratch.store.save(&caller, None, Some(choice)), "choice");
        assert_eq!(err, StoreError::ChoiceNeedsEdit);
        assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    }
    assert!(scratch.store.history("q").is_err());
}

#[test]
fn save_as_copy_keeps_the_pins_of_the_source_profile() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    let pin = crate::profile::pin_module("search", "1", b"bytes").expect("pin");
    scratch
        .store
        .save_with_pins(&profile, std::slice::from_ref(&pin), None, None)
        .expect("pin");
    let lock = std::fs::read_to_string(scratch.root.join("p/profile.lock.json")).expect("lock");
    write_outside(&scratch.root, "p", &profile_json("p", "theirs"), &lock);
    let caller = sample("p", &["copy-tool"]);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::SaveAsCopy { new_id: "q" }))
        .expect("copy");
    let copied = scratch.store.pins("q").expect("copy pins");
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].id(), "search");
    assert_eq!(copied[0].version(), "1");
    assert_eq!(copied[0].digest(), pin.digest());
    let source = scratch.store.pins("p").expect("source pins");
    assert_eq!(source.len(), 1);
    assert_eq!(source[0].id(), "search");
}

#[test]
fn save_as_copy_leaves_the_original_profile() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let outside = profile_json("p", "theirs");
    write_outside(&scratch.root, "p", &outside, r#"{"kept":true}"#);
    let caller = sample("p", &["copy-tool"]);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::SaveAsCopy { new_id: "q" }))
        .expect("copy");
    assert_eq!(scratch.store.history("p").expect("original").len(), 1);
    let head = std::fs::read(scratch.root.join("p/profile.json")).expect("head");
    assert_eq!(head, outside.as_bytes());
    let copied = scratch.store.history("q").expect("copy");
    assert_eq!(copied.len(), 1);
    assert_eq!(scratch.store.profile_at("q", 1).expect("load").id(), "q");
    assert_eq!(
        scratch.store.profile_at("q", 1).expect("load").tools(),
        &["copy-tool".to_string()]
    );
}

#[test]
fn codec_rejects_trailing_data() {
    let codec = StrictJson;
    assert!(codec.accept_strict(br#"{"a":1} true"#).is_err());
    assert!(codec.accept_strict(b"[]{}").is_err());
    assert!(codec.accept_strict(b"null null").is_err());
    let profile = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]}} true"#;
    assert!(codec.decode_profile(profile).is_err());
}

#[test]
fn partial_head_stops_the_save() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let head = scratch.root.join("p/profile.json");
    let before = std::fs::read(&head).expect("head");
    std::fs::remove_file(scratch.root.join("p/profile.lock.json")).expect("remove");
    let err = err_only(scratch.store.save(&profile, None, None), "partial");
    assert_eq!(err, StoreError::OutsideEdit);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert_eq!(std::fs::read(&head).expect("still"), before);
    assert!(!scratch.root.join("p/profile.lock.json").exists());
    assert!(!scratch.root.join("p/versions/2").exists());
}

#[test]
fn keep_theirs_rejects_non_strict_bytes() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let bad = br#"{"a":1} true"#;
    write_outside(
        &scratch.root,
        "p",
        std::str::from_utf8(bad).expect("utf8"),
        "{}",
    );
    let caller = sample("p", &["caller"]);
    let err = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::KeepTheirs)),
        "keep",
    );
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert_eq!(
        std::fs::read(scratch.root.join("p/profile.json")).expect("head"),
        bad
    );
    assert!(!scratch.root.join("p/versions/2").exists());
}

#[test]
fn keep_theirs_rejects_schema_invalid_bytes() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let caller = sample("p", &["caller"]);
    let bodies = [
        r#"{"schema_version":1,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["theirs"]}}"#,
        r#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["theirs"]},"extra":1}"#,
        r#"{"schema_version":0,"profile_id":"a/b","owner_id":"owner","name":"work","modules":{"tools":["theirs"]}}"#,
    ];
    for body in bodies {
        write_outside(&scratch.root, "p", body, "{}");
        let err = err_only(
            scratch
                .store
                .save(&caller, None, Some(SaveChoice::KeepTheirs)),
            "schema",
        );
        assert_eq!(err, StoreError::Codec);
        assert_eq!(scratch.store.history("p").expect("history").len(), 1);
        assert_eq!(
            std::fs::read(scratch.root.join("p/profile.json")).expect("head"),
            body.as_bytes()
        );
        assert!(!scratch.root.join("p/versions/2").exists());
    }
}

#[test]
fn keep_theirs_rejects_a_different_profile_id() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let outside = r#"{"schema_version":0,"profile_id":"q","owner_id":"owner","name":"work","modules":{"tools":["theirs"]}}"#;
    write_outside(&scratch.root, "p", outside, "{}");
    let caller = sample("p", &["caller"]);
    let err = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::KeepTheirs)),
        "id",
    );
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert_eq!(
        std::fs::read(scratch.root.join("p/profile.json")).expect("head"),
        outside.as_bytes()
    );
    assert!(!scratch.root.join("p/versions/2").exists());
}

#[test]
fn save_as_copy_rejects_the_same_id_and_an_existing_id() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    let other = sample("q", &["planner"]);
    scratch.store.save(&profile, None, None).expect("p");
    scratch.store.save(&other, None, None).expect("q");
    write_outside(&scratch.root, "p", &profile_json("p", "theirs"), "{}");
    let caller = sample("p", &["caller"]);
    let same = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::SaveAsCopy { new_id: "p" })),
        "same",
    );
    assert_eq!(same, StoreError::SameId);
    let exists = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::SaveAsCopy { new_id: "q" })),
        "exists",
    );
    assert_eq!(exists, StoreError::ProfileExists);
    assert_eq!(scratch.store.history("p").expect("p").len(), 1);
    assert_eq!(scratch.store.history("q").expect("q").len(), 1);
    assert!(!scratch.root.join("p/versions/2").exists());
    assert!(!scratch.root.join("q/versions/2").exists());
}

#[test]
fn copy_rejects_an_existing_id() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("p");
    scratch
        .store
        .save(&sample("q", &["calendar"]), None, None)
        .expect("q");
    let err = err_only(scratch.store.copy("p", "q"), "exists");
    assert_eq!(err, StoreError::ProfileExists);
    assert_eq!(scratch.store.history("p").expect("p").len(), 1);
    assert_eq!(scratch.store.history("q").expect("q").len(), 1);
    assert_eq!(
        scratch.store.profile_at("q", 1).expect("q").tools(),
        &["calendar".to_string()]
    );
}

#[test]
fn unknown_version_is_refused() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    assert_eq!(
        err_only(scratch.store.profile_at("p", 2), "at"),
        StoreError::UnknownVersion
    );
    assert_eq!(
        err_only(scratch.store.rollback("p", 2, None), "rollback"),
        StoreError::UnknownVersion
    );
    assert_eq!(
        err_only(scratch.store.diff("p", 1, 2), "diff"),
        StoreError::UnknownVersion
    );
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert!(!scratch.root.join("p/versions/2").exists());
}

#[test]
fn bad_id_is_refused() {
    assert_eq!(
        err_only(Profile::new("a/b", "owner", "work", Vec::new()), "slash"),
        StoreError::BadId
    );
    assert_eq!(
        err_only(Profile::new("..", "owner", "work", Vec::new()), "dot"),
        StoreError::BadId
    );
    assert_eq!(
        err_only(Profile::new("", "owner", "work", Vec::new()), "empty"),
        StoreError::BadId
    );
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    assert_eq!(
        err_only(scratch.store.copy("p", "a/b"), "copy"),
        StoreError::BadId
    );
    assert_eq!(
        err_only(scratch.store.copy("p", ".."), "copy-dot"),
        StoreError::BadId
    );
    write_outside(&scratch.root, "p", &profile_json("p", "theirs"), "{}");
    let err = err_only(
        scratch.store.save(
            &profile,
            None,
            Some(SaveChoice::SaveAsCopy { new_id: "a/b" }),
        ),
        "save-copy",
    );
    assert_eq!(err, StoreError::BadId);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert!(!scratch.root.join("a").exists());
}

#[test]
fn codec_rejects_duplicate_keys() {
    let codec = StrictJson;
    assert!(codec.accept_strict(br#"{"a":1,"a":2}"#).is_err());
    assert!(codec.accept_strict(br#"{"a":{"a":1}}"#).is_ok());
    let profile = br#"{"schema_version":0,"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]}}"#;
    assert!(codec.decode_profile(profile).is_err());
}

#[test]
fn codec_rejects_a_trailing_comma() {
    let codec = StrictJson;
    assert!(codec.accept_strict(br#"{"a":1,}"#).is_err());
    assert!(codec.accept_strict(br#"[1,]"#).is_err());
}

#[test]
fn codec_rejects_a_comment() {
    let codec = StrictJson;
    assert!(codec.accept_strict(br#"{"a":1}//no"#).is_err());
    assert!(codec.accept_strict(br#"{"a":/*no*/1}"#).is_err());
}

#[test]
fn codec_rejects_a_leading_zero() {
    let codec = StrictJson;
    assert!(codec.accept_strict(br#"{"a":01}"#).is_err());
    assert!(codec.accept_strict(br#"{"a":0}"#).is_ok());
}

#[test]
fn codec_rejects_an_unknown_profile_key() {
    let codec = StrictJson;
    let extra = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]},"extra":1}"#;
    assert!(codec.decode_profile(extra).is_err());
    let nested = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[],"model":1}}"#;
    assert!(codec.decode_profile(nested).is_err());
}

#[test]
fn a_valid_model_round_trips_and_a_bad_model_fails() {
    let codec = StrictJson;
    let model = ModelRef::new(LocalKind::Ollama, "llama3.1:8b").expect("name");
    let profile = Profile::new_with_model(
        "p",
        "owner",
        "work",
        vec!["planner".to_string()],
        Some(model.clone()),
    )
    .expect("profile");
    let bytes = codec.encode_profile(&profile).expect("encode");
    let back = codec.decode_profile(&bytes).expect("decode");
    assert_eq!(back.model(), Some(&model));
    let text = std::str::from_utf8(&bytes).expect("utf8");
    assert!(text.contains("\"kind\":\"ollama\""));
    assert!(!text.contains("127.0.0.1"));
    let bad = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[],"model":{"kind":"ollama","name":"a..b"}}}"#;
    assert!(codec.decode_profile(bad).is_err());
    let blank = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[],"model":{"kind":"llama_cpp","name":" "}}}"#;
    assert!(codec.decode_profile(blank).is_err());
    let kind = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[],"model":{"kind":"remote","name":"ok"}}}"#;
    assert!(codec.decode_profile(kind).is_err());
    assert!(ModelRef::new(LocalKind::LlamaCpp, "has\u{200E}bidi").is_none());
    let bad_name = Profile::new_with_model(
        "p",
        "owner",
        "work",
        Vec::new(),
        Some(ModelRef {
            kind: LocalKind::Ollama,
            name: "..".to_string(),
            loop_depth: None,
        }),
    );
    assert!(matches!(bad_name, Err(StoreError::BadModel)));
}

#[test]
fn loop_depth_loads_from_old_json_and_rejects_bad_values() {
    let codec = StrictJson;
    let old = model_profile_json(r#"{"kind":"ollama","name":"llama3"}"#);
    let loaded = codec.decode_profile(&old).expect("old");
    assert_eq!(loaded.model().expect("model").loop_depth, None);
    let model = ModelRef::new(LocalKind::Ollama, "llama3")
        .expect("name")
        .with_loop_depth(LoopDepth::new(4));
    let profile =
        Profile::new_with_model("p", "o", "n", Vec::new(), Some(model.clone())).expect("profile");
    let bytes = codec.encode_profile(&profile).expect("encode");
    let text = std::str::from_utf8(&bytes).expect("utf8");
    assert!(text.contains("\"loop_depth\":4"));
    assert_eq!(
        codec.decode_profile(&bytes).expect("round").model(),
        Some(&model)
    );
    let plain = ModelRef::new(LocalKind::LlamaCpp, "local").expect("name");
    let stored = Profile::new_with_model("p", "o", "n", Vec::new(), Some(plain)).expect("profile");
    let encoded = codec.encode_profile(&stored).expect("encode");
    assert!(!std::str::from_utf8(&encoded)
        .expect("utf8")
        .contains("loop_depth"));
    for bad in [
        r#"{"kind":"ollama","loop_depth":0,"name":"llama3"}"#,
        r#"{"kind":"ollama","loop_depth":9,"name":"llama3"}"#,
        r#"{"kind":"ollama","loop_depth":"4","name":"llama3"}"#,
        r#"{"kind":"ollama","loop_depth":4.0,"name":"llama3"}"#,
        r#"{"kind":"ollama","name":"llama3","extra":1}"#,
        r#"{"kind":"ollama","loop_depth":4,"loop_depth":4,"name":"llama3"}"#,
    ] {
        assert!(
            codec.decode_profile(&model_profile_json(bad)).is_err(),
            "{bad}"
        );
    }
}

fn model_profile_json(model: &str) -> Vec<u8> {
    format!(
        r#"{{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{{"tools":[],"model":{model}}}}}"#
    )
    .into_bytes()
}

#[test]
fn the_store_lists_the_latest_profile() {
    let mut scratch = Scratch::new();
    let model = ModelRef::new(LocalKind::LlamaCpp, "local/model").expect("name");
    let profile = Profile::new_with_model("home", "owner", "Home", Vec::new(), Some(model.clone()))
        .expect("profile");
    scratch.store.save(&profile, None, None).expect("save");
    let listed = scratch.store.list().expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "home");
    assert_eq!(listed[0].name, "Home");
    assert_eq!(listed[0].model.as_ref(), Some(&model));
    assert_eq!(listed[0].version, 1);
    assert!(!listed[0].offline_only);
    assert!(listed[0].needs_network.is_empty());
    let latest = scratch.store.latest("home").expect("latest");
    assert_eq!(latest.id(), 1);
}

#[test]
fn codec_rejects_a_schema_version_other_than_zero() {
    let codec = StrictJson;
    let bytes = br#"{"schema_version":1,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]}}"#;
    assert!(codec.decode_profile(bytes).is_err());
}

#[test]
fn codec_round_trips_a_profile() {
    let codec = StrictJson;
    let profile = sample("p", &["planner"]);
    let bytes = codec.encode_profile(&profile).expect("encode");
    let back = codec.decode_profile(&bytes).expect("decode");
    assert_eq!(back.id(), profile.id());
    assert_eq!(back.owner_id(), profile.owner_id());
    assert_eq!(back.name(), profile.name());
    assert_eq!(back.tools(), profile.tools());
    assert!(back.model().is_none());
    assert_eq!(
        bytes,
        br#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["planner"]},"offline_only":false,"prompt":"","persona":"","policy":{}}"#
    );
    assert_eq!(codec.encode_lock(), b"{}");
    let reordered = br#"{"name":"work","modules":{"tools":["planner"]},"owner_id":"owner","profile_id":"p","schema_version":0}"#;
    assert_eq!(
        codec.decode_profile(reordered).expect("order").tools(),
        &["planner".to_string()]
    );
    assert!(codec.accept_strict(b"true").is_ok());
    assert!(codec.accept_strict(b"trueblue").is_err());
    assert!(codec.accept_strict(b"\"\n\"").is_err());
    let meta = codec.encode_version(1, None);
    assert!(!std::str::from_utf8(&meta).expect("utf8").contains("note"));
    let (timestamp, note) = codec.decode_version(&meta).expect("version");
    assert_eq!(timestamp, 1);
    assert_eq!(note, None);
}

#[test]
fn store_encodes_through_the_codec_port() {
    let source = include_str!("store.rs");
    assert!(!source.contains("\"schema_version\""));
    assert!(!source.contains("\"profile_id\""));
    assert!(!source.contains("\"modules\""));
    assert!(!source.contains("merge"));
    let open = source.find("fn open").expect("open");
    assert!(!source[..open].contains("StrictJson"));
    let body = &source[open..];
    let next = body.find("\n    pub fn ").expect("next");
    assert!(body[..next].contains("StrictJson"));
    assert!(!body[next..].contains("StrictJson"));
    assert!(source.contains("dyn ProfileCodec"));
}

#[cfg(unix)]
fn perm_bits(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(path)
        .expect("meta")
        .permissions()
        .mode()
        & 0o777
}

#[cfg(unix)]
#[test]
fn new_profile_files_are_owner_only() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    assert_eq!(perm_bits(&scratch.root.join("p")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("p/versions")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("p/versions/1")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("p/profile.json")), 0o600);
    assert_eq!(perm_bits(&scratch.root.join("p/profile.lock.json")), 0o600);
    assert_eq!(
        perm_bits(&scratch.root.join("p/versions/1/profile.json")),
        0o600
    );
}

#[cfg(unix)]
#[test]
fn symlinked_profile_dir_is_an_error() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    let real = scratch.root.join("p");
    let moved = scratch.root.join("p-real");
    std::fs::rename(&real, &moved).expect("rename");
    std::os::unix::fs::symlink(&moved, &real).expect("link");
    assert_eq!(err_only(scratch.store.history("p"), "dir"), StoreError::Io);
}

#[cfg(unix)]
#[test]
fn symlinked_versions_dir_is_an_error() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    let versions = scratch.root.join("p/versions");
    let moved = scratch.root.join("p/versions-real");
    std::fs::rename(&versions, &moved).expect("rename");
    std::os::unix::fs::symlink(&moved, &versions).expect("link");
    assert_eq!(
        err_only(scratch.store.history("p"), "versions"),
        StoreError::Io
    );
}

#[cfg(unix)]
#[test]
fn fifo_profile_file_does_not_block() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    let path = scratch.root.join("p/versions/1/profile.json");
    std::fs::remove_file(&path).expect("remove");
    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("mkfifo");
    assert!(status.success());
    assert_eq!(err_only(scratch.store.history("p"), "fifo"), StoreError::Io);
}

#[cfg(unix)]
#[test]
fn hard_linked_profile_file_is_an_error() {
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    let head = scratch.root.join("p/profile.json");
    std::fs::hard_link(&head, scratch.root.join("p/profile-link.json")).expect("link");
    assert_eq!(
        err_only(
            scratch
                .store
                .save(&sample("p", &["planner", "next"]), None, None),
            "nlink"
        ),
        StoreError::Io
    );
}

#[cfg(unix)]
#[test]
fn loose_profile_modes_are_tightened() {
    use std::os::unix::fs::PermissionsExt;
    let mut scratch = Scratch::new();
    scratch
        .store
        .save(&sample("p", &["planner"]), None, None)
        .expect("save");
    let dir = scratch.root.join("p");
    let versions = scratch.root.join("p/versions");
    let head = scratch.root.join("p/profile.json");
    let version_file = scratch.root.join("p/versions/1/profile.json");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("dir");
    std::fs::set_permissions(&versions, std::fs::Permissions::from_mode(0o755)).expect("versions");
    std::fs::set_permissions(&head, std::fs::Permissions::from_mode(0o644)).expect("file");
    std::fs::set_permissions(&version_file, std::fs::Permissions::from_mode(0o644))
        .expect("version");
    scratch.store.history("p").expect("history");
    assert_eq!(perm_bits(&version_file), 0o600);
    scratch
        .store
        .save(&sample("p", &["planner", "next"]), None, None)
        .expect("again");
    assert_eq!(perm_bits(&head), 0o600);
    assert_eq!(perm_bits(&dir), 0o700);
    assert_eq!(perm_bits(&versions), 0o700);
    crate::owner_fs::fsync_dir(&versions).expect("fsync");
}

#[test]
fn keep_theirs_rejects_a_foreign_lock() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    write_outside(
        &scratch.root,
        "p",
        &profile_json("p", "theirs"),
        r#"{"kept":true}"#,
    );
    let caller = sample("p", &["caller"]);
    let err = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::KeepTheirs)),
        "lock",
    );
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
}

#[test]
fn keep_mine_recovers_a_foreign_lock() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    write_outside(
        &scratch.root,
        "p",
        &profile_json("p", "theirs"),
        r#"{"kept":true}"#,
    );
    let caller = sample("p", &["kept-mine"]);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::KeepMine))
        .expect("keep mine");
    assert!(scratch.store.pins("p").expect("pins").is_empty());
    assert_eq!(
        scratch.store.profile_at("p", 2).expect("new").tools(),
        &["kept-mine".to_string()]
    );
}

#[test]
fn keep_mine_recovers_a_committed_foreign_lock() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let foreign = r#"{"kept":true}"#;
    std::fs::write(scratch.root.join("p/profile.lock.json"), foreign).expect("head");
    std::fs::write(scratch.root.join("p/versions/1/profile.lock.json"), foreign).expect("version");
    let caller = sample("p", &["kept-mine"]);
    let err = err_only(scratch.store.save(&caller, None, None), "none");
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::KeepMine))
        .expect("keep mine");
    assert!(scratch.store.pins("p").expect("pins").is_empty());
    assert_eq!(
        scratch.store.profile_at("p", 2).expect("new").tools(),
        &["kept-mine".to_string()]
    );
}

#[test]
fn keep_theirs_and_save_as_copy_need_an_outside_edit_on_a_foreign_lock() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let foreign = r#"{"kept":true}"#;
    std::fs::write(scratch.root.join("p/profile.lock.json"), foreign).expect("head");
    std::fs::write(scratch.root.join("p/versions/1/profile.lock.json"), foreign).expect("version");
    let caller = sample("p", &["caller"]);
    let theirs = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::KeepTheirs)),
        "theirs",
    );
    assert_eq!(theirs, StoreError::Codec);
    let copy = err_only(
        scratch
            .store
            .save(&caller, None, Some(SaveChoice::SaveAsCopy { new_id: "q" })),
        "copy",
    );
    assert_eq!(copy, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert!(scratch.store.history("q").is_err());
}

#[test]
fn save_with_pins_keeps_the_caller_pins_on_keep_mine() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    write_outside(&scratch.root, "p", &profile_json("p", "theirs"), "{}");
    let pin = crate::profile::pin_module("search", "1", b"bytes").expect("pin");
    let caller = sample("p", &["kept-mine"]);
    scratch
        .store
        .save_with_pins(
            &caller,
            std::slice::from_ref(&pin),
            None,
            Some(SaveChoice::KeepMine),
        )
        .expect("keep mine");
    let pins = scratch.store.pins("p").expect("pins");
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].id(), "search");
}

#[test]
fn save_with_pins_rejects_duplicate_module_ids() {
    let mut scratch = Scratch::new();
    let profile = sample("p", &["planner"]);
    scratch.store.save(&profile, None, None).expect("save");
    let first = crate::profile::pin_module("search", "1", b"bytes").expect("first");
    let second = crate::profile::pin_module("search", "2", b"other").expect("second");
    let err = err_only(
        scratch
            .store
            .save_with_pins(&profile, &[first, second], None, None),
        "dup",
    );
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 1);
    assert!(scratch.store.pins("p").expect("pins").is_empty());
}

#[test]
fn a_missing_offline_only_field_loads_as_false() {
    let codec = StrictJson;
    let old = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]}}"#;
    let loaded = codec.decode_profile(old).expect("old");
    assert!(!loaded.offline_only());
}

#[test]
fn offline_only_round_trips_and_rejects_a_bad_type() {
    let codec = StrictJson;
    let profile = sample("p", &["planner"]).with_offline_only(true);
    let bytes = codec.encode_profile(&profile).expect("encode");
    let text = std::str::from_utf8(&bytes).expect("utf8");
    assert!(text.contains("\"offline_only\":true"));
    assert!(codec.decode_profile(&bytes).expect("round").offline_only());
    let bad = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]},"offline_only":"true"}"#;
    assert!(codec.decode_profile(bad).is_err());
}

#[test]
fn offline_only_survives_history_rollback_copy_and_save_choices() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(true);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["planner", "calendar"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    assert!(scratch.store.profile_at("p", 1).expect("v1").offline_only());
    scratch.store.rollback("p", 1, None).expect("rollback");
    assert!(scratch
        .store
        .profile_at("p", 3)
        .expect("rolled")
        .offline_only());
    scratch.store.copy("p", "q").expect("copy");
    assert!(scratch
        .store
        .profile_at("q", 1)
        .expect("copy")
        .offline_only());

    write_outside(
        &scratch.root,
        "p",
        r#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["theirs"]},"offline_only":true}"#,
        "{}",
    );
    let mine = sample("p", &["mine"]).with_offline_only(true);
    scratch
        .store
        .save(&mine, None, Some(SaveChoice::KeepMine))
        .expect("keep mine");
    assert!(scratch
        .store
        .profile_at("p", scratch.store.latest("p").expect("latest").id())
        .expect("mine")
        .offline_only());

    write_outside(
        &scratch.root,
        "p",
        r#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["theirs"]},"offline_only":true}"#,
        "{}",
    );
    let caller = sample("p", &["caller"]).with_offline_only(false);
    scratch
        .store
        .save(&caller, None, Some(SaveChoice::KeepTheirs))
        .expect("keep theirs");
    assert!(scratch
        .store
        .profile_at("p", scratch.store.latest("p").expect("latest").id())
        .expect("theirs")
        .offline_only());

    write_outside(
        &scratch.root,
        "p",
        r#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["disk"]},"offline_only":true}"#,
        "{}",
    );
    let copy_src = sample("p", &["copy"]).with_offline_only(true);
    scratch
        .store
        .save(
            &copy_src,
            None,
            Some(SaveChoice::SaveAsCopy { new_id: "r" }),
        )
        .expect("save as copy");
    assert!(scratch
        .store
        .profile_at("r", 1)
        .expect("copied")
        .offline_only());
}

#[test]
fn rollback_keeps_offline_only_on_when_the_old_flag_is_false() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(false);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["calendar"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let rolled = scratch.store.profile_at("p", 3).expect("rolled");
    assert!(rolled.offline_only());
    assert_eq!(rolled.tools(), &["planner".to_string()]);
    let history = scratch.store.history("p").expect("history");
    assert_ne!(history[2].profile_bytes(), history[0].profile_bytes());
    assert_eq!(history[2].lock_bytes(), history[0].lock_bytes());
}

#[test]
fn rollback_keeps_offline_only_on_when_the_old_file_has_no_field() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]);
    scratch.store.save(&first, None, None).expect("first");
    let old = scratch.root.join("p/versions/1/profile.json");
    let missing = br#"{"schema_version":0,"profile_id":"p","owner_id":"owner","name":"work","modules":{"tools":["planner"]}}"#;
    std::fs::write(&old, missing).expect("old");
    std::fs::write(scratch.root.join("p/profile.json"), missing).expect("head");
    let second = sample("p", &["calendar"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let rolled = scratch.store.profile_at("p", 3).expect("rolled");
    assert!(rolled.offline_only());
    assert_eq!(rolled.tools(), &["planner".to_string()]);
}

#[test]
fn rollback_from_false_to_an_old_true_restores_true() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(true);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["calendar"]).with_offline_only(false);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history[2].profile_bytes(), history[0].profile_bytes());
    assert!(scratch
        .store
        .profile_at("p", 3)
        .expect("rolled")
        .offline_only());
}

#[test]
fn rollback_from_false_to_false_keeps_the_exact_bytes() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(false);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["calendar"]).with_offline_only(false);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let history = scratch.store.history("p").expect("history");
    assert_eq!(history[2].profile_bytes(), history[0].profile_bytes());
    assert_eq!(history[2].lock_bytes(), history[0].lock_bytes());
}

#[test]
fn rollback_that_keeps_offline_only_on_keeps_the_old_pins() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(false);
    let pin = crate::profile::pin_module("search", "1", b"bytes").expect("pin");
    scratch
        .store
        .save_with_pins(&first, std::slice::from_ref(&pin), None, None)
        .expect("first");
    let second = sample("p", &["calendar"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("p", 1, None).expect("rollback");
    let pins = scratch.store.pins("p").expect("pins");
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].id(), "search");
    assert!(scratch
        .store
        .profile_at("p", 3)
        .expect("rolled")
        .offline_only());
}

#[test]
fn rollback_stops_when_the_current_flag_cannot_be_read() {
    let mut scratch = Scratch::new();
    let first = sample("p", &["planner"]).with_offline_only(false);
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("p", &["calendar"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    let bad = b"not-json";
    std::fs::write(scratch.root.join("p/profile.json"), bad).expect("head");
    std::fs::write(scratch.root.join("p/versions/2/profile.json"), bad).expect("latest");
    let err = err_only(scratch.store.rollback("p", 1, None), "rollback");
    assert_eq!(err, StoreError::Codec);
    assert_eq!(scratch.store.history("p").expect("history").len(), 2);
}

#[test]
fn missing_prompt_persona_and_policy_load_as_empty() {
    let codec = StrictJson;
    let old = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]}}"#;
    let loaded = codec.decode_profile(old).expect("old");
    assert_eq!(loaded.prompt(), "");
    assert_eq!(loaded.persona(), "");
    assert!(loaded.policy().is_empty());
    assert_eq!(loaded.loop_rule("read_note"), crate::safety::Rule::Deny);
}

#[test]
fn prompt_persona_and_policy_round_trip_and_reject_a_bad_rule() {
    let codec = StrictJson;
    let mut policy = std::collections::BTreeMap::new();
    policy.insert("read_note".to_string(), crate::safety::Rule::Allow);
    let profile = sample("p", &["read_note"])
        .with_prompt("Ask first.")
        .with_persona("Careful.")
        .with_policy(policy);
    let bytes = codec.encode_profile(&profile).expect("encode");
    let loaded = codec.decode_profile(&bytes).expect("round");
    assert_eq!(loaded.prompt(), "Ask first.");
    assert_eq!(loaded.persona(), "Careful.");
    assert_eq!(
        loaded.policy().get("read_note"),
        Some(&crate::safety::Rule::Allow)
    );
    assert_eq!(loaded.loop_rule("read_note"), crate::safety::Rule::Allow);
    assert_eq!(loaded.loop_rule("list_notes"), crate::safety::Rule::Deny);
    let bad = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[]},"policy":{"read_note":"yes"}}"#;
    assert!(codec.decode_profile(bad).is_err());
}

#[test]
fn a_declared_tool_without_a_stored_rule_stays_ask() {
    let profile = sample("p", &["read_note"]);
    assert_eq!(profile.loop_rule("read_note"), crate::safety::Rule::Ask);
    assert_eq!(profile.loop_rule("fetch_page"), crate::safety::Rule::Deny);
}

#[test]
fn loop_rule_denies_a_tool_that_is_not_on_the_list() {
    let mut policy = std::collections::BTreeMap::new();
    policy.insert("list_notes".to_string(), crate::safety::Rule::Allow);
    let profile = sample("p", &["read_note"]).with_policy(policy);
    assert_eq!(profile.loop_rule("list_notes"), crate::safety::Rule::Deny);
    assert_eq!(profile.loop_rule("read_note"), crate::safety::Rule::Ask);
}

#[test]
fn decode_strips_an_undeclared_allow_and_rejects_bad_prompt_text() {
    let codec = StrictJson;
    let raw = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":["read_note"]},"policy":{"list_notes":"allow","read_note":"ask"}}"#;
    let loaded = codec.decode_profile(raw).expect("decode");
    assert_eq!(loaded.policy().get("list_notes"), None);
    assert_eq!(
        loaded.policy().get("read_note"),
        Some(&crate::safety::Rule::Ask)
    );
    assert_eq!(loaded.loop_rule("list_notes"), crate::safety::Rule::Deny);
    let nul = b"{\"schema_version\":0,\"profile_id\":\"p\",\"owner_id\":\"o\",\"name\":\"n\",\"modules\":{\"tools\":[]},\"prompt\":\"bad\\u0000text\"}";
    assert!(codec.decode_profile(nul).is_err());
    let control = b"{\"schema_version\":0,\"profile_id\":\"p\",\"owner_id\":\"o\",\"name\":\"n\",\"modules\":{\"tools\":[]},\"persona\":\"bad\\btext\"}";
    assert!(codec.decode_profile(control).is_err());
}

#[test]
fn copy_and_save_keep_prompt_persona_and_policy() {
    let mut scratch = Scratch::new();
    let mut policy = std::collections::BTreeMap::new();
    policy.insert("read_note".to_string(), crate::safety::Rule::Ask);
    let profile = sample("p", &["read_note"])
        .with_prompt("Ask first.")
        .with_persona("Careful.")
        .with_policy(policy);
    scratch.store.save(&profile, None, None).expect("save");
    let loaded = scratch.store.profile_at("p", 1).expect("load");
    assert_eq!(loaded.prompt(), "Ask first.");
    assert_eq!(loaded.persona(), "Careful.");
    assert_eq!(
        loaded.policy().get("read_note"),
        Some(&crate::safety::Rule::Ask)
    );
    scratch.store.copy("p", "q").expect("copy");
    let copied = scratch.store.profile_at("q", 1).expect("copy load");
    assert_eq!(copied.prompt(), "Ask first.");
    assert_eq!(copied.persona(), "Careful.");
    assert_eq!(
        copied.policy().get("read_note"),
        Some(&crate::safety::Rule::Ask)
    );
}

#[test]
fn a_hosted_model_round_trips_kind_name_and_key_name() {
    let codec = StrictJson;
    let hosted = crate::hosted_profile::HostedModelRef::new(
        crate::hosted_profile::HostedKind::OpenAi,
        "gpt-test",
        "openai/home",
    )
    .expect("hosted");
    let profile = sample("p", &["planner"])
        .with_hosted_model(Some(hosted.clone()))
        .expect("hosted profile");
    let bytes = codec.encode_profile(&profile).expect("encode");
    let text = std::str::from_utf8(&bytes).expect("utf8");
    assert!(text.contains("\"kind\":\"openai\""));
    assert!(text.contains("\"name\":\"gpt-test\""));
    assert!(text.contains("\"key_name\":\"openai/home\""));
    assert!(!text.contains("loop_depth"));
    let back = codec.decode_profile(&bytes).expect("decode");
    assert_eq!(back.hosted_model(), Some(&hosted));
    assert!(back.model().is_none());
    assert!(back.hosted_ready());
}

#[test]
fn the_codec_refuses_bedrock_a_secret_field_and_offline_hosted() {
    let codec = StrictJson;
    let bedrock =
        model_profile_json(r#"{"kind":"bedrock","name":"bedrock-test","key_name":"openai/home"}"#);
    assert!(codec.decode_profile(&bedrock).is_err());
    let extra_field = ["api", "_key"].concat();
    let extra_json = format!(
        "{{\"kind\":\"openai\",\"name\":\"gpt-test\",\"key_name\":\"openai/home\",\"{extra_field}\":\"not-a-name\"}}"
    );
    let secret_field = model_profile_json(&extra_json);
    assert!(codec.decode_profile(&secret_field).is_err());
    let local_keys = model_profile_json(r#"{"kind":"openai","name":"gpt-test"}"#);
    assert!(codec.decode_profile(&local_keys).is_err());
    let mismatch =
        model_profile_json(r#"{"kind":"openai","name":"gpt-test","key_name":"anthropic/home"}"#);
    assert!(codec.decode_profile(&mismatch).is_err());
    let hosted =
        crate::hosted_profile::parse_hosted_model("anthropic", "claude-test", "anthropic/home")
            .expect("hosted");
    let offline = sample("p", &[])
        .with_hosted_model(Some(hosted))
        .expect("hosted")
        .with_offline_only(true);
    assert!(offline.hosted_model().is_none());
    assert!(!offline.hosted_ready());
    let raw = br#"{"schema_version":0,"profile_id":"p","owner_id":"o","name":"n","modules":{"tools":[],"model":{"kind":"openai","name":"gpt-test","key_name":"openai/home"}},"offline_only":true}"#;
    assert!(codec.decode_profile(raw).is_err());
}

#[test]
fn the_store_saves_a_hosted_model_and_refuses_offline_ready() {
    let mut scratch = Scratch::new();
    let hosted = crate::hosted_profile::parse_hosted_model("openai", "gpt-test", "openai/home")
        .expect("hosted");
    let profile = sample("home", &["read_note"])
        .with_hosted_model(Some(hosted.clone()))
        .expect("hosted");
    scratch.store.save(&profile, None, None).expect("save");
    let loaded = scratch.store.profile_at("home", 1).expect("load");
    assert_eq!(loaded.hosted_model(), Some(&hosted));
    assert!(loaded.hosted_ready());
    scratch.store.copy("home", "away").expect("copy");
    let copied = scratch.store.profile_at("away", 1).expect("copy");
    assert_eq!(copied.hosted_model(), Some(&hosted));
    let offline = sample("offline", &[]).with_offline_only(true);
    assert!(offline.with_hosted_model(Some(hosted)).is_err());
}

#[test]
fn rollback_that_keeps_offline_only_drops_a_hosted_model() {
    let mut scratch = Scratch::new();
    let hosted = crate::hosted_profile::parse_hosted_model("openai", "gpt-test", "openai/home")
        .expect("hosted");
    let first = sample("home", &["read_note"])
        .with_hosted_model(Some(hosted))
        .expect("hosted");
    scratch.store.save(&first, None, None).expect("first");
    let second = sample("home", &["read_note"]).with_offline_only(true);
    scratch.store.save(&second, None, None).expect("second");
    scratch.store.rollback("home", 1, None).expect("rollback");
    let rolled = scratch.store.profile_at("home", 3).expect("rolled");
    assert!(rolled.offline_only());
    assert!(rolled.hosted_model().is_none());
    assert!(!rolled.hosted_ready());
}
