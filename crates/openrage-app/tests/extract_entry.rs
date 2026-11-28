//! Extracting entries of an archive to disk.

mod common;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use common::Scratch;
use openrage_app::extract::{ExtractSummary, extract_entry};
use rage_rpf::{ArchiveWriter, Rpf7};

fn archive() -> (Scratch, Arc<Rpf7>) {
    let s = Scratch::new("extract-src");
    let mut nested = ArchiveWriter::new();
    nested.add_file("inner.txt", b"inner".to_vec()).unwrap();
    nested.add_file("deep/more.txt", b"more".to_vec()).unwrap();
    let mut w = ArchiveWriter::new();
    w.add_file("data/a.txt", b"original".to_vec()).unwrap();
    w.add_file("data/sub/b.txt", b"bee".to_vec()).unwrap();
    w.add_file("top.txt", b"top".to_vec()).unwrap();
    w.add_file("dlc.rpf", nested.build().unwrap()).unwrap();
    let path = s.write("game.rpf", &w.build().unwrap());
    let rpf = Arc::new(Rpf7::open(&path, None).unwrap());
    (s, rpf)
}

fn id(rpf: &Rpf7, path: &str) -> rage_rpf::EntryId {
    let mut dir = Rpf7::ROOT;
    for part in path.split('/') {
        dir = rpf.find_child(dir, part).unwrap();
    }
    dir
}

fn extract(
    rpf: &Arc<Rpf7>,
    path: &str,
    out: &Scratch,
    expand: bool,
    cancel: bool,
) -> (ExtractSummary, Vec<(u64, String)>) {
    let target = if path.is_empty() { Rpf7::ROOT } else { id(rpf, path) };
    let mut seen = Vec::new();
    let summary = extract_entry(rpf, target, out.path(), expand, &AtomicBool::new(cancel), &mut |s, name| {
        seen.push((s.files, name.to_owned()))
    })
    .unwrap();
    (summary, seen)
}

#[test]
fn one_file_is_written_by_its_name() {
    let (_s, rpf) = archive();
    let out = Scratch::new("extract-file");
    let (summary, seen) = extract(&rpf, "data/a.txt", &out, false, false);
    assert_eq!((summary.files, summary.bytes, summary.cancelled), (1, 8, false));
    assert_eq!(summary.target, out.join("a.txt"));
    assert_eq!(std::fs::read(out.join("a.txt")).unwrap(), b"original");
    assert_eq!(seen, [(1, "a.txt".to_owned())]);
}

#[test]
fn a_folder_is_written_with_its_files_and_subfolders() {
    let (_s, rpf) = archive();
    let out = Scratch::new("extract-folder");
    let (summary, seen) = extract(&rpf, "data", &out, false, false);
    assert_eq!((summary.files, summary.bytes), (2, 11));
    assert_eq!(summary.target, out.join("data"));
    assert_eq!(std::fs::read(out.join("data/a.txt")).unwrap(), b"original");
    assert_eq!(std::fs::read(out.join("data/sub/b.txt")).unwrap(), b"bee");
    let mut names: Vec<String> = seen.into_iter().map(|(_, n)| n).collect();
    names.sort();
    assert_eq!(names, ["a.txt", "sub/b.txt"]);
}

#[test]
fn the_whole_archive_goes_into_a_folder_named_after_it() {
    let (_s, rpf) = archive();
    let out = Scratch::new("extract-root");
    let (summary, _) = extract(&rpf, "", &out, false, false);
    assert_eq!(summary.target, out.join("game.rpf"));
    assert_eq!(std::fs::read(out.join("game.rpf/top.txt")).unwrap(), b"top");
    assert_eq!(std::fs::read(out.join("game.rpf/data/sub/b.txt")).unwrap(), b"bee");
    assert!(out.join("game.rpf/dlc.rpf").is_file(), "a nested archive is written as it is");
    assert_eq!(summary.files, 4);
}

#[test]
fn a_nested_archive_is_a_file_or_a_folder() {
    let (_s, rpf) = archive();
    let plain = Scratch::new("extract-nested-file");
    let (summary, _) = extract(&rpf, "dlc.rpf", &plain, false, false);
    assert_eq!(summary.target, plain.join("dlc.rpf"));
    assert!(plain.join("dlc.rpf").is_file());
    let expanded = Scratch::new("extract-nested-folder");
    let (summary, seen) = extract(&rpf, "dlc.rpf", &expanded, true, false);
    assert_eq!(summary.files, 2);
    assert_eq!(std::fs::read(expanded.join("dlc.rpf/inner.txt")).unwrap(), b"inner");
    assert_eq!(std::fs::read(expanded.join("dlc.rpf/deep/more.txt")).unwrap(), b"more");
    assert_eq!(seen.len(), 2);
}

#[test]
fn expanding_the_whole_archive_opens_nested_archives_too() {
    let (_s, rpf) = archive();
    let out = Scratch::new("extract-expand");
    let (summary, _) = extract(&rpf, "", &out, true, false);
    assert_eq!(summary.files, 5);
    assert!(out.join("game.rpf/dlc.rpf/deep/more.txt").is_file());
}

#[test]
fn a_cancelled_extraction_stops_before_the_first_file() {
    let (_s, rpf) = archive();
    let out = Scratch::new("extract-cancel");
    let (summary, seen) = extract(&rpf, "data", &out, false, true);
    assert!(summary.cancelled);
    assert_eq!(summary.files, 0);
    assert!(seen.is_empty());
    assert!(!out.join("data/a.txt").exists());
}

#[test]
fn the_output_folder_is_created() {
    let (_s, rpf) = archive();
    let nested = Scratch::new("extract-new-folder-parent");
    let target = nested.join("a/b/c");
    let summary =
        extract_entry(&rpf, id(&rpf, "top.txt"), &target, false, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
    assert_eq!(std::fs::read(target.join("top.txt")).unwrap(), b"top");
    assert_eq!(summary.target, target.join("top.txt"));
}
