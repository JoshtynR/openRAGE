use slint::Model;

use super::*;
use crate::util::test_support::*;

fn hit(name: &str, vpath: &str, kind: EntryTag, reason: HitReason) -> rage_index::Hit {
    rage_index::Hit { vpath: vpath.into(), name: name.into(), kind, size: 10, reason }
}

fn results(hits: Vec<rage_index::Hit>) -> rage_index::SearchResults {
    rage_index::SearchResults { query_hash: 0xB779_A091, hits, ..Default::default() }
}

fn status_rows(ui: &AppWindow) -> Vec<String> {
    let files = ui.get_files();
    (0..files.row_count()).map(|i| files.row_data(i).unwrap().name.to_string()).collect()
}

fn summary(ui: &AppWindow) -> String {
    ui.get_search_summary().to_string()
}

#[test]
fn hits_become_items_with_their_reason_kind_and_path() {
    install_app(None);
    let ui = headless();
    let hits = vec![
        hit("a.ydr", "x.rpf/a.ydr", EntryTag::Resource, HitReason::Name),
        hit("b", "x.rpf/b", EntryTag::Dir, HitReason::NameHash),
        hit("c.rpf", "c.rpf", EntryTag::Archive, HitReason::Content),
        hit("d.txt", "x.rpf/d.txt", EntryTag::File, HitReason::Name),
    ];
    show_search_results(&ui, "adder".into(), results(hits), true, 12, true);
    let view = with_app(|a| {
        a.listing
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|i| (i.kind, i.info.clone(), i.vpath.clone().unwrap()))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        view,
        [
            (ItemKind::Resource, "name".to_owned(), "x.rpf/a.ydr".to_owned()),
            (ItemKind::Dir, "hash".to_owned(), "x.rpf/b".to_owned()),
            (ItemKind::Archive, "text".to_owned(), "c.rpf".to_owned()),
            (ItemKind::File, "name".to_owned(), "x.rpf/d.txt".to_owned()),
        ]
    );
    assert_eq!(status_rows(&ui), ["a.ydr", "b", "c.rpf", "d.txt"]);
}

#[test]
fn a_name_search_summary_shows_the_joaat_of_the_query() {
    install_app(None);
    let ui = headless();
    show_search_results(
        &ui,
        "adder".into(),
        results(vec![hit("a", "a", EntryTag::File, HitReason::Name)]),
        true,
        7,
        true,
    );
    assert_eq!(summary(&ui), "\"adder\" · joaat 0xB779A091 (-1216765807) · 1 hits in 7 ms");
}

#[test]
fn a_hash_search_summary_lists_the_names_that_hash_to_it() {
    install_app(None);
    let ui = headless();
    let mut r = results(Vec::new());
    r.hash = Some(0xB779_A091);
    r.dictionary = vec!["adder".into(), "Adder".into()];
    show_search_results(&ui, "0xB779A091".into(), r, true, 3, true);
    assert_eq!(summary(&ui), "Hash 0xB779A091 (3078201489 / -1216765807) = \"adder\", \"Adder\" · 0 hits in 3 ms");
    let mut r = results(Vec::new());
    r.hash = Some(1);
    show_search_results(&ui, "1".into(), r, true, 0, true);
    assert_eq!(summary(&ui), "Hash 0x00000001 (1 / 1) = no known name · 0 hits in 0 ms");
}

#[test]
fn a_limited_or_incomplete_search_says_so() {
    install_app(None);
    let ui = headless();
    let mut r = results(Vec::new());
    r.limited = true;
    show_search_results(&ui, "q".into(), r, false, 1, true);
    assert_eq!(
        summary(&ui),
        "\"q\" · joaat 0xB779A091 (-1216765807) · 0 hits (first 1000) in 1 ms · the index is still being built, there may be more"
    );
}

