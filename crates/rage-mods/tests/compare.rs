//! Change detection between a game folder and its mods folder.

mod common;

use common::{Scratch, img3, rpf2, rpf7};
use rage_mods::{
    Change, ChangeKind, CompareMode, Mark, compare_folders, compare_gta4_folders, list_changes, list_game_changes,
    originals_dir,
};
use rage_rpf::{ArchiveWriter, Gta4Archive, Rpf7};

fn changes(game: &Scratch, mode: CompareMode) -> Vec<(String, ChangeKind)> {
    let mut found: Vec<(String, ChangeKind)> =
        list_changes(game.path(), None, mode, &mut |_, _, _| {}).into_iter().map(|c| (c.vpath, c.kind)).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn pseudo_random(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

fn rsc7(version: u32, body: &[u8]) -> Vec<u8> {
    let mut out = b"RSC7".to_vec();
    out.extend(version.to_le_bytes());
    out.extend(0x2000_0001u32.to_le_bytes());
    out.extend(0x3000_0000u32.to_le_bytes());
    out.extend_from_slice(body);
    out
}

fn open_pair(game: &Scratch, rel: &str) -> (Rpf7, Rpf7) {
    let m = Rpf7::open(&game.path().join("mods").join(rel), None).unwrap();
    let b = Rpf7::open(&game.path().join(rel), None).unwrap();
    (m, b)
}

#[test]
fn the_change_kinds_have_labels() {
    let labels: Vec<&str> = [
        ChangeKind::NewFile,
        ChangeKind::ReplacedFile,
        ChangeKind::IdenticalCopy,
        ChangeKind::Added,
        ChangeKind::Removed,
        ChangeKind::Modified,
    ]
    .iter()
    .map(|k| k.label())
    .collect();
    assert_eq!(labels, ["new file", "replaced", "identical copy", "added", "removed", "modified"]);
}

#[test]
fn a_game_without_mods_has_no_changes() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("x.txt", b"1")]));
    assert!(changes(&game, CompareMode::Quick).is_empty());
    assert!(list_game_changes(game.path()).is_empty());
    assert_eq!(originals_dir(game.path()), None);
}

#[test]
fn the_progress_callback_sees_every_mod_file() {
    let game = Scratch::new();
    game.write("mods/a.txt", b"1");
    game.write("mods/b.txt", b"22");
    let mut seen = Vec::new();
    list_changes(game.path(), None, CompareMode::Quick, &mut |i, n, rel| seen.push((i, n, rel.to_owned())));
    assert_eq!(seen, [(0, 2, "a.txt".to_owned()), (1, 2, "b.txt".to_owned())]);
}

#[test]
fn plain_files_are_new_replaced_or_identical() {
    let game = Scratch::new();
    game.write("same.txt", b"abc");
    game.write("diff.txt", b"abc");
    game.write("mods/same.txt", b"abc");
    game.write("mods/diff.txt", b"abd");
    game.write("mods/fresh.txt", b"x");
    assert_eq!(
        changes(&game, CompareMode::Deep),
        [
            ("diff.txt".to_owned(), ChangeKind::ReplacedFile),
            ("fresh.txt".to_owned(), ChangeKind::NewFile),
            ("same.txt".to_owned(), ChangeKind::IdenticalCopy),
        ]
    );
}

#[test]
fn a_replacement_of_a_different_size_is_a_replaced_file() {
    let game = Scratch::new();
    game.write("a.txt", b"short");
    game.write("mods/a.txt", b"much longer content");
    let found = list_changes(game.path(), None, CompareMode::Quick, &mut |_, _, _| {});
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].size, found[0].is_dir), (ChangeKind::ReplacedFile, 19, false));
}

#[test]
fn an_archive_that_cannot_be_opened_counts_as_a_replaced_file() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("x.txt", b"1")]));
    game.write("mods/a.rpf", b"this is not an archive at all");
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf".to_owned(), ChangeKind::ReplacedFile)]);
}

