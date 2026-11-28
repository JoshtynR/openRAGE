use std::time::Duration;

use slint::Model;

use super::super::*;
use super::support::*;

fn ped() -> std::sync::Arc<ModelPreview> {
    model(&[("body", "")], Vec::new(), Some(skeleton()))
}

/// A window on a ped whose dictionary has a clip that turns its root and one that moves none of its bones.
fn with_dictionary() -> Harness {
    let h = harness(Content::Model(ped()));
    wire_animation(&h.win, &h.state);
    show_clip_dictionary(&h.win, &h.state, "anims/ped.ycd", dictionary(vec![turning(10, 1.0), turning(99, 2.0)]));
    h
}

fn quarter_turn(m: &rage_formats::math::Mat4) -> bool {
    let x = rage_formats::math::transform_dir(m, [1.0, 0.0, 0.0]);
    x[0].abs() < 1e-5 && (x[1] - 1.0).abs() < 1e-5
}

#[test]
fn a_clip_is_as_long_as_it_says_and_no_clip_has_no_length() {
    let dict = dictionary(vec![turning(10, 1.5)]);
    assert_eq!(anim_state(dict.clone(), None).clip_duration(), 0.0);
    assert_eq!(anim_state(dict.clone(), Some(0)).clip_duration(), 1.5);
    assert_eq!(anim_state(dict, Some(4)).clip_duration(), 0.0);
}

fn posed(time: f32) -> AnimState {
    let dict = dictionary(vec![turning(10, 1.0)]);
    let sk = skeleton();
    let binding = Binding::new(&sk, &dict.animations[0]);
    AnimState { bindings: vec![Some(binding)], time, ..anim_state(dict, Some(0)) }
}

#[test]
fn the_skin_follows_the_animation() {
    let preview = ped();
    let start = posed(0.0).skin(&preview).expect("a pose");
    assert_eq!(start.len(), 2);
    assert!(start.iter().all(|m| rage_formats::math::transform_dir(m, [1.0, 0.0, 0.0]) == [1.0, 0.0, 0.0]));
    let end = posed(1.0).skin(&preview).expect("a pose");
    assert!(quarter_turn(&end[0]) && quarter_turn(&end[1]), "the child follows its parent");
}

#[test]
fn there_is_no_skin_without_a_clip_a_skeleton_or_a_binding() {
    let preview = ped();
    assert!(AnimState { clip: None, ..posed(0.0) }.skin(&preview).is_none());
    assert!(AnimState { clip: Some(3), ..posed(0.0) }.skin(&preview).is_none());
    assert!(AnimState { bindings: Vec::new(), ..posed(0.0) }.skin(&preview).is_none());
    assert!(AnimState { bindings: vec![None], ..posed(0.0) }.skin(&preview).is_none());
    assert!(posed(0.0).skin(&model(&[("body", "")], Vec::new(), None)).is_none());
}

#[test]
fn a_full_path_to_a_clip_dictionary_is_opened_without_a_search() {
    let h = image_harness();
    wire_animation(&h.win, &h.state);
    h.win.invoke_anim_search("  dlc/anims/Move.YCD ".into());
    assert_eq!(h.state.borrow().results, ["dlc/anims/Move.YCD"]);
    let row = h.win.get_anim_results().row_data(0).unwrap();
    assert_eq!((row.name.as_str(), row.info.as_str()), ("Move.YCD", "dlc/anims"));
    assert_eq!(h.win.get_anim_status().as_str(), "");
    h.win.invoke_anim_search("x/clips.#cd".into());
    assert_eq!(h.state.borrow().results, ["x/clips.#cd"]);
}

#[test]
fn a_search_without_a_game_finds_nothing_and_says_so() {
    let h = image_harness();
    wire_animation(&h.win, &h.state);
    h.win.invoke_anim_search("walk".into());
    assert!(h.state.borrow().results.is_empty());
    assert_eq!(h.win.get_anim_results().row_count(), 0);
    assert_eq!(
        h.win.get_anim_status().as_str(),
        "No clip dictionaries match \"walk\" (the search index may still be building)."
    );
    h.win.invoke_anim_search("some/folder/walk.ydr".into());
    assert!(h.state.borrow().results.is_empty());
}

#[test]
fn a_result_that_cannot_be_read_is_reported() {
    let h = image_harness();
    wire_animation(&h.win, &h.state);
    h.win.invoke_anim_search("anims/walk.ycd".into());
    h.win.invoke_anim_open(0);
    assert_eq!(h.win.get_anim_status().as_str(), "Cannot read anims/walk.ycd: no game folder");
    assert!(h.state.borrow().anim.is_none());
}

