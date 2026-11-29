//! The change journal of the mods folder, and rebuilding an archive with edits.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::Scratch;
use openrage_app::journal::{Journal, Kind};
use openrage_app::repack::{Edit, repack, repack_into};
use rage_rpf::{ArchiveWriter, Backup, Rpf7};

fn journal(s: &Scratch) -> Journal {
    Journal::new(&s.join("mods"))
}

fn descriptions(j: &Journal) -> Vec<String> {
    j.entries().unwrap().into_iter().map(|e| e.description).collect()
}

#[test]
fn an_empty_journal_has_nothing_to_undo() {
    let s = Scratch::new("journal-empty");
    let j = journal(&s);
    assert!(j.entries().unwrap().is_empty());
    assert!(j.undo_last().unwrap().is_none());
    assert!(j.groups().unwrap().is_empty());
    assert_eq!(j.undo_group("x").unwrap_err().to_string(), "nothing recorded for \"x\"");
}

#[test]
fn entries_are_numbered_and_listed_newest_first() {
    let s = Scratch::new("journal-order");
    s.write("mods/a.rpf", b"");
    let j = journal(&s);
    assert_eq!(j.record_created("a.rpf", "first").unwrap(), 1);
    assert_eq!(j.record_created("a.rpf", "second\nline").unwrap(), 2);
    let entries = j.entries().unwrap();
    assert_eq!(entries.iter().map(|e| e.id).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(entries[0].description, "second line", "a description is one line");
    assert_eq!(
        (entries[0].kind.clone(), entries[0].archive.as_str(), entries[0].group.clone()),
        (Kind::Created, "a.rpf", None)
    );
    assert!(entries[0].time >= entries[1].time);
}

#[test]
fn undoing_a_created_file_removes_it_and_a_missing_one_is_an_error() {
    let s = Scratch::new("journal-created");
    s.write("mods/x/a.rpf", b"data");
    let j = journal(&s);
    j.record_created("X/A.rpf", "created").unwrap();
    let undone = j.undo_last().unwrap().unwrap();
    assert_eq!(undone.description, "created");
    assert!(!s.join("mods/x/a.rpf").exists());
    j.record_created("x/a.rpf", "again").unwrap();
    let error = j.undo_last().unwrap_err().to_string();
    assert_eq!(error, "x/a.rpf no longer exists in the mods folder");
    assert_eq!(j.entries().unwrap().len(), 1, "an entry that could not be undone stays");
}

#[test]
fn an_edit_is_undone_from_its_backup() {
    let s = Scratch::new("journal-edit");
    let path = s.write("mods/a.rpf", b"NEW!yy");
    let j = journal(&s);
    let backup = Backup { old_len: 4, new_len: 6, region: b"old.".to_vec() };
    j.record_edit("a.rpf", "edit", &backup).unwrap();
    assert!(matches!(j.entries().unwrap()[0].kind, Kind::Edited { old_len: 4, new_len: 6, in_game: false }));
    j.undo_last().unwrap().unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"old.");
    assert!(j.entries().unwrap().is_empty());
}

#[test]
fn an_edit_is_not_undone_when_the_archive_changed_since() {
    let s = Scratch::new("journal-edit-changed");
    s.write("mods/a.rpf", b"NEW!yyzz");
    let j = journal(&s);
    j.record_edit("a.rpf", "edit", &Backup { old_len: 4, new_len: 6, region: b"old.".to_vec() }).unwrap();
    let error = j.undo_last().unwrap_err().to_string();
    assert!(error.starts_with("cannot undo \"edit\": "), "{error}");
    assert!(error.contains("length 8, expected 6"), "{error}");
    assert_eq!(std::fs::read(s.join("mods/a.rpf")).unwrap(), b"NEW!yyzz");
    assert_eq!(j.entries().unwrap().len(), 1);
}

