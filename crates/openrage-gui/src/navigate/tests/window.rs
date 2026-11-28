use slint::Model;

use super::super::*;
use crate::util::test_support::*;

fn rows(ui: &AppWindow) -> Vec<String> {
    let files = ui.get_files();
    (0..files.row_count()).map(|i| files.row_data(i).unwrap().name.to_string()).collect()
}

fn started(scratch: &Scratch) -> AppWindow {
    install_app(Some(&game_path(scratch)));
    let ui = headless();
    rebuild_tree(&ui);
    ui
}

fn sample_items() -> Vec<Item> {
    let sized = |name: &str, kind, size| Item { size, ..item(name, kind) };
    vec![
        sized("b.txt", ItemKind::File, 5),
        sized("A.ydr", ItemKind::Resource, 9),
        sized("zdir", ItemKind::Dir, 0),
        sized("Arc.rpf", ItemKind::Archive, 0),
    ]
}

#[test]
fn the_address_bar_shows_the_path_and_its_breadcrumbs() {
    install_app(None);
    let ui = headless();
    ui.set_address_editing(true);
    set_location(&ui, "a.rpf/data");
    assert_eq!(ui.get_address(), "a.rpf/data");
    assert!(!ui.get_address_editing());
    let crumbs = ui.get_crumbs();
    let paths: Vec<_> = (0..crumbs.row_count()).map(|i| crumbs.row_data(i).unwrap().path.to_string()).collect();
    assert_eq!(paths, ["", "a.rpf", "a.rpf/data"]);
}

#[test]
fn the_info_panel_shows_title_path_rows_and_icon() {
    install_app(None);
    let ui = headless();
    let meta: Meta = vec![kv("Type", "Folder"), note("Hint")];
    set_info(&ui, "Title", "a/b", &meta, ("folder", badges::NEUTRAL));
    assert_eq!(
        (ui.get_info_title(), ui.get_info_path(), ui.get_info_icon()),
        ("Title".into(), "a/b".into(), "folder".into())
    );
    assert_eq!(ui.get_info_tint(), badges::NEUTRAL);
    let rows = ui.get_info_rows();
    assert_eq!(rows.row_count(), 2);
    assert_eq!((rows.row_data(0).unwrap().key, rows.row_data(0).unwrap().value), ("Type".into(), "Folder".into()));
    assert_eq!((rows.row_data(1).unwrap().key, rows.row_data(1).unwrap().value), ("".into(), "Hint".into()));
}

#[test]
fn a_listing_fills_the_file_list_sorted_with_containers_first() {
    install_app(None);
    let ui = headless();
    show_items("x", Location::Disk(PathBuf::new()), sample_items());
    refresh_files(&ui, None);
    assert_eq!(rows(&ui), ["Arc.rpf", "zdir", "A.ydr", "b.txt"]);
    assert_eq!(ui.get_total_count(), 4);
    assert_eq!(ui.get_file_selected(), -1);
    assert!(!ui.get_can_extract() && !ui.get_texture_mode() && !ui.get_archive_mode() && !ui.get_history_mode());
    assert_eq!(with_app(|a| a.visible.clone()), [3, 2, 1, 0]);
}

#[test]
fn the_filter_keeps_the_names_that_contain_it_ignoring_case() {
    install_app(None);
    let ui = headless();
    show_items("x", Location::Disk(PathBuf::new()), sample_items());
    with_app(|a| a.filter = "RP".into());
    refresh_files(&ui, None);
    assert_eq!(rows(&ui), ["Arc.rpf"]);
    assert_eq!(ui.get_total_count(), 4, "the total counts the unfiltered items");
    with_app(|a| a.filter = "nothing".into());
    refresh_files(&ui, None);
    assert!(rows(&ui).is_empty());
}

#[test]
fn the_sort_column_and_direction_reach_the_window() {
    install_app(None);
    let ui = headless();
    show_items("x", Location::Disk(PathBuf::new()), sample_items());
    with_app(|a| {
        a.sort_column = 2;
        a.sort_descending = true;
    });
    refresh_files(&ui, None);
    assert_eq!(rows(&ui), ["zdir", "Arc.rpf", "A.ydr", "b.txt"]);
    assert_eq!((ui.get_sort_column(), ui.get_sort_descending()), (2, true));
}

#[test]
fn search_results_and_history_keep_their_relevance_order() {
    install_app(None);
    let ui = headless();
    let location = Location::Search { query: "x".into(), summary: String::new() };
    show_items("?x", location, sample_items());
    refresh_files(&ui, None);
    assert_eq!(rows(&ui), ["b.txt", "A.ydr", "zdir", "Arc.rpf"]);
    show_items("!history", Location::History, sample_items());
    refresh_files(&ui, None);
    assert!(ui.get_history_mode());
    assert_eq!(rows(&ui)[0], "b.txt");
}

#[test]
fn leaving_the_history_clears_its_group() {
    install_app(None);
    let ui = headless();
    ui.set_history_group("pack".into());
    show_items("x", Location::Disk(PathBuf::new()), sample_items());
    refresh_files(&ui, None);
    assert_eq!(ui.get_history_group(), "");
}

#[test]
fn without_a_listing_the_file_list_is_empty() {
    install_app(None);
    let ui = headless();
    refresh_files(&ui, None);
    assert!(rows(&ui).is_empty());
    assert_eq!(ui.get_total_count(), 0);
}

#[test]
fn a_selected_item_can_be_extracted_and_its_row_is_found_through_the_filter() {
    install_app(None);
    let ui = headless();
    show_items("x", Location::Disk(PathBuf::new()), sample_items());
    with_app(|a| a.selected = Some(0));
    refresh_files(&ui, None);
    assert!(ui.get_can_extract());
    assert_eq!(ui.get_file_selected(), 3);
}

