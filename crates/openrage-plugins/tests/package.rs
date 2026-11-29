//! `.orp` packages: reading untrusted ZIP files, installing, uninstalling and packing.

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_plugins::API_VERSION;
use openrage_plugins::package::{EXTENSION, Package, pack, uninstall};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
const WASM: &[u8] = b"\0asm\x01\0\0\0";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plugins-package-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn dir(&self, name: &str) -> PathBuf {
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

fn manifest_text(id: &str) -> String {
    format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\napi = \"{API_VERSION}\"\nwasm = \"{id}.wasm\"\n")
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut out);
    for (name, content) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(content).unwrap();
    }
    z.finish().unwrap();
    out.into_inner()
}

fn good(id: &str) -> Vec<u8> {
    zip(&[("plugin.toml", manifest_text(id).as_bytes()), (&format!("{id}.wasm"), WASM)])
}

fn error_of(data: &[u8]) -> String {
    format!("{:#}", Package::from_bytes(data).expect_err("the package should be rejected"))
}

#[test]
fn a_package_knows_its_hash_and_size() {
    let data = good("demo");
    let pkg = Package::from_bytes(&data).unwrap();
    assert_eq!(pkg.size, data.len() as u64);
    assert_eq!(pkg.sha256.len(), 64);
    assert!(pkg.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    assert_eq!(pkg.sha256, Package::from_bytes(&data).unwrap().sha256);
    let other = Package::from_bytes(&good("demo2")).unwrap();
    assert_ne!(pkg.sha256, other.sha256);
    assert_eq!(EXTENSION, "orp");
}

#[test]
fn something_that_is_not_a_zip_is_rejected() {
    assert!(error_of(b"plain text").contains("not a ZIP file"));
    assert!(error_of(b"").contains("not a ZIP file"));
}

#[test]
fn a_package_without_a_manifest_is_rejected() {
    assert!(error_of(&zip(&[("demo.wasm", WASM)])).contains("it has no plugin.toml"));
    assert!(error_of(&zip(&[])).contains("it has no plugin.toml"));
}

#[test]
fn the_manifest_must_be_at_the_top_or_in_one_folder() {
    let t = manifest_text("demo");
    let e = error_of(&zip(&[("a/plugin.toml", t.as_bytes()), ("b/demo.wasm", WASM)]));
    assert!(e.contains("no plugin.toml at the top or in a single folder"), "{e}");
    let e = error_of(&zip(&[("a/plugin.toml", t.as_bytes()), ("a/demo.wasm", WASM), ("loose.txt", b"x")]));
    assert!(e.contains("no plugin.toml at the top or in a single folder"), "{e}");
    let e = error_of(&zip(&[("a/b/plugin.toml", t.as_bytes()), ("a/b/demo.wasm", WASM)]));
    assert!(e.contains("no plugin.toml"), "{e}");
}

#[test]
fn file_names_that_could_escape_are_rejected() {
    let t = manifest_text("demo");
    for bad in ["../evil.txt", "/abs.txt", "a/../../b.txt", "c:evil.txt", "a//b.txt"] {
        let data = zip(&[("plugin.toml", t.as_bytes()), ("demo.wasm", WASM), (bad, b"x")]);
        let e = error_of(&data);
        assert!(e.contains("which is not allowed"), "{bad:?}: {e}");
    }
}

#[test]
fn backslashes_in_names_become_slashes() {
    let t = manifest_text("demo");
    let pkg =
        Package::from_bytes(&zip(&[("plugin.toml", t.as_bytes()), ("demo.wasm", WASM), ("docs\\guide.txt", b"g")]))
            .unwrap();
    let names: Vec<&str> = pkg.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["plugin.toml", "demo.wasm", "docs/guide.txt"]);
}

#[test]
fn the_component_must_exist_and_be_webassembly() {
    let t = manifest_text("demo");
    let e = error_of(&zip(&[("plugin.toml", t.as_bytes())]));
    assert!(e.contains("does not contain demo.wasm"), "{e}");
    let e = error_of(&zip(&[("plugin.toml", t.as_bytes()), ("demo.wasm", b"MZ\x90\0")]));
    assert!(e.contains("demo.wasm is not WebAssembly"), "{e}");
    let e = error_of(&zip(&[("plugin.toml", t.as_bytes()), ("demo.wasm", b"")]));
    assert!(e.contains("is not WebAssembly"), "{e}");
}

#[test]
fn the_component_name_is_matched_ignoring_case() {
    let t = manifest_text("demo");
    assert!(Package::from_bytes(&zip(&[("plugin.toml", t.as_bytes()), ("DEMO.WASM", WASM)])).is_ok());
}

#[test]
fn a_bad_manifest_is_reported_as_in_plugin_toml() {
    let e = error_of(&zip(&[("plugin.toml", b"id = 1"), ("demo.wasm", WASM)]));
    assert!(e.contains("in plugin.toml"), "{e}");
    let wrong_api = manifest_text("demo").replace(API_VERSION, "0.1");
    let e = error_of(&zip(&[("plugin.toml", wrong_api.as_bytes()), ("demo.wasm", WASM)]));
    assert!(e.contains("built for plugin API 0.1"), "{e}");
}