#[test]
fn an_archive_with_the_same_entries_in_another_layout_is_an_identical_copy() {
    let game = Scratch::new();
    let mut w = ArchiveWriter::new();
    w.add_file("a.txt", b"same".to_vec()).unwrap();
    game.write("a.rpf", &w.build().unwrap());
    w.add_file("pad.txt", b"x".to_vec()).unwrap();
    w.remove("pad.txt");
    let mut other = w.build().unwrap();
    other.extend([0u8; 512]);
    game.write("mods/a.rpf", &other);
    assert_eq!(changes(&game, CompareMode::Deep), [("a.rpf".to_owned(), ChangeKind::IdenticalCopy)]);
}

#[test]
fn added_and_removed_folders_are_reported_once() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("old/one.txt", b"1"), ("old/two.txt", b"2"), ("keep.txt", b"k")]));
    game.write("mods/a.rpf", &rpf7(&[("fresh/x.txt", b"1"), ("fresh/y.txt", b"2"), ("keep.txt", b"k")]));
    let found: Vec<Change> = list_changes(game.path(), None, CompareMode::Quick, &mut |_, _, _| {});
    let mut got: Vec<(String, ChangeKind, bool)> = found.into_iter().map(|c| (c.vpath, c.kind, c.is_dir)).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        got,
        [("a.rpf/fresh".to_owned(), ChangeKind::Added, true), ("a.rpf/old".to_owned(), ChangeKind::Removed, true)]
    );
}

#[test]
fn a_file_that_became_a_folder_is_modified() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("thing", b"file")]));
    game.write("mods/a.rpf", &rpf7(&[("thing/inner.txt", b"x")]));
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf/thing".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn entries_are_matched_by_name_ignoring_case() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("Data/File.TXT", b"same")]));
    game.write("mods/a.rpf", &rpf7(&[("data/file.txt", b"same")]));
    assert_eq!(changes(&game, CompareMode::Deep), [("a.rpf".to_owned(), ChangeKind::IdenticalCopy)]);
}

#[test]
fn a_changed_nested_archive_is_compared_entry_by_entry() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("n.rpf", &rpf7(&[("deep.txt", b"one"), ("gone.txt", b"g")]))]));
    game.write("mods/a.rpf", &rpf7(&[("n.rpf", &rpf7(&[("deep.txt", b"two"), ("new.txt", b"n")]))]));
    assert_eq!(
        changes(&game, CompareMode::Deep),
        [
            ("a.rpf/n.rpf/deep.txt".to_owned(), ChangeKind::Modified),
            ("a.rpf/n.rpf/gone.txt".to_owned(), ChangeKind::Removed),
            ("a.rpf/n.rpf/new.txt".to_owned(), ChangeKind::Added),
        ]
    );
}

#[test]
fn a_damaged_nested_archive_is_compared_as_a_file() {
    let game = Scratch::new();
    let good = rpf7(&[("deep.txt", b"one")]);
    game.write("a.rpf", &rpf7(&[("n.rpf", &good)]));
    game.write("mods/a.rpf", &rpf7(&[("n.rpf", b"not an archive, but a long enough blob to be one")]));
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf/n.rpf".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn quick_mode_trusts_large_entries_of_equal_size_and_deep_mode_does_not() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("big.bin", &pseudo_random(300_000, 1))]));
    game.write("mods/a.rpf", &rpf7(&[("big.bin", &pseudo_random(300_000, 2))]));
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf".to_owned(), ChangeKind::IdenticalCopy)]);
    assert_eq!(changes(&game, CompareMode::Deep), [("a.rpf/big.bin".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn small_entries_of_equal_size_are_compared_by_content_in_quick_mode() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("s.bin", &pseudo_random(1000, 1))]));
    game.write("mods/a.rpf", &rpf7(&[("s.bin", &pseudo_random(1000, 2))]));
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf/s.bin".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn a_larger_entry_of_another_size_is_modified_even_in_quick_mode() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("big.bin", &pseudo_random(300_000, 1))]));
    game.write("mods/a.rpf", &rpf7(&[("big.bin", &pseudo_random(300_001, 1))]));
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf/big.bin".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn resources_ignore_their_first_sixteen_stored_bytes() {
    let game = Scratch::new();
    let mut base = ArchiveWriter::new();
    base.add_resource_file("r.ytd", rsc7(1, b"payload")).unwrap();
    let mut modded = ArchiveWriter::new();
    modded.add_resource_file("r.ytd", rsc7(9, b"payload")).unwrap();
    game.write("a.rpf", &base.build().unwrap());
    game.write("mods/a.rpf", &modded.build().unwrap());
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf".to_owned(), ChangeKind::IdenticalCopy)]);
}

