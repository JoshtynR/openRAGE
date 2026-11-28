use openrage_app::cutscene::Light;
use rage_formats::clip::{Animation, BoneTrack};
use rage_formats::wad::TRACK_LIGHT_INTENSITY;

use super::super::*;
use super::support::*;

fn light(intensity: f32, colour: [f32; 3]) -> Light {
    Light {
        position: [1.0, 2.0, 3.0],
        direction: [0.0, 1.0, 0.0],
        color: colour,
        intensity,
        range: 7.0,
        cone: 45.0,
        spot: false,
    }
}

#[test]
fn lights_are_scaled_by_the_square_root_of_their_share_of_the_brightest() {
    let lights = scene_lights(&[light(1.0, [1.0; 3]), light(4.0, [0.5, 1.0, 0.0])]);
    assert_eq!(lights.len(), 2);
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    assert!(close(lights[0].color, [0.8, 0.8, 0.8]), "{:?}", lights[0].color);
    assert!(close(lights[1].color, [0.8, 1.6, 0.0]), "{:?}", lights[1].color);
}

#[test]
fn the_strongest_lights_come_first_and_only_the_most_the_renderer_takes_remain() {
    let many: Vec<Light> = (1..=crate::gpu::MAX_LIGHTS + 3).map(|k| light(k as f32, [1.0; 3])).collect();
    let lights = scene_lights(&many);
    assert_eq!(lights.len(), crate::gpu::MAX_LIGHTS);
    assert!(lights.windows(2).all(|w| w[0].color[0] >= w[1].color[0]));
    assert!((lights[0].color[0] - 1.6).abs() < 1e-6);
}

#[test]
fn a_spot_light_keeps_its_direction_and_cone_and_a_point_light_has_none() {
    let spot = Light { spot: true, ..light(1.0, [1.0; 3]) };
    let lights = scene_lights_scaled(&[spot, light(1.0, [1.0; 3])], 1.0);
    let with: Vec<_> = lights.iter().filter(|l| l.spot.is_some()).collect();
    let without: Vec<_> = lights.iter().filter(|l| l.spot.is_none()).collect();
    assert_eq!(with[0].spot, Some(([0.0, 1.0, 0.0], 45.0)));
    assert_eq!((with[0].position, with[0].range), ([1.0, 2.0, 3.0], 7.0));
    assert_eq!(without.len(), 1);
}

#[test]
fn lights_without_any_intensity_give_no_light() {
    let lights = scene_lights(&[light(0.0, [1.0; 3])]);
    assert_eq!(lights[0].color, [0.0; 3]);
    assert!(scene_lights(&[]).is_empty());
}

fn glowing(intensities: [f32; 2]) -> Animation {
    let position = (BoneTrack { bone: 0, format: 0, track: 5, ..BoneTrack::default() }, vec![[0.0; 4], [0.0; 4]]);
    let glow = (
        BoneTrack { bone: 0, format: 0, track: TRACK_LIGHT_INTENSITY, ..BoneTrack::default() },
        intensities.iter().map(|i| [*i, 0.0, 0.0, 0.0]).collect(),
    );
    animation(1.0, vec![position, glow])
}

#[test]
fn the_brightest_light_is_found_over_the_whole_clip() {
    let dict = dictionary(vec![glowing([1.0, 3.0]), glowing([2.0, 2.0])]);
    assert_eq!(brightest_light(&dict, &[0]), 3.0);
    assert_eq!(brightest_light(&dict, &[1]), 2.0);
    assert_eq!(brightest_light(&dict, &[0, 1]), 3.0);
}

#[test]
fn no_light_clips_or_unknown_ones_are_not_bright() {
    let dict = dictionary(vec![glowing([1.0, 3.0])]);
    assert_eq!(brightest_light(&dict, &[]), 0.0);
    assert_eq!(brightest_light(&dict, &[8]), 0.0);
}

#[test]
fn a_light_that_is_off_never_counts() {
    let dict = dictionary(vec![glowing([0.0, 0.0])]);
    assert_eq!(brightest_light(&dict, &[0]), 0.0);
}

#[test]
fn the_scene_number_goes_up_with_every_scene() {
    let (a, b) = (scene_number(), scene_number());
    assert!(b > a);
}

#[test]
fn a_new_map_view_starts_in_the_early_afternoon_without_a_sea() {
    let w = Weather::default();
    assert_eq!((w.hour, w.haze, w.brightness, w.fov, w.range), (13.0, 0.3, 1.0, 60.0, 1.0));
    assert!(w.moving && !w.sea);
}