#[test]
fn showing_results_opens_the_search_page() {
    install_app(None);
    let ui = headless();
    ui.set_filter("old".into());
    ui.set_tree_selected(3);
    ui.set_status("Searching…".into());
    show_search_results(
        &ui,
        "adder".into(),
        results(vec![hit("a", "a", EntryTag::File, HitReason::Name)]),
        true,
        1,
        true,
    );
    assert_eq!((ui.get_address(), ui.get_filter(), ui.get_status()), ("?adder".into(), "".into(), "".into()));
    assert!(ui.get_search_mode() && ui.get_show_language());
    assert_eq!(ui.get_tree_selected(), -1);
    assert_eq!(ui.get_info_title(), "Search: adder");
    assert_eq!(ui.get_info_rows().row_count(), 1);
    assert!(with_app(
        |a| matches!(&a.listing.as_ref().unwrap().location, Location::Search { query, .. } if query == "adder")
    ));
}

#[test]
fn a_search_is_recorded_in_the_history_only_when_asked() {
    install_app(None);
    let ui = headless();
    show_search_results(&ui, "a".into(), results(Vec::new()), true, 1, true);
    show_search_results(&ui, "b".into(), results(Vec::new()), true, 1, false);
    assert!(!ui.get_can_back(), "only the first was recorded");
    show_search_results(&ui, "c".into(), results(Vec::new()), true, 1, true);
    assert!(ui.get_can_back());
    assert_eq!(with_app(|a| a.history.back()).as_deref(), Some("?a"));
}

fn change(vpath: &str, kind: ChangeKind, is_dir: bool, size: u64) -> rage_mods::Change {
    rage_mods::Change { vpath: vpath.into(), kind, is_dir, size }
}

fn show(changes: Vec<rage_mods::Change>, scratch: &Scratch) -> AppWindow {
    install_app(Some(&game_path(scratch)));
    let ui = headless();
    show_changes(&ui, changes, 5, true);
    ui
}

#[test]
fn changes_become_items_with_their_marks_and_kinds() {
    let s = game_folder();
    s.write("game/mods/one.bin", b"1");
    s.write("game/mods/two.bin", b"2");
    let changes = vec![
        change("x64a.rpf/data/new.xml", ChangeKind::Added, false, 4),
        change("x64a.rpf/gone", ChangeKind::Removed, true, 0),
        change("x64a.rpf/data/edit.xml", ChangeKind::Modified, false, 8),
        change("dlc.rpf", ChangeKind::ReplacedFile, false, 100),
        change("one.bin", ChangeKind::NewFile, false, 1),
        change("two.bin", ChangeKind::IdenticalCopy, false, 1),
    ];
    let ui = show(changes, &s);
    let view = with_app(|a| {
        a.listing
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|i| (i.name.clone(), i.kind, i.mark, i.info.clone()))
            .collect::<Vec<_>>()
    });
    let expected = [
        ("new.xml", ItemKind::File, Mark::Added, "added"),
        ("gone", ItemKind::Dir, Mark::Removed, "removed"),
        ("edit.xml", ItemKind::File, Mark::Changed, "modified"),
        ("dlc.rpf", ItemKind::Archive, Mark::Replaced, "replaced"),
        ("one.bin", ItemKind::File, Mark::New, "new file"),
        ("two.bin", ItemKind::File, Mark::Replaced, "identical copy"),
    ];
    for (got, want) in view.iter().zip(expected) {
        assert_eq!((got.0.as_str(), got.1, got.2, got.3.as_str()), (want.0, want.1, Some(want.2), want.3));
    }
    assert_eq!(view.len(), expected.len());
    assert_eq!(ui.get_address(), "!mods");
}

#[test]
fn the_summary_counts_changes_files_and_copies() {
    let s = game_folder();
    s.write("game/mods/one.bin", b"1");
    s.write("game/mods/two.bin", b"2");
    let changes =
        vec![change("a.rpf/x", ChangeKind::Added, false, 1), change("two.bin", ChangeKind::IdenticalCopy, false, 1)];
    let ui = show(changes, &s);
    assert_eq!(
        summary(&ui),
        "2 changes from 2 files in the mods folder · 5 ms · 1 unchanged copy of game files (can be deleted)"
    );
    let ui = show(
        vec![change("a", ChangeKind::IdenticalCopy, false, 1), change("b", ChangeKind::IdenticalCopy, false, 1)],
        &s,
    );
    assert!(summary(&ui).ends_with("· 2 unchanged copies of game files (can be deleted)"), "{}", summary(&ui));
}

