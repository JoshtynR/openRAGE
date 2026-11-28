use std::sync::Arc;

use super::*;

fn silence(seconds: usize) -> Arc<Pcm> {
    Arc::new(Pcm { sample_rate: 1, channels: 1, samples: vec![0; seconds] })
}

fn state_with(pcm: Option<Arc<Pcm>>) -> State {
    State { pcm, ..State::default() }
}

fn window() -> PlayerWindow {
    thread_local! {
        static READY: Cell<bool> = const { Cell::new(false) };
    }
    if !READY.with(|r| r.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
    PlayerWindow::new().expect("the player window builds")
}

fn shared(pcm: Option<Arc<Pcm>>) -> Shared {
    Rc::new(RefCell::new(state_with(pcm)))
}

#[test]
fn a_player_without_sound_is_a_millisecond_long() {
    assert_eq!(State::default().total(), 0.001);
}

#[test]
fn the_length_is_that_of_the_sound() {
    assert_eq!(state_with(Some(silence(12))).total(), 12.0);
}

#[test]
fn seeking_while_stopped_sets_where_playback_starts_within_the_sound() {
    let mut s = state_with(Some(silence(10)));
    s.seek(4.0);
    assert_eq!((s.start, s.position()), (4.0, 4.0));
    s.seek(99.0);
    assert_eq!(s.start, 10.0);
    s.seek(-3.0);
    assert_eq!(s.start, 0.0);
}

#[test]
fn a_position_never_passes_the_end() {
    let mut s = state_with(Some(silence(10)));
    s.start = 50.0;
    assert_eq!(s.position(), 10.0);
}

#[test]
fn an_output_that_played_to_its_end_is_not_running() {
    let mut s = state_with(Some(silence(3)));
    s.output = Some(audio::Output::silent(silence(3), Duration::from_secs(3)));
    assert!(s.running().is_none());
    s.start = 1.5;
    assert_eq!(s.position(), 1.5);
}

#[test]
fn seeking_a_running_output_moves_it_and_leaves_the_start_alone() {
    let mut s = state_with(Some(silence(10)));
    s.output = Some(audio::Output::silent(silence(10), Duration::ZERO));
    s.seek(6.0);
    assert_eq!(s.start, 0.0);
    assert!(s.position() >= 6.0 && s.position() < 7.0);
}

#[test]
fn without_sound_the_pictures_still_play_on_a_clock() {
    let mut s = state_with(Some(silence(10)));
    s.start = 2.0;
    s.play();
    let output = s.output.as_ref().expect("an output");
    assert!(output.is_playing() && output.position() >= Duration::from_secs(2));
}

#[test]
fn playing_from_the_end_starts_again_from_the_beginning() {
    let mut s = state_with(Some(silence(10)));
    s.start = 10.0;
    s.play();
    assert!(s.output.as_ref().unwrap().position() < Duration::from_secs(1));
}

#[test]
fn nothing_plays_without_a_sound() {
    let mut s = State::default();
    s.play();
    assert!(s.output.is_none());
}

#[test]
fn the_sound_arrives_and_starts_playing() {
    let win = window();
    let state = shared(None);
    handle(&win, &state, Event::Sound(Pcm { sample_rate: 1, channels: 1, samples: vec![0; 8] }, None));
    assert!(win.get_ready() && win.get_playing());
    assert!(!state.borrow().has_sound, "silence is not played on the sound device");
    assert!(state.borrow().output.is_some());
    assert!(win.get_time().starts_with("0:0"), "{}", win.get_time());
    assert!(win.get_time().ends_with("/ 0:08.0"), "{}", win.get_time());
}

#[test]
fn a_video_that_cannot_be_read_shows_its_error() {
    let win = window();
    handle(&win, &shared(None), Event::Failed("damaged".into()));
    assert_eq!(win.get_error().as_str(), "damaged");
}

#[test]
fn a_new_picture_replaces_the_shown_one() {
    let win = window();
    let picture = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(4, 2);
    handle(&win, &shared(None), Event::Picture(picture));
    let size = win.get_picture().size();
    assert_eq!((size.width, size.height), (4, 2));
}

#[test]
fn refresh_shows_the_position_and_the_length() {
    let win = window();
    let state = shared(Some(silence(120)));
    state.borrow_mut().start = 30.0;
    state.borrow_mut().output = Some(audio::Output::silent(silence(120), Duration::from_secs(30)));
    state.borrow().output.as_ref().unwrap().pause();
    refresh(&win, &state);
    assert!(!win.get_playing());
    assert!((win.get_position() - 0.25).abs() < 0.01);
    assert!(win.get_time().ends_with("/ 2:00.0"), "{}", win.get_time());
}

#[test]
fn a_finished_sound_is_let_go_and_starts_again_when_it_loops() {
    let win = window();
    let state = shared(Some(silence(5)));
    state.borrow_mut().output = Some(audio::Output::silent(silence(5), Duration::from_secs(5)));
    win.set_loop(false);
    refresh(&win, &state);
    assert!(state.borrow().output.is_none() && state.borrow().start == 0.0);
    assert!(!win.get_playing() && win.get_position() == 0.0);
    state.borrow_mut().output = Some(audio::Output::silent(silence(5), Duration::from_secs(5)));
    win.set_loop(true);
    refresh(&win, &state);
    assert!(win.get_playing());
    assert!(state.borrow().output.as_ref().unwrap().position() < Duration::from_secs(1));
}

#[test]
fn refresh_does_nothing_before_the_sound_is_there() {
    let win = window();
    win.set_time("unchanged".into());
    refresh(&win, &shared(None));
    assert_eq!(win.get_time().as_str(), "unchanged");
}

#[test]
fn the_play_button_pauses_and_resumes() {
    let win = window();
    let state = shared(Some(silence(20)));
    wire(&win, &state, u64::MAX);
    win.invoke_toggle();
    assert!(state.borrow().output.is_none(), "not ready: the button does nothing");
    win.set_ready(true);
    win.invoke_toggle();
    assert!(win.get_playing());
    win.invoke_toggle();
    assert!(!win.get_playing());
    win.invoke_toggle();
    assert!(win.get_playing());
}

#[test]
fn stop_goes_back_to_the_beginning() {
    let win = window();
    let state = shared(Some(silence(20)));
    wire(&win, &state, u64::MAX);
    state.borrow_mut().start = 7.0;
    state.borrow_mut().output = Some(audio::Output::silent(silence(20), Duration::from_secs(7)));
    win.invoke_stop();
    assert!(state.borrow().output.is_none());
    assert_eq!((state.borrow().start, win.get_position()), (0.0, 0.0));
    assert!(!win.get_playing());
}

#[test]
fn seeking_by_a_fraction_and_skipping_by_seconds_move_the_position() {
    let win = window();
    let state = shared(Some(silence(100)));
    wire(&win, &state, u64::MAX);
    win.invoke_seek(0.5);
    assert_eq!(state.borrow().start, 50.0);
    assert!((win.get_position() - 0.5).abs() < 1e-6);
    win.invoke_skip(10.0);
    assert_eq!(state.borrow().start, 60.0);
    win.invoke_skip(-100.0);
    assert_eq!(state.borrow().start, 0.0);
    win.invoke_seek(3.0);
    assert_eq!(state.borrow().start, 100.0);
}

#[test]
fn the_volume_of_a_window_is_remembered_for_the_next() {
    let win = window();
    let state = shared(Some(silence(10)));
    wire(&win, &state, u64::MAX);
    win.set_volume(0.25);
    win.invoke_volume_changed();
    assert_eq!(VOLUME.with(Cell::get), 0.25);
}

#[test]
fn closing_a_window_that_is_not_open_does_nothing() {
    forget(u64::MAX - 1);
    set_theme(1);
    set_accent();
    assert!(OPEN.with(|o| o.borrow().is_empty()));
}
