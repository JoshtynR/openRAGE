use super::support::*;
use crate::models::LoadedModel;
use crate::render::{View, bounds, fly_camera, orbit_camera, render};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn all_close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| close(*a, b))
}

#[test]
fn the_default_view_looks_down_a_little_from_behind() {
    let view = View::default();
    assert_eq!((view.yaw, view.pitch, view.zoom), (-2.3, 0.35, 1.15));
}

#[test]
fn bounds_are_the_extent_of_the_shown_vertices() {
    let mut mesh = triangle(0, 1.0);
    mesh.positions.push([f32::NAN, 0.0, f32::INFINITY]);
    let mut model = model(vec![mesh], vec![], vec![]);
    assert_eq!(bounds(&model, &[true]), Some(([-2.0, 1.0, -2.0], [2.0, 1.0, 2.0])));
    model.parts[0].transform = translation(10.0, 0.0, 0.0);
    assert_eq!(bounds(&model, &[true]), Some(([8.0, 1.0, -2.0], [12.0, 1.0, 2.0])));
}

#[test]
fn bounds_of_nothing_shown_are_none() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    assert_eq!(bounds(&model, &[false]), None);
    assert_eq!(bounds(&LoadedModel::from_drawables(Vec::new()), &[]), None);
}

#[test]
fn the_orbit_camera_looks_at_the_middle_of_the_bounds_from_a_distance() {
    let camera = orbit_camera([0.0; 3], [2.0; 3], View { yaw: 0.0, pitch: 0.0, zoom: 1.0 });
    let radius = 12f32.sqrt() / 2.0;
    let distance = radius / 20f32.to_radians().sin() * 1.05;
    assert!(close(camera.radius, radius));
    assert!(close(camera.distance, distance));
    assert!(close(camera.fov, 40f32.to_radians()));
    assert!(all_close(camera.eye, [1.0 + distance, 1.0, 1.0]));
    assert!(all_close(camera.forward, [-1.0, 0.0, 0.0]));
    assert!(all_close(camera.right, [0.0, 1.0, 0.0]));
    assert!(all_close(camera.up, [0.0, 0.0, 1.0]));
}

#[test]
fn zooming_in_brings_the_camera_closer_and_the_zoom_has_a_floor() {
    let at = |zoom| orbit_camera([0.0; 3], [2.0; 3], View { yaw: 0.0, pitch: 0.0, zoom }).distance;
    assert!(close(at(2.0) * 2.0, at(1.0)));
    assert!(close(at(0.0), at(0.05)));
    assert!(close(at(-1.0), at(0.05)));
}

#[test]
fn the_orbit_camera_stays_on_its_circle_and_faces_the_middle() {
    for (yaw, pitch) in [(0.7, 0.3), (-2.3, 0.35), (3.0, -0.5)] {
        let camera = orbit_camera([-1.0, 0.0, 2.0], [3.0, 4.0, 6.0], View { yaw, pitch, zoom: 1.0 });
        let centre = [1.0, 2.0, 4.0];
        let to_centre: [f32; 3] = std::array::from_fn(|k| centre[k] - camera.eye[k]);
        let length = to_centre.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!(close(length, camera.distance));
        assert!(all_close(camera.forward, to_centre.map(|c| c / length)));
        let dot = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        assert!(close(dot(camera.right, camera.up), 0.0));
        assert!(close(dot(camera.right, camera.forward), 0.0));
        assert!(close(dot(camera.up, camera.up), 1.0));
    }
}

#[test]
fn the_fly_camera_looks_along_its_angles() {
    let camera = fly_camera([1.0, 2.0, 3.0], 0.0, 0.0, 4.0);
    assert_eq!(camera.eye, [1.0, 2.0, 3.0]);
    assert!(all_close(camera.forward, [1.0, 0.0, 0.0]));
    assert!(all_close(camera.right, [0.0, -1.0, 0.0]));
    assert!(all_close(camera.up, [0.0, 0.0, 1.0]));
    assert!(close(camera.fov, 60f32.to_radians()));
    assert_eq!((camera.distance, camera.radius), (4.0, 4.0));
    let up = fly_camera([0.0; 3], 0.0, std::f32::consts::FRAC_PI_4, 1.0);
    assert!(close(up.forward[2], up.forward[0]) && up.forward[2] > 0.0);
}

#[test]
fn the_fly_camera_keeps_a_minimum_radius() {
    let camera = fly_camera([0.0; 3], 0.0, 0.0, 0.0);
    assert_eq!((camera.distance, camera.radius), (0.01, 0.01));
}

#[test]
fn render_fits_the_model_into_the_picture() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let look = model.default_look();
    let materials = crate::render::Materials::new(&model);
    let view = View { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0.0, zoom: 1.0 };
    let image = render(&model, &look, &materials, view, 48, 32);
    assert_eq!(image.len(), 48 * 32 * 4);
    assert_eq!(pixel(&image, 48, 24, 16)[3], 255);
    assert_eq!(pixel(&image, 48, 0, 0)[3], 0);
    assert_eq!(pixel(&image, 48, 47, 31)[3], 0);
    assert!(covered(&image) > 100);
}

#[test]
fn render_of_nothing_shown_is_transparent_and_never_empty() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let mut look = model.default_look();
    look.parts[0] = false;
    let materials = crate::render::Materials::new(&model);
    assert_eq!(render(&model, &look, &materials, View::default(), 5, 3), vec![0u8; 5 * 3 * 4]);
    assert_eq!(render(&model, &look, &materials, View::default(), 0, 0), vec![0u8; 4]);
}
