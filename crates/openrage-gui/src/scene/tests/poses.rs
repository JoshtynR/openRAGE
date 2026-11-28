use openrage_app::cutscene::Kind;
use rage_formats::clip::{Animation, BoneTrack, TRACK_BONE_ROTATION};

use super::super::*;
use super::support::*;

fn at(p: [f32; 3]) -> Mat4 {
    math::from_trs(p, [0.0, 0.0, 0.0, 1.0], [1.0; 3])
}

/// The mover stands at (3, 4, 0); the root bone (tag 10) turns a quarter about Z over the clip.
fn turning_at_the_spot() -> Animation {
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    let root = BoneTrack { bone: 10, format: 1, track: TRACK_BONE_ROTATION, ..BoneTrack::default() };
    let mut tracks = vec![constant(5, 0, [3.0, 4.0, 0.0, 0.0]), constant(6, 1, [0.0, 0.0, 0.0, 1.0])];
    tracks.push((root, vec![[0.0, 0.0, 0.0, 1.0], [0.0, 0.0, quarter, quarter]]));
    animation(1.0, tracks)
}

fn wearing_a_hat(dict: &ClipDictionary) -> SceneActor {
    let extras = ActorExtras { costumes: Vec::new(), worn: vec![(model("hat", false, 0.0), "head")], paint: None };
    scene_actor(&actor(Kind::Ped, "p"), dict, model("p", true, 0.0), 0, extras)
}

#[test]
fn actors_stand_where_their_mover_says_and_wear_their_accessories_on_the_bone() {
    let dict = dictionary(vec![turning_at_the_spot()]);
    let mut st = state(dict.clone(), vec![wearing_a_hat(&dict)]);
    let posed = pose_actors(&st);
    assert_eq!((posed.shown.len(), posed.poses.len(), posed.worn.len()), (1, 1, 1));
    assert_eq!(&posed.poses[0].0[12..15], &[3.0, 4.0, 0.0]);
    assert_eq!(posed.poses[0].1.as_ref().map(Vec::len), Some(2));
    let hat = posed.worn[0].2;
    assert!((hat[12] - 3.0).abs() < 1e-5 && (hat[13] - 4.0).abs() < 1e-5 && (hat[14] - 1.7).abs() < 1e-5);
    st.time = 1.0;
    let turned = pose_actors(&st).worn[0].2;
    let along_x = math::transform_dir(&turned, [1.0, 0.0, 0.0]);
    assert!(along_x[0].abs() < 1e-4 && (along_x[1] - 1.0).abs() < 1e-4, "the hat turns with the bone: {along_x:?}");
}

#[test]
fn an_actor_without_tracks_in_the_current_section_is_not_in_the_picture() {
    let dict = dictionary(vec![standing([1.0, 0.0, 0.0], 1.0), animation(1.0, Vec::new())]);
    let actors = vec![
        scene_actor_of(&dict, Kind::Prop, model("here", false, 0.0), 0),
        scene_actor_of(&dict, Kind::Prop, model("away", false, 0.0), 1),
    ];
    let st = state(dict, actors);
    let posed = pose_actors(&st);
    assert_eq!(posed.shown.len(), 1);
    assert_eq!(posed.shown[0].preview.name, "here");
    assert!(posed.worn.is_empty());
}

#[test]
fn an_actor_without_a_skeleton_has_a_place_but_no_pose() {
    let dict = dictionary(vec![standing([1.0, 2.0, 3.0], 1.0)]);
    let actors = vec![scene_actor_of(&dict, Kind::Prop, model("rock", false, 0.0), 0)];
    let st = state(dict, actors);
    let posed = pose_actors(&st);
    assert_eq!(&posed.poses[0].0[12..15], &[1.0, 2.0, 3.0]);
    assert!(posed.poses[0].1.is_none());
}

fn placed(name: &str, places: Vec<Mat4>) -> (Arc<ModelPreview>, openrage_app::models::Look, Vec<Mat4>) {
    let p = model(name, false, 0.0);
    let look = p.loaded.default_look();
    (Arc::new(p), look, places)
}

