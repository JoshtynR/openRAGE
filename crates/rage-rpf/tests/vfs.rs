//! The virtual file system: folders, archives and archives in archives as one tree.

mod common;

use common::Scratch;
use rage_rpf::vfs::{self, Node, find_case_insensitive, match_case_insensitive, safe_relative_path};
use rage_rpf::{ArchiveWriter, RpfError};

fn rpf(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = ArchiveWriter::new();
    for (p, d) in files {
        w.add_file(p, d.to_vec()).unwrap();
    }
    w.build().unwrap()
}

fn game(s: &Scratch) {
    let inner = rpf(&[("deep/inner.txt", b"nested text"), ("top.txt", b"nested top")]);
    s.write("Data/Common.rpf", &rpf(&[("x/file.txt", b"in archive"), ("inner.rpf", &inner)]));
    s.write("Data/readme.txt", b"plain file");
    s.write("empty/placeholder.txt", b"");
}

fn file_bytes(node: Node) -> Vec<u8> {
    match node {
        Node::ArchiveFile(rpf, id) => rpf.read(id).unwrap(),
        Node::PlainFile(path) => std::fs::read(path).unwrap(),
        _ => panic!("not a file"),
    }
}

#[test]
fn an_empty_path_is_the_root_directory() {
    let s = Scratch::new();
    game(&s);
    assert!(matches!(vfs::resolve(s.path(), "", None).unwrap(), Node::Dir(p) if p == s.path()));
}

#[test]
fn folders_on_disk_are_directories_matched_without_regard_to_case() {
    let s = Scratch::new();
    game(&s);
    match vfs::resolve(s.path(), "DATA", None).unwrap() {
        Node::Dir(p) => assert_eq!(p.file_name().unwrap(), "Data"),
        _ => panic!("a directory"),
    }
    assert!(matches!(vfs::resolve(s.path(), "empty/", None).unwrap(), Node::Dir(_)));
}

#[test]
fn a_plain_file_resolves_to_itself_but_has_no_children() {
    let s = Scratch::new();
    game(&s);
    assert_eq!(file_bytes(vfs::resolve(s.path(), "data/readme.txt", None).unwrap()), b"plain file");
    assert!(
        matches!(vfs::resolve(s.path(), "data/readme.txt/more", None), Err(RpfError::NotFound(p)) if p == "data/readme.txt/more")
    );
}

#[test]
fn missing_paths_are_not_found_with_the_path_as_given() {
    let s = Scratch::new();
    game(&s);
    for p in ["nothing", "data/nothing.txt", "Data/Common.rpf/nothing", "Data/Common.rpf/x/nothing.txt"] {
        assert!(matches!(vfs::resolve(s.path(), p, None), Err(RpfError::NotFound(q)) if q == p), "{p}");
    }
}

#[test]
fn an_archive_is_a_directory_and_its_folders_and_files_resolve() {
    let s = Scratch::new();
    game(&s);
    match vfs::resolve(s.path(), "data/common.rpf", None).unwrap() {
        Node::ArchiveDir(rpf, id) => assert_eq!((id, rpf.entries().len() > 1), (0, true)),
        _ => panic!("an archive directory"),
    }
    assert!(matches!(vfs::resolve(s.path(), "data/common.rpf/X", None).unwrap(), Node::ArchiveDir(_, id) if id != 0));
    assert_eq!(file_bytes(vfs::resolve(s.path(), "DATA/COMMON.RPF/X/FILE.TXT", None).unwrap()), b"in archive");
}

#[test]
fn nested_archives_are_entered_and_nothing_is_found_below_a_file() {
    let s = Scratch::new();
    game(&s);
    assert_eq!(
        file_bytes(vfs::resolve(s.path(), "data/common.rpf/inner.rpf/deep/inner.txt", None).unwrap()),
        b"nested text"
    );
    assert_eq!(file_bytes(vfs::resolve(s.path(), "data/common.rpf/inner.rpf/top.txt", None).unwrap()), b"nested top");
    assert!(matches!(vfs::resolve(s.path(), "data/common.rpf/inner.rpf", None).unwrap(), Node::ArchiveDir(_, 0)));
    assert!(matches!(vfs::resolve(s.path(), "data/common.rpf/x/file.txt/below", None), Err(RpfError::NotFound(_))));
}

#[test]
fn an_absolute_path_is_resolved_as_it_is() {
    let s = Scratch::new();
    game(&s);
    let absolute = s.path().join("data").join("readme.txt");
    let node = vfs::resolve(std::path::Path::new("somewhere-else"), &absolute.to_string_lossy(), None).unwrap();
    assert_eq!(file_bytes(node), b"plain file");
}

