use openrage_app::gta4_effects::{Image, Sprite};
use openrage_app::models::Look;
use rage_formats::math;

use super::super::*;
use super::support::*;

const NEAR: f32 = 0.05;
const FAR: f32 = 300.0;

fn projection() -> [f32; 16] {
    view_projection(&camera(), 800, 600, NEAR, FAR)
}

fn depth_of(p: [f32; 3]) -> f32 {
    let clip = project(&projection(), p);
    clip[2] / clip[3]
}

#[test]
fn a_point_ahead_lands_in_the_middle_of_the_picture() {
    let clip = project(&projection(), [0.0, 10.0, 0.0]);
    assert!(clip[0].abs() < 1e-6 && clip[1].abs() < 1e-6);
    assert!((clip[3] - 10.0).abs() < 1e-4);
}

#[test]
fn depth_runs_from_one_at_the_near_plane_to_zero_at_the_far_plane() {
    assert!((depth_of([0.0, NEAR, 0.0]) - 1.0).abs() < 1e-4);
    assert!(depth_of([0.0, FAR, 0.0]).abs() < 1e-4);
    assert!(depth_of([0.0, 1.0, 0.0]) > depth_of([0.0, 10.0, 0.0]));
}

#[test]
fn the_field_of_view_fits_the_shorter_side() {
    let tan = (camera().fov / 2.0).tan();
    let up = project(&projection(), [0.0, 1.0, tan]);
    assert!((up[1] / up[3] - 1.0).abs() < 1e-5, "the top edge of the shorter side");
    let right = project(&projection(), [tan * 800.0 / 600.0, 1.0, 0.0]);
    assert!((right[0] / right[3] - 1.0).abs() < 1e-5, "the right edge of the longer side");
}

#[test]
fn the_view_follows_the_eye() {
    let mut cam = camera();
    cam.eye = [0.0, 100.0, 0.0];
    let clip = project(&view_projection(&cam, 800, 600, NEAR, FAR), [0.0, 110.0, 0.0]);
    assert!((clip[3] - 10.0).abs() < 1e-3);
}

#[test]
fn the_frustum_planes_are_unit_planes_around_the_view() {
    let planes = frustum_planes(&projection());
    for p in planes {
        assert!(((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]) - 1.0).abs() < 1e-5);
    }
    let inside = |c: [f32; 3]| planes.iter().all(|p| p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3] >= 0.0);
    assert!(inside([0.0, 10.0, 0.0]));
    assert!(!inside([0.0, -10.0, 0.0]));
    assert!(!inside([0.0, NEAR / 2.0, 0.0]));
    assert!(inside([0.0, FAR - 1.0, 0.0]));
    assert!(!inside([0.0, FAR + 1.0, 0.0]));
    assert!(!inside([0.0, 10.0, 20.0]));
}

#[test]
fn the_largest_scale_of_a_placement_is_found() {
    assert_eq!(scale_of(&math::IDENTITY), 1.0);
    assert!((scale_of(&scaled([3.0; 3])) - 3.0).abs() < 1e-6);
    assert!((scale_of(&scaled([1.0, 5.0, 2.0])) - 5.0).abs() < 1e-6);
    assert_eq!(scale_of(&[0.0; 16]), 0.0);
}

#[test]
fn a_scaled_sphere_reaches_further() {
    let planes = frustum_planes(&projection());
    let sphere = ([0.0; 3], 1.0);
    let beside = math::mul(&at([40.0, 10.0, 0.0]), &scaled([1.0; 3]));
    assert!(!sphere_visible(&planes, &beside, sphere));
    let large = math::mul(&at([40.0, 10.0, 0.0]), &scaled([40.0; 3]));
    assert!(sphere_visible(&planes, &large, sphere));
}

fn cull<'a>(camera: &'a openrage_app::render::Camera, outdoors: Option<Outdoors>) -> Cull<'a> {
    Cull::new(camera, outdoors, &view_projection(camera, 800, 600, NEAR, FAR), (800, 600))
}

fn outdoors() -> Option<Outdoors> {
    Some(Outdoors { haze: 0.0, hour: 12.0, brightness: 1.0, seconds: 0.0, sea: false })
}

fn draw(sphere: ([f32; 3], f32)) -> Draw {
    Draw { part: 0, drawable: 0, shader: 0, base_vertex: 0, indices: 0..3, texture: 0, decal: false, sphere }
}

#[test]
fn what_is_as_small_as_a_pixel_and_a_half_is_too_small() {
    let cam = camera();
    let cull = cull(&cam, outdoors());
    assert!((cull.pixels - 300.0 / (30f32.to_radians()).tan()).abs() < 1e-2);
    let sphere = ([0.0; 3], 1.0);
    assert!(!cull.too_small(&at([0.0, 100.0, 0.0]), sphere));
    assert!(cull.too_small(&at([0.0, 1000.0, 0.0]), sphere));
    assert!(!cull.too_small(&math::mul(&at([0.0, 1000.0, 0.0]), &scaled([10.0; 3])), sphere));
}

