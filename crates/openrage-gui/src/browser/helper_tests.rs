use super::*;
use crate::util::test_support::item;

fn named(name: &str, kind: ItemKind, size: u64, info: &str) -> Item {
    Item { size, info: info.into(), ..item(name, kind) }
}

fn order(items: &[Item], column: i32, descending: bool) -> Vec<&str> {
    sort_order(items, column, descending, |i| i.name.rsplit('.').next().unwrap_or_default().to_owned())
        .into_iter()
        .map(|i| items[i].name.as_str())
        .collect()
}

fn mixed() -> Vec<Item> {
    vec![
        named("b.txt", ItemKind::File, 5, "z"),
        named("A.ydr", ItemKind::Resource, 9, "a"),
        named("zdir", ItemKind::Dir, 0, ""),
        named("Arc.rpf", ItemKind::Archive, 0, ""),
    ]
}

#[test]
fn only_folders_and_archives_are_containers() {
    assert!(ItemKind::Dir.is_container());
    assert!(ItemKind::Archive.is_container());
    for kind in [ItemKind::File, ItemKind::Resource, ItemKind::Texture, ItemKind::Sound, ItemKind::Ped] {
        assert!(!kind.is_container(), "{kind:?}");
    }
}

#[test]
fn marks_have_short_labels() {
    let labels: Vec<_> = [Mark::Replaced, Mark::New, Mark::ContainsMods, Mark::Added, Mark::Changed, Mark::Removed]
        .into_iter()
        .map(Mark::label)
        .collect();
    assert_eq!(labels, ["mod", "new", "has mods", "added", "changed", "removed"]);
}

#[test]
fn file_kinds_are_told_by_extension_ignoring_case() {
    assert!(is_video("intro.BK2") && is_video("a.bik") && !is_video("a.bik.txt"));
    assert!(is_audio("sounds.AWC") && !is_audio("sounds.awc.bak"));
    for name in ["a.ytd", "a.YPT", "a.wtd", "a.#td"] {
        assert!(is_texture_dict(name), "{name}");
    }
    assert!(!is_texture_dict("a.ydr"));
    assert!(is_texture_pool("pool.TTPF") && !is_texture_pool("pool.ytd"));
    assert!(is_particles("fx.ypt") && !is_particles("a.ytd"));
}

#[test]
fn a_pool_page_names_its_pool_and_first_texture() {
    assert_eq!(pool_page("x/pool.ttpf/000128-000191"), Some(("x/pool.ttpf", 128)));
    assert_eq!(pool_page("pool.ttpf/000000-000063"), Some(("pool.ttpf", 0)));
}

#[test]
fn something_that_is_not_a_pool_page_is_none() {
    assert_eq!(pool_page("x/pool.ttpf/0128-0191"), None);
    assert_eq!(pool_page("x/pool.ytd/000128-000191"), None);
    assert_eq!(pool_page("x/pool.ttpf/00012a-000191"), None);
    assert_eq!(pool_page("x/pool.ttpf/000128"), None);
    assert_eq!(pool_page("pool.ttpf"), None);
}

#[test]
fn the_textures_of_a_model_are_the_textures_folder_below_it() {
    assert_eq!(model_of_textures("a.rpf/adder.ydr/textures"), Some("a.rpf/adder.ydr"));
    assert_eq!(model_of_textures("a.img/car.wdr/textures"), Some("a.img/car.wdr"));
    assert_eq!(model_of_textures("a.rpf/adder.ydr"), None);
    assert_eq!(model_of_textures("a.rpf/data/textures"), None);
    assert_eq!(model_of_textures("textures"), None);
}

#[test]
fn texture_edits_go_to_the_model_or_the_dictionary() {
    assert_eq!(texture_owner("a.rpf/adder.ydr/textures"), "a.rpf/adder.ydr");
    assert_eq!(texture_owner("a.rpf/props.ytd"), "a.rpf/props.ytd");
}

#[test]
fn only_a_question_mark_starts_a_search() {
    assert_eq!(search_query("?adder"), Some("adder"));
    assert_eq!(search_query("?  adder  "), Some("adder"));
    assert_eq!(search_query("?   "), None);
    assert_eq!(search_query("?"), None);
    assert_eq!(search_query("adder"), None);
    assert_eq!(search_query("!mods"), None);
}

#[test]
fn special_paths_are_not_split_into_segments() {
    assert_eq!(normalize("?a/b\\c  "), "?a/b\\c");
    assert_eq!(normalize("!mods "), "!mods");
    assert_eq!(normalize("a//b\\\\c/"), "a/b/c");
    assert_eq!(normalize(""), "");
    assert_eq!(parent("?query"), None);
    assert_eq!(parent("!history"), None);
    assert_eq!(join("a/b", "c"), "a/b/c");
}

