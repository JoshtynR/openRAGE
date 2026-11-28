use super::test_support::*;
use super::*;

#[test]
fn capitalize_uppercases_only_the_first_letter() {
    assert_eq!(capitalize("english"), "English");
    assert_eq!(capitalize("ÄPFEL"), "ÄPFEL");
    assert_eq!(capitalize("äpfel"), "Äpfel");
    assert_eq!(capitalize("x"), "X");
}

#[test]
fn capitalize_of_nothing_is_nothing() {
    assert_eq!(capitalize(""), "");
}

#[test]
fn grouped_puts_a_comma_before_every_third_digit() {
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1000), "1,000");
    assert_eq!(grouped(13379), "13,379");
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(100_000), "100,000");
}

#[test]
fn kv_and_note_make_rows_of_text() {
    assert_eq!(kv("Entries", 12), ("Entries".to_owned(), "12".to_owned()));
    assert_eq!(kv("Path", "a/b"), ("Path".to_owned(), "a/b".to_owned()));
    assert_eq!(note("hello"), (String::new(), "hello".to_owned()));
}

#[test]
fn game_dir_is_the_configured_folder() {
    install_app(None);
    assert_eq!(game_dir(), None);
    install_app(Some(Path::new("some/game")));
    assert_eq!(game_dir(), Some(PathBuf::from("some/game")));
}

#[test]
fn an_error_shows_in_the_status_and_the_error_slot() {
    install_app(None);
    let ui = headless();
    show_error(&ui, "It broke".into());
    assert_eq!(ui.get_status_error(), "It broke");
    assert_eq!(ui.get_status(), "It broke");
}

#[test]
fn busy_without_cancel_shows_no_cancel_button() {
    install_app(None);
    let ui = headless();
    set_busy(&ui, true, "Working…".into());
    assert!(ui.get_busy());
    assert!(!ui.get_cancellable());
    assert_eq!(ui.get_status(), "Working…");
    assert!(with_app(|a| a.busy));
}

#[test]
fn a_cancellable_task_offers_cancel_until_it_is_done() {
    install_app(None);
    let ui = headless();
    set_busy_cancellable(&ui, "Extracting…".into());
    assert!(ui.get_busy() && ui.get_cancellable());
    set_busy(&ui, false, String::new());
    assert!(!ui.get_busy() && !ui.get_cancellable());
    assert_eq!(ui.get_status(), "");
    assert!(!with_app(|a| a.busy));
}
