//! Building and refreshing the index from a synthetic game folder.

mod common;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Scratch, gxt2, rpf7, update, vpaths};
use rage_index::{EntryTag, Index, Progress};

fn sample_game(s: &Scratch) {
    s.write(
        "common.rpf",
        &rpf7(&[
            ("data/vehicles.meta", b"<Item>adder_handling</Item>"),
            ("data/names.nametable", b"alpha\0bravo\0"),
            ("models/adder.bin", &[1, 2, 3]),
            ("inner.rpf", &rpf7(&[("deep/readme.txt", b"nested words here")])),
        ]),
    );
    s.write("update.rpf", &rpf7(&[("x.txt", b"update text")]));
    s.write("loose/notes.txt", b"loose words");
    s.write("loose/picture.bin", &[0, 1, 2]);
}

#[test]
fn a_first_update_indexes_archives_nested_archives_and_loose_files() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    assert!(!index.is_complete().unwrap());
    let stats = update(&mut index, &s.game());
    assert_eq!((stats.archives_indexed, stats.archives_removed, stats.archives_unchanged), (2, 0, 0));
    assert_eq!((stats.read_errors, stats.cancelled), (0, false));
    assert_eq!(stats.entries_added, 9, "entries of archives; loose files are written apart");
    assert!(index.is_complete().unwrap());
    assert_eq!(vpaths(&index, "readme.txt"), ["common.rpf/inner.rpf/deep/readme.txt"]);
    assert_eq!(vpaths(&index, "notes.txt"), ["loose/notes.txt"]);
}

#[test]
fn the_stats_count_archives_entries_text_and_dictionary() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    let stats = index.stats().unwrap();
    assert_eq!(stats.archives, 2);
    assert!(stats.entries >= 10);
    assert_eq!(stats.text_documents, 5, "vehicles.meta, names.nametable, readme.txt, x.txt, notes.txt");
    assert!(stats.dictionary > 0);
    assert!(stats.file_bytes > 0);
    assert!(stats.updated_at.is_some());
}

#[test]
fn entries_have_their_kind_and_size() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    let hit = |q: &str| index.search(q, 50, None).unwrap().hits.into_iter().find(|h| h.name == q).unwrap();
    let archive = hit("inner.rpf");
    assert_eq!(archive.kind, EntryTag::Archive);
    assert!(archive.kind.is_container());
    let dir = hit("deep");
    assert_eq!(dir.kind, EntryTag::Dir);
    assert!(dir.kind.is_container());
    let file = hit("adder.bin");
    assert_eq!((file.kind, file.size), (EntryTag::File, 3));
    assert!(!file.kind.is_container());
    assert_eq!(hit("loose").kind, EntryTag::Dir);
    assert_eq!(hit("common.rpf").kind, EntryTag::Archive);
}

#[test]
fn a_second_update_without_changes_reads_nothing() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    let mut read = Vec::new();
    let stats = index
        .update(&s.game(), None, &AtomicBool::new(false), &mut |p: &Progress| read.push(p.current.clone()))
        .unwrap();
    assert_eq!((stats.archives_indexed, stats.archives_unchanged, stats.entries_added), (0, 2, 0));
    assert!(read.is_empty());
    assert_eq!(vpaths(&index, "notes.txt"), ["loose/notes.txt"], "loose files are listed again, not duplicated");
}

#[test]
fn only_a_changed_archive_is_read_again() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    s.write("update.rpf", &rpf7(&[("y.txt", b"completely different update text"), ("z.txt", b"more")]));
    let mut read = Vec::new();
    let stats = index
        .update(&s.game(), None, &AtomicBool::new(false), &mut |p: &Progress| read.push(p.current.clone()))
        .unwrap();
    assert_eq!(read, ["update.rpf"]);
    assert_eq!((stats.archives_indexed, stats.archives_unchanged), (1, 1));
    assert_eq!(stats.archives_removed, 0, "a changed archive is not gone");
    assert!(vpaths(&index, "x.txt").is_empty(), "entries of the old version are gone");
    assert_eq!(vpaths(&index, "y.txt"), ["update.rpf/y.txt"]);
    assert_eq!(vpaths(&index, "update text"), ["update.rpf/y.txt"]);
    assert_eq!(vpaths(&index, "adder_handling"), ["common.rpf/data/vehicles.meta"], "the unchanged archive stays");
}

