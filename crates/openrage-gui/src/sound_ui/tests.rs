use std::sync::Arc;
use std::time::Duration;

use rage_formats::awc::Pcm;
use rage_mods::Origin;

use super::*;
use crate::audio::Output;

thread_local! {
    static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A window on Slint's testing backend (no display, no event loop) and the thread's app state with default settings
/// and no game.
fn window() -> AppWindow {
    if !READY.with(|r| r.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let app = crate::initial_app(openrage_app::config::Config::default(), None, None);
    APP.with(|a| *a.borrow_mut() = Some(app));
    AppWindow::new().expect("the main window builds")
}

fn pcm(seconds: usize) -> Arc<Pcm> {
    Arc::new(Pcm { sample_rate: 1, channels: 1, samples: vec![0; seconds] })
}

fn item(name: &str, kind: ItemKind) -> Item {
    Item { name: name.into(), kind, size: 0, info: String::new(), entry: None, vpath: None, mark: None, detail: None }
}

fn list(kinds: &[ItemKind]) {
    let items: Vec<Item> = kinds.iter().enumerate().map(|(i, k)| item(&format!("item{i}"), *k)).collect();
    with_app(|a| {
        a.visible = (0..items.len()).collect();
        let location = Location::Search { query: String::new(), summary: String::new() };
        a.listing = Some(Listing { vpath: "sounds.awc".into(), origin: Origin::Base, location, items });
    });
}

/// The selected sound, with a clock standing for its output (so that no sound device is needed).
fn selected_sound(seconds: usize, output_at: Option<Duration>) -> Arc<Pcm> {
    let p = pcm(seconds);
    with_app(|a| {
        a.sound = Some(Arc::clone(&p));
        a.output = output_at.map(|at| Output::silent(Arc::clone(&p), at));
    });
    p
}

#[test]
fn only_sounds_have_neighbours_that_are_sounds() {
    let ui = window();
    list(&[ItemKind::Sound, ItemKind::Sound, ItemKind::File]);
    ui.set_file_selected(1);
    update_sound_neighbours(&ui);
    assert!(ui.get_audio_has_prev() && !ui.get_audio_has_next());
    ui.set_file_selected(0);
    update_sound_neighbours(&ui);
    assert!(!ui.get_audio_has_prev() && ui.get_audio_has_next());
}

#[test]
fn a_list_without_sounds_has_no_neighbours() {
    let ui = window();
    list(&[ItemKind::File, ItemKind::Dir]);
    ui.set_file_selected(0);
    ui.set_audio_has_next(true);
    update_sound_neighbours(&ui);
    assert!(!ui.get_audio_has_prev() && !ui.get_audio_has_next());
}

#[test]
fn stepping_to_something_that_is_no_sound_does_not_move() {
    let ui = window();
    list(&[ItemKind::Sound, ItemKind::File]);
    ui.set_file_selected(0);
    assert!(!step_sound(&ui, 1, true));
    assert!(!step_sound(&ui, -1, true));
    assert!(!step_sound(&ui, 7, false));
    assert!(!with_app(|a| a.play_when_ready));
}

#[test]
fn stepping_without_a_list_does_not_move() {
    let ui = window();
    assert!(!step_sound(&ui, 1, true));
}

#[test]
fn nothing_is_shown_while_no_sound_is_selected() {
    let ui = window();
    ui.set_audio_time("unchanged".into());
    update_sound_ui(&ui);
    seek_sound(&ui, 0.5);
    toggle_sound(&ui);
    assert_eq!(ui.get_audio_time().as_str(), "unchanged");
    assert!(with_app(|a| a.output.is_none()));
}

#[test]
fn the_player_controls_show_the_time_and_the_position() {
    let ui = window();
    selected_sound(120, None);
    with_app(|a| a.sound_start = 30.0);
    update_sound_ui(&ui);
    assert_eq!(ui.get_audio_position(), 0.25);
    assert_eq!(ui.get_audio_time().as_str(), "0:30.0 / 2:00.0");
    assert!(!ui.get_audio_playing());
}

#[test]
fn a_running_output_is_what_the_controls_show() {
    let ui = window();
    selected_sound(100, Some(Duration::from_secs(40)));
    update_sound_ui(&ui);
    assert!(ui.get_audio_playing());
    assert!(ui.get_audio_position() >= 0.4 && ui.get_audio_position() < 0.5);
}

#[test]
fn an_output_of_another_sound_is_not_shown() {
    let ui = window();
    selected_sound(100, Some(Duration::from_secs(40)));
    with_app(|a| a.sound = Some(pcm(100)));
    update_sound_ui(&ui);
    assert!(!ui.get_audio_playing() && ui.get_audio_position() == 0.0);
}

#[test]
fn a_sound_played_to_its_end_goes_back_to_the_start() {
    let ui = window();
    selected_sound(10, Some(Duration::from_secs(10)));
    with_app(|a| a.sound_start = 3.0);
    update_sound_ui(&ui);
    assert!(with_app(|a| a.output.is_none() && a.sound_start == 0.0));
    assert!(!ui.get_audio_playing() && ui.get_audio_position() == 0.0);
}

#[test]
fn seeking_a_stopped_sound_sets_where_it_starts() {
    let ui = window();
    selected_sound(10, None);
    seek_sound(&ui, 0.5);
    assert_eq!(with_app(|a| a.sound_start), 5.0);
    assert_eq!(ui.get_audio_position(), 0.5);
    seek_sound(&ui, 7.0);
    assert_eq!(with_app(|a| a.sound_start), 10.0);
    seek_sound(&ui, -1.0);
    assert_eq!(with_app(|a| a.sound_start), 0.0);
}

#[test]
fn seeking_a_playing_sound_moves_its_output() {
    let ui = window();
    selected_sound(100, Some(Duration::ZERO));
    seek_sound(&ui, 0.75);
    assert_eq!(with_app(|a| a.sound_start), 0.0);
    let at = with_app(|a| a.output.as_ref().unwrap().position());
    assert!(at >= Duration::from_secs(75) && at < Duration::from_secs(76));
    assert!(ui.get_audio_position() >= 0.75);
}

#[test]
fn stopping_drops_the_output_and_the_start() {
    let ui = window();
    selected_sound(10, Some(Duration::from_secs(4)));
    with_app(|a| a.sound_start = 4.0);
    stop_sound(&ui);
    assert!(with_app(|a| a.output.is_none() && a.sound_start == 0.0));
    assert_eq!((ui.get_audio_position(), ui.get_audio_playing()), (0.0, false));
}

#[test]
fn a_playing_sound_is_paused_and_resumed() {
    let ui = window();
    selected_sound(100, Some(Duration::from_secs(10)));
    toggle_sound(&ui);
    assert!(!ui.get_audio_playing());
    assert!(!with_app(|a| a.output.as_ref().unwrap().is_playing()));
    toggle_sound(&ui);
    assert!(ui.get_audio_playing());
}

#[test]
fn resuming_close_to_the_end_starts_again_from_the_beginning() {
    let ui = window();
    selected_sound(10, Some(Duration::from_secs(10) - SOUND_END_MARGIN_DURATION));
    with_app(|a| a.output.as_ref().unwrap().pause());
    toggle_sound(&ui);
    assert!(ui.get_audio_playing());
    assert!(with_app(|a| a.output.as_ref().unwrap().position()) < Duration::from_secs(1));
}

const SOUND_END_MARGIN_DURATION: Duration = Duration::from_millis(40);

#[test]
fn exporting_and_saving_need_something_to_save() {
    let ui = window();
    save_wav(&ui);
    export_sounds(&ui);
    assert!(with_app(|a| a.sound.is_none() && a.listing.is_none()));
}