#[test]
fn a_package_with_too_many_files_is_rejected() {
    let t = manifest_text("demo");
    let names: Vec<String> = (0..1000).map(|i| format!("f{i}.txt")).collect();
    let mut files: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
    files.push(("plugin.toml", t.as_bytes()));
    let e = error_of(&zip(&files));
    assert!(e.contains("it holds 1001 files, more than 1000"), "{e}");
}

#[test]
fn folder_entries_in_the_zip_are_skipped() {
    let mut out = Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut out);
    let opts = zip::write::SimpleFileOptions::default();
    z.add_directory("assets/", opts).unwrap();
    z.start_file("plugin.toml", opts).unwrap();
    z.write_all(manifest_text("demo").as_bytes()).unwrap();
    z.start_file("demo.wasm", opts).unwrap();
    z.write_all(WASM).unwrap();
    z.finish().unwrap();
    let pkg = Package::from_bytes(&out.into_inner()).unwrap();
    assert_eq!(pkg.files.len(), 2);
}

#[test]
fn a_package_is_opened_from_a_file() {
    let s = Scratch::new();
    let path = s.0.join("demo.orp");
    fs::write(&path, good("demo")).unwrap();
    assert_eq!(Package::open(&path).unwrap().manifest.id, "demo");
}

#[test]
fn opening_a_missing_or_damaged_file_names_the_path() {
    let s = Scratch::new();
    let missing = s.0.join("missing.orp");
    let e = format!("{:#}", Package::open(&missing).err().unwrap());
    assert!(e.contains("reading") && e.contains("missing.orp"), "{e}");
    let damaged = s.0.join("damaged.orp");
    fs::write(&damaged, b"nope").unwrap();
    let e = format!("{:#}", Package::open(&damaged).err().unwrap());
    assert!(e.contains("damaged.orp is not a valid plugin package") && e.contains("not a ZIP file"), "{e}");
}

#[test]
fn installing_writes_every_file_below_the_plugin_id() {
    let s = Scratch::new();
    let root = s.0.join("not-yet-there").join("plugins");
    let t = manifest_text("demo");
    let pkg =
        Package::from_bytes(&zip(&[("plugin.toml", t.as_bytes()), ("demo.wasm", WASM), ("docs/guide.txt", b"guide")]))
            .unwrap();
    let dir = pkg.install(&root).unwrap();
    assert_eq!(dir, root.join("demo"));
    assert_eq!(fs::read(dir.join("demo.wasm")).unwrap(), WASM);
    assert_eq!(fs::read(dir.join("docs").join("guide.txt")).unwrap(), b"guide");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1, "no staging folder is left");
}

#[test]
fn installing_again_replaces_the_old_files() {
    let s = Scratch::new();
    let root = s.dir("plugins");
    let first = Package::from_bytes(&zip(&[
        ("plugin.toml", manifest_text("demo").as_bytes()),
        ("demo.wasm", WASM),
        ("old.txt", b"old"),
    ]))
    .unwrap();
    first.install(&root).unwrap();
    Package::from_bytes(&good("demo")).unwrap().install(&root).unwrap();
    assert!(!root.join("demo").join("old.txt").exists());
    assert!(root.join("demo").join("demo.wasm").is_file());
}

#[test]
fn leftovers_of_an_interrupted_install_are_cleared() {
    let s = Scratch::new();
    let root = s.dir("plugins");
    fs::create_dir_all(root.join(".demo.installing")).unwrap();
    fs::write(root.join(".demo.installing").join("junk"), "x").unwrap();
    fs::create_dir_all(root.join(".demo.old")).unwrap();
    Package::from_bytes(&good("demo")).unwrap().install(&root).unwrap();
    assert!(!root.join(".demo.installing").exists());
    assert!(!root.join(".demo.old").exists());
    assert!(!root.join("demo").join("junk").exists());
}

#[test]
fn installing_into_a_path_below_a_file_fails() {
    let s = Scratch::new();
    let blocker = s.0.join("blocker");
    fs::write(&blocker, "x").unwrap();
    let e =
        format!("{:#}", Package::from_bytes(&good("demo")).unwrap().install(&blocker.join("plugins")).err().unwrap());
    assert!(e.contains("creating"), "{e}");
}

#[test]
fn uninstalling_removes_the_folder_of_that_plugin() {
    let s = Scratch::new();
    let root = s.dir("plugins");
    Package::from_bytes(&good("demo")).unwrap().install(&root).unwrap();
    Package::from_bytes(&good("keep")).unwrap().install(&root).unwrap();
    assert_eq!(uninstall(&root, "demo").unwrap(), root.join("demo"));
    assert!(!root.join("demo").exists());
    assert!(root.join("keep").is_dir());
}

