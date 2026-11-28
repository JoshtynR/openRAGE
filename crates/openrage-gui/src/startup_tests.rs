use std::path::PathBuf;

use crate::pick_game_dir;
use crate::test_env::{Scratch, fresh_app};
use crate::{Config, with_app, with_ui};

fn gta5(dir: &Scratch, name: &str) -> PathBuf {
    dir.write(&format!("{name}/GTA5.exe"), b"MZ");
    dir.path().join(name)
}

#[test]
fn without_games_nothing_is_opened_and_nothing_is_asked() {
    assert_eq!(pick_game_dir(&Config::default()), (false, None));
}

#[test]
fn a_single_game_opens_without_asking() {
    let dir = Scratch::new("startup-one");
    let a = gta5(&dir, "a");
    let cfg = Config { games: vec![a.clone()], ..Config::default() };
    assert_eq!(pick_game_dir(&cfg), (false, Some(a)));
}

#[test]
fn several_games_without_a_default_ask_first() {
    let dir = Scratch::new("startup-ask");
    let (a, b) = (gta5(&dir, "a"), gta5(&dir, "b"));
    let cfg = Config { games: vec![a, b], ..Config::default() };
    assert_eq!(pick_game_dir(&cfg), (true, None));
}

#[test]
fn the_default_game_opens_without_asking() {
    let dir = Scratch::new("startup-default");
    let (a, b) = (gta5(&dir, "a"), gta5(&dir, "b"));
    let cfg = Config {
        games: vec![a.clone(), b.clone()],
        default_game: Some(b.clone()),
        game_dir: Some(a),
        ..Config::default()
    };
    assert_eq!(pick_game_dir(&cfg), (false, Some(b)));
}

#[test]
fn a_default_game_that_is_gone_counts_as_none() {
    let dir = Scratch::new("startup-gone");
    let (a, b) = (gta5(&dir, "a"), gta5(&dir, "b"));
    let gone = dir.path().join("gone");
    let cfg = Config { games: vec![a, b], default_game: Some(gone), ..Config::default() };
    assert_eq!(pick_game_dir(&cfg), (true, None));
}

#[test]
fn the_state_at_start_has_no_listing_and_no_selection() {
    fresh_app();
    with_app(|a| {
        assert!(a.listing.is_none() && a.visible.is_empty() && a.selected.is_none());
        assert_eq!((a.sort_column, a.sort_descending, a.filter.as_str()), (0, false, ""));
        assert!(!a.busy && !a.overlay && !a.pending_viewer && !a.play_when_ready);
        assert!(a.game_dir.is_none() && a.keys.is_none() && a.model.is_none());
        assert_eq!(a.preview_generation.load(std::sync::atomic::Ordering::SeqCst), 0);
    });
}

#[test]
fn a_window_that_is_gone_is_not_called() {
    let ui = crate::test_env::main_window();
    let weak = slint::ComponentHandle::as_weak(&ui);
    let mut called = 0;
    with_ui(&weak, |_| called += 1);
    assert_eq!(called, 1);
    drop(ui);
    with_ui(&weak, |_| called += 1);
    assert_eq!(called, 1);
}