#[test]
fn the_tree_rows_carry_name_path_depth_and_icon() {
    let s = game_folder();
    let ui = started(&s);
    let tree = ui.get_tree();
    assert_eq!(tree.row_count(), 2);
    let archive = tree.row_data(1).unwrap();
    assert_eq!(
        (archive.name.as_str(), archive.path.as_str(), archive.depth, archive.icon.as_str()),
        ("common.rpf", "common.rpf", 0, "archive")
    );
    assert!(archive.expandable && !archive.expanded);
    assert_eq!(tree.row_data(0).unwrap().icon, "folder");
    assert_eq!(ui.get_tree_selected(), -1);
}

#[test]
fn an_explicit_tree_selection_is_kept() {
    let s = game_folder();
    let ui = started(&s);
    refresh_tree(&ui, Some(1));
    assert_eq!(ui.get_tree_selected(), 1);
}

#[test]
fn the_tree_highlights_the_node_of_the_open_folder_ignoring_case() {
    let s = game_folder();
    let ui = started(&s);
    show_items("COMMON.RPF", Location::Disk(PathBuf::new()), Vec::new());
    refresh_tree(&ui, None);
    assert_eq!(ui.get_tree_selected(), 1);
}

#[test]
fn opening_an_archive_folder_shows_it() {
    let s = game_folder();
    let ui = started(&s);
    navigate_now(&ui, "common.rpf/data", true);
    assert_eq!(rows(&ui), ["config.xml", "hello.txt"]);
    assert_eq!(
        (ui.get_address(), ui.get_location_title(), ui.get_status()),
        ("common.rpf/data".into(), "data".into(), "".into())
    );
    assert!(ui.get_archive_mode() && ui.get_can_up() && !ui.get_can_back());
    assert!(!ui.get_search_mode());
    assert_eq!(ui.get_total_count(), 2);
    let expanded: Vec<_> =
        (0..ui.get_tree().row_count()).map(|i| ui.get_tree().row_data(i).unwrap().path.to_string()).collect();
    assert!(expanded.contains(&"common.rpf/data".to_owned()), "{expanded:?}");
}

#[test]
fn navigating_records_history_unless_told_not_to() {
    let s = game_folder();
    let ui = started(&s);
    navigate_now(&ui, "", true);
    navigate_now(&ui, "common.rpf", true);
    assert!(ui.get_can_back() && !ui.get_can_forward());
    navigate_now(&ui, "", false);
    assert!(ui.get_can_back() && !ui.get_can_forward(), "going there again without recording adds nothing");
    assert!(!ui.get_can_up(), "the game folder has no parent");
    assert_eq!(ui.get_location_title(), "Game");
}

#[test]
fn a_new_folder_clears_the_filter_and_the_selection() {
    let s = game_folder();
    let ui = started(&s);
    with_app(|a| {
        a.filter = "x".into();
        a.selected = Some(0);
    });
    ui.set_filter("x".into());
    navigate_now(&ui, "common.rpf", true);
    assert_eq!(ui.get_filter(), "");
    assert_eq!(with_app(|a| (a.filter.clone(), a.selected)), (String::new(), None));
}

#[test]
fn a_path_that_cannot_be_listed_shows_the_error_and_keeps_the_folder() {
    let s = game_folder();
    let ui = started(&s);
    navigate_now(&ui, "common.rpf", true);
    navigate_now(&ui, "no/such/place", true);
    assert_eq!(ui.get_status(), ui.get_status_error());
    assert!(ui.get_status().contains("no/such/place"), "{}", ui.get_status());
    assert_eq!(with_app(|a| a.listing.as_ref().map(|l| l.vpath.clone())).as_deref(), Some("common.rpf"));
}

#[test]
fn navigating_without_a_game_does_nothing() {
    install_app(None);
    let ui = headless();
    navigate_now(&ui, "common.rpf", true);
    assert!(with_app(|a| a.listing.is_none()));
    assert_eq!(ui.get_status(), "");
}

#[test]
fn a_game_without_a_mods_folder_says_so_instead_of_listing_changes() {
    let s = Scratch::new("nomods");
    s.write("game/readme.txt", b"x");
    install_app(Some(&game_path(&s)));
    let ui = headless();
    assert!(navigate_special(&ui, "!mods", true));
    assert_eq!(ui.get_status(), "This game has no mods folder.");
    assert!(with_app(|a| a.listing.is_none()));
}

#[test]
fn ordinary_paths_are_not_special() {
    install_app(None);
    let ui = headless();
    assert!(!navigate_special(&ui, "common.rpf", true));
    assert!(!navigate_special(&ui, "", true));
    assert!(!navigate_special(&ui, "!other", true));
}

#[test]
fn the_history_page_lists_the_journal_of_the_game() {
    let s = game_folder();
    let ui = started(&s);
    assert!(navigate_special(&ui, " !history ", true));
    assert_eq!(ui.get_address(), "!history");
    assert!(ui.get_search_mode() && ui.get_history_mode());
    assert_eq!(ui.get_search_summary(), "0 recorded changes");
    assert_eq!(ui.get_info_title(), "History");
    assert!(with_app(|a| matches!(a.listing.as_ref().map(|l| &l.location), Some(Location::History))));
    assert!(!ui.get_can_up());
}

#[test]
fn nothing_is_open_yet_so_no_navigation_is_possible() {
    install_app(None);
    let ui = headless();
    update_nav_buttons(&ui);
    assert!(!ui.get_can_back() && !ui.get_can_forward() && !ui.get_can_up());
}