#[test]
fn resources_with_other_content_or_flags_differ() {
    let game = Scratch::new();
    let mut base = ArchiveWriter::new();
    base.add_resource_file("r.ytd", rsc7(1, b"payload")).unwrap();
    base.add_resource_file("f.ytd", rsc7(1, b"payload")).unwrap();
    let mut modded = ArchiveWriter::new();
    modded.add_resource_file("r.ytd", rsc7(1, b"payl0ad")).unwrap();
    let mut other_flags = rsc7(1, b"payload");
    other_flags[8] = 0x02;
    modded.add_resource_file("f.ytd", other_flags).unwrap();
    game.write("a.rpf", &base.build().unwrap());
    game.write("mods/a.rpf", &modded.build().unwrap());
    assert_eq!(
        changes(&game, CompareMode::Quick),
        [("a.rpf/f.ytd".to_owned(), ChangeKind::Modified), ("a.rpf/r.ytd".to_owned(), ChangeKind::Modified)]
    );
}

#[test]
fn a_file_replaced_by_a_resource_is_modified() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("x.dat", b"plain bytes here")]));
    let mut modded = ArchiveWriter::new();
    modded.add_resource_file("x.dat", rsc7(1, b"payload")).unwrap();
    game.write("mods/a.rpf", &modded.build().unwrap());
    assert_eq!(changes(&game, CompareMode::Quick), [("a.rpf/x.dat".to_owned(), ChangeKind::Modified)]);
}

#[test]
fn rdr2_files_in_the_replace_folder_are_new_or_replaced() {
    let game = Scratch::new();
    game.write("RDR2.exe", b"");
    game.write("update_4.rpf", &rpf7(&[("x.txt", b"1")]));
    game.write("lml/replace/update_4/x.txt", b"2");
    game.write("lml/replace/other/y.txt", b"3");
    assert_eq!(
        changes(&game, CompareMode::Quick),
        [("other/y.txt".to_owned(), ChangeKind::NewFile), ("update_4.rpf/x.txt".to_owned(), ChangeKind::ReplacedFile)]
    );
}

#[test]
fn folder_marks_cover_added_changed_unchanged_and_removed() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("same.txt", b"s"), ("chg.txt", b"1"), ("Gone.txt", b"gone!"), ("d/x.txt", b"x")]));
    game.write("mods/a.rpf", &rpf7(&[("SAME.txt", b"s"), ("chg.txt", b"2"), ("new.txt", b"n"), ("d/x.txt", b"x")]));
    let (m, b) = open_pair(&game, "a.rpf");
    let diff = compare_folders(&m, Rpf7::ROOT, &b, Rpf7::ROOT, CompareMode::Deep);
    assert_eq!(diff.marks["same.txt"], Mark::Unchanged);
    assert_eq!(diff.marks["chg.txt"], Mark::Changed);
    assert_eq!(diff.marks["new.txt"], Mark::Added);
    assert_eq!(diff.marks["d"], Mark::Unchanged);
    assert_eq!(diff.marks.len(), 4);
    assert_eq!(diff.removed.len(), 1);
    let gone = &diff.removed[0];
    assert_eq!((gone.name.as_str(), gone.is_dir, gone.is_archive, gone.size), ("Gone.txt", false, false, 5));
}

#[test]
fn removed_folders_and_nested_archives_are_marked_as_containers() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("dir/x.txt", b"x"), ("n.rpf", &rpf7(&[("y.txt", b"y")]))]));
    game.write("mods/a.rpf", &rpf7(&[("other.txt", b"o")]));
    let (m, b) = open_pair(&game, "a.rpf");
    let diff = compare_folders(&m, Rpf7::ROOT, &b, Rpf7::ROOT, CompareMode::Quick);
    let flags: Vec<(&str, bool, bool)> =
        diff.removed.iter().map(|r| (r.name.as_str(), r.is_dir, r.is_archive)).collect();
    assert_eq!(flags, [("dir", true, false), ("n.rpf", true, true)]);
}