#[test]
fn a_sphere_around_the_eye_is_never_too_small() {
    let cam = camera();
    assert!(!cull(&cam, outdoors()).too_small(&math::IDENTITY, ([0.0; 3], 0.5)));
}

#[test]
fn a_skinned_item_is_always_in_view() {
    let cam = camera();
    let (preview, look) = (empty_preview(), Look { parts: Vec::new(), materials: Vec::new() });
    let skin = [math::IDENTITY];
    let item = SceneItem { preview: &preview, look: &look, model: at([0.0, -50.0, 0.0]), skin: Some(&skin) };
    assert!(is_in_view(&item, &draw(([0.0; 3], 1.0)), &cull(&cam, outdoors())));
}

#[test]
fn an_item_outside_the_view_is_left_out() {
    let cam = camera();
    let (preview, look) = (empty_preview(), Look { parts: Vec::new(), materials: Vec::new() });
    let item = |model| SceneItem { preview: &preview, look: &look, model, skin: None };
    let cull = cull(&cam, None);
    let d = draw(([0.0; 3], 1.0));
    assert!(is_in_view(&item(at([0.0, 10.0, 0.0])), &d, &cull));
    assert!(!is_in_view(&item(at([0.0, -10.0, 0.0])), &d, &cull));
}

#[test]
fn only_outdoors_things_far_away_are_left_out_for_their_size() {
    let cam = camera();
    let (preview, look) = (empty_preview(), Look { parts: Vec::new(), materials: Vec::new() });
    let item = SceneItem { preview: &preview, look: &look, model: at([0.0, 250.0, 0.0]), skin: None };
    let tiny = draw(([0.0; 3], 0.05));
    assert!(is_in_view(&item, &tiny, &cull(&cam, None)));
    assert!(!is_in_view(&item, &tiny, &cull(&cam, outdoors())));
}

fn sprite(position: [f32; 3], rotation: f32, image: &std::sync::Arc<Image>) -> Sprite {
    Sprite {
        position,
        size: [2.0, 4.0],
        rotation,
        colour: [0.1, 0.2, 0.3, 0.4],
        uv: [0.25, 0.5, 0.75, 1.0],
        texture: std::sync::Arc::clone(image),
        additive: false,
    }
}

fn image() -> std::sync::Arc<Image> {
    std::sync::Arc::new(Image { width: 1, height: 1, rgba: vec![255; 4] })
}

#[test]
fn no_sprites_make_no_vertices_or_runs() {
    let (vertices, runs) = sprite_vertices(&[], &camera());
    assert!(vertices.is_empty() && runs.is_empty());
}

#[test]
fn a_sprite_is_two_triangles_with_the_corners_of_its_picture() {
    let (v, _) = sprite_vertices(&[sprite([0.0, 5.0, 0.0], 0.0, &image())], &camera());
    let uvs: Vec<[f32; 2]> = v.iter().map(|v| v.uv).collect();
    assert_eq!(uvs, [[0.25, 0.5], [0.75, 0.5], [0.75, 1.0], [0.25, 0.5], [0.75, 1.0], [0.25, 1.0]]);
    assert!(v.iter().all(|v| v.colour == [0.1, 0.2, 0.3, 0.4]));
    assert_eq!(v[0].pos, [-1.0, 5.0, 2.0]);
    assert_eq!(v[2].pos, [1.0, 5.0, -2.0]);
}

#[test]
fn a_turned_sprite_turns_in_the_view_plane() {
    let (v, _) = sprite_vertices(&[sprite([0.0, 5.0, 0.0], std::f32::consts::FRAC_PI_2, &image())], &camera());
    let top_left = v[0].pos;
    assert!((top_left[0] + 2.0).abs() < 1e-5 && (top_left[2] + 1.0).abs() < 1e-5 && top_left[1] == 5.0, "{top_left:?}");
}

#[test]
fn sprites_of_one_picture_share_a_run_and_other_pictures_start_a_new_one() {
    let (one, other) = (image(), image());
    let sprites = [
        sprite([0.0, 9.0, 0.0], 0.0, &one),
        sprite([0.0, 8.0, 0.0], 0.0, &one),
        sprite([0.0, 7.0, 0.0], 0.0, &other),
        sprite([0.0, 6.0, 0.0], 0.0, &one),
    ];
    let (_, runs) = sprite_vertices(&sprites, &camera());
    assert_eq!(runs.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), [(0, 2), (2, 1), (3, 1)]);
}
