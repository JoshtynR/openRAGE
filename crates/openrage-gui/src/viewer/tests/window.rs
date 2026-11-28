use slint::Model;

use super::super::*;
use super::support::*;

const SPLASH: &str = "viewer_window_paint";

fn wired_model() -> (Harness, std::sync::Arc<ModelPreview>) {
    rage_formats::shaders::register(rage_core::hash::joaat(SPLASH), "Window paint", [0.5, 0.5, 0.5, 1.0]);
    let preview = model(&[("a", ""), ("b", "")], vec![shader(SPLASH, false)], None);
    let h = harness(Content::Model(preview.clone()));
    refresh_lists(&h.win, &preview, &h.state.borrow().entries);
    wire_parts(&h.main, &h.win, &h.state);
    wire_materials(&h.main, &h.win, &h.state);
    (h, preview)
}

fn view(h: &Harness) -> View {
    h.state.borrow().view
}

#[test]
fn the_window_shows_the_labels_it_was_given() {
    let h = image_harness();
    let labels = Labels {
        heading: "Heading".into(),
        path: "a/b/c.ydr".into(),
        icon: "model".into(),
        tint: slint::Color::from_rgb_u8(1, 2, 3),
        rows: ModelRc::default(),
    };
    fill_window(&h.main, &h.win, labels, &Content::Image(slint::Image::default()));
    assert_eq!((h.win.get_heading().as_str(), h.win.get_path().as_str()), ("Heading", "a/b/c.ydr"));
    assert_eq!(h.win.get_icon_name().as_str(), "model");
    assert_eq!(h.win.get_tint(), slint::Color::from_rgb_u8(1, 2, 3));
    assert!(!h.win.get_model_mode());
}

#[test]
fn a_model_window_is_in_model_mode() {
    let h = image_harness();
    let labels = Labels {
        heading: String::new(),
        path: String::new(),
        icon: String::new(),
        tint: slint::Color::default(),
        rows: ModelRc::default(),
    };
    fill_window(&h.main, &h.win, labels, &Content::Model(model(&[], Vec::new(), None)));
    assert!(h.win.get_model_mode());
}

#[test]
fn an_image_window_shows_the_image() {
    let h = image_harness();
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(3, 2);
    let labels = Labels {
        heading: String::new(),
        path: String::new(),
        icon: String::new(),
        tint: slint::Color::default(),
        rows: ModelRc::default(),
    };
    fill_window(&h.main, &h.win, labels, &Content::Image(slint::Image::from_rgba8(buffer)));
    let size = h.win.get_image().size();
    assert_eq!((size.width, size.height), (3, 2));
}

#[test]
fn dragging_turns_the_view_and_stops_short_of_the_poles() {
    let h = image_harness();
    wire_orbit(&h.win, &h.state);
    let before = view(&h);
    h.win.invoke_orbit(10.0, 20.0);
    let after = view(&h);
    assert!((after.yaw - (before.yaw - 0.1)).abs() < 1e-6);
    assert!((after.pitch - (before.pitch + 0.2)).abs() < 1e-6);
    h.win.invoke_orbit(0.0, 1e6);
    assert_eq!(view(&h).pitch, MAX_PITCH);
    h.win.invoke_orbit(0.0, -1e6);
    assert_eq!(view(&h).pitch, -MAX_PITCH);
}

#[test]
fn the_wheel_zooms_within_limits() {
    let h = image_harness();
    wire_zoom(&h.win, &h.state);
    let before = view(&h).zoom;
    h.win.invoke_zoom(120.0);
    assert!((view(&h).zoom - before * ZOOM_PER_NOTCH).abs() < 1e-5);
    h.win.invoke_zoom(1e5);
    assert_eq!(view(&h).zoom, 20.0);
    h.win.invoke_zoom(-1e5);
    assert_eq!(view(&h).zoom, 0.2);
}

#[test]
fn looking_along_an_axis_sets_the_angles_and_leaves_fly_mode() {
    let h = image_harness();
    wire_fly(&h.win, &h.state);
    h.win.set_fly_mode(true);
    h.win.invoke_look_along(1);
    assert!(!h.win.get_fly_mode());
    assert_eq!((view(&h).yaw, view(&h).pitch), (std::f32::consts::FRAC_PI_2, 0.0));
    h.win.invoke_look_along(2);
    assert_eq!(view(&h).pitch, 1.5);
}