#[test]
fn the_surroundings_shown_are_those_switched_on_with_each_of_their_places() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.surroundings = vec![
        placed("a", vec![at([1.0; 3]), at([2.0; 3])]),
        placed("b", vec![at([3.0; 3])]),
        placed("c", vec![at([4.0; 3])]),
    ];
    st.object_shown = vec![true, false];
    let shown: Vec<(String, f32)> = surroundings_shown(&st).map(|(p, _, t)| (p.name.clone(), t[12])).collect();
    assert_eq!(shown, [("a".to_owned(), 1.0), ("a".to_owned(), 2.0), ("c".to_owned(), 4.0)]);
}

#[test]
fn the_gpu_gets_the_actors_their_accessories_and_the_surroundings() {
    let dict = dictionary(vec![turning_at_the_spot()]);
    let mut st = state(dict.clone(), vec![wearing_a_hat(&dict)]);
    st.surroundings = vec![placed("house", vec![at([9.0; 3]), at([8.0; 3])])];
    let posed = pose_actors(&st);
    let items = posed.gpu_items(&st);
    assert_eq!(items.len(), 4);
    assert!(items[0].skin.is_some() && items[1].skin.is_none() && items[2].skin.is_none());
    assert_eq!(items[3].model[12], 8.0);
    st.show_surroundings = false;
    assert_eq!(pose_actors(&st).gpu_items(&st).len(), 2);
}

#[test]
fn the_software_renderer_draws_the_surroundings_only_in_a_scene_without_actors() {
    let dict = dictionary(vec![standing([0.0; 3], 1.0)]);
    let mut with_actor = state(dict.clone(), vec![scene_actor_of(&dict, Kind::Prop, model("p", false, 0.0), 0)]);
    with_actor.surroundings = vec![placed("house", vec![math::IDENTITY])];
    assert_eq!(pose_actors(&with_actor).soft_items(&with_actor).len(), 1);
    let mut map = state(ClipDictionary::default(), Vec::new());
    map.surroundings = vec![placed("house", vec![math::IDENTITY; 3])];
    assert_eq!(pose_actors(&map).soft_items(&map).len(), 3);
    map.show_surroundings = false;
    assert!(pose_actors(&map).soft_items(&map).is_empty());
}

fn status(actors: usize, missing: (usize, usize), effects: (usize, usize), problems: &[&str]) -> String {
    let problems: Vec<String> = problems.iter().map(|p| (*p).to_owned()).collect();
    loaded_status(actors, Missing { model: missing.0, clip: missing.1 }, effects.0, effects.1, &problems)
}

const HINT: &str = " · drag to turn the free camera, scroll to zoom, Space plays";

#[test]
fn the_status_counts_actors_and_ends_with_the_controls() {
    assert_eq!(status(3, (0, 0), (0, 0), &[]), format!("3 actors{HINT}"));
}

#[test]
fn the_status_says_what_is_missing() {
    assert_eq!(status(2, (1, 4), (0, 0), &[]), format!("2 actors · 1 models not found · 4 without animation{HINT}"));
}

#[test]
fn the_status_counts_effects_and_those_without_a_list() {
    assert_eq!(status(1, (0, 0), (5, 0), &[]), format!("1 actors · 5 effects{HINT}"));
    assert_eq!(status(1, (0, 0), (5, 2), &[]), format!("1 actors · 5 effects (2 not in the effect lists){HINT}"));
    assert_eq!(status(1, (0, 0), (0, 2), &[]), format!("1 actors · 0 effects (2 not in the effect lists){HINT}"));
}

#[test]
fn the_status_lists_what_the_game_files_lack() {
    assert_eq!(
        status(1, (0, 0), (0, 0), &["sound a", "sound b"]),
        format!("1 actors · missing in the game's files: sound a, sound b{HINT}")
    );
}

#[test]
fn progress_texts_are_shown_with_their_counts() {
    super::support::headless();
    let win = SceneWindow::new().unwrap();
    let progress = LoadProgress::default();
    assert!(!progress.show(&win), "nothing loads");
    progress.set("Loading the actors' models", 3, 12);
    assert!(progress.show(&win));
    assert_eq!(win.get_load_text().as_str(), "Loading the actors' models 3/12");
    assert_eq!(win.get_load_progress(), 0.25);
    progress.step(6, 12);
    progress.show(&win);
    assert_eq!(win.get_load_progress(), 0.5);
    progress.set("Reading the map …", 0, 0);
    assert!(progress.show(&win));
    assert_eq!((win.get_load_text().as_str(), win.get_load_progress()), ("Reading the map …", -1.0));
    progress.set("", 0, 0);
    assert!(!progress.show(&win));
}
