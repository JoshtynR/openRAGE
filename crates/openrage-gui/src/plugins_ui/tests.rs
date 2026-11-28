use std::sync::Arc;

use rage_rpf::{ArchiveWriter, Rpf7};
use slint::Model;

use super::*;
use crate::test_env::{Scratch, main_window};

#[test]
fn a_plain_file_is_read_for_the_preview() {
    let dir = Scratch::new("plugins-ui-plain");
    let path = dir.write("a.bin", b"bytes");
    assert_eq!(read_plain_for_preview(&path), Some(b"bytes".to_vec()));
    assert_eq!(read_plain_for_preview(&dir.path().join("missing")), None);
}

#[test]
fn an_archive_file_is_read_for_the_preview() {
    let dir = Scratch::new("plugins-ui-archive");
    let mut writer = ArchiveWriter::new();
    writer.add_file("x.bin", b"inside".to_vec()).expect("added");
    let path = dir.write("a.rpf", &writer.build().expect("built"));
    let rpf = Arc::new(Rpf7::open(&path, None).expect("opens"));
    let id = rpf.find_child(Rpf7::ROOT, "x.bin").expect("entry");
    assert_eq!(preview_bytes(Node::ArchiveFile(Arc::clone(&rpf), id)), Some(b"inside".to_vec()));
    assert_eq!(preview_bytes(Node::PlainFile(dir.write("p.bin", b"plain"))), Some(b"plain".to_vec()));
}

#[test]
fn folders_have_no_bytes_for_a_plugin() {
    let dir = Scratch::new("plugins-ui-folder");
    assert_eq!(preview_bytes(Node::Dir(dir.path().to_path_buf())), None);
}

#[test]
fn a_plugin_is_not_asked_without_an_open_game_or_about_a_missing_file() {
    let dir = Scratch::new("plugins-ui-ask");
    let none = plugins::GameContext { dir: None, keys: None };
    assert!(plugin_preview("demo", true, &none, "a.bin").is_none());
    let game = plugins::GameContext { dir: Some(dir.path().to_path_buf()), keys: None };
    assert!(plugin_preview("demo", true, &game, "missing.bin").is_none());
}

#[test]
fn a_fallback_plugin_is_not_asked_about_text() {
    let dir = Scratch::new("plugins-ui-fallback");
    dir.write("a.txt", b"plain readable text\n");
    dir.write("b.bin", &[0, 1, 2, 3, 0xFF, 0xFE, 0, 0]);
    let game = plugins::GameContext { dir: Some(dir.path().to_path_buf()), keys: None };
    assert!(plugin_preview("demo", false, &game, "a.txt").is_none());
    let result = plugin_preview("demo", false, &game, "b.bin").expect("asked about binary data");
    assert_eq!(result.info, vec![("Plugin error".to_owned(), "plugins are not loaded".to_owned())]);
    let specific = plugin_preview("demo", true, &game, "a.txt").expect("a specific plugin is asked about text too");
    assert_eq!(specific.info[0].0, "Plugin error");
}

#[test]
fn the_plugin_list_is_empty_without_plugins_and_names_the_user_folder() {
    let ui = main_window();
    refresh_plugin_rows(&ui);
    assert_eq!(ui.get_plugins().row_count(), 0);
    let folder = plugins::user_folder().map(|d| format!("Plugin folder: {}", d.display())).unwrap_or_default();
    assert_eq!(ui.get_plugin_folder(), folder);
}

#[test]
fn an_action_that_changes_game_files_needs_edit_mode() {
    let ui = main_window();
    let action = plugins::ActionRef {
        plugin_id: "demo".into(),
        plugin_name: "Demo".into(),
        action_id: "fix".into(),
        title: "Fix everything…".into(),
        modify: true,
        pick: Vec::new(),
        pick_title: String::new(),
    };
    run_plugin_action(&ui, action, "a.bin".into());
    assert_eq!(
        ui.get_status(),
        "Fix everything changes game files: unlock editing first (Read-only button in the toolbar)."
    );
    assert!(!with_app(|a| a.busy));
}

fn action() -> plugins::ActionRef {
    plugins::ActionRef {
        plugin_id: "demo".into(),
        plugin_name: "Demo".into(),
        action_id: "fix".into(),
        title: "Fix".into(),
        modify: false,
        pick: Vec::new(),
        pick_title: String::new(),
    }
}

#[test]
fn a_run_without_results_says_so_with_the_last_log_line() {
    let mut result = openrage_app::plugins::RunResult::default();
    assert_eq!(
        finish_plugin_run(&action(), "Fix", &result, None, &None),
        ("Demo: nothing to save or change".to_owned(), false)
    );
    result.log.push(openrage_plugins::LogLine { level: openrage_plugins::Level::Info, message: "no match".into() });
    assert_eq!(
        finish_plugin_run(&action(), "Fix", &result, None, &None).0,
        "Demo: nothing to save or change: no match"
    );
}

#[test]
fn failures_are_counted_with_the_first_reason() {
    let result = openrage_app::plugins::RunResult {
        files: 5,
        failures: vec![("a/b.bin".into(), "boom".into()), ("c.bin".into(), "bang".into())],
        ..Default::default()
    };
    assert_eq!(
        finish_plugin_run(&action(), "Fix", &result, None, &None),
        ("2 of 5 files failed (a/b.bin: boom)".to_owned(), false)
    );
}

#[test]
fn changes_without_an_open_game_are_not_applied() {
    let result = openrage_app::plugins::RunResult {
        writes: vec![openrage_plugins::ModWrite { vpath: "a.txt".into(), data: b"x".to_vec() }],
        ..Default::default()
    };
    assert_eq!(
        finish_plugin_run(&action(), "Fix", &result, None, &None),
        ("No game is open to change".to_owned(), false)
    );
}

#[test]
fn changes_to_a_loose_file_go_into_the_mods_folder() {
    let dir = Scratch::new("plugins-ui-writes");
    let result = openrage_app::plugins::RunResult {
        writes: vec![openrage_plugins::ModWrite { vpath: "loose/a.txt".into(), data: b"changed".to_vec() }],
        ..Default::default()
    };
    let (message, changed) = finish_plugin_run(&action(), "Fix", &result, Some(dir.path()), &None);
    assert!(changed);
    assert!(message.starts_with("Changed ") && message.ends_with(" (undo in History)"), "{message}");
    assert_eq!(std::fs::read(dir.path().join("mods/loose/a.txt")).expect("written"), b"changed");
}

#[test]
fn no_outputs_means_nothing_to_save() {
    assert_eq!(save_plugin_outputs("Fix", &[]), "");
}

#[test]
fn an_action_without_a_file_picker_asks_for_no_files() {
    let ui = main_window();
    let picked = pick_plugin_files(&action(), "Fix", &ui.as_weak()).expect("nothing to pick");
    assert!(picked.is_empty());
}