#[test]
fn opening_a_result_that_is_not_in_the_list_does_nothing() {
    let h = image_harness();
    wire_animation(&h.win, &h.state);
    h.win.set_anim_status("before".into());
    h.win.invoke_anim_open(3);
    assert_eq!(h.win.get_anim_status().as_str(), "before");
}

#[test]
fn closing_the_dictionary_forgets_the_animation() {
    let h = with_dictionary();
    assert!(h.state.borrow().anim.is_some());
    h.win.invoke_anim_open(-1);
    assert!(h.state.borrow().anim.is_none());
    assert_eq!((h.win.get_anim_dictionary().as_str(), h.win.get_anim_clip()), ("", -1));
}

#[test]
fn a_clip_dictionary_is_listed_with_the_length_of_every_clip() {
    let h = with_dictionary();
    let rows: Vec<(String, String)> =
        h.win.get_anim_clips().iter().map(|r| (r.name.to_string(), r.info.to_string())).collect();
    assert_eq!(rows, [("clip0".to_owned(), "1.0 s".to_owned()), ("clip1".to_owned(), "2.0 s".to_owned())]);
    assert_eq!(h.win.get_anim_dictionary().as_str(), "ped.ycd");
    assert_eq!(h.win.get_anim_status().as_str(), "2 clips · anims/ped.ycd");
    let st = h.state.borrow();
    let anim = st.anim.as_ref().expect("an animation state");
    assert!(anim.clip.is_none() && !anim.playing && anim.speed == 1.0);
}

#[test]
fn a_dictionary_with_flagged_animations_warns_about_approximated_motion() {
    let h = image_harness();
    let mut dict = dictionary(vec![turning(10, 1.0)]);
    dict.animations[0].flags = 4;
    show_clip_dictionary(&h.win, &h.state, "ped.ycd", dict);
    assert_eq!(h.win.get_anim_status().as_str(), format!("1 clips · ped.ycd{RDR2_MOTION_NOTE}"));
}

#[test]
fn choosing_a_clip_binds_it_and_counts_the_bones_it_moves() {
    let h = with_dictionary();
    assert!(bind_clip(&h.win.as_weak(), &h.state, 0));
    assert_eq!(h.win.get_anim_status().as_str(), "1 bones animated");
    assert_eq!(h.win.get_anim_clip(), 0);
    let st = h.state.borrow();
    let anim = st.anim.as_ref().unwrap();
    assert!(anim.playing && anim.time == 0.0 && anim.clip == Some(0) && anim.bindings.len() == 1);
}

#[test]
fn a_clip_of_another_skeleton_says_it_moves_nothing() {
    let h = with_dictionary();
    assert!(bind_clip(&h.win.as_weak(), &h.state, 1));
    assert_eq!(h.win.get_anim_status().as_str(), "This clip animates none of the model's bones (different skeleton).");
}

#[test]
fn a_clip_that_does_not_exist_is_not_bound() {
    let h = with_dictionary();
    assert!(!bind_clip(&h.win.as_weak(), &h.state, 7));
    assert!(!bind_clip(&h.win.as_weak(), &h.state, -1));
    assert!(h.state.borrow().anim.as_ref().unwrap().clip.is_none());
    let none = image_harness();
    assert!(!bind_clip(&none.win.as_weak(), &none.state, 0));
}

#[test]
fn a_model_without_a_skeleton_gets_clips_without_bindings() {
    let h = harness(Content::Model(model(&[("a", "")], Vec::new(), None)));
    show_clip_dictionary(&h.win, &h.state, "a.ycd", dictionary(vec![turning(10, 1.0)]));
    assert!(bind_clip(&h.win.as_weak(), &h.state, 0));
    assert_eq!(h.state.borrow().anim.as_ref().unwrap().bindings.len(), 1);
    assert!(h.state.borrow().anim.as_ref().unwrap().bindings[0].is_none());
    assert!(h.win.get_anim_status().as_str().starts_with("This clip animates none"));
}

#[test]
fn the_clip_that_moves_most_of_the_bones_is_the_best() {
    let h = with_dictionary();
    h.win.set_path("anims/ped.ycd".into());
    assert_eq!(best_clip_index(&h.win, &h.state), 0);
    let mut other = dictionary(vec![turning(99, 1.0), turning(20, 1.0)]);
    other.clips[0].name = "first".into();
    h.state.borrow_mut().anim = Some(anim_state(other, None));
    assert_eq!(best_clip_index(&h.win, &h.state), 1);
}

