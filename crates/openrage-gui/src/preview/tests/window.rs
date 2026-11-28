use std::path::PathBuf;

use slint::Model;

use super::support::{item, listing};
use crate::browser::{ItemKind, Location};
use crate::preview::*;
use crate::test_env::main_window;
use crate::with_app;

fn rows(ui: &crate::AppWindow) -> Vec<(String, String)> {
    let model = ui.get_info_rows();
    (0..model.row_count()).filter_map(|i| model.row_data(i)).map(|r| (r.key.to_string(), r.value.to_string())).collect()
}

#[test]
fn loaded_text_replaces_the_preview_and_clears_the_loading_state() {
    let ui = main_window();
    ui.set_preview_loading(true);
    show_loaded_preview(&ui, vec![], vec![], "hello".into(), None);
    assert_eq!(ui.get_preview_text(), "hello");
    assert!(!ui.get_preview_loading());
    assert!(!ui.get_has_image());
}

#[test]
fn loaded_extra_rows_follow_the_rows_of_the_selection() {
    let ui = main_window();
    let info = vec![("Type".to_owned(), "Text".to_owned())];
    let extra = vec![("Format".to_owned(), "x".to_owned())];
    show_loaded_preview(&ui, info.clone(), extra, String::new(), None);
    assert_eq!(rows(&ui), vec![info[0].clone(), ("Format".to_owned(), "x".to_owned())]);
}

#[test]
fn without_extra_rows_the_selection_rows_stay() {
    let ui = main_window();
    set_meta(&ui, &vec![("Type".to_owned(), "Text".to_owned())]);
    show_loaded_preview(&ui, vec![("Other".to_owned(), "x".to_owned())], vec![], String::new(), None);
    assert_eq!(rows(&ui), vec![("Type".to_owned(), "Text".to_owned())]);
}

#[test]
fn a_loaded_image_is_shown_and_does_not_open_the_viewer_unasked() {
    let ui = main_window();
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&[1, 2, 3, 255], 1, 1);
    with_app(|a| a.play_when_ready = true);
    show_loaded_preview(&ui, vec![], vec![], String::new(), Some(buffer));
    assert!(ui.get_has_image());
    assert_eq!(ui.get_preview_image().size().width, 1);
    assert!(!with_app(|a| a.play_when_ready));
    assert!(!with_app(|a| a.pending_viewer));
}

#[test]
fn selecting_a_folder_shows_its_info_and_starts_no_preview() {
    let ui = main_window();
    let mut folder = item("sub", ItemKind::Dir);
    folder.size = 3;
    with_app(|a| {
        a.listing = Some(listing("top", Location::Disk(PathBuf::from("dir")), vec![folder]));
        a.visible = vec![0];
        a.pending_viewer = true;
    });
    ui.set_preview_text("old".into());
    select_row(&ui, 0);
    assert_eq!(ui.get_file_selected(), 0);
    assert_eq!(ui.get_info_title(), "sub");
    assert_eq!(ui.get_info_path(), "top/sub");
    assert_eq!(ui.get_info_icon(), "folder");
    assert_eq!(ui.get_preview_text(), "");
    assert!(!ui.get_preview_loading());
    assert!(ui.get_can_extract());
    assert!(!ui.get_entry_selected());
    assert!(!ui.get_texture_selected());
    assert!(!with_app(|a| a.pending_viewer));
    assert_eq!(rows(&ui), vec![("Type".to_owned(), "Folder".to_owned()), ("Size".to_owned(), "3B".to_owned())]);
}

#[test]
fn selecting_a_row_that_does_not_exist_leaves_the_window_alone() {
    let ui = main_window();
    ui.set_file_selected(-1);
    select_row(&ui, 5);
    assert_eq!(ui.get_file_selected(), -1);
}

#[test]
fn a_texture_row_is_marked_as_a_texture_and_viewable() {
    let ui = main_window();
    let dict = std::sync::Arc::new(super::loading::dictionary(&["a".into()]));
    with_app(|a| {
        a.listing = Some(listing("", Location::Textures { dict, read_only: true }, vec![item("a", ItemKind::Texture)]));
        a.visible = vec![0];
    });
    mark_selected(&ui, 0, &item("a", ItemKind::Texture));
    assert!(ui.get_texture_selected());
    assert!(ui.get_image_viewable());
    assert!(!ui.get_entry_selected());
}
