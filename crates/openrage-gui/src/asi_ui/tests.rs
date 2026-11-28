use slint::Model;

use super::*;
use crate::test_env::{Scratch, main_window};

const LOADER: &[u8] = b"MZ Ultimate ASI Loader";

fn gta5(dir: &Scratch) -> PathBuf {
    let game = dir.path().join("steamapps/common/GTAV");
    dir.write("steamapps/common/GTAV/GTA5.exe", b"MZ");
    game
}

fn open(dir: &Scratch) -> (AppWindow, PathBuf) {
    let ui = main_window();
    let game = gta5(dir);
    with_app(|a| a.game_dir = Some(game.clone()));
    (ui, game)
}

#[cfg(not(windows))]
fn through_proton(dir: &Scratch) {
    dir.write("steamapps/common/GTAV/dinput8.dll", LOADER);
    dir.write(
        "steamapps/appmanifest_9999991.acf",
        b"\"AppState\"\n{\n\t\"appid\"\t\t\"9999991\"\n\t\"installdir\"\t\t\"GTAV\"\n}\n",
    );
    dir.write(
        "steamapps/compatdata/9999991/pfx/user.reg",
        b"WINE REGISTRY Version 2\n\n[Software\\\\Wine\\\\Fonts] 1\n\"x\"=\"y\"\n",
    );
}

fn rows(win: &AsiWindow) -> Vec<(String, String, bool)> {
    let mods = win.get_mods();
    (0..mods.row_count())
        .filter_map(|i| mods.row_data(i))
        .map(|m| (m.name.to_string(), m.size.to_string(), m.enabled))
        .collect()
}

#[test]
fn only_a_gta5_folder_counts_for_asi_mods() {
    let dir = Scratch::new("asi-dir");
    main_window();
    assert_eq!(gta5_dir(), None);
    with_app(|a| a.game_dir = Some(dir.path().to_path_buf()));
    assert_eq!(gta5_dir(), None);
    let game = gta5(&dir);
    with_app(|a| a.game_dir = Some(game.clone()));
    assert_eq!(gta5_dir(), Some(game));
}

#[test]
fn the_menu_entry_follows_the_open_game() {
    let dir = Scratch::new("asi-menu");
    let ui = main_window();
    refresh_asi(&ui);
    assert!(!ui.get_asi_available());
    assert_eq!(ui.get_asi_hint(), "");
    let game = gta5(&dir);
    with_app(|a| a.game_dir = Some(game));
    refresh_asi(&ui);
    assert!(ui.get_asi_available());
    assert_eq!(ui.get_asi_hint(), "");
}

#[test]
fn the_window_lists_the_loader_script_hook_and_mods_of_the_game() {
    let dir = Scratch::new("asi-window");
    let (ui, game) = open(&dir);
    dir.write("steamapps/common/GTAV/dinput8.dll", LOADER);
    dir.write("steamapps/common/GTAV/trainer.asi", &[0; 2048]);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    assert_eq!(win.get_game(), game.display().to_string());
    assert_eq!(
        win.get_summary(),
        "Game: GTA V Legacy\nLoader: dinput8.dll (Ultimate ASI Loader)\nScript Hook V: not installed"
    );
    assert_eq!(win.get_problem(), "Script Hook V (ScriptHookV.dll) is missing: most ASI mods need it.");
    assert_eq!(rows(&win), vec![("trainer.asi".to_owned(), "2.0K".to_owned(), true)]);
    assert!(!win.get_can_fix_proton() && !win.get_proton_set());
}

#[test]
fn a_game_without_a_loader_is_told_to_install_one() {
    let dir = Scratch::new("asi-no-loader");
    let (ui, _) = open(&dir);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    assert_eq!(
        win.get_summary(),
        "Game: GTA V Legacy\nLoader: none for this edition of the game\nScript Hook V: not installed"
    );
    assert_eq!(win.get_problem(), "No ASI loader in the game folder: install one (Script Hook V comes with one).");
    assert!(rows(&win).is_empty());
}

#[test]
fn switching_a_mod_off_puts_it_aside_and_on_brings_it_back() {
    let dir = Scratch::new("asi-toggle");
    let (ui, game) = open(&dir);
    dir.write("steamapps/common/GTAV/trainer.asi", b"MZ");
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    win.invoke_toggled("trainer.asi".into(), false);
    assert_eq!(win.get_status(), "trainer.asi disabled (put aside, not deleted)");
    assert_eq!(rows(&win), vec![("trainer.asi".to_owned(), "2B".to_owned(), false)]);
    assert!(!game.join("trainer.asi").exists());
    win.invoke_toggled("trainer.asi".into(), true);
    assert_eq!(win.get_status(), "trainer.asi enabled");
    assert!(game.join("trainer.asi").is_file());
}