#[test]
fn without_a_dictionary_or_a_skeleton_the_first_clip_is_the_best() {
    let h = image_harness();
    assert_eq!(best_clip_index(&h.win, &h.state), 0);
    let bare = harness(Content::Model(model(&[("a", "")], Vec::new(), None)));
    bare.state.borrow_mut().anim = Some(anim_state(dictionary(vec![turning(10, 1.0)]), None));
    assert_eq!(best_clip_index(&bare.win, &bare.state), 0);
}

#[test]
fn the_controls_show_the_position_in_the_clip() {
    let h = with_dictionary();
    assert!(bind_clip(&h.win.as_weak(), &h.state, 1));
    h.state.borrow_mut().anim.as_mut().unwrap().time = 0.5;
    update_anim_ui(&h.win.as_weak(), &h.state);
    assert_eq!(h.win.get_anim_time().as_str(), "0.50 / 2.00 s");
    assert_eq!(h.win.get_anim_position(), 0.25);
    assert!(h.win.get_anim_playing());
}

#[test]
fn seeking_moves_to_a_fraction_of_the_clip() {
    let h = with_dictionary();
    assert!(bind_clip(&h.win.as_weak(), &h.state, 1));
    wire_animation(&h.win, &h.state);
    h.win.invoke_anim_seek(0.5);
    assert_eq!(h.state.borrow().anim.as_ref().unwrap().time, 1.0);
    assert_eq!(h.win.get_anim_time().as_str(), "1.00 / 2.00 s");
    h.win.invoke_anim_seek(7.0);
    assert_eq!(h.state.borrow().anim.as_ref().unwrap().time, 2.0);
}

#[test]
fn the_speed_menu_picks_a_playback_speed() {
    let h = with_dictionary();
    for (index, speed) in [(0, 0.25), (1, 0.5), (2, 1.0), (3, 2.0), (9, 1.0), (-1, 1.0)] {
        h.win.invoke_anim_speed(index);
        assert_eq!(h.state.borrow().anim.as_ref().unwrap().speed, speed, "{index}");
    }
}

#[test]
fn play_pauses_and_resumes_and_starts_again_from_the_end() {
    let h = with_dictionary();
    let w = h.win.as_weak();
    anim_toggle(&w, &h.state);
    assert!(h.state.borrow().anim.as_ref().unwrap().clip.is_none(), "no clip chosen: nothing to play");
    assert!(bind_clip(&w, &h.state, 0));
    anim_toggle(&w, &h.state);
    assert!(!h.state.borrow().anim.as_ref().unwrap().playing && !h.win.get_anim_playing());
    h.state.borrow_mut().anim.as_mut().unwrap().time = 1.0;
    anim_toggle(&w, &h.state);
    let st = h.state.borrow();
    let anim = st.anim.as_ref().unwrap();
    assert!(anim.playing && anim.time == 0.0);
    assert!(st.anim_timer.running());
}

#[test]
fn toggling_without_a_dictionary_does_nothing() {
    let h = image_harness();
    anim_toggle(&h.win.as_weak(), &h.state);
    assert!(h.state.borrow().anim.is_none());
}

fn tick(h: &Harness) {
    h.state.borrow_mut().anim.as_mut().unwrap().last = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
}

#[test]
fn a_clip_that_is_not_looped_stops_at_its_end() {
    let h = with_dictionary();
    h.win.set_anim_loop(false);
    anim_select(&h.win.as_weak(), &h.state, 0);
    tick(&h);
    let st = h.state.borrow();
    let anim = st.anim.as_ref().unwrap();
    assert_eq!(anim.time, 0.1);
    assert!(anim.playing);
    drop(st);
    h.state.borrow_mut().anim.as_mut().unwrap().time = 0.95;
    tick(&h);
    let st = h.state.borrow();
    assert_eq!(st.anim.as_ref().unwrap().time, 1.0);
    assert!(!st.anim.as_ref().unwrap().playing);
    assert!(!st.anim_timer.running());
}

#[test]
fn a_looped_clip_starts_again() {
    let h = with_dictionary();
    h.win.set_anim_loop(true);
    anim_select(&h.win.as_weak(), &h.state, 0);
    h.state.borrow_mut().anim.as_mut().unwrap().time = 0.95;
    tick(&h);
    let st = h.state.borrow();
    let anim = st.anim.as_ref().unwrap();
    assert!(anim.playing && anim.time < 0.2, "{}", anim.time);
    assert!(st.anim_timer.running());
}