#[test]
fn a_folder_with_a_changed_file_inside_is_marked_changed() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("d/x.txt", b"1")]));
    game.write("mods/a.rpf", &rpf7(&[("d/x.txt", b"2")]));
    let (m, b) = open_pair(&game, "a.rpf");
    let diff = compare_folders(&m, Rpf7::ROOT, &b, Rpf7::ROOT, CompareMode::Quick);
    assert_eq!(diff.marks["d"], Mark::Changed);
}

#[test]
fn a_file_and_a_folder_of_the_same_name_are_changed() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("thing", b"file")]));
    game.write("mods/a.rpf", &rpf7(&[("thing/x.txt", b"x")]));
    let (m, b) = open_pair(&game, "a.rpf");
    let diff = compare_folders(&m, Rpf7::ROOT, &b, Rpf7::ROOT, CompareMode::Quick);
    assert_eq!(diff.marks["thing"], Mark::Changed);
}

#[test]
fn gta4_images_report_changed_added_and_removed_entries() {
    let game = Scratch::new();
    game.write("pc/a.img", &img3(&[("keep.txt", b"keep"), ("size.txt", b"short"), ("gone.txt", b"gone")]));
    game.write("mods/pc/a.img", &img3(&[("keep.txt", b"keep"), ("size.txt", b"much longer"), ("new.txt", b"new")]));
    assert_eq!(
        changes(&game, CompareMode::Quick),
        [
            ("pc/a.img/gone.txt".to_owned(), ChangeKind::Removed),
            ("pc/a.img/new.txt".to_owned(), ChangeKind::Added),
            ("pc/a.img/size.txt".to_owned(), ChangeKind::Modified),
        ]
    );
}

#[test]
fn a_gta4_image_with_only_padding_changes_is_an_identical_copy() {
    let game = Scratch::new();
    let base = img3(&[("a.txt", b"same")]);
    let mut modded = base.clone();
    let last = modded.len() - 1;
    modded[last] = 0x42;
    game.write("pc/a.img", &base);
    game.write("mods/pc/a.img", &modded);
    assert_eq!(changes(&game, CompareMode::Quick), [("pc/a.img".to_owned(), ChangeKind::IdenticalCopy)]);
}

#[test]
fn gta4_entries_that_moved_are_compared_by_content() {
    let game = Scratch::new();
    let big = vec![7u8; 3000];
    game.write("pc/a.img", &img3(&[("first.txt", b"one"), ("moved.txt", b"same-same")]));
    game.write("mods/pc/a.img", &img3(&[("first.txt", &big), ("moved.txt", b"same-same")]));
    let found = changes(&game, CompareMode::Quick);
    assert_eq!(found, [("pc/a.img/first.txt".to_owned(), ChangeKind::Modified)]);

    let game = Scratch::new();
    game.write("pc/a.img", &img3(&[("first.txt", b"one"), ("moved.txt", b"AAAAAAAAA")]));
    game.write("mods/pc/a.img", &img3(&[("first.txt", &big), ("moved.txt", b"BBBBBBBBB")]));
    let found = changes(&game, CompareMode::Quick);
    assert_eq!(
        found,
        [
            ("pc/a.img/first.txt".to_owned(), ChangeKind::Modified),
            ("pc/a.img/moved.txt".to_owned(), ChangeKind::Modified)
        ]
    );
}

