use super::support::{close, drawable, triangle};
use crate::models::{grid_layout, thumbnail_layout};

fn block(lo: [f32; 3], hi: [f32; 3]) -> (String, rage_formats::drawable::Drawable) {
    let mut mesh = triangle(0);
    mesh.positions = vec![lo, hi];
    ("block".to_owned(), drawable(Vec::new(), vec![mesh]))
}

fn translation(m: &rage_formats::math::Mat4) -> [f32; 3] {
    [m[12], m[13], m[14]]
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| close(*x, y))
}

#[test]
fn a_single_drawable_in_a_grid_is_centred_on_its_floor() {
    let layout = grid_layout(&[block([0.0; 3], [2.0, 1.0, 4.0])]);
    assert_eq!(layout.len(), 1);
    assert!(near(translation(&layout[0]), [-1.0, -0.5, 0.0]));
    assert_eq!(layout[0][0], 1.0);
}

#[test]
fn grid_cells_are_as_wide_as_the_widest_drawable_with_a_margin() {
    let blocks: Vec<_> = (0..5).map(|_| block([0.0; 3], [2.0, 1.0, 1.0])).collect();
    let layout = grid_layout(&blocks);
    // Three columns for five drawables; a cell is 2 * 1.2 + 0.1 wide.
    assert!(near(translation(&layout[1]), [2.5 - 1.0, -0.5, 0.0]));
    assert!(near(translation(&layout[2]), [5.0 - 1.0, -0.5, 0.0]));
    assert!(near(translation(&layout[3]), [-1.0, -2.5 - 0.5, 0.0]));
}

#[test]
fn a_grid_of_drawables_without_geometry_does_not_divide_by_zero() {
    let layout = grid_layout(&[("empty".to_owned(), drawable(Vec::new(), Vec::new()))]);
    assert!(near(translation(&layout[0]), [0.0, 0.0, 0.0]));
    assert!(grid_layout(&[]).is_empty());
}

#[test]
fn the_grid_wraps_around_after_sixty_four_drawables() {
    let blocks: Vec<_> = (0..70).map(|_| block([0.0; 3], [1.0; 3])).collect();
    let layout = grid_layout(&blocks);
    assert_eq!(layout.len(), 70);
    assert_eq!(translation(&layout[64]), translation(&layout[0]));
}

#[test]
fn thumbnails_are_scaled_to_the_same_size() {
    let layout = thumbnail_layout(&[block([0.0; 3], [4.0, 1.0, 1.0]), block([0.0; 3], [0.5, 0.5, 0.5])]);
    assert!(close(layout[0][0], 0.25) && close(layout[0][5], 0.25) && close(layout[0][10], 0.25));
    assert!(close(layout[1][0], 2.0));
    // Centred in x and y, standing on its floor in z.
    assert!(near(translation(&layout[0]), [-0.5, -0.125, 0.0]));
    // The second thumbnail is in the next column.
    assert!(near(translation(&layout[1]), [1.3 - 0.5, -0.5, 0.0]));
}

#[test]
fn a_thumbnail_without_geometry_is_still_placed() {
    let layout = thumbnail_layout(&[("empty".to_owned(), drawable(Vec::new(), Vec::new()))]);
    assert!(close(layout[0][0], 1000.0));
    assert!(thumbnail_layout(&[]).is_empty());
}
