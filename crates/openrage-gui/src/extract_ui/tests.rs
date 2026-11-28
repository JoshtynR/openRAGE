use super::*;
use crate::util::test_support::*;

fn open(scratch: &Scratch, vpath: &str, selected: Option<&str>) {
    install_app(Some(&game_path(scratch)));
    open_listing(&game_path(scratch), vpath);
    if let Some(name) = selected {
        let i = index_of(name);
        with_app(|a| a.selected = Some(i));
    }
}

fn target() -> Result<(Arc<Rpf7>, EntryId), String> {
    with_app(archive_target)
}

fn error(result: Result<(Arc<Rpf7>, EntryId), String>) -> String {
    match result {
        Ok((rpf, id)) => panic!("extracts {} / {id}", rpf.name()),
        Err(e) => e,
    }
}

#[test]
fn extracting_with_nothing_open_is_refused() {
    install_app(None);
    assert_eq!(error(target()), "nothing to extract");
}

#[test]
fn the_selected_entry_of_an_archive_is_what_gets_extracted() {
    let s = game_folder();
    open(&s, "common.rpf/data", Some("hello.txt"));
    let (rpf, id) = target().expect("target");
    assert_eq!(rpf.entry(id).name, "hello.txt");
}

#[test]
fn without_a_selection_the_open_archive_folder_is_extracted() {
    let s = game_folder();
    open(&s, "common.rpf/data", None);
    let (rpf, id) = target().expect("target");
    assert_eq!(rpf.entry(id).name, "data");
}

#[test]
fn an_archive_on_disk_is_extracted_whole() {
    let s = game_folder();
    open(&s, "", Some("common.rpf"));
    let (rpf, id) = target().expect("target");
    assert_eq!(id, Rpf7::ROOT);
    assert!(rpf.name().ends_with("common.rpf"));
}

#[test]
fn a_damaged_archive_on_disk_reports_why_it_cannot_be_opened() {
    let s = Scratch::new("badrpf");
    s.write("game/broken.rpf", b"RPF7 but not really");
    open(&s, "", Some("broken.rpf"));
    assert!(!error(target()).is_empty());
}

#[test]
fn a_loose_file_or_folder_on_disk_cannot_be_extracted() {
    let s = game_folder();
    let hint = "Select an archive or something inside an archive to extract.";
    open(&s, "", Some("readme.txt"));
    assert_eq!(error(target()), hint);
    open(&s, "", Some("mods"));
    assert_eq!(error(target()), hint);
    open(&s, "", None);
    assert_eq!(error(target()), hint);
}

fn searched(scratch: &Scratch, vpath: &str, kind: ItemKind, mark: Option<Mark>) {
    install_app(Some(&game_path(scratch)));
    let hit = Item { vpath: Some(vpath.into()), mark, ..item("hit", kind) };
    show_items("?x", Location::Search { query: "x".into(), summary: String::new() }, vec![hit]);
    with_app(|a| a.selected = Some(0));
}

#[test]
fn a_search_hit_in_an_archive_is_resolved_to_its_entry() {
    let s = game_folder();
    searched(&s, "common.rpf/data/hello.txt", ItemKind::File, None);
    let (rpf, id) = target().expect("target");
    assert_eq!(rpf.entry(id).name, "hello.txt");
    searched(&s, "common.rpf/data", ItemKind::Dir, None);
    let (rpf, id) = target().expect("target");
    assert_eq!(rpf.entry(id).name, "data");
}

#[test]
fn a_change_hit_is_resolved_the_same_way() {
    let s = game_folder();
    install_app(Some(&game_path(&s)));
    let hit = Item { vpath: Some("common.rpf/inner.rpf".into()), ..item("inner.rpf", ItemKind::Archive) };
    show_items("!mods", Location::Changes { summary: String::new() }, vec![hit]);
    with_app(|a| a.selected = Some(0));
    assert_eq!(
        target().expect("target").1,
        with_app(|a| resolve_listed(a, &a.listing.as_ref().unwrap().items[0])).unwrap().1
    );
}

#[test]
fn only_archive_contents_can_be_extracted_from_a_hit() {
    let s = game_folder();
    searched(&s, "readme.txt", ItemKind::File, None);
    assert_eq!(error(target()), "Only archive contents can be extracted.");
}

#[test]
fn a_hit_that_no_longer_exists_reports_the_error() {
    let s = game_folder();
    searched(&s, "common.rpf/gone.txt", ItemKind::File, None);
    let message = error(target());
    assert!(message.contains("common.rpf/gone.txt"), "{message}");
}

#[test]
fn a_removed_hit_has_nothing_to_extract() {
    let s = game_folder();
    searched(&s, "common.rpf/data/hello.txt", ItemKind::File, Some(Mark::Removed));
    assert_eq!(error(target()), "Select an archive or something inside an archive to extract.");
}

#[test]
fn a_hit_needs_the_game_folder_to_be_resolved() {
    let s = game_folder();
    searched(&s, "common.rpf/data/hello.txt", ItemKind::File, None);
    with_app(|a| a.game_dir = None);
    assert_eq!(error(target()), "no game directory");
}

#[test]
fn starting_to_extract_without_a_valid_selection_says_what_to_select() {
    let s = game_folder();
    open(&s, "", Some("readme.txt"));
    let ui = headless();
    start_extract(&ui);
    assert_eq!(ui.get_status(), "Select an archive or something inside an archive to extract.");
    assert!(!ui.get_busy());
}

fn summary(files: u64, bytes: u64) -> openrage_app::extract::ExtractSummary {
    openrage_app::extract::ExtractSummary { target: PathBuf::from("out"), files, bytes, ..Default::default() }
}

#[test]
fn a_finished_extraction_reports_files_size_and_target() {
    assert_eq!(
        extract_message(Ok(summary(3, 2048))),
        format!("Extracted 3 files (2.0K) to {}", Path::new("out").display())
    );
}

#[test]
fn failures_are_counted_with_the_first_one() {
    let mut s = summary(1, 10);
    s.failures = vec!["a.bin: bad".into(), "b.bin: worse".into()];
    assert_eq!(
        extract_message(Ok(s)),
        format!("Extracted 1 files (10B) to {} — 2 failures, first: a.bin: bad", Path::new("out").display())
    );
}

#[test]
fn a_cancelled_extraction_says_after_how_many_files() {
    let mut s = summary(7, 10);
    s.cancelled = true;
    assert_eq!(extract_message(Ok(s)), "Cancelled after 7 files.");
}

#[test]
fn a_failed_extraction_shows_the_whole_chain_of_causes() {
    let e = anyhow::anyhow!("disk full").context("writing a.bin");
    assert_eq!(extract_message(Err(e)), "Extraction failed: writing a.bin: disk full");
}