#[test]
fn gta4_folders_are_compared_by_stored_place_and_size() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf2(&[("r.txt", b"root")], &[("a.txt", b"aaa"), ("b.txt", b"bbbb")]));
    game.write(
        "m.rpf",
        &rpf2(&[("r.txt", b"root"), ("extra.txt", b"x")], &[("a.txt", b"aaa"), ("b.txt", b"BBBBBBBB")]),
    );
    let m = Gta4Archive::open(&game.path().join("m.rpf"), None).unwrap();
    let b = Gta4Archive::open(&game.path().join("a.rpf"), None).unwrap();
    let diff = compare_gta4_folders(&m, Gta4Archive::ROOT, &b, Gta4Archive::ROOT);
    assert_eq!(diff.marks["extra.txt"], Mark::Added);
    assert_eq!(diff.marks["data"], Mark::Unchanged, "folders carry no data of their own");
    assert!(diff.removed.is_empty());

    let (md, bd) = (m.find_child(Gta4Archive::ROOT, "data").unwrap(), b.find_child(Gta4Archive::ROOT, "data").unwrap());
    let diff = compare_gta4_folders(&m, md, &b, bd);
    assert_eq!(diff.marks["b.txt"], Mark::Changed);
    assert_eq!(diff.marks.len(), 2);
}

#[test]
fn removed_gta4_entries_are_listed_with_their_size() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf2(&[("r.txt", b"root"), ("zz.txt", b"123456")], &[]));
    game.write("m.rpf", &rpf2(&[("r.txt", b"root")], &[]));
    let m = Gta4Archive::open(&game.path().join("m.rpf"), None).unwrap();
    let b = Gta4Archive::open(&game.path().join("a.rpf"), None).unwrap();
    let diff = compare_gta4_folders(&m, Gta4Archive::ROOT, &b, Gta4Archive::ROOT);
    assert_eq!(diff.removed.len(), 1);
    assert_eq!((diff.removed[0].name.as_str(), diff.removed[0].size, diff.removed[0].is_archive), ("zz.txt", 6, false));
}

#[test]
fn changes_inside_gta4_folders_are_reported_with_their_path() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf2(&[("r.txt", b"root")], &[("a.txt", b"aaa"), ("b.txt", b"bbbb")]));
    game.write(
        "mods/a.rpf",
        &rpf2(&[("r.txt", b"root")], &[("a.txt", b"aaa"), ("b.txt", b"BBBBBBBB"), ("c.txt", b"c")]),
    );
    assert_eq!(
        changes(&game, CompareMode::Quick),
        [("a.rpf/data/b.txt".to_owned(), ChangeKind::Modified), ("a.rpf/data/c.txt".to_owned(), ChangeKind::Added)]
    );
}

#[test]
fn the_originals_folder_is_inside_the_mods_folder() {
    let game = Scratch::new();
    game.write("GTAIV.exe", b"");
    game.write("update/readme.txt", b"x");
    let dir = originals_dir(game.path()).unwrap();
    assert_eq!(dir, game.path().join("update").join(".openrage").join("originals"));
}

#[test]
fn game_changes_compare_files_with_their_kept_originals() {
    let game = Scratch::new();
    game.write("GTAIV.exe", b"");
    game.write("pc/data/same.txt", b"unchanged");
    game.write("pc/data/edited.txt", b"edited now");
    game.write("pc/a.img", &img3(&[("a.txt", b"new"), ("b.txt", b"b")]));
    game.write("pc/gone.txt", b"x");
    game.write("update/.openrage/originals/pc/data/same.txt", b"unchanged");
    game.write("update/.openrage/originals/pc/data/edited.txt", b"edited before");
    game.write("update/.openrage/originals/pc/a.img", &img3(&[("a.txt", b"old!"), ("b.txt", b"b")]));
    game.write("update/.openrage/originals/pc/missing.txt", b"original of a file that is gone");
    game.write("update/.openrage/originals/pc/data/half.openrage-tmp", b"partial");
    let mut got: Vec<(String, ChangeKind)> =
        list_game_changes(game.path()).into_iter().map(|c| (c.vpath, c.kind)).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        got,
        [
            ("pc/a.img/a.txt".to_owned(), ChangeKind::Modified),
            ("pc/data/edited.txt".to_owned(), ChangeKind::ReplacedFile)
        ]
    );
}

#[test]
fn a_changed_game_file_reports_its_current_size() {
    let game = Scratch::new();
    game.write("GTAIV.exe", b"");
    game.write("x.bin", b"123456789");
    game.write("update/.openrage/originals/x.bin", b"12");
    let found = list_game_changes(game.path());
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].vpath.as_str(), found[0].size, found[0].is_dir), ("x.bin", 9, false));
}