#[test]
fn a_removed_archive_leaves_the_index() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    fs::remove_file(s.game().join("update.rpf")).unwrap();
    let stats = update(&mut index, &s.game());
    assert_eq!((stats.archives_removed, stats.archives_indexed, stats.archives_unchanged), (1, 0, 1));
    assert!(vpaths(&index, "x.txt").is_empty());
    assert!(vpaths(&index, "update text").is_empty());
    assert_eq!(index.stats().unwrap().archives, 1);
}

#[test]
fn a_new_archive_is_added_and_the_others_stay() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    s.write("dlc/new.rpf", &rpf7(&[("fresh.txt", b"fresh content")]));
    let stats = update(&mut index, &s.game());
    assert_eq!((stats.archives_indexed, stats.archives_unchanged), (1, 2));
    assert_eq!(vpaths(&index, "fresh content"), ["dlc/new.rpf/fresh.txt"]);
}

#[test]
fn a_file_removed_from_the_loose_files_is_forgotten() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    fs::remove_file(s.game().join("loose").join("notes.txt")).unwrap();
    update(&mut index, &s.game());
    assert!(vpaths(&index, "notes.txt").is_empty());
    assert!(vpaths(&index, "loose words").is_empty());
}

#[test]
fn the_openrage_folder_is_never_indexed() {
    let s = Scratch::new();
    s.write(".openrage/journal.txt", b"secret journal");
    s.write("visible.txt", b"visible");
    let mut index = s.open();
    update(&mut index, &s.game());
    assert!(vpaths(&index, "journal").is_empty());
    assert_eq!(vpaths(&index, "visible"), ["visible.txt"]);
}

#[test]
fn a_damaged_archive_counts_as_a_read_error_but_is_listed() {
    let s = Scratch::new();
    s.write("broken.rpf", b"RPF7 but not really an archive at all.....");
    s.write("fine.rpf", &rpf7(&[("a.txt", b"fine text")]));
    let mut index = s.open();
    let stats = update(&mut index, &s.game());
    assert_eq!((stats.archives_indexed, stats.read_errors), (2, 1));
    assert_eq!(vpaths(&index, "fine text"), ["fine.rpf/a.txt"]);
    assert_eq!(vpaths(&index, "broken.rpf"), ["broken.rpf"]);
}

#[test]
fn the_progress_reports_each_archive_with_totals() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    let mut seen: Vec<Progress> = Vec::new();
    index.update(&s.game(), None, &AtomicBool::new(false), &mut |p| seen.push(p.clone())).unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|p| p.archives_total == 2 && p.bytes_total > 0));
    assert_eq!(seen.iter().map(|p| p.archives_done).collect::<Vec<_>>(), [1, 2]);
    assert!(seen[1].entries >= seen[0].entries);
    let mut names: Vec<&str> = seen.iter().map(|p| p.current.as_str()).collect();
    names.sort();
    assert_eq!(names, ["common.rpf", "update.rpf"]);
    assert!(seen[1].bytes_done <= seen[1].bytes_total);
}

#[test]
fn an_update_that_is_cancelled_before_it_starts_reads_nothing() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    let cancel = AtomicBool::new(true);
    let stats = index.update(&s.game(), None, &cancel, &mut |_| {}).unwrap();
    assert!(stats.cancelled);
    assert_eq!((stats.archives_indexed, stats.entries_added), (0, 0));
    assert!(!index.is_complete().unwrap(), "a cancelled update is not complete");
    assert_eq!(index.stats().unwrap().archives, 0);
    cancel.store(false, Ordering::SeqCst);
    let stats = index.update(&s.game(), None, &cancel, &mut |_| {}).unwrap();
    assert!(!stats.cancelled);
    assert_eq!(stats.archives_indexed, 2);
    assert!(index.is_complete().unwrap());
}

#[test]
fn cancelling_with_nothing_to_read_is_not_reported_as_cancelled() {
    let s = Scratch::new();
    s.write("only-loose.txt", b"x");
    let mut index = s.open();
    let stats = index.update(&s.game(), None, &AtomicBool::new(true), &mut |_| {}).unwrap();
    assert!(!stats.cancelled);
    assert!(index.is_complete().unwrap());
}