#[test]
fn a_game_edit_is_undone_in_the_game_folder() {
    let s = Scratch::new("journal-game-edit");
    let path = s.write("pc/a.img", b"NEW!yy");
    s.write("mods/.keep", b"");
    let j = journal(&s);
    j.record_game_edit("pc/a.img", "in game", &Backup { old_len: 4, new_len: 6, region: b"old.".to_vec() }).unwrap();
    assert!(matches!(j.entries().unwrap()[0].kind, Kind::Edited { in_game: true, .. }));
    j.undo_last().unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"old.");
}

#[test]
fn a_written_file_is_restored_or_removed_on_undo() {
    let s = Scratch::new("journal-files");
    s.write("mods/cfg/a.txt", b"before");
    let j = journal(&s);
    let path = j.write_file(false, "CFG/a.txt", b"after", "overwrite").unwrap();
    assert_eq!(path, s.join("mods/cfg/a.txt"), "the existing file's own spelling is used");
    j.write_file(false, "new/b.txt", b"fresh", "create").unwrap();
    assert_eq!(std::fs::read(s.join("mods/new/b.txt")).unwrap(), b"fresh");
    j.undo_last().unwrap();
    assert!(!s.join("mods/new/b.txt").exists());
    j.undo_last().unwrap();
    assert_eq!(std::fs::read(s.join("mods/cfg/a.txt")).unwrap(), b"before");
}

#[test]
fn a_file_written_into_the_game_folder_is_undone_there() {
    let s = Scratch::new("journal-game-file");
    s.write("mods/.keep", b"");
    let j = journal(&s);
    j.write_file(true, "plugin.asi", b"asi", "plugin").unwrap();
    assert_eq!(std::fs::read(s.join("plugin.asi")).unwrap(), b"asi");
    assert!(matches!(j.entries().unwrap()[0].kind, Kind::FileWritten { in_game: true, existed: false }));
    j.undo_last().unwrap();
    assert!(!s.join("plugin.asi").exists());
}

#[test]
fn unsafe_or_missing_paths_are_refused() {
    let s = Scratch::new("journal-paths");
    s.write("mods/.keep", b"");
    let j = journal(&s);
    assert_eq!(
        j.write_file(false, "../x.txt", b"x", "escape").unwrap_err().to_string(),
        "../x.txt: not a valid relative path"
    );
    assert_eq!(j.delete_file("../x.txt", "escape").unwrap_err().to_string(), "../x.txt: not a valid relative path");
    assert_eq!(j.delete_file("nothing.txt", "delete").unwrap_err().to_string(), "no such file");
    assert!(j.entries().unwrap().is_empty(), "nothing is recorded for a refused change");
}

#[test]
fn a_deleted_file_comes_back_on_undo() {
    let s = Scratch::new("journal-delete");
    s.write("mods/a.txt", b"keep");
    let j = journal(&s);
    j.delete_file("a.txt", "delete").unwrap();
    assert!(!s.join("mods/a.txt").exists());
    j.undo_last().unwrap();
    assert_eq!(std::fs::read(s.join("mods/a.txt")).unwrap(), b"keep");
}

#[test]
fn a_file_deleted_under_another_spelling_comes_back_under_its_own() {
    let s = Scratch::new("journal-delete-case");
    s.write("mods/sub/a.txt", b"keep");
    let j = journal(&s);
    j.delete_file("SUB/A.TXT", "delete").unwrap();
    assert_eq!(j.entries().unwrap()[0].archive, "sub/a.txt");
    j.undo_last().unwrap();
    assert_eq!(std::fs::read(s.join("mods/sub/a.txt")).unwrap(), b"keep");
    let names: Vec<_> = std::fs::read_dir(s.join("mods/sub")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names, ["a.txt"]);
}

