use super::super::*;

#[test]
fn a_palette_pixel_is_interpolated_between_columns() {
    let pal = [0, 0, 0, 255, 100, 50, 0, 255, 200, 100, 20, 255];
    assert_eq!(palette_at(&pal, 3, 1, 0, 0.0), [0.0, 0.0, 0.0]);
    assert_eq!(palette_at(&pal, 3, 1, 0, 0.5), [50.0, 25.0, 0.0]);
    assert_eq!(palette_at(&pal, 3, 1, 0, 1.5), [150.0, 75.0, 10.0]);
    assert_eq!(palette_at(&pal, 3, 1, 0, 2.0), [200.0, 100.0, 20.0]);
}

#[test]
fn a_palette_pixel_outside_the_palette_is_clamped_to_its_edge() {
    let pal = [10, 0, 0, 255, 20, 0, 0, 255, 30, 0, 0, 255, 40, 0, 0, 255];
    assert_eq!(palette_at(&pal, 2, 2, 0, -5.0)[0], 10.0);
    assert_eq!(palette_at(&pal, 2, 2, 0, 99.0)[0], 20.0);
    assert_eq!(palette_at(&pal, 2, 2, 7, 0.0)[0], 30.0, "a row past the end is the last row");
    assert_eq!(palette_at(&pal, 1, 4, 0, 3.0)[0], 10.0);
}

#[test]
fn a_palette_shorter_than_it_says_reads_zeros() {
    assert_eq!(palette_at(&[5, 6, 7, 255], 2, 1, 0, 1.0), [0.0, 0.0, 0.0]);
}

#[test]
fn the_vehicle_shade_picks_the_column_and_scratches_blend_to_the_worn_row() {
    let pal = super::support::vehicle_palette();
    let slot = VehicleSlot { paint: 0, worn: 1 };
    assert_eq!(bake_vehicle(&[0, 255, 0, 7], &pal, 3, 2, slot), [200, 0, 0, 7]);
    assert_eq!(bake_vehicle(&[0, 0, 255, 255], &pal, 3, 2, slot), [0, 0, 90, 255]);
    assert_eq!(bake_vehicle(&[0, 255, 128, 255], &pal, 3, 2, slot), [100, 0, 45, 255]);
}

#[test]
fn every_vehicle_pixel_keeps_its_alpha_and_trailing_bytes_are_dropped() {
    let pal = super::support::vehicle_palette();
    let slot = VehicleSlot { paint: 0, worn: 0 };
    let out = bake_vehicle(&[0, 0, 0, 1, 0, 255, 0, 2, 9, 9], &pal, 3, 2, slot);
    assert_eq!(out, [0, 0, 0, 1, 200, 0, 0, 2]);
}

#[test]
fn an_empty_palette_leaves_the_vehicle_shade_as_it_is() {
    let shade = [1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(bake_vehicle(&shade, &[], 0, 0, VehicleSlot { paint: 0, worn: 0 }), shade);
    assert_eq!(bake_vehicle(&shade, &[0; 8], 2, 0, VehicleSlot { paint: 0, worn: 0 }), shade);
}

#[test]
fn hard_light_darkens_below_mid_grey_and_lightens_above() {
    let colour = [200.0, 100.0, 0.0];
    assert_eq!(bake_tint(&[0, 64, 0, 9], colour), [100, 50, 0, 9]);
    assert_eq!(bake_tint(&[0, 192, 0, 9], colour), [228, 178, 129, 9]);
}

#[test]
fn black_stays_black_and_white_stays_white_whatever_the_colour() {
    assert_eq!(bake_tint(&[0, 0, 0, 255], [200.0, 100.0, 50.0]), [0, 0, 0, 255]);
    assert_eq!(bake_tint(&[0, 255, 0, 255], [200.0, 100.0, 50.0]), [255, 255, 255, 255]);
}

#[test]
fn the_tint_uses_the_green_channel_and_keeps_every_alpha() {
    let out = bake_tint(&[255, 0, 255, 3, 0, 255, 0, 4, 1, 2], [50.0; 3]);
    assert_eq!(out, [0, 0, 0, 3, 255, 255, 255, 4]);
}

#[test]
fn the_colour_is_clamped_to_a_byte() {
    assert_eq!(bake_tint(&[0, 128, 0, 255], [900.0, -50.0, 255.0])[..3], [255, 0, 255]);
}