#[test]
fn an_empty_game_folder_gives_an_empty_complete_index() {
    let s = Scratch::new();
    let mut index = s.open();
    let stats = update(&mut index, &s.game());
    assert_eq!((stats.archives_indexed, stats.entries_added), (0, 0));
    assert!(index.is_complete().unwrap());
    assert_eq!(index.stats().unwrap().entries, 0);
}

#[test]
fn a_missing_game_folder_is_treated_as_empty() {
    let s = Scratch::new();
    let mut index = s.open();
    let stats = update(&mut index, &s.game().join("not-there"));
    assert_eq!(stats.entries_added, 0);
}

#[test]
fn changed_at_stays_while_nothing_changes_and_moves_with_the_archives() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    assert_eq!(index.changed_at().unwrap(), None);
    update(&mut index, &s.game());
    let first = index.changed_at().unwrap();
    assert!(first.is_some());
    assert_eq!(first, index.stats().unwrap().updated_at);
    update(&mut index, &s.game());
    assert_eq!(index.changed_at().unwrap(), first);
}

#[test]
fn an_index_of_another_schema_version_is_rebuilt() {
    let s = Scratch::new();
    sample_game(&s);
    let mut index = s.open();
    update(&mut index, &s.game());
    let path = index.path().to_path_buf();
    drop(index);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE meta SET value = '1' WHERE key = 'schema'", []).unwrap();
    drop(conn);
    let index = Index::open(&path).unwrap();
    assert_eq!(index.stats().unwrap().entries, 0);
    assert!(!index.is_complete().unwrap());
}

#[test]
fn the_index_file_is_created_with_its_folders() {
    let s = Scratch::new();
    let index = s.open();
    assert_eq!(index.path(), s.index_path());
    assert!(s.index_path().is_file());
}

#[test]
fn opening_a_folder_as_an_index_is_an_error() {
    let s = Scratch::new();
    assert!(Index::open(&s.game()).is_err());
}

#[test]
fn opening_below_a_file_is_an_io_error() {
    let s = Scratch::new();
    let blocker = s.write("blocker", b"x");
    let err = Index::open(&blocker.join("index.sqlite")).err().unwrap();
    assert!(matches!(err, rage_index::IndexError::Io(_)), "{err}");
    assert!(err.to_string().starts_with("I/O error"));
}

#[test]
fn files_are_listed_by_extension_with_lowercase_names() {
    let s = Scratch::new();
    s.write("A.rpf", &rpf7(&[("Data/Vehicles.META", b"<a/>"), ("b.txt", b"b")]));
    s.write("loose/Two.Meta", b"<b/>");
    let mut index = s.open();
    update(&mut index, &s.game());
    let mut found = index.files_with_extensions(&[".meta"]).unwrap();
    found.sort();
    assert_eq!(
        found,
        [
            ("two.meta".to_owned(), "loose/Two.Meta".to_owned()),
            ("vehicles.meta".to_owned(), "A.rpf/Data/Vehicles.META".to_owned())
        ]
    );
    assert!(index.files_with_extensions(&[".nothing"]).unwrap().is_empty());
    assert!(index.files_with_extensions(&[]).unwrap().is_empty());
}

#[test]
fn known_names_hold_file_stems_and_dictionary_words() {
    let s = Scratch::new();
    s.write(
        "x.rpf",
        &rpf7(&[("models/adder.bin", &[1]), ("data/h.meta", b"<Item>WEAPON_PISTOL</Item>"), ("noext", &[2])]),
    );
    let mut index = s.open();
    update(&mut index, &s.game());
    let names = index.known_names().unwrap();
    for expected in ["adder", "noext", "h", "WEAPON_PISTOL", "Item", "x"] {
        assert!(names.contains(&expected.to_owned()), "{expected} missing from {names:?}");
    }
}

#[test]
fn the_text_of_string_tables_is_searchable_by_label_hash() {
    let s = Scratch::new();
    s.write("text.rpf", &rpf7(&[("global.gxt2", &gxt2(&[(0xB779_A091, "Adder sports car"), (7, "Hello")]))]));
    let mut index = s.open();
    update(&mut index, &s.game());
    assert_eq!(vpaths(&index, "sports car"), ["text.rpf/global.gxt2"]);
    assert_eq!(vpaths(&index, "0xB779A091"), ["text.rpf/global.gxt2"]);
}
