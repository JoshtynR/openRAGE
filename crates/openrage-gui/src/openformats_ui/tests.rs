use std::sync::Arc;

use rage_rpf::{ArchiveWriter, Rpf7};

use super::*;
use crate::browser::{Item, ItemKind, Listing, Location};
use crate::test_env::{Scratch, main_window};

fn game_with_archive(dir: &Scratch) -> Arc<Rpf7> {
    let mut writer = ArchiveWriter::new();
    writer.add_file("x.ydr", b"not a resource".to_vec()).expect("added");
    writer.add_file("x.ydd", b"not a resource".to_vec()).expect("added");
    writer.add_file("notes.txt", b"text".to_vec()).expect("added");
    let path = dir.write("common.rpf", &writer.build().expect("built"));
    with_app(|a| a.game_dir = Some(dir.path().to_path_buf()));
    Arc::new(Rpf7::open(&path, None).expect("opens"))
}

fn select(rpf: &Arc<Rpf7>, name: &str) {
    let id = rpf.find_child(Rpf7::ROOT, name).expect("entry");
    let item = Item {
        name: name.into(),
        kind: ItemKind::File,
        size: 0,
        info: String::new(),
        entry: Some(id),
        vpath: None,
        mark: None,
        detail: None,
    };
    with_app(|a| {
        a.listing = Some(Listing {
            vpath: "common.rpf".into(),
            origin: rage_mods::Origin::Base,
            location: Location::Archive(Arc::clone(rpf), Rpf7::ROOT),
            items: vec![item],
        });
        a.visible = vec![0];
        a.selected = Some(0);
    });
}

#[test]
fn the_resource_of_a_file_needs_an_open_game() {
    main_window();
    assert_eq!(read_resource("common.rpf/x.ydr").err().map(|e| e.to_string()).as_deref(), Some("no game folder"));
}

#[test]
fn only_files_inside_archives_have_openformats() {
    let dir = Scratch::new("openformats-plain");
    dir.write("loose.ydr", b"x");
    main_window();
    with_app(|a| a.game_dir = Some(dir.path().to_path_buf()));
    let error = read_resource("loose.ydr").err().expect("an error");
    assert_eq!(error.to_string(), "openFormats are for GTA V files inside archives");
}

#[test]
fn a_file_in_an_archive_that_is_no_resource_is_refused() {
    let dir = Scratch::new("openformats-binary");
    let ui = main_window();
    game_with_archive(&dir);
    let error = read_resource("common.rpf/x.ydr").err().expect("an error");
    assert_eq!(error.to_string(), "common.rpf/x.ydr is not a resource");
    export(&ui, "common.rpf/x.ydr".into());
    assert_eq!(ui.get_status(), "Cannot read x.ydr: common.rpf/x.ydr is not a resource");
    assert_eq!(ui.get_status_error(), ui.get_status());
}

#[test]
fn exporting_without_a_game_reports_the_missing_folder() {
    let ui = main_window();
    export(&ui, "common.rpf/x.ydr".into());
    assert_eq!(ui.get_status(), "Cannot read x.ydr: no game folder");
}

#[test]
fn importing_needs_a_selected_archive_entry() {
    let ui = main_window();
    import(&ui);
    assert_eq!(ui.get_status(), "");
}

#[test]
fn importing_is_refused_for_files_without_an_importable_counterpart() {
    let dir = Scratch::new("openformats-import-kind");
    let ui = main_window();
    let rpf = game_with_archive(&dir);
    select(&rpf, "notes.txt");
    import(&ui);
    assert_eq!(ui.get_status(), "openFormats cannot be imported onto notes.txt");
    select(&rpf, "x.ydd");
    import(&ui);
    assert_eq!(ui.get_status(), "openFormats cannot be imported onto x.ydd");
}

#[test]
fn importing_onto_a_file_that_is_no_resource_reports_it_before_asking_for_a_file() {
    let dir = Scratch::new("openformats-import-binary");
    let ui = main_window();
    let rpf = game_with_archive(&dir);
    select(&rpf, "x.ydr");
    import(&ui);
    assert_eq!(ui.get_status(), "Cannot read x.ydr: common.rpf/x.ydr is not a resource");
}
