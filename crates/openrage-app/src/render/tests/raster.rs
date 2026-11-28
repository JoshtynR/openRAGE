use super::support::*;
use crate::models::LoadedModel;
use crate::render::{Materials, SceneItem, fly_camera, render_scene};
use rage_formats::math;

#[test]
fn a_triangle_covers_its_pixels_and_leaves_the_rest_transparent() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let image = draw(&model, &model.default_look(), &view());
    assert_eq!(image.len(), W * W * 4);
    assert_eq!(pixel(&image, W, 16, 16), [LIT, LIT, LIT, 255]);
    assert_eq!(pixel(&image, W, 16, 8), [LIT, LIT, LIT, 255]);
    assert_eq!(pixel(&image, W, 1, 1), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, W, 30, 30), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, W, 2, 2), [0, 0, 0, 0]);
    let count = covered(&image);
    assert!((230..=255).contains(&count), "half of a 22 by 22 pixel square, not {count}");
}

#[test]
fn the_material_tint_colours_the_triangle() {
    let model = model(vec![triangle(0, 0.0)], vec![shader(7, &[])], vec![]);
    let mut look = model.default_look();
    look.materials[0].tint = [1.0, 0.5, 0.0, 1.0];
    let image = draw(&model, &look, &view());
    assert_eq!(pixel(&image, W, 16, 16), [LIT, 114, 0, 255]);
}

#[test]
fn a_hidden_material_draws_nothing() {
    let model = model(vec![triangle(0, 0.0)], vec![shader(7, &[])], vec![]);
    let mut look = model.default_look();
    look.materials[0].visible = false;
    assert_eq!(covered(&draw(&model, &look, &view())), 0);
}

#[test]
fn a_hidden_part_draws_nothing() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let mut look = model.default_look();
    look.parts[0] = false;
    assert_eq!(covered(&draw(&model, &look, &view())), 0);
}

fn two_triangles(near_first: bool) -> Vec<u8> {
    let near = triangle(0, -1.0);
    let far = triangle(1, 1.0);
    let meshes = if near_first { vec![near, far] } else { vec![far, near] };
    let shaders = vec![shader(1, &[]), shader(2, &[])];
    let model = model(meshes, shaders, vec![]);
    let mut look = model.default_look();
    look.materials[0].tint = [1.0, 0.0, 0.0, 1.0];
    look.materials[1].tint = [0.0, 1.0, 0.0, 1.0];
    draw(&model, &look, &view())
}

#[test]
fn the_nearer_triangle_wins_whatever_the_drawing_order() {
    for near_first in [true, false] {
        let image = two_triangles(near_first);
        assert_eq!(pixel(&image, W, 16, 16), [LIT, 0, 0, 255], "near first: {near_first}");
    }
}

#[test]
fn the_farther_triangle_sticks_out_when_it_is_bigger() {
    let mut far = triangle(1, 3.0);
    far.positions = vec![[-6.0, 3.0, -6.0], [6.0, 3.0, -6.0], [0.0, 3.0, 6.0]];
    let model = model(vec![far, triangle(0, -1.0)], vec![shader(1, &[]), shader(2, &[])], vec![]);
    let mut look = model.default_look();
    look.materials[0].tint = [1.0, 0.0, 0.0, 1.0];
    look.materials[1].tint = [0.0, 1.0, 0.0, 1.0];
    let image = draw(&model, &look, &view());
    assert_eq!(pixel(&image, W, 16, 16), [LIT, 0, 0, 255]);
    assert_eq!(pixel(&image, W, 16, 31), [0, LIT, 0, 255]);
}

#[test]
fn a_camera_looking_away_draws_nothing() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let away = fly_camera([0.0, -5.0, 0.0], -std::f32::consts::FRAC_PI_2, 0.0, 3.0);
    assert_eq!(draw(&model, &model.default_look(), &away), vec![0u8; W * W * 4]);
}

#[test]
fn a_triangle_behind_the_near_plane_is_dropped() {
    let model = model(vec![triangle(0, -5.0)], vec![], vec![]);
    assert_eq!(covered(&draw(&model, &model.default_look(), &view())), 0);
}