#[test]
fn a_file_that_is_not_an_archive_is_reported_as_such() {
    let s = Scratch::new();
    s.write("fake.rpf", &[0x41; 100]);
    s.write("zero.rpf", b"");
    assert!(matches!(vfs::resolve(s.path(), "fake.rpf", None), Err(RpfError::BadMagic(..))));
    assert!(matches!(vfs::resolve(s.path(), "zero.rpf", None), Err(RpfError::Empty(_, 0))));
}

#[test]
fn walking_visits_depth_first_and_can_enter_archives() {
    let s = Scratch::new();
    game(&s);
    let Node::ArchiveDir(rpf, dir) = vfs::resolve(s.path(), "data/common.rpf", None).unwrap() else { panic!() };
    let walk = |into: bool| {
        let mut seen = Vec::new();
        vfs::walk(&rpf, dir, "", into, &mut |_, _, p| seen.push(p.to_owned()), &mut |e| panic!("{e}"));
        seen
    };
    assert_eq!(walk(false), ["inner.rpf", "x", "x/file.txt"]);
    assert_eq!(
        walk(true),
        ["inner.rpf", "inner.rpf/deep", "inner.rpf/deep/inner.txt", "inner.rpf/top.txt", "x", "x/file.txt"]
    );
    let mut prefixed = Vec::new();
    vfs::walk(&rpf, dir, "pre", false, &mut |_, _, p| prefixed.push(p.to_owned()), &mut |_| {});
    assert_eq!(prefixed[0], "pre/inner.rpf");
}

#[test]
fn walking_reports_nested_archives_that_cannot_be_opened_and_goes_on() {
    let s = Scratch::new();
    s.write("a.rpf", &rpf(&[("bad.rpf", &[0x41; 600]), ("ok.txt", b"fine")]));
    let Node::ArchiveDir(rpf, dir) = vfs::resolve(s.path(), "a.rpf", None).unwrap() else { panic!() };
    let (mut seen, mut errors) = (Vec::new(), Vec::new());
    vfs::walk(&rpf, dir, "", true, &mut |_, _, p| seen.push(p.to_owned()), &mut |e| errors.push(e));
    assert_eq!(seen, ["bad.rpf", "ok.txt"]);
    assert!(matches!(errors.as_slice(), [RpfError::BadMagic(..)]), "{errors:?}");
}

#[test]
fn a_name_is_found_in_a_folder_ignoring_case_and_the_real_spelling_is_returned() {
    let s = Scratch::new();
    s.write("Dir/File.TXT", b"x");
    let found = match_case_insensitive(&s.path().join("Dir"), "file.txt").unwrap();
    assert_eq!(found.file_name().unwrap(), "File.TXT");
    assert_eq!(match_case_insensitive(&s.path().join("Dir"), "File.TXT").unwrap().file_name().unwrap(), "File.TXT");
    assert!(match_case_insensitive(&s.path().join("Dir"), "other").is_none());
    assert!(match_case_insensitive(&s.path().join("missing-dir"), "x").is_none());
}

#[test]
fn special_names_are_taken_as_they_are() {
    let s = Scratch::new();
    s.write("dir/x.txt", b"x");
    let dir = s.path().join("dir");
    assert_eq!(match_case_insensitive(&dir, ".").unwrap(), dir.join("."));
    assert_eq!(match_case_insensitive(&dir, "..").unwrap(), dir.join(".."));
    assert!(match_case_insensitive(&dir, "a/b").is_none());
    assert!(match_case_insensitive(&dir, "x:y").is_none());
}

#[test]
fn a_relative_path_is_found_part_by_part() {
    let s = Scratch::new();
    s.write("A/B/c.txt", b"x");
    let found = find_case_insensitive(s.path(), "a/b/C.TXT").unwrap();
    assert!(found.is_file());
    assert_eq!(found, s.path().join("A").join("B").join("c.txt"));
    assert_eq!(find_case_insensitive(s.path(), "").unwrap(), s.path());
    assert_eq!(find_case_insensitive(s.path(), "//a//").unwrap(), s.path().join("A"));
    assert!(find_case_insensitive(s.path(), "a/zzz/c.txt").is_none());
}

#[test]
fn relative_paths_inside_archives_must_stay_inside_the_target_folder() {
    assert_eq!(safe_relative_path("a/b.txt"), Some(std::path::PathBuf::from("a").join("b.txt")));
    assert_eq!(safe_relative_path("a\\b\\c"), Some(std::path::PathBuf::from("a").join("b").join("c")));
    assert_eq!(safe_relative_path("single"), Some(std::path::PathBuf::from("single")));
    for bad in ["", "/", "a//b", "a/", "/a", ".", "a/./b", "..", "a/..", "C:", "a/b:c", "a\tb", "a\nb", "a\u{7f}b"] {
        assert_eq!(safe_relative_path(bad), None, "{bad:?}");
    }
}