#[test]
fn a_group_is_undone_together_newest_first() {
    let s = Scratch::new("journal-group");
    s.write("mods/.keep", b"");
    let j = journal(&s);
    let pkg = Journal::new(&s.join("mods")).grouped(Some("Pkg 1"));
    j.write_file(false, "solo.txt", b"s", "solo").unwrap();
    pkg.write_file(false, "a.txt", b"a", "pkg a").unwrap();
    pkg.write_file(false, "b.txt", b"b", "pkg b").unwrap();
    assert_eq!(j.groups().unwrap(), [("Pkg 1".to_owned(), 2)]);
    let undone: Vec<String> = j.undo_group("Pkg 1").unwrap().into_iter().map(|e| e.description).collect();
    assert_eq!(undone, ["pkg b", "pkg a"]);
    assert_eq!(descriptions(&j), ["solo"]);
    assert!(!s.join("mods/a.txt").exists() && s.join("mods/solo.txt").exists());
}

#[test]
fn a_group_is_not_undone_after_a_later_change_to_one_of_its_files() {
    let s = Scratch::new("journal-group-later");
    s.write("mods/.keep", b"");
    let j = journal(&s);
    let pkg = Journal::new(&s.join("mods")).grouped(Some("Pkg"));
    pkg.write_file(false, "a.txt", b"a", "pkg a").unwrap();
    j.write_file(false, "A.txt", b"changed", "later").unwrap();
    let error = j.undo_group("Pkg").unwrap_err().to_string();
    assert_eq!(error, "\"later\" changed A.txt later; undo that first");
    assert_eq!(descriptions(&j), ["later", "pkg a"]);
}

#[test]
fn entries_the_journal_does_not_know_are_skipped() {
    let s = Scratch::new("journal-foreign");
    let j = journal(&s);
    j.record_created("a.rpf", "known").unwrap();
    let dir = s.join("mods/.openrage/journal");
    std::fs::write(dir.join("000009.txt"), "kind=mystery\narchive=x\n").unwrap();
    std::fs::write(dir.join("notes.txt"), "kind=created\n").unwrap();
    std::fs::write(dir.join("000003.bin"), b"orphan").unwrap();
    assert_eq!(descriptions(&j), ["known"]);
    assert_eq!(j.record_created("b.rpf", "next").unwrap(), 2, "numbering continues after the known entries");
}

#[test]
fn game_entries_of_a_file_are_forgotten_case_insensitively() {
    let s = Scratch::new("journal-forget");
    s.write("mods/.keep", b"");
    s.write("pc/a.img", b"NEW!yy");
    let j = journal(&s);
    j.record_game_edit("pc/a.img", "edit 1", &Backup { old_len: 4, new_len: 6, region: b"old.".to_vec() }).unwrap();
    j.write_file(true, "pc/b.txt", b"b", "other file").unwrap();
    j.write_file(true, "PC/A.IMG.txt", b"x", "similar name").unwrap();
    j.record_created("pc/a.img", "a mods copy").unwrap();
    assert_eq!(j.forget_game_file("PC/A.img").unwrap(), 1);
    assert_eq!(descriptions(&j), ["a mods copy", "similar name", "other file"]);
    assert_eq!(j.forget_game_file("pc/none").unwrap(), 0);
}

fn archive() -> (Scratch, Arc<Rpf7>) {
    let s = Scratch::new("repack");
    let mut nested = ArchiveWriter::new();
    nested.add_file("deep/inner.txt", b"inner".to_vec()).unwrap();
    nested.add_file("keep.txt", b"keep".to_vec()).unwrap();
    let mut w = ArchiveWriter::new();
    w.add_file("data/a.txt", b"original".to_vec()).unwrap();
    w.add_file("data/b.txt", b"bee".to_vec()).unwrap();
    w.add_file("dlc.rpf", nested.build().unwrap()).unwrap();
    let path = s.write("a.rpf", &w.build().unwrap());
    let rpf = Arc::new(Rpf7::open(&path, None).unwrap());
    (s, rpf)
}

