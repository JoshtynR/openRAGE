//! Running plugin actions on a game folder: the checks before a plugin is called, batches with progress and
//! cancellation (the plugin is an empty component, so every call to it fails), reading and listing archives, writes.

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::{Scratch, write_img};
use openrage_app::plugins::{GameDir, Picked, RunResult, apply_writes, game_id, run_action};
use openrage_plugins::{
    Component, DirEntry, GameFiles, GameId, Host, Limits, ModWrite, Plugin, Status, manifest::Manifest,
};
use rage_rpf::ArchiveWriter;

const MANIFEST: &str = r#"id = "probe"
name = "Probe"
version = "1"
api = "0.3"
permissions = ["read-game"]

[[actions]]
id = "one"
title = "One"
extensions = ["txt"]

[[actions]]
id = "many"
title = "Many"
extensions = ["txt"]
batch = true

[[actions]]
id = "patch"
title = "Patch"
extensions = ["txt"]
pick = ["bin"]
"#;

/// A WebAssembly component with no contents: it compiles, but exports no plugin interface.
const EMPTY_COMPONENT: [u8; 8] = [0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00];

struct Fixture {
    host: Host,
    plugin: Plugin,
    component: Component,
    _scratch: Scratch,
}

fn fixture() -> Fixture {
    let scratch = Scratch::new("plugin");
    scratch.write("probe/plugin.toml", MANIFEST.as_bytes());
    scratch.write("probe/plugin.wasm", &EMPTY_COMPONENT);
    let manifest = Manifest::parse(MANIFEST).unwrap();
    let plugin = Plugin {
        dir: scratch.join("probe"),
        manifest,
        status: Status::Enabled,
        granted: vec![openrage_plugins::Permission::ReadGame],
    };
    let host = Host::new(Limits::default()).unwrap();
    let component = host.compile(&plugin).unwrap();
    Fixture { host, plugin, component, _scratch: scratch }
}

/// Game files in memory; reading the paths in `unreadable` fails.
struct Files {
    files: HashMap<&'static str, &'static [u8]>,
    unreadable: Vec<&'static str>,
}

impl GameFiles for Files {
    fn game(&self) -> Option<GameId> {
        Some(GameId::Gta5)
    }

    fn read(&self, vpath: &str) -> anyhow::Result<Vec<u8>> {
        if self.unreadable.contains(&vpath) {
            anyhow::bail!("{vpath}: cannot be read");
        }
        self.files.get(vpath).map(|d| d.to_vec()).ok_or_else(|| anyhow::anyhow!("{vpath}: no such file"))
    }

    fn list(&self, vpath: &str) -> anyhow::Result<Vec<DirEntry>> {
        let prefix = if vpath.is_empty() { String::new() } else { format!("{vpath}/") };
        let mut names: Vec<(String, bool)> = Vec::new();
        for path in self.files.keys() {
            if let Some(rest) = path.strip_prefix(prefix.as_str()) {
                let entry = match rest.split_once('/') {
                    Some((dir, _)) => (dir.to_owned(), true),
                    None => (rest.to_owned(), false),
                };
                if !names.contains(&entry) {
                    names.push(entry);
                }
            }
        }
        if names.is_empty() {
            anyhow::bail!("{vpath}: no such folder");
        }
        names.sort();
        Ok(names.into_iter().map(|(name, is_dir)| DirEntry { name, is_dir, size: 0 }).collect())
    }
}