#[test]
fn a_short_path_is_not_shortened_and_a_long_one_keeps_whole_segments() {
    assert_eq!(shorten_front("abc", 3), "abc");
    assert_eq!(shorten_front("aaaa/bbbb/cccc", 10), "…/cccc");
    assert_eq!(shorten_front("aaaa/bbbb/cccc", 14), "aaaa/bbbb/cccc");
    assert_eq!(shorten_front("aaaa/bbbb/cccc", 13), "…/bbbb/cccc");
    assert_eq!(shorten_front("a/verylongsegmentname", 8), "…/verylongsegmentname");
}

#[test]
fn a_dlc_location_drops_the_dlc_rpf_folder_only_before_a_subfolder() {
    assert_eq!(short_location("update/x64/dlcpacks/mpbeach/dlc.rpf", 40), "mpbeach: dlc.rpf");
    assert_eq!(short_location("update/x64/dlcpacks/mpbeach/dlc1.rpf/x64/a.rpf", 40), "mpbeach: x64/a.rpf");
    assert_eq!(short_location("update/update.rpf/dlc_patch/mpx/dlc.rpf/common/data", 40), "mpx: common/data");
}

#[test]
fn seconds_are_minutes_and_tenths() {
    assert_eq!(seconds(0.0), "0:00.0");
    assert_eq!(seconds(2.0), "0:02.0");
    assert_eq!(seconds(59.94), "0:59.9");
    assert_eq!(seconds(83.4), "1:23.4");
    assert_eq!(seconds(600.0), "10:00.0");
}

#[test]
fn sorting_by_name_puts_containers_first_and_ignores_case() {
    assert_eq!(order(&mixed(), 0, false), ["Arc.rpf", "zdir", "A.ydr", "b.txt"]);
}

#[test]
fn descending_order_reverses_each_group_but_keeps_containers_first() {
    assert_eq!(order(&mixed(), 0, true), ["zdir", "Arc.rpf", "b.txt", "A.ydr"]);
}

#[test]
fn sorting_by_size_and_info_and_type() {
    assert_eq!(order(&mixed(), 2, false), ["Arc.rpf", "zdir", "b.txt", "A.ydr"]);
    assert_eq!(order(&mixed(), 2, true), ["zdir", "Arc.rpf", "A.ydr", "b.txt"]);
    assert_eq!(order(&mixed(), 3, false), ["Arc.rpf", "zdir", "A.ydr", "b.txt"]);
    assert_eq!(order(&mixed(), 1, false), ["Arc.rpf", "zdir", "b.txt", "A.ydr"]);
}

#[test]
fn equal_sizes_are_ordered_by_name() {
    let items =
        [named("b", ItemKind::File, 1, ""), named("a", ItemKind::File, 1, ""), named("c", ItemKind::File, 0, "")];
    assert_eq!(order(&items, 2, false), ["c", "a", "b"]);
}

#[test]
fn an_unknown_sort_column_sorts_by_name() {
    assert_eq!(order(&mixed(), 9, false), order(&mixed(), 0, false));
}

#[test]
fn history_ignores_the_current_path_pushed_again() {
    let mut h = History::default();
    h.push("a");
    h.push("a");
    assert!(!h.can_back());
    h.push("b");
    assert_eq!(h.back().as_deref(), Some("a"));
    assert_eq!(h.back(), None);
}

#[test]
fn history_forward_stops_at_the_newest_entry() {
    let mut h = History::default();
    for p in ["", "a", "b"] {
        h.push(p);
    }
    assert!(h.can_back() && !h.can_forward());
    h.back();
    h.back();
    assert!(h.can_forward());
    assert_eq!(h.forward().as_deref(), Some("a"));
    assert_eq!(h.forward().as_deref(), Some("b"));
    assert_eq!(h.forward(), None);
}

#[test]
fn an_empty_history_goes_nowhere() {
    let mut h = History::default();
    assert!(!h.can_back() && !h.can_forward());
    assert_eq!((h.back(), h.forward()), (None, None));
}

fn entry(name: &str, kind: ItemKind) -> Item {
    item(name, kind)
}

#[test]
fn mod_items_replace_mark_and_add() {
    let mut l = Listing {
        vpath: String::new(),
        origin: Origin::Base,
        location: Location::History,
        items: vec![
            entry("Keep.txt", ItemKind::File),
            Item { size: 1, ..entry("swap.bin", ItemKind::File) },
            entry("folder", ItemKind::Dir),
        ],
    };
    let mods = vec![
        Item { size: 7, ..entry("SWAP.BIN", ItemKind::File) },
        entry("FOLDER", ItemKind::Dir),
        Item { size: 4, ..entry("fresh.bin", ItemKind::File) },
    ];
    apply_mod_items(&mut l, mods);
    let view: Vec<_> = l.items.iter().map(|i| (i.name.as_str(), i.size, i.mark)).collect();
    assert_eq!(
        view,
        [
            ("Keep.txt", 0, None),
            ("swap.bin", 7, Some(Mark::Replaced)),
            ("folder", 0, Some(Mark::ContainsMods)),
            ("fresh.bin", 4, Some(Mark::New)),
        ]
    );
}