#[test]
fn the_view_is_reset_by_the_button_and_by_the_r_key() {
    let h = image_harness();
    wire_orbit(&h.win, &h.state);
    wire_fly(&h.win, &h.state);
    wire_reset_view(&h.win, &h.state);
    let default = View::default();
    for reset in [|w: &ViewerWindow| w.invoke_reset_view(), |w: &ViewerWindow| w.invoke_key_down("R".into(), false)] {
        h.win.invoke_orbit(50.0, 50.0);
        assert_ne!(view(&h).yaw, default.yaw);
        reset(&h.win);
        assert_eq!((view(&h).yaw, view(&h).pitch, view(&h).zoom), (default.yaw, default.pitch, default.zoom));
        assert!(!h.win.get_fly_mode());
    }
}

#[test]
fn flying_needs_a_model() {
    let h = image_harness();
    wire_fly(&h.win, &h.state);
    h.win.invoke_toggle_fly();
    h.win.invoke_key_down("f".into(), false);
    h.win.invoke_key_down("w".into(), false);
    assert!(h.state.borrow().fly.is_none() && !h.state.borrow().timer.running());
    assert!(!h.win.get_fly_mode());
}

#[test]
fn losing_the_focus_stops_the_fly_timer() {
    let h = image_harness();
    wire_fly(&h.win, &h.state);
    h.win.invoke_focus_lost();
    h.win.invoke_key_up("w".into(), false);
    assert!(!h.state.borrow().timer.running());
}

#[test]
fn hiding_a_part_hides_it_in_the_model_and_in_the_list() {
    let (h, preview) = wired_model();
    h.win.invoke_part_toggled(1, false);
    assert_eq!(preview.look.read().unwrap().parts, [true, false]);
    assert!(!h.win.get_parts().row_data(1).unwrap().visible);
    h.win.invoke_part_toggled(9, false);
    assert_eq!(preview.look.read().unwrap().parts, [true, false]);
}

#[test]
fn all_parts_are_shown_or_hidden_at_once() {
    let (h, preview) = wired_model();
    h.win.invoke_all_parts(false);
    assert_eq!(preview.look.read().unwrap().parts, [false, false]);
    assert!(h.win.get_parts().iter().all(|r| !r.visible));
    h.win.invoke_all_parts(true);
    assert_eq!(preview.look.read().unwrap().parts, [true, true]);
}

#[test]
fn a_material_is_hidden_and_coloured_from_the_list() {
    let (h, preview) = wired_model();
    h.win.invoke_material_visible(0, false);
    assert!(!preview.look.read().unwrap().materials[0].visible);
    assert!(!h.win.get_materials().row_data(0).unwrap().visible);
    h.win.invoke_material_color(0, slint::Color::from_rgb_u8(255, 0, 51));
    assert_eq!(preview.look.read().unwrap().materials[0].tint, [1.0, 0.0, 0.2, 1.0]);
    assert_eq!(h.win.get_materials().row_data(0).unwrap().color, slint::Color::from_rgb_u8(255, 0, 51));
}

#[test]
fn a_colour_typed_as_hex_is_applied_and_a_bad_one_is_ignored() {
    let (h, preview) = wired_model();
    h.win.invoke_material_hex(0, "#00FF00".into());
    assert_eq!(preview.look.read().unwrap().materials[0].tint, [0.0, 1.0, 0.0, 1.0]);
    h.win.invoke_material_hex(0, "#nothex".into());
    assert_eq!(preview.look.read().unwrap().materials[0].tint, [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn a_material_colour_is_reset_to_its_default() {
    let (h, preview) = wired_model();
    h.win.invoke_material_hex(0, "#00FF00".into());
    h.win.invoke_material_reset(0);
    assert_eq!(preview.look.read().unwrap().materials[0].tint, [0.5, 0.5, 0.5, 1.0]);
    assert_eq!(h.win.get_materials().row_data(0).unwrap().color, slint::Color::from_rgb_u8(128, 128, 128));
}