#[test]
fn a_change_made_in_the_game_files_is_marked_by_a_bang() {
    let s = game_folder();
    let ui = show(
        vec![change("!pc/data/a.dat", ChangeKind::Modified, false, 3), change("b.bin", ChangeKind::NewFile, false, 1)],
        &s,
    );
    let view = with_app(|a| {
        a.listing.as_ref().unwrap().items.iter().map(|i| (i.vpath.clone().unwrap(), i.info.clone())).collect::<Vec<_>>()
    });
    assert_eq!(
        view,
        [("pc/data/a.dat".to_owned(), "in the game".to_owned()), ("b.bin".to_owned(), "new file".to_owned())]
    );
    assert_eq!(summary(&ui), "1 changes from 0 files in the mods folder · 5 ms · 1 in the game files");
}

#[test]
fn the_changes_page_is_a_search_page_without_languages() {
    let s = game_folder();
    let ui = show(Vec::new(), &s);
    assert!(ui.get_search_mode() && !ui.get_show_language());
    assert_eq!(ui.get_info_title(), "Mod changes");
    assert_eq!(ui.get_tree_selected(), -1);
    assert_eq!(summary(&ui), "0 changes from 0 files in the mods folder · 5 ms");
}

fn diff_removed(name: &str, is_dir: bool, is_archive: bool) -> rage_mods::RemovedEntry {
    rage_mods::RemovedEntry { name: name.into(), is_dir, is_archive, size: 9 }
}

fn open_folder_with(scratch: &Scratch) -> AppWindow {
    install_app(Some(&game_path(scratch)));
    let ui = headless();
    open_listing(&game_path(scratch), "common.rpf/data");
    refresh_files(&ui, None);
    ui
}

#[test]
fn a_folder_diff_marks_added_and_changed_items_and_lists_removed_ones() {
    let s = game_folder();
    let ui = open_folder_with(&s);
    let mut diff = rage_mods::FolderDiff::default();
    diff.marks.insert("hello.txt".into(), rage_mods::Mark::Added);
    diff.marks.insert("config.xml".into(), rage_mods::Mark::Changed);
    diff.removed = vec![
        diff_removed("old.rpf", false, true),
        diff_removed("olddir", true, false),
        diff_removed("old.txt", false, false),
    ];
    apply_folder_diff(&ui, "common.rpf/data", Some(diff));
    let view = with_app(|a| {
        a.listing.as_ref().unwrap().items.iter().map(|i| (i.name.clone(), i.kind, i.mark)).collect::<Vec<_>>()
    });
    let find = |n: &str| view.iter().find(|v| v.0 == n).cloned().unwrap();
    assert_eq!(find("hello.txt").2, Some(Mark::Added));
    assert_eq!(find("config.xml").2, Some(Mark::Changed));
    assert_eq!((find("old.rpf").1, find("old.rpf").2), (ItemKind::Archive, Some(Mark::Removed)));
    assert_eq!((find("olddir").1, find("olddir").2), (ItemKind::Dir, Some(Mark::Removed)));
    assert_eq!((find("old.txt").1, find("old.txt").2), (ItemKind::File, Some(Mark::Removed)));
    assert_eq!(ui.get_total_count(), 5);
    assert_eq!(status_rows(&ui).len(), 5);
}

#[test]
fn without_a_diff_the_whole_folder_is_new() {
    let s = game_folder();
    let ui = open_folder_with(&s);
    apply_folder_diff(&ui, "common.rpf/data", None);
    assert!(with_app(|a| a.listing.as_ref().unwrap().items.iter().all(|i| i.mark == Some(Mark::New))));
}

#[test]
fn a_diff_for_another_folder_is_ignored() {
    let s = game_folder();
    let ui = open_folder_with(&s);
    apply_folder_diff(&ui, "common.rpf/textures", None);
    assert!(with_app(|a| a.listing.as_ref().unwrap().items.iter().all(|i| i.mark.is_none())));
}