#[test]
fn uninstalling_something_that_is_not_installed_fails() {
    let s = Scratch::new();
    let root = s.dir("plugins");
    let e = format!("{:#}", uninstall(&root, "ghost").err().unwrap());
    assert!(e.contains("ghost is not installed in"), "{e}");
    fs::create_dir_all(root.join("empty")).unwrap();
    assert!(uninstall(&root, "empty").is_err());
    assert!(root.join("empty").is_dir(), "a folder without a manifest is not touched");
}

#[test]
fn uninstalling_refuses_a_folder_that_holds_another_plugin() {
    let s = Scratch::new();
    let root = s.dir("plugins");
    let dir = root.join("alias");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), manifest_text("real")).unwrap();
    let e = format!("{:#}", uninstall(&root, "alias").err().unwrap());
    assert!(e.contains("holds plugin \"real\", not \"alias\""), "{e}");
    assert!(dir.is_dir());
}

fn source(s: &Scratch) -> PathBuf {
    let src = s.dir("src");
    fs::write(src.join("plugin.toml"), manifest_text("demo")).unwrap();
    fs::write(src.join("demo.wasm"), WASM).unwrap();
    src
}

#[test]
fn packing_ships_the_manifest_the_component_and_the_usual_documents() {
    let s = Scratch::new();
    let src = source(&s);
    for name in ["README.md", "licence.txt", "LICENSE", "Changelog", "NOTICE.md", "COPYING", "notes.txt", "build.sh"] {
        fs::write(src.join(name), name).unwrap();
    }
    fs::create_dir_all(src.join("README-dir")).unwrap();
    let pkg = Package::from_bytes(&pack(&src, None).unwrap()).unwrap();
    let mut names: Vec<&str> = pkg.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(&names[..2], ["plugin.toml", "demo.wasm"]);
    names.sort();
    let mut expected =
        vec!["COPYING", "Changelog", "LICENSE", "NOTICE.md", "README.md", "demo.wasm", "licence.txt", "plugin.toml"];
    expected.sort();
    assert_eq!(names, expected);
}

#[test]
fn packing_can_take_the_component_from_elsewhere() {
    let s = Scratch::new();
    let src = s.dir("src");
    fs::write(src.join("plugin.toml"), manifest_text("demo")).unwrap();
    let built = s.0.join("build-output.wasm");
    fs::write(&built, [WASM, b"payload"].concat()).unwrap();
    let pkg = Package::from_bytes(&pack(&src, Some(&built)).unwrap()).unwrap();
    let wasm = pkg.files.iter().find(|(n, _)| n == "demo.wasm").unwrap();
    assert_eq!(wasm.1, [WASM, b"payload"].concat());
}

#[test]
fn packing_without_a_built_component_says_to_build_it() {
    let s = Scratch::new();
    let src = s.dir("src");
    fs::write(src.join("plugin.toml"), manifest_text("demo")).unwrap();
    let e = format!("{:#}", pack(&src, None).err().unwrap());
    assert!(e.contains("build the plugin first"), "{e}");
}

#[test]
fn packing_a_folder_without_a_manifest_fails() {
    let s = Scratch::new();
    let e = format!("{:#}", pack(&s.dir("empty"), None).err().unwrap());
    assert!(e.contains("plugin.toml"), "{e}");
}

#[test]
fn packing_a_component_that_is_not_webassembly_is_refused() {
    let s = Scratch::new();
    let src = source(&s);
    fs::write(src.join("demo.wasm"), b"MZ").unwrap();
    let e = format!("{:#}", pack(&src, None).err().unwrap());
    assert!(e.contains("the packed plugin does not check out"), "{e}");
}

#[test]
fn a_nested_wasm_path_is_packed_below_its_folder() {
    let s = Scratch::new();
    let src = s.dir("src");
    fs::write(src.join("plugin.toml"), manifest_text("demo").replace("demo.wasm", "bin/demo.wasm")).unwrap();
    fs::create_dir_all(src.join("bin")).unwrap();
    fs::write(src.join("bin").join("demo.wasm"), WASM).unwrap();
    let pkg = Package::from_bytes(&pack(&src, None).unwrap()).unwrap();
    assert!(pkg.files.iter().any(|(n, _)| n == "bin/demo.wasm"));
}

#[test]
fn a_wasm_path_with_a_backslash_is_packed_and_installed_with_a_slash() {
    let s = Scratch::new();
    let src = s.dir("src");
    fs::write(src.join("plugin.toml"), manifest_text("demo").replace("demo.wasm", "bin\\\\demo.wasm")).unwrap();
    fs::create_dir_all(src.join("bin")).unwrap();
    fs::write(src.join("bin").join("demo.wasm"), WASM).unwrap();
    let pkg = Package::from_bytes(&pack(&src, None).unwrap()).unwrap();
    assert!(pkg.files.iter().any(|(n, _)| n == "bin/demo.wasm"));
    let dir = pkg.install(&s.dir("plugins")).unwrap();
    assert_eq!(fs::read(dir.join("bin").join("demo.wasm")).unwrap(), WASM);
}

#[test]
fn packing_twice_gives_the_same_bytes() {
    let s = Scratch::new();
    let src = source(&s);
    assert_eq!(pack(&src, None).unwrap(), pack(&src, None).unwrap());
}
