use openrage_app::render::{Camera, View};

use crate::browser::{Item, ItemKind};
use crate::model_ui::*;
use crate::test_env::main_window;
use crate::with_app;
use slint::Model;

fn item(name: &str, kind: ItemKind) -> Item {
    Item { name: name.into(), kind, size: 0, info: String::new(), entry: None, vpath: None, mark: None, detail: None }
}

#[test]
fn clip_dictionaries_are_found_by_name_and_wad_resources_only_as_resources() {
    assert!(is_clip_dictionary(&item("walk.ycd", ItemKind::Resource)));
    assert!(is_clip_dictionary(&item("WALK.YCD", ItemKind::File)));
    assert!(is_clip_dictionary(&item("walk.#cd", ItemKind::File)));
    assert!(is_clip_dictionary(&item("walk.wad", ItemKind::Resource)));
    assert!(!is_clip_dictionary(&item("walk.wad", ItemKind::File)));
    assert!(!is_clip_dictionary(&item("walk.ydd", ItemKind::Resource)));
}

#[test]
fn looking_down_an_axis_sets_the_matching_angles_and_keeps_the_zoom() {
    let start = View { yaw: 0.7, pitch: 0.3, zoom: 2.5 };
    let x = axis_view(0, start);
    assert_eq!((x.yaw, x.pitch, x.zoom), (0.0, 0.0, 2.5));
    let y = axis_view(1, start);
    assert_eq!((y.yaw, y.pitch, y.zoom), (std::f32::consts::FRAC_PI_2, 0.0, 2.5));
    let z = axis_view(2, start);
    assert_eq!((z.yaw, z.pitch, z.zoom), (0.7, 1.5, 2.5));
    assert_eq!(axis_view(9, start).pitch, 1.5);
}

#[test]
fn the_compass_projects_the_world_axes_onto_the_camera() {
    let camera = Camera {
        eye: [0.0; 3],
        forward: [0.0, 0.0, 1.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        distance: 1.0,
        radius: 1.0,
        fov: 1.0,
    };
    let axes = gizmo_axes(&camera);
    let rows: Vec<_> = (0..3).filter_map(|i| axes.row_data(i)).map(|a| (a.dx, a.dy, a.away)).collect();
    assert_eq!(rows, [(1.0, 0.0, false), (0.0, -1.0, false), (0.0, 0.0, true)]);
}

#[test]
fn the_preview_is_rendered_at_the_size_of_its_area_minus_a_margin() {
    let ui = main_window();
    let (w, h) = (ui.get_preview_area_width(), ui.get_preview_area_height());
    assert!(w > 80.0 && h > 80.0, "{w} x {h}");
    assert_eq!(preview_pixels(&ui), ((w - 16.0).round() as usize, (h - 16.0).round() as usize));
}

#[test]
fn files_are_found_through_the_index_only_when_a_game_is_open() {
    main_window();
    assert!(find_files("adder", ".yft", 10).is_empty());
}

#[test]
fn a_clip_dictionary_needs_an_open_game() {
    main_window();
    assert_eq!(load_clip_dictionary("a.ycd").err().map(|e| e.to_string()).as_deref(), Some("no game folder"));
}

#[test]
fn selecting_a_clip_dictionary_that_cannot_be_read_adds_an_error_row() {
    let ui = main_window();
    show_clip_dictionary(&ui, "anims/a.ycd".into(), vec![("Type".to_owned(), "Clip dict".to_owned())]);
    let rows = ui.get_info_rows();
    let texts: Vec<(String, String)> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| (r.key.to_string(), r.value.to_string()))
        .collect();
    assert_eq!(texts, [("Type".to_owned(), "Clip dict".to_owned()), ("Error".to_owned(), "no game folder".to_owned())]);
    assert!(!ui.get_suggest_pending());
}

#[test]
fn the_viewer_waits_for_a_preview_that_is_still_loading() {
    let ui = main_window();
    open_viewer(&ui);
    assert!(!with_app(|a| a.pending_viewer));
    assert_eq!(ui.get_status(), "");
    ui.set_preview_loading(true);
    open_viewer(&ui);
    assert!(with_app(|a| a.pending_viewer));
    assert_eq!(ui.get_status(), "The viewer opens when the preview has loaded…");
}

#[test]
fn exporting_without_a_model_does_nothing() {
    let ui = main_window();
    export_gltf(&ui);
    assert_eq!(ui.get_status(), "");
}

#[test]
fn a_model_that_cannot_be_loaded_is_an_error() {
    let dir = crate::test_env::Scratch::new("model-ui-load");
    assert!(load_model_preview(dir.path(), None, "missing/car.yft").is_err());
}

#[test]
fn a_file_that_is_no_particle_dictionary_gives_an_error_row() {
    let dir = crate::test_env::Scratch::new("model-ui-particles");
    dir.write("fx.ypt", b"nothing");
    let rows = particle_rows(dir.path(), None, "fx.ypt");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, "Error");
    assert!(rows[0].1.starts_with("Cannot read the particle dictionary: "), "{}", rows[0].1);
}
