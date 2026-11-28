use super::super::*;
use super::support::*;

fn point(position: [f32; 3]) -> SceneLight {
    SceneLight { position, color: [1.0, 0.5, 0.25], range: 8.0, spot: None }
}

fn outdoors(hour: f32) -> Outdoors {
    Outdoors { haze: 0.5, hour, brightness: 0.7, seconds: 3.0, sea: true }
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

#[test]
fn no_lights_leave_every_slot_empty() {
    let lights = gpu_lights(&[]);
    assert_eq!(lights.len(), MAX_LIGHTS);
    assert!(lights.iter().all(|l| bytemuck::bytes_of(l).iter().all(|b| *b == 0)));
}

#[test]
fn a_point_light_keeps_its_place_colour_and_reach() {
    let lights = gpu_lights(&[point([1.0, 2.0, 3.0])]);
    assert_eq!(lights[0].position, [1.0, 2.0, 3.0, 8.0]);
    assert_eq!(lights[0].color, [1.0, 0.5, 0.25, 0.0]);
    assert_eq!(lights[0].direction, [0.0, 0.0, -1.0, -1.0]);
}

#[test]
fn a_spot_light_passes_its_direction_and_half_cone_cosine() {
    let spot = SceneLight { spot: Some(([0.0, 1.0, 0.0], 90.0)), ..point([0.0; 3]) };
    let lights = gpu_lights(&[spot]);
    assert_eq!(lights[0].color[3], 1.0);
    assert_eq!(&lights[0].direction[..3], &[0.0, 1.0, 0.0]);
    assert!((lights[0].direction[3] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
}

#[test]
fn lights_beyond_the_most_a_scene_uses_are_left_out() {
    let many: Vec<SceneLight> = (0..MAX_LIGHTS + 4).map(|k| point([k as f32, 0.0, 0.0])).collect();
    let lights = gpu_lights(&many);
    assert_eq!(lights[MAX_LIGHTS - 1].position[0], (MAX_LIGHTS - 1) as f32);
}

#[test]
fn the_light_always_comes_from_a_unit_direction() {
    for hour in [0.0, 3.0, 5.9, 6.0, 9.0, 12.0, 17.5, 18.0, 21.0, 23.9] {
        let light = light_at(hour);
        assert!((length(light.towards) - 1.0).abs() < 1e-5, "hour {hour}");
    }
}

#[test]
fn the_sun_rises_in_the_east_and_sets_in_the_west() {
    assert!(light_at(7.0).towards[0] > 0.0);
    assert!(light_at(17.0).towards[0] < 0.0);
    assert!(light_at(12.0).towards[0].abs() < 1e-5);
}

#[test]
fn night_has_a_cold_light_and_noon_a_warm_one() {
    assert_eq!(light_at(0.0).colour, [0.16, 0.20, 0.30]);
    let noon = light_at(12.0).colour;
    assert!(noon[0] > noon[2]);
}

#[test]
fn the_sky_is_brighter_by_day_than_by_night() {
    let (day, night) = (light_at(12.0), light_at(0.0));
    let sum = |v: [f32; 3]| v.iter().sum::<f32>();
    assert!(sum(day.ambient) > sum(night.ambient));
    assert!(sum(day.zenith) > sum(night.zenith));
    assert!(sum(day.horizon) > sum(night.horizon));
    assert!(sum(day.below) > sum(night.below));
    assert!(day.lamps == 0.0 && (night.lamps - 1.6).abs() < 1e-6);
}

#[test]
fn the_horizon_glows_at_dusk() {
    let dusk = light_at(18.0).horizon;
    let noon = light_at(12.0).horizon;
    assert!(dusk[0] > noon[0] && dusk[2] < noon[2]);
}

#[test]
fn a_scene_indoors_has_no_haze_and_full_brightness() {
    let g = scene_globals(&camera(), &[point([0.0; 3])], None, (800, 600));
    assert_eq!(g.forward, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!((g.eye[3], g.right[3], g.sun[3], g.ambient[3]), (0.0, 0.0, 0.0, 1.0));
    assert_eq!(g.lights[0].position, [0.0, 0.0, 0.0, 8.0]);
}

#[test]
fn a_scene_outdoors_passes_its_weather_on() {
    let g = scene_globals(&camera(), &[], Some(outdoors(0.0)), (800, 600));
    assert_eq!(g.forward[3], 0.0);
    assert_eq!((g.eye[3], g.right[3], g.sun[3], g.ambient[3]), (0.5, 1.0, 3.0, 0.7));
    assert!((g.sun_colour[3] - 1.6).abs() < 1e-6);
    assert_eq!(&g.sun_colour[..3], &[0.16, 0.20, 0.30]);
}

#[test]
fn the_number_of_lights_given_is_capped_at_the_most_the_shader_takes() {
    let many: Vec<SceneLight> = (0..MAX_LIGHTS + 5).map(|_| point([0.0; 3])).collect();
    assert_eq!(scene_globals(&camera(), &many, None, (800, 600)).forward[3], MAX_LIGHTS as f32);
}

#[test]
fn the_sides_of_the_picture_are_as_long_as_the_view_angle_says() {
    let g = scene_globals(&camera(), &[], None, (800, 600));
    let tan = 30f32.to_radians().tan();
    assert!((g.right[0] - tan * 800.0 / 600.0).abs() < 1e-5);
    assert!((g.up[2] - tan).abs() < 1e-5);
    assert_eq!((g.right[1], g.right[2], g.up[0], g.up[1]), (0.0, 0.0, 0.0, 0.0));
    assert_eq!(&g.eye[..3], &[0.0; 3]);
}

#[test]
fn the_view_projection_of_the_globals_reaches_as_far_as_the_camera_needs() {
    let g = scene_globals(&camera(), &[], None, (800, 600));
    let ahead = project(&g.view_proj, [0.0, 100.0, 0.0]);
    let depth = ahead[2] / ahead[3];
    assert!(depth > 0.0 && depth < 1.0);
    let beyond = project(&g.view_proj, [0.0, 300.0, 0.0]);
    assert!(beyond[2] / beyond[3] < 0.0, "the far plane is at 5 + 4 × 50 + 1 metres");
}
