//! Finding plugins in folders and deciding which of them may run.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_plugins::{API_VERSION, GameId, Permission, Registry, Status, parse_grants, search_dirs, user_dir};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plugins-registry-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn root(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn plugin(root: &Path, folder: &str, id: &str, extra: &str) -> PathBuf {
    let dir = root.join(folder);
    fs::create_dir_all(&dir).unwrap();
    let text = format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\napi = \"{API_VERSION}\"\n{extra}");
    fs::write(dir.join("plugin.toml"), text).unwrap();
    dir
}

fn grants(entries: &[(&str, &[Permission])]) -> HashMap<String, Vec<Permission>> {
    entries.iter().map(|(id, p)| ((*id).to_owned(), p.to_vec())).collect()
}

#[test]
fn a_plugin_without_a_grant_entry_is_disabled() {
    let s = Scratch::new();
    let root = s.root("p");
    plugin(&root, "one", "one", "");
    let reg = Registry::discover(&[root], &HashMap::new());
    let p = reg.get("one").unwrap();
    assert_eq!(p.status, Status::Disabled);
    assert!(!p.enabled());
    assert!(p.granted.is_empty());
}

#[test]
fn a_granted_plugin_runs_with_the_permissions_it_asks_for() {
    let s = Scratch::new();
    let root = s.root("p");
    plugin(&root, "one", "one", "permissions = [\"read-game\"]\n");
    let reg = Registry::discover(&[root], &grants(&[("one", &[Permission::ReadGame, Permission::WriteMods])]));
    let p = reg.get("one").unwrap();
    assert!(p.enabled());
    assert_eq!(p.granted, [Permission::ReadGame], "grants beyond what it asks for are not passed on");
}

#[test]
fn a_plugin_asking_for_more_than_granted_needs_approval() {
    let s = Scratch::new();
    let root = s.root("p");
    plugin(&root, "one", "one", "permissions = [\"read-game\", \"write-mods\"]\n");
    let reg = Registry::discover(&[root], &grants(&[("one", &[Permission::ReadGame])]));
    let p = reg.get("one").unwrap();
    assert_eq!(p.status, Status::NeedsApproval(vec![Permission::WriteMods]));
    assert!(!p.enabled());
    assert!(p.granted.is_empty());
}

#[test]
fn folders_are_read_in_sorted_order_and_the_first_id_wins() {
    let s = Scratch::new();
    let (a, b) = (s.root("a"), s.root("b"));
    plugin(&a, "z-last", "zed", "");
    plugin(&a, "a-first", "alpha", "");
    plugin(&b, "copy", "alpha", "");
    let reg = Registry::discover(&[a.clone(), b.clone()], &HashMap::new());
    let ids: Vec<&str> = reg.plugins.iter().map(|p| p.manifest.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "zed"]);
    assert_eq!(reg.get("alpha").unwrap().dir, a.join("a-first"));
    assert_eq!(reg.broken.len(), 1);
    assert_eq!(reg.broken[0].dir, b.join("copy"));
    assert!(reg.broken[0].error.contains("id \"alpha\" is already used by"), "{}", reg.broken[0].error);
    assert!(reg.broken[0].error.contains("a-first"), "{}", reg.broken[0].error);
}

#[test]
fn a_manifest_with_an_error_is_listed_as_broken_with_its_reason() {
    let s = Scratch::new();
    let root = s.root("p");
    let dir = plugin(&root, "bad", "Bad Id", "");
    plugin(&root, "good", "good", "");
    let reg = Registry::discover(&[root], &HashMap::new());
    assert_eq!(reg.plugins.len(), 1);
    assert_eq!(reg.broken.len(), 1);
    assert_eq!(reg.broken[0].dir, dir);
    assert!(reg.broken[0].error.contains("lowercase letters"), "{}", reg.broken[0].error);
    assert!(reg.broken[0].error.contains("plugin.toml"), "{}", reg.broken[0].error);
}

#[test]
fn folders_without_a_manifest_and_plain_files_are_ignored() {
    let s = Scratch::new();
    let root = s.root("p");
    fs::create_dir_all(root.join("empty")).unwrap();
    fs::write(root.join("file.txt"), "x").unwrap();
    fs::create_dir_all(root.join("has-dir-named-manifest").join("plugin.toml")).unwrap();
    let reg = Registry::discover(&[root, s.0.join("missing")], &HashMap::new());
    assert!(reg.plugins.is_empty() && reg.broken.is_empty());
}

#[test]
fn a_plugin_is_found_by_id() {
    let s = Scratch::new();
    let root = s.root("p");
    plugin(&root, "one", "one", "");
    let reg = Registry::discover(&[root], &HashMap::new());
    assert!(reg.get("one").is_some());
    assert!(reg.get("two").is_none());
}