#[test]
fn a_diff_keeps_the_selected_item_selected() {
    let s = game_folder();
    let ui = open_folder_with(&s);
    let selected = index_of("hello.txt");
    with_app(|a| a.selected = Some(selected));
    let diff = rage_mods::FolderDiff { removed: vec![diff_removed("aaa.txt", false, false)], ..Default::default() };
    apply_folder_diff(&ui, "common.rpf/data", Some(diff));
    let row = ui.get_file_selected();
    assert!(row >= 0);
    assert_eq!(ui.get_files().row_data(row as usize).unwrap().name, "hello.txt");
}

#[test]
fn the_folder_diff_does_nothing_for_listings_that_are_not_modded_archives() {
    let s = game_folder();
    install_app(Some(&game_path(&s)));
    let ui = headless();
    start_folder_diff(&ui);
    open_listing(&game_path(&s), "common.rpf");
    start_folder_diff(&ui);
    assert_eq!(with_app(|a| a.diff_generation.load(Ordering::SeqCst)), 0);
}

#[test]
fn an_index_run_is_claimed_once_per_game() {
    let s = game_folder();
    install_app(Some(&game_path(&s)));
    let first = with_app(claim_index_run).expect("claimed");
    assert_eq!(first.0, game_path(&s));
    assert!(!first.2.load(Ordering::Relaxed));
    assert!(with_app(claim_index_run).is_none(), "the game is being indexed already");
}

#[test]
fn opening_another_game_cancels_the_run_of_the_first() {
    let (a, b) = (game_folder(), game_folder());
    install_app(Some(&game_path(&a)));
    let first = with_app(claim_index_run).expect("claimed");
    with_app(|app| app.game_dir = Some(game_path(&b)));
    let second = with_app(claim_index_run).expect("claimed");
    assert!(first.2.load(Ordering::Relaxed));
    assert!(!second.2.load(Ordering::Relaxed));
    assert_eq!(second.0, game_path(&b));
}

#[test]
fn no_index_run_without_a_game() {
    install_app(None);
    assert!(with_app(claim_index_run).is_none());
}

#[test]
fn stopping_the_index_flags_the_run_and_updates_the_status() {
    let s = game_folder();
    install_app(Some(&game_path(&s)));
    let ui = headless();
    stop_index_update(&ui);
    assert_eq!(ui.get_index_status(), "");
    let (_, _, cancel) = with_app(claim_index_run).expect("claimed");
    ui.set_index_running(true);
    stop_index_update(&ui);
    assert!(cancel.load(Ordering::Relaxed));
    assert_eq!(ui.get_index_status(), "Index: stopping…");
    assert!(!ui.get_index_running());
}

#[test]
fn index_progress_reads_as_percent_archives_and_entries() {
    let seen = std::cell::RefCell::new(Vec::new());
    let status = |text: String, part: f32| seen.borrow_mut().push((text, part));
    let progress = rage_index::Progress {
        archives_done: 3,
        archives_total: 12,
        entries: 4500,
        bytes_done: 250,
        bytes_total: 1000,
        current: String::new(),
    };
    report_index_progress(&progress, &status);
    let empty = rage_index::Progress { bytes_total: 0, bytes_done: 0, ..progress };
    report_index_progress(&empty, &status);
    let seen = seen.into_inner();
    assert_eq!(seen[0], ("Indexing: 25 % · 3 of 12 archives · 4500 entries".to_owned(), 0.25));
    assert_eq!(seen[1].1, 0.0);
}

#[test]
fn changes_need_a_mods_folder() {
    let s = Scratch::new("changes");
    s.write("game/readme.txt", b"x");
    install_app(Some(&game_path(&s)));
    let ui = headless();
    start_changes(&ui, true);
    assert_eq!(ui.get_status(), "This game has no mods folder.");
}

#[test]
fn changes_without_a_game_do_nothing() {
    install_app(None);
    let ui = headless();
    start_changes(&ui, true);
    assert_eq!(ui.get_status(), "");
}