#[test]
fn a_triangle_seen_edge_on_is_dropped() {
    let mut flat = triangle(0, 0.0);
    flat.positions = vec![[-2.0, 0.0, 0.0], [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
    let model = model(vec![flat], vec![], vec![]);
    assert_eq!(covered(&draw(&model, &model.default_look(), &view())), 0);
}

#[test]
fn a_mesh_without_triangles_and_a_model_without_meshes_draw_nothing() {
    let empty = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let mut none = empty;
    none.drawables[0].1.meshes[0].indices.clear();
    assert_eq!(covered(&draw(&none, &none.default_look(), &view())), 0);
    let nothing = LoadedModel::from_drawables(Vec::new());
    assert_eq!(covered(&draw(&nothing, &nothing.default_look(), &view())), 0);
}

#[test]
fn a_trailing_incomplete_triangle_is_ignored() {
    let mut mesh = triangle(0, 0.0);
    mesh.indices.extend([0, 1]);
    let model = model(vec![mesh], vec![], vec![]);
    assert_eq!(pixel(&draw(&model, &model.default_look(), &view()), W, 16, 16)[3], 255);
}

#[test]
fn a_zero_sized_image_is_one_pixel() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let materials = Materials::new(&model);
    let item = SceneItem {
        model: &model,
        look: &model.default_look(),
        materials: &materials,
        transform: math::IDENTITY,
        skin: None,
    };
    assert_eq!(render_scene(&[item], &view(), 0, 0).len(), 4);
}

#[test]
fn the_scene_item_placement_moves_the_model() {
    let model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    let (look, materials) = (model.default_look(), Materials::new(&model));
    let at = |x| SceneItem {
        model: &model,
        look: &look,
        materials: &materials,
        transform: translation(x, 0.0, 0.0),
        skin: None,
    };
    let image = render_scene(&[at(0.0)], &view(), 64, 64);
    assert_eq!(pixel(&image, 64, 32, 32)[3], 255);
    let moved = render_scene(&[at(3.0)], &view(), 64, 64);
    assert_eq!(pixel(&moved, 64, 32, 32)[3], 0);
    assert_eq!(pixel(&moved, 64, 60, 40)[3], 255);
    let both = render_scene(&[at(0.0), at(3.0)], &view(), 64, 64);
    assert_eq!(pixel(&both, 64, 32, 32)[3], 255);
    assert_eq!(pixel(&both, 64, 60, 40)[3], 255);
}

#[test]
fn a_part_placement_and_the_skin_move_the_vertices() {
    let mut model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    model.drawables[0].1.meshes[0].bone_indices = vec![[0, 0, 0, 0]; 3];
    model.drawables[0].1.meshes[0].bone_weights = vec![[1.0, 0.0, 0.0, 0.0]; 3];
    let (look, materials) = (model.default_look(), Materials::new(&model));
    let skin = [translation(3.0, 0.0, 0.0)];
    let item = |skin| SceneItem { model: &model, look: &look, materials: &materials, transform: math::IDENTITY, skin };
    let rest = render_scene(&[item(None)], &view(), 64, 64);
    let posed = render_scene(&[item(Some(&skin))], &view(), 64, 64);
    assert_eq!(pixel(&rest, 64, 32, 32)[3], 255);
    assert_eq!(pixel(&posed, 64, 32, 32)[3], 0);
    assert_eq!(pixel(&posed, 64, 60, 40)[3], 255);
}

#[test]
fn a_part_attached_to_a_bone_follows_it_and_unweighted_vertices_stay() {
    let mut model = model(vec![triangle(0, 0.0)], vec![], vec![]);
    model.parts[0].bone = Some(1);
    let (look, materials) = (model.default_look(), Materials::new(&model));
    let skin = [math::IDENTITY, translation(3.0, 0.0, 0.0)];
    let item =
        SceneItem { model: &model, look: &look, materials: &materials, transform: math::IDENTITY, skin: Some(&skin) };
    let posed = render_scene(&[item], &view(), 64, 64);
    assert_eq!(pixel(&posed, 64, 32, 32)[3], 0);
    assert_eq!(pixel(&posed, 64, 60, 40)[3], 255);

    model.parts[0].bone = None;
    let materials = Materials::new(&model);
    let item =
        SceneItem { model: &model, look: &look, materials: &materials, transform: math::IDENTITY, skin: Some(&skin) };
    let unweighted = render_scene(&[item], &view(), 64, 64);
    assert_eq!(pixel(&unweighted, 64, 32, 32)[3], 255);
}
