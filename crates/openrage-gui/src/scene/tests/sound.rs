use rage_formats::awc::Pcm;

use super::super::*;
use super::support::*;

fn pcm(seconds: usize) -> Arc<Pcm> {
    Arc::new(Pcm { sample_rate: 1, channels: 1, samples: vec![0; seconds] })
}

/// A scene with a sound on a clock instead of a sound device.
fn with_output(at: u64) -> State {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.audio = Some(pcm(20));
    st.output = Some(crate::audio::Output::silent(pcm(20), Duration::from_secs(at)));
    st
}

#[test]
fn the_sound_runs_along_while_the_scene_plays() {
    let mut st = with_output(0);
    st.output.as_ref().unwrap().pause();
    (st.playing, st.sound_on, st.time) = (true, true, 5.0);
    st.sync_sound();
    let out = st.output.as_ref().unwrap();
    assert!(out.is_playing());
    assert!(out.position() >= Duration::from_secs(5) && out.position() < Duration::from_secs(6));
}

#[test]
fn a_sound_that_is_nearly_in_step_is_not_moved() {
    let mut st = with_output(5);
    (st.playing, st.sound_on, st.time) = (true, true, 5.1);
    st.sync_sound();
    let position = st.output.as_ref().unwrap().position();
    assert!(position >= Duration::from_secs(5) && position < Duration::from_millis(5100));
}

#[test]
fn a_sound_that_is_off_or_a_scene_that_stands_still_pauses_the_sound() {
    for (playing, sound_on) in [(false, true), (true, false), (false, false)] {
        let mut st = with_output(3);
        (st.playing, st.sound_on) = (playing, sound_on);
        st.sync_sound();
        assert!(!st.output.as_ref().unwrap().is_playing(), "{playing} {sound_on}");
    }
}

#[test]
fn nothing_starts_after_the_end_of_the_sound() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.audio = Some(pcm(5));
    (st.playing, st.sound_on, st.time) = (true, true, 9.0);
    st.sync_sound();
    assert!(st.output.is_none());
}

#[test]
fn a_scene_without_sound_has_none_to_sync() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    (st.playing, st.sound_on) = (true, true);
    st.sync_sound();
    assert!(st.output.is_none());
}

fn window_with(st: State) -> (SceneWindow, Shared) {
    headless();
    let win = SceneWindow::new().unwrap();
    let state: Shared = Rc::new(RefCell::new(Some(st)));
    wire(&win, &state);
    (win, state)
}

#[test]
fn the_sound_switch_needs_a_sound() {
    let (win, state) = window_with(state(ClipDictionary::default(), Vec::new()));
    win.invoke_toggle_sound();
    assert!(!win.get_sound_on() && !state.borrow().as_ref().unwrap().sound_on);
}

#[test]
fn the_sound_is_switched_on_and_off_while_the_scene_stands_still() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.audio = Some(pcm(5));
    let (win, state) = window_with(st);
    win.invoke_toggle_sound();
    assert!(win.get_sound_on() && state.borrow().as_ref().unwrap().sound_on);
    assert!(state.borrow().as_ref().unwrap().output.is_none(), "a scene that stands still plays nothing");
    win.invoke_toggle_sound();
    assert!(!win.get_sound_on());
}

#[test]
fn a_key_that_moves_the_flying_camera_starts_the_timer_and_focus_loss_stops_it() {
    let mut st = state(ClipDictionary::default(), Vec::new());
    st.fly = Some(Fly::new(&render::fly_camera([0.0; 3], 0.0, 0.0, 1.0), 10.0));
    let (win, state) = window_with(st);
    win.invoke_key_down("x".into(), false);
    assert!(!state.borrow().as_ref().unwrap().fly_timer.running());
    win.invoke_key_down("W".into(), false);
    assert!(state.borrow().as_ref().unwrap().fly_timer.running());
    win.invoke_focus_lost();
    assert!(!state.borrow().as_ref().unwrap().fly_timer.running());
}

#[test]
fn keys_do_nothing_without_a_flying_camera() {
    let (win, state) = window_with(state(ClipDictionary::default(), Vec::new()));
    win.invoke_key_down("w".into(), false);
    assert!(!state.borrow().as_ref().unwrap().fly_timer.running());
    win.invoke_focus_lost();
}