#[test]
fn a_mod_that_cannot_be_switched_is_reported_with_the_reason() {
    let dir = Scratch::new("asi-toggle-bad");
    let (ui, _) = open(&dir);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    win.invoke_toggled("absent.asi".into(), false);
    assert_eq!(win.get_status(), "Cannot change absent.asi: absent.asi is not in the game folder");
    win.invoke_toggled("../evil.asi".into(), true);
    assert!(win.get_status().starts_with("Cannot change ../evil.asi: "), "{}", win.get_status());
}

#[test]
fn refreshing_the_window_clears_the_status() {
    let dir = Scratch::new("asi-refresh");
    let (ui, _) = open(&dir);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    win.set_status("old".into());
    win.invoke_refresh();
    assert_eq!(win.get_status(), "");
}

#[test]
fn a_second_open_reuses_the_window_and_leaving_gta5_hides_it() {
    let dir = Scratch::new("asi-reuse");
    let (ui, _) = open(&dir);
    open_asi_window(&ui);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    assert!(win.window().is_visible());
    with_app(|a| a.game_dir = Some(dir.path().to_path_buf()));
    refresh_asi(&ui);
    assert!(!ui.get_asi_available());
    assert!(!win.window().is_visible());
}

#[cfg(not(windows))]
#[test]
fn a_game_that_runs_through_proton_with_its_own_loader_gets_a_hint() {
    let dir = Scratch::new("asi-proton-hint");
    let (ui, game) = open(&dir);
    through_proton(&dir);
    refresh_asi(&ui);
    assert_eq!(
        ui.get_asi_hint(),
        "ASI mods will not load: Proton uses its own dinput8.dll instead of the ASI loader in the game folder."
    );
    with_app(|a| a.cfg.asi_hint_off.push(game));
    refresh_asi(&ui);
    assert_eq!(ui.get_asi_hint(), "");
}

#[cfg(not(windows))]
#[test]
fn proton_can_be_told_to_load_the_games_loader_and_to_stop() {
    let dir = Scratch::new("asi-proton-fix");
    let (ui, game) = open(&dir);
    through_proton(&dir);
    assert_eq!(fix_proton(&game, true), Ok("Proton now loads the game's dinput8.dll".to_owned()));
    refresh_asi(&ui);
    assert_eq!(ui.get_asi_hint(), "");
    let reg = std::fs::read_to_string(dir.path().join("steamapps/compatdata/9999991/pfx/user.reg")).expect("user.reg");
    assert!(reg.contains("\"dinput8\"=\"native,builtin\""), "{reg}");
    assert_eq!(fix_proton(&game, false), Ok("Proton uses its own dinput8.dll again".to_owned()));
    assert!(
        !std::fs::read_to_string(dir.path().join("steamapps/compatdata/9999991/pfx/user.reg"))
            .expect("user.reg")
            .contains("dinput8")
    );
}

#[cfg(not(windows))]
#[test]
fn the_window_offers_the_fix_and_the_hint_button_applies_it() {
    let dir = Scratch::new("asi-proton-window");
    let (ui, _) = open(&dir);
    through_proton(&dir);
    wire_asi(&ui);
    open_asi_window(&ui);
    let win = asi_window().expect("the ASI window");
    assert!(win.get_can_fix_proton() && !win.get_proton_set());
    assert!(win.get_summary().ends_with("Proton (app 9999991): uses its own dinput8.dll"), "{}", win.get_summary());
    ui.invoke_asi_hint_fix();
    assert_eq!(ui.get_status(), "Proton now loads the game's dinput8.dll");
    assert_eq!(ui.get_asi_hint(), "");
    win.invoke_refresh();
    assert!(!win.get_can_fix_proton() && win.get_proton_set());
    win.invoke_proton(false);
    assert_eq!(win.get_status(), "Proton uses its own dinput8.dll again");
    assert!(win.get_can_fix_proton());
    assert!(ui.get_asi_hint().starts_with("ASI mods will not load"));
}

#[test]
fn proton_cannot_be_set_for_a_game_that_does_not_run_through_it() {
    let dir = Scratch::new("asi-no-proton");
    let (_, game) = open(&dir);
    dir.write("steamapps/common/GTAV/dinput8.dll", LOADER);
    assert_eq!(
        fix_proton(&game, true),
        Err("Cannot change the Proton setting: the game does not run through Proton here".to_owned())
    );
    assert!(fix_proton(dir.path(), true).is_err());
}

#[test]
fn the_hint_button_does_nothing_without_a_gta5_game() {
    let ui = main_window();
    wire_asi(&ui);
    ui.invoke_asi_hint_fix();
    assert_eq!(ui.get_status(), "");
}