fn files(unreadable: &[&'static str]) -> Arc<dyn GameFiles> {
    let files = HashMap::from([
        ("dir/a.txt", &b"a"[..]),
        ("dir/b.txt", &b"b"[..]),
        ("dir/c.txt", &b"c"[..]),
        ("dir/skip.bin", &b"x"[..]),
        ("top.txt", &b"t"[..]),
    ]);
    Arc::new(Files { files, unreadable: unreadable.to_vec() })
}

fn run(
    f: &Fixture,
    action: &str,
    targets: &[&str],
    picked: &[Picked],
    files: Arc<dyn GameFiles>,
    progress: &mut openrage_app::plugins::BatchProgress,
) -> anyhow::Result<RunResult> {
    let targets: Vec<String> = targets.iter().map(|t| (*t).to_owned()).collect();
    run_action(&f.host, &f.plugin, &f.component, files, action, &targets, picked, progress)
}

fn go(f: &Fixture, action: &str, targets: &[&str]) -> anyhow::Result<RunResult> {
    run(f, action, targets, &[], files(&[]), &mut |_, _, _| true)
}

#[test]
fn an_unknown_action_is_refused() {
    let f = fixture();
    assert_eq!(go(&f, "nothing", &["top.txt"]).err().unwrap().to_string(), "no action \"nothing\"");
}

#[test]
fn an_action_that_needs_a_file_from_disk_refuses_to_run_without_one() {
    let f = fixture();
    assert_eq!(go(&f, "patch", &["top.txt"]).err().unwrap().to_string(), "Patch needs a file from disk (bin)");
}

#[test]
fn an_action_for_files_refuses_a_folder() {
    let f = fixture();
    assert_eq!(go(&f, "one", &["dir"]).err().unwrap().to_string(), "One works on files, not on folders like dir");
}

#[test]
fn a_single_run_that_cannot_read_a_file_names_it() {
    let f = fixture();
    let error = run(&f, "one", &["top.txt"], &[], files(&["top.txt"]), &mut |_, _, _| true).err().unwrap();
    assert_eq!(error.to_string(), "reading top.txt");
    assert_eq!(error.root_cause().to_string(), "top.txt: cannot be read");
}

#[test]
fn a_failing_plugin_fails_a_single_run() {
    let f = fixture();
    let picked = [Picked { name: "patch.bin".into(), data: vec![1] }];
    assert!(run(&f, "patch", &["top.txt"], &picked, files(&[]), &mut |_, _, _| true).is_err());
    assert!(go(&f, "one", &["top.txt"]).is_err());
}

#[test]
fn a_batch_goes_on_after_a_failure_and_reports_progress() {
    let f = fixture();
    let mut seen = Vec::new();
    let result = run(&f, "many", &["dir"], &[], files(&["dir/b.txt"]), &mut |i, total, path| {
        seen.push((i, total, path.to_owned()));
        true
    })
    .unwrap();
    assert_eq!(
        seen,
        [
            (0, 3, "dir/c.txt".to_owned()),
            (1, 3, "dir/b.txt".to_owned()),
            (2, 3, "dir/a.txt".to_owned()),
            (3, 3, String::new())
        ]
    );
    assert_eq!(result.files, 2, "the file that could not be read was not handed to the plugin");
    assert!(!result.cancelled);
    let failed: Vec<&str> = result.failures.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(failed, ["dir/c.txt", "dir/b.txt", "dir/a.txt"], "the files of a folder come in reverse listing order");
    assert_eq!(result.failures[1].1, "dir/b.txt: cannot be read");
    assert!(result.outputs.is_empty());
}

#[test]
fn a_batch_can_be_cancelled_between_files() {
    let f = fixture();
    let mut calls = 0;
    let result = run(&f, "many", &["dir"], &[], files(&[]), &mut |i, _, _| {
        calls += 1;
        i < 1
    })
    .unwrap();
    assert!(result.cancelled);
    assert_eq!(result.files, 1);
    assert_eq!(calls, 2);
}

#[test]
fn a_batch_may_take_a_folder_and_a_file_together() {
    let f = fixture();
    let result = run(&f, "many", &["dir", "top.txt"], &[], files(&[]), &mut |_, _, _| true).unwrap();
    assert_eq!(result.files, 4);
    assert_eq!(result.failures.len(), 4);
}

fn game_with_archive() -> Scratch {
    let game = Scratch::new("plugin-game");
    let mut nested = ArchiveWriter::new();
    nested.add_file("inner.txt", b"inner".to_vec()).unwrap();
    let mut w = ArchiveWriter::new();
    w.add_file("data/a.txt", b"original".to_vec()).unwrap();
    w.add_file("data/sub/b.txt", b"bee".to_vec()).unwrap();
    w.add_file("dlc.rpf", nested.build().unwrap()).unwrap();
    game.write("update/update.rpf", &w.build().unwrap());
    game.write("GTA5.exe", b"");
    game.write("readme.txt", b"readme");
    game.write("mods/readme.txt", b"modded");
    game
}

#[test]
fn archives_are_listed_and_read_like_folders() {
    let game = game_with_archive();
    let dir = GameDir::new(game.path(), None);
    let top: Vec<(String, bool)> = dir.list("").unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect();
    assert!(top.contains(&("update".to_owned(), true)) && top.contains(&("readme.txt".to_owned(), false)), "{top:?}");
    let inside: Vec<(String, bool)> =
        dir.list("update/update.rpf").unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect();
    assert_eq!(inside, [("data".to_owned(), true), ("dlc.rpf".to_owned(), true)]);
    let data = dir.list("update/update.rpf/data").unwrap();
    assert_eq!(data[0].name, "sub", "folders first");
    assert_eq!((data[1].name.as_str(), data[1].size), ("a.txt", 8));
    assert_eq!(dir.read("update/update.rpf/data/a.txt").unwrap(), b"original");
    assert_eq!(dir.read("update/update.rpf/dlc.rpf/inner.txt").unwrap(), b"inner");
    assert_eq!(dir.read("readme.txt").unwrap(), b"modded", "the mods folder wins");
}

#[test]
fn reading_a_folder_or_listing_a_file_is_an_error() {
    let game = game_with_archive();
    let dir = GameDir::new(game.path(), None);
    assert_eq!(dir.read("update/update.rpf/data").err().unwrap().to_string(), "update/update.rpf/data is a folder");
    assert_eq!(
        dir.list("update/update.rpf/data/a.txt").err().unwrap().to_string(),
        "update/update.rpf/data/a.txt is a file"
    );
    assert!(dir.read("update/update.rpf/data/missing.txt").is_err());
    assert!(dir.list("missing").is_err());
}

#[test]
fn what_a_plugin_asks_for_that_is_not_a_model_or_texture_is_refused() {
    let game = game_with_archive();
    let dir = GameDir::new(game.path(), None);
    let error = dir.model("readme.txt").err().unwrap().to_string();
    assert_eq!(error, "readme.txt is not a model (.ydr, .yft, .ydd, .wdr, .wdd, .wft)");
    assert!(dir.texture("readme.txt", "x").is_err());
    assert!(dir.texture("update/update.rpf/data/a.txt", "x").is_err());
    let model = openrage_plugins::Model { meshes: Vec::new(), materials: Vec::new() };
    assert_eq!(
        dir.build_model("update/update.rpf/data/a.txt", &model).err().unwrap().to_string(),
        "update/update.rpf/data/a.txt: only drawables (.ydr), fragments (.yft) and drawable dictionaries (.ydd) can be built so far"
    );
    assert!(dir.build_model("readme.txt", &model).is_err());
}

#[test]
fn the_game_is_told_from_the_folder() {
    let game = game_with_archive();
    assert_eq!(game_id(game.path()), GameId::Gta5);
    assert_eq!(GameDir::new(game.path(), None).game(), Some(GameId::Gta5));
    let four = Scratch::new("plugin-gta4");
    four.write("GTAIV.exe", b"");
    assert_eq!(game_id(four.path()), GameId::Gta4);
    let _ = write_img(&four, "pc/a.img", &[("x.txt", b"gta4")]);
    let dir = GameDir::new(four.path(), None);
    let names: Vec<String> = dir.list("pc/a.img").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["x.txt"]);
    assert_eq!(dir.read("pc/a.img/x.txt").unwrap(), b"gta4");
}