#[test]
fn the_wasm_path_is_below_the_plugin_folder() {
    let s = Scratch::new();
    let root = s.root("p");
    plugin(&root, "one", "one", "wasm = \"bin/one.wasm\"\n");
    let reg = Registry::discover(std::slice::from_ref(&root), &HashMap::new());
    assert_eq!(reg.get("one").unwrap().wasm_path(), root.join("one").join("bin").join("one.wasm"));
}

fn busy_registry(s: &Scratch) -> Registry {
    let root = s.root("p");
    plugin(
        &root,
        "a-generic",
        "generic",
        "[[preview]]\nextensions = [\"*\"]\n[[file-types]]\nextensions = [\"any\"]\nname = \"Generic\"\ncategory = \"data\"\n",
    );
    plugin(
        &root,
        "b-xyz",
        "xyz",
        "games = [\"gta5\"]\n[[preview]]\nextensions = [\"xyz\"]\n[[file-types]]\nextensions = [\"xyz\"]\nname = \"Xyz file\"\n\
         [[actions]]\nid = \"go\"\ntitle = \"Go\"\nextensions = [\"xyz\"]\n\
         [[actions]]\nid = \"all\"\ntitle = \"All\"\nextensions = [\"*\"]\n",
    );
    plugin(
        &root,
        "c-off",
        "off",
        "[[preview]]\nextensions = [\"xyz\"]\n[[actions]]\nid = \"x\"\ntitle = \"X\"\nextensions = [\"*\"]\n",
    );
    Registry::discover(&[root], &grants(&[("generic", &[]), ("xyz", &[])]))
}

#[test]
fn the_preview_plugin_that_names_the_extension_wins_over_the_fallback() {
    let s = Scratch::new();
    let reg = busy_registry(&s);
    assert_eq!(reg.preview_for("a.xyz", Some(GameId::Gta5)).unwrap().manifest.id, "xyz");
    assert_eq!(reg.preview_for("DIR/A.XYZ", Some(GameId::Gta5)).unwrap().manifest.id, "xyz");
    assert_eq!(reg.preview_for("a.bin", Some(GameId::Gta5)).unwrap().manifest.id, "generic");
}

#[test]
fn plugins_for_other_games_or_switched_off_are_not_used() {
    let s = Scratch::new();
    let reg = busy_registry(&s);
    assert_eq!(reg.preview_for("a.xyz", Some(GameId::Gta4)).unwrap().manifest.id, "generic");
    assert_eq!(reg.preview_for("a.xyz", None).unwrap().manifest.id, "generic");
    assert!(reg.actions_for("a.xyz", Some(GameId::Gta4)).is_empty());
    assert!(reg.file_type("a.xyz", Some(GameId::Gta4)).is_none());
}

#[test]
fn actions_apply_by_extension_or_wildcard_in_manifest_order() {
    let s = Scratch::new();
    let reg = busy_registry(&s);
    let ids = |name: &str| -> Vec<String> {
        reg.actions_for(name, Some(GameId::Gta5))
            .into_iter()
            .map(|(p, a)| format!("{}:{}", p.manifest.id, a.id))
            .collect()
    };
    assert_eq!(ids("a.xyz"), ["xyz:go", "xyz:all"]);
    assert_eq!(ids("a.other"), ["xyz:all"]);
    assert_eq!(ids("noext"), ["xyz:all"]);
}

#[test]
fn file_types_give_a_name_and_an_icon_group() {
    let s = Scratch::new();
    let reg = busy_registry(&s);
    assert_eq!(reg.file_type("x.xyz", Some(GameId::Gta5)), Some(("Xyz file", "file")));
    assert_eq!(reg.file_type("x.ANY", None), Some(("Generic", "data")));
    assert_eq!(reg.file_type("x.none", None), None);
}

#[test]
fn grants_text_is_split_at_plus_and_unknown_names_are_dropped() {
    assert_eq!(parse_grants("read-game+write-mods"), [Permission::ReadGame, Permission::WriteMods]);
    assert_eq!(parse_grants(" read-game + bogus +"), [Permission::ReadGame]);
    assert!(parse_grants("").is_empty());
    assert!(parse_grants("READ-GAME").is_empty());
}

#[test]
fn the_search_folders_contain_the_user_folder_and_have_no_duplicates() {
    let dirs = search_dirs();
    if let Some(user) = user_dir() {
        assert!(dirs.contains(&user));
        assert!(user.ends_with(Path::new("openrage").join("plugins")));
    }
    // The folder beside the program comes last.
    let last = dirs.last().expect("at least the folder beside the program");
    assert_eq!(last.file_name(), Some(std::ffi::OsStr::new("plugins")));
    assert_ne!(Some(last), user_dir().as_ref());
    for (i, d) in dirs.iter().enumerate() {
        assert!(!dirs[..i].contains(d), "{} is listed twice", d.display());
    }
}
