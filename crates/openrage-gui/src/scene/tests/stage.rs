use openrage_app::cutscene::Kind;
use rage_formats::clip::Clip;

use super::super::*;
use super::support::*;

fn actors_at(positions: &[[f32; 3]]) -> (ClipDictionary, Vec<SceneActor>) {
    let dict = dictionary(positions.iter().map(|p| standing(*p, 1.0)).collect());
    let actors = (0..positions.len()).map(|i| scene_actor_of(&dict, Kind::Prop, model("p", false, 0.0), i)).collect();
    (dict, actors)
}

#[test]
fn the_free_camera_looks_at_the_box_around_the_actors() {
    let (dict, actors) = actors_at(&[[10.0, 20.0, 0.0], [-4.0, 6.0, 2.0]]);
    assert_eq!(stage_bounds(&dict, &actors), ([-5.0, 5.0, -1.0], [11.0, 21.0, 3.0]));
}

#[test]
fn without_anyone_on_stage_the_box_is_a_small_default() {
    assert_eq!(stage_bounds(&ClipDictionary::default(), &[]), ([-1.0; 3], [1.0; 3]));
}

#[test]
fn an_actor_whose_clip_has_no_tracks_is_not_on_stage() {
    let mut dict = dictionary(vec![standing([100.0, 0.0, 0.0], 1.0), animation(1.0, Vec::new())]);
    dict.clips[1].name = "empty".into();
    let actors: Vec<SceneActor> =
        (0..2).map(|i| scene_actor_of(&dict, Kind::Prop, model("p", false, 0.0), i)).collect();
    assert!(on_stage(&dict, &dict.clips[0], 0.0));
    assert!(!on_stage(&dict, &dict.clips[1], 0.0));
    assert_eq!(stage_bounds(&dict, &actors), ([99.0, -1.0, -1.0], [101.0, 1.0, 1.0]));
}

#[test]
fn a_clip_without_parts_is_always_on_stage() {
    let dict = ClipDictionary::default();
    let clip = Clip { name: "x".into(), parts: Vec::new(), sequential: false };
    assert!(on_stage(&dict, &clip, 0.0));
}

#[test]
fn the_cutscene_camera_follows_its_tracks() {
    let camera_animation = animation(
        1.0,
        vec![
            constant(7, 0, [1.0, 2.0, 3.0, 0.0]),
            constant(8, 1, [0.0, 0.0, 0.0, 1.0]),
            constant(27, 0, [90.0, 0.0, 0.0, 0.0]),
        ],
    );
    let dict = dictionary(vec![camera_animation]);
    let mut st = state(dict, Vec::new());
    assert!(cut_camera(&st).is_none(), "there is no camera clip yet");
    st.camera_clip = Some(0);
    let camera = cut_camera(&st).expect("a camera");
    assert_eq!(camera.eye, [1.0, 2.0, 3.0]);
    assert_eq!((camera.forward, camera.right, camera.up), ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
    assert!((camera.fov - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!((camera.distance, camera.radius), (5.0, 250.0));
}

#[test]
fn a_turned_camera_looks_along_its_turned_axis() {
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    let turned = animation(1.0, vec![constant(7, 0, [0.0; 4]), constant(8, 1, [0.0, 0.0, quarter, quarter])]);
    let mut st = state(dictionary(vec![turned]), Vec::new());
    st.camera_clip = Some(0);
    let camera = cut_camera(&st).unwrap();
    assert!((camera.forward[0] + 1.0).abs() < 1e-5 && camera.forward[1].abs() < 1e-5);
    assert!((camera.fov - 45f32.to_radians()).abs() < 1e-6, "no field of view track: 45 degrees");
}

#[test]
fn a_field_of_view_out_of_range_becomes_45_degrees() {
    for fov in [0.5, 170.0, 400.0] {
        let a = animation(
            1.0,
            vec![constant(7, 0, [0.0; 4]), constant(8, 1, [0.0, 0.0, 0.0, 1.0]), constant(27, 0, [fov, 0.0, 0.0, 0.0])],
        );
        let mut st = state(dictionary(vec![a]), Vec::new());
        st.camera_clip = Some(0);
        assert!((cut_camera(&st).unwrap().fov - 45f32.to_radians()).abs() < 1e-6, "{fov}");
    }
}

#[test]
fn a_camera_clip_without_position_gives_no_camera() {
    let mut st = state(dictionary(vec![animation(1.0, Vec::new())]), Vec::new());
    st.camera_clip = Some(0);
    assert!(cut_camera(&st).is_none());
    st.camera_clip = Some(5);
    assert!(cut_camera(&st).is_none());
}

#[test]
fn the_orbit_camera_looks_at_the_bounds_of_the_scene() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.bounds = ([0.0; 3], [2.0, 2.0, 2.0]);
    let camera = st.free_camera();
    let expected = render::orbit_camera([0.0; 3], [2.0; 3], View::default());
    assert_eq!((camera.eye, camera.forward), (expected.eye, expected.forward));
}

#[test]
fn the_flying_camera_stays_close_to_things_and_takes_the_weather_angle() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.bounds = ([-1000.0; 3], [1000.0; 3]);
    st.fly = Some(Fly::new(&render::fly_camera([5.0, 6.0, 7.0], 0.0, 0.0, 1.0), 1.0));
    let camera = st.free_camera();
    assert_eq!(camera.eye, [5.0, 6.0, 7.0]);
    assert!(camera.distance <= 50.0);
    assert!((camera.radius - 1732.0508).abs() < 0.01, "half the diagonal of the scene: {}", camera.radius);
    assert!((camera.fov - 60f32.to_radians()).abs() < 1e-6);
    st.outdoors = Some(Weather { fov: 90.0, ..Weather::default() });
    assert!((st.free_camera().fov - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn a_track_that_is_not_there_leaves_the_mover_at_the_origin() {
    let dict = dictionary(vec![animation(1.0, vec![constant(99, 0, [1.0; 4])])]);
    assert_eq!(cutscene::mover(&dict, &dict.clips[0], 0.0), math::IDENTITY);
}