fn write(vpath: &str, data: &[u8]) -> ModWrite {
    ModWrite { vpath: vpath.into(), data: data.to_vec() }
}

#[test]
fn writes_that_could_do_harm_are_refused() {
    let game = game_with_archive();
    let apply = |w: ModWrite| apply_writes(game.path(), None, &[w], "test", "group").err().unwrap().to_string();
    assert_eq!(
        apply(write("update/update.rpf", b"x")),
        "update/update.rpf is an archive; plugins change files inside it"
    );
    assert_eq!(apply(write("x/none.rpf/a.txt", b"x")), "x/none.rpf/a.txt: no such archive in the game");
    assert_eq!(apply(write("mods/none.RPF/a.txt", b"x")), "mods/none.RPF/a.txt: no such archive in the game");
    assert_eq!(apply(write("plugin.asi", b"x")), "plugin.asi: plugins may not write .asi files");
    assert_eq!(apply(write("mods/tools/run.SH", b"x")), "mods/tools/run.SH: plugins may not write .sh files");
    assert!(!game.join("plugin.asi").exists());
}

#[test]
fn loose_files_and_archive_files_are_written_to_the_mods_folder() {
    let game = game_with_archive();
    let writes = [
        write("update/update.rpf/data/a.txt", b"changed"),
        write("update/update.rpf/data/new.txt", b"new"),
        write("config/notes.txt", b"notes"),
        write("mods/config/more.txt", b"more"),
    ];
    let done = apply_writes(game.path(), None, &writes, "Plugin run", "Plugin run (now)").unwrap();
    assert_eq!(
        done,
        ["2 file(s) in mods/update/update.rpf (copied there first)", "mods/config/notes.txt", "mods/config/more.txt"]
    );
    assert_eq!(std::fs::read(game.join("mods/config/notes.txt")).unwrap(), b"notes");
    assert_eq!(std::fs::read(game.join("mods/config/more.txt")).unwrap(), b"more");
    let dir = GameDir::new(game.path(), None);
    assert_eq!(dir.read("update/update.rpf/data/a.txt").unwrap(), b"changed");
    assert_eq!(dir.read("update/update.rpf/data/new.txt").unwrap(), b"new");
    let again =
        apply_writes(game.path(), None, &[write("update/update.rpf/data/a.txt", b"twice")], "Again", "g2").unwrap();
    assert_eq!(again, ["1 file(s) in mods/update/update.rpf"]);
    let journal = openrage_app::journal::Journal::new(&game.join("mods"));
    assert_eq!(journal.groups().unwrap().len(), 2);
    journal.undo_group("Plugin run (now)").unwrap_err();
    journal.undo_group("g2").unwrap();
    journal.undo_group("Plugin run (now)").unwrap();
    assert!(!game.join("mods/config/notes.txt").exists());
    assert_eq!(dir_read(&game, "update/update.rpf/data/a.txt"), b"original");
}

fn dir_read(game: &Scratch, vpath: &str) -> Vec<u8> {
    GameDir::new(game.path(), None).read(vpath).unwrap()
}