fn contents(s: &Scratch, bytes: &[u8], rel: &str) -> Option<Vec<u8>> {
    let path = s.write("out.rpf", bytes);
    let rpf = Rpf7::open(&path, None).unwrap();
    let mut dir = Rpf7::ROOT;
    for part in rel.split('/') {
        let id = rpf.find_child(dir, part)?;
        if rpf.entry(id).is_archive() {
            let inner = rpf.open_child(id).unwrap();
            let rest = rel.split_once(&format!("{part}/")).unwrap().1;
            let mut d = Rpf7::ROOT;
            let mut found = None;
            for p in rest.split('/') {
                let c = inner.find_child(d, p)?;
                found = Some(c);
                d = c;
            }
            return inner.read(found?).ok();
        }
        if !rpf.entry(id).is_dir() {
            return rpf.read(id).ok();
        }
        dir = id;
    }
    None
}

fn edits(list: &[(&str, Edit)]) -> BTreeMap<String, Edit> {
    list.iter().map(|(p, e)| ((*p).to_owned(), e.clone())).collect()
}

#[test]
fn an_archive_is_rebuilt_with_added_replaced_and_removed_files() {
    let (s, rpf) = archive();
    let out = repack(
        &rpf,
        &edits(&[
            ("data/a.txt", Edit::Set(b"changed".to_vec())),
            ("data/b.txt", Edit::Remove),
            ("new/c.txt", Edit::Set(b"cee".to_vec())),
        ]),
    )
    .unwrap();
    assert_eq!(contents(&s, &out, "data/a.txt").unwrap(), b"changed");
    assert!(contents(&s, &out, "data/b.txt").is_none());
    assert_eq!(contents(&s, &out, "new/c.txt").unwrap(), b"cee");
    assert_eq!(contents(&s, &out, "dlc.rpf/keep.txt").unwrap(), b"keep", "untouched entries are copied");
}

#[test]
fn edits_reach_into_nested_archives() {
    let (s, rpf) = archive();
    let out = repack(
        &rpf,
        &edits(&[
            ("dlc.rpf/deep/inner.txt", Edit::Set(b"changed".to_vec())),
            ("dlc.rpf/keep.txt", Edit::Remove),
            ("DLC.rpf/added.txt", Edit::Set(b"added".to_vec())),
        ]),
    )
    .unwrap();
    assert_eq!(contents(&s, &out, "dlc.rpf/deep/inner.txt").unwrap(), b"changed");
    assert!(contents(&s, &out, "dlc.rpf/keep.txt").is_none());
    assert_eq!(contents(&s, &out, "dlc.rpf/added.txt").unwrap(), b"added");
    assert_eq!(contents(&s, &out, "data/a.txt").unwrap(), b"original");
}

#[test]
fn removing_what_is_not_there_is_an_error() {
    let (_s, rpf) = archive();
    let error = repack(&rpf, &edits(&[("data/none.txt", Edit::Remove)])).unwrap_err().to_string();
    assert_eq!(error, "data/none.txt: no such entry to remove");
    let nested = repack(&rpf, &edits(&[("dlc.rpf/none.txt", Edit::Remove)])).unwrap_err();
    assert_eq!(nested.to_string(), "rebuilding dlc.rpf");
    assert_eq!(nested.root_cause().to_string(), "none.txt: no such entry to remove");
}

#[test]
fn streaming_gives_the_same_archive_and_its_length() {
    let (s, rpf) = archive();
    let list = edits(&[("data/a.txt", Edit::Set(b"streamed".to_vec()))]);
    let mut streamed = Vec::new();
    let written = repack_into(&rpf, &list, &mut streamed).unwrap();
    assert_eq!(written, streamed.len() as u64);
    assert_eq!(contents(&s, &streamed, "data/a.txt").unwrap(), b"streamed");
    assert_eq!(repack(&rpf, &list).unwrap().len(), streamed.len());
}

#[test]
fn no_edits_keep_every_file() {
    let (s, rpf) = archive();
    let out = repack(&rpf, &BTreeMap::new()).unwrap();
    assert_eq!(contents(&s, &out, "data/b.txt").unwrap(), b"bee");
    assert_eq!(contents(&s, &out, "dlc.rpf/deep/inner.txt").unwrap(), b"inner");
}
