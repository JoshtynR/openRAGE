use openrage_app::licenses;
use slint::Model;

use super::*;
use crate::test_env::main_window;

fn dep_names(ui: &AppWindow) -> Vec<String> {
    let deps = ui.get_about_deps();
    (0..deps.row_count()).filter_map(|i| deps.row_data(i)).map(|d| d.name.to_string()).collect()
}

#[test]
fn opening_the_dialog_shows_the_version_notice_credits_and_all_crates() {
    let ui = main_window();
    register_about(&ui);
    ui.invoke_about_open();
    assert_eq!(ui.get_about_version(), format!("Version {}", licenses::VERSION));
    assert_eq!(ui.get_about_notice(), licenses::NOTICE_SHORT);
    assert_eq!(ui.get_about_credits().row_count(), licenses::credits().len());
    assert_eq!(ui.get_about_deps().row_count(), licenses::dependencies().len());
    assert!(ui.get_about_deps_summary().starts_with(&format!("{} crates: ", licenses::dependencies().len())));
    assert!(ui.get_about_deps_summary().ends_with(", …"));
    assert!(ui.get_about_visible());
    assert_eq!(ui.get_about_tab(), 0);
    assert_eq!(ui.get_about_selected(), 0);
}

#[test]
fn the_first_crate_is_selected_and_its_text_starts_with_name_version_and_license() {
    let ui = main_window();
    register_about(&ui);
    filter_about(&ui, "");
    let first = &licenses::dependencies()[0];
    let text = ui.get_about_text().to_string();
    assert!(text.starts_with(&format!("{} {}\n{}\n", first.name, first.version, first.license)), "{text:.80}");
}

#[test]
fn filtering_keeps_the_crates_whose_name_or_license_contains_the_text_in_any_case() {
    let ui = main_window();
    register_about(&ui);
    let wanted = licenses::dependencies()[0].name.to_uppercase();
    filter_about(&ui, &format!("  {wanted} "));
    let names = dep_names(&ui);
    assert!(names.iter().any(|n| *n == licenses::dependencies()[0].name));
    assert!(names.iter().all(|n| {
        n.to_lowercase().contains(&wanted.to_lowercase())
            || licenses::dependencies()
                .iter()
                .any(|d| d.name == *n && d.license.to_lowercase().contains(&wanted.to_lowercase()))
    }));
    assert_eq!(ui.get_about_selected(), 0);
}

#[test]
fn a_filter_nothing_matches_clears_the_list_and_the_text() {
    let ui = main_window();
    register_about(&ui);
    filter_about(&ui, "");
    filter_about(&ui, "no crate is called like this ~~");
    assert_eq!(ui.get_about_deps().row_count(), 0);
    assert_eq!(ui.get_about_selected(), -1);
    assert_eq!(ui.get_about_text(), "");
}

#[test]
fn editing_the_filter_through_the_callback_filters() {
    let ui = main_window();
    register_about(&ui);
    ui.invoke_about_filter_edited("no crate is called like this ~~".into());
    assert_eq!(ui.get_about_deps().row_count(), 0);
}

#[test]
fn selecting_a_row_shows_that_crate_and_a_row_past_the_end_does_nothing() {
    let ui = main_window();
    register_about(&ui);
    filter_about(&ui, "");
    let last = licenses::dependencies().len() - 1;
    ui.invoke_about_select(last as i32);
    assert_eq!(ui.get_about_selected(), last as i32);
    let d = &licenses::dependencies()[last];
    assert!(ui.get_about_text().starts_with(&format!("{} {}\n", d.name, d.version)));
    ui.invoke_about_select(last as i32 + 5);
    assert_eq!(ui.get_about_selected(), last as i32);
}

#[test]
fn the_license_texts_replace_the_crate_text_and_select_the_third_tab() {
    let ui = main_window();
    register_about(&ui);
    ui.invoke_about_show("gpl".into());
    assert_eq!(ui.get_about_text(), licenses::gpl_text());
    assert_eq!((ui.get_about_tab(), ui.get_about_selected()), (2, -1));
    ui.invoke_about_show("agpl".into());
    assert_eq!(ui.get_about_text(), licenses::agpl_text());
    ui.invoke_about_show("anything else".into());
    assert_eq!(ui.get_about_text(), licenses::notice());
}
