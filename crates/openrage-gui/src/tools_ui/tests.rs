use openrage_plugins::manifest::{Field, FieldKind, Tool};
use slint::Model;

use super::*;
use crate::test_env::main_window;

fn field(id: &str, kind: FieldKind, default: &str, choices: &[&str]) -> Field {
    Field {
        id: id.into(),
        label: format!("Label {id}"),
        kind,
        default: default.into(),
        choices: choices.iter().map(|c| (*c).to_owned()).collect(),
    }
}

fn tool(fields: Vec<Field>) -> plugins::ToolRef {
    plugins::ToolRef {
        plugin_id: "demo".into(),
        plugin_name: "Demo plugin".into(),
        tool: Tool { id: "convert".into(), title: "Converter".into(), description: "Converts things".into(), fields },
    }
}

fn install(tools: Vec<plugins::ToolRef>) {
    TOOLS.with(|t| *t.borrow_mut() = tools);
}

#[test]
fn the_tools_menu_is_empty_without_plugins() {
    let ui = main_window();
    install(vec![tool(vec![])]);
    refresh_tool_menu(&ui);
    assert_eq!(ui.get_plugin_tools().row_count(), 0);
    assert!(TOOLS.with(|t| t.borrow().is_empty()));
}

#[test]
fn a_tool_window_is_drawn_from_the_declared_fields() {
    let ui = main_window();
    install(vec![tool(vec![
        field("name", FieldKind::Text, "start", &[]),
        field("mode", FieldKind::Choice, "", &["fast", "slow"]),
        field("pick", FieldKind::Choice, "slow", &["fast", "slow"]),
        field("on", FieldKind::Check, "", &[]),
    ])]);
    open_tool(&ui, 0);
    let win = newest_tool_window().expect("a tool window");
    assert_eq!(win.get_tool_title(), "Converter");
    assert_eq!(win.get_plugin(), "Demo plugin");
    assert_eq!(win.get_description(), "Converts things");
    let fields = win.get_fields();
    let rows: Vec<_> = (0..fields.row_count()).filter_map(|i| fields.row_data(i)).collect();
    assert_eq!(rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [0, 1, 1, 2]);
    assert_eq!(rows.iter().map(|r| r.value.to_string()).collect::<Vec<_>>(), ["start", "fast", "slow", "false"]);
    assert_eq!(rows.iter().map(|r| r.choice_index).collect::<Vec<_>>(), [0, 0, 1, 0]);
    assert_eq!(rows[0].label, "Label name");
    assert_eq!(rows[1].choices.row_count(), 2);
    assert_eq!(rows[1].choices.row_data(1).as_deref(), Some("slow"));
    assert!(win.window().is_visible());
}

#[test]
fn the_window_follows_the_main_window_theme_and_font() {
    let ui = main_window();
    ui.set_theme_mode(2);
    install(vec![tool(vec![])]);
    open_tool(&ui, 0);
    let win = newest_tool_window().expect("a tool window");
    assert_eq!(win.get_theme_mode(), 2);
    assert_eq!(win.get_mono_font(), ui.get_mono_font());
}

#[test]
fn an_index_past_the_menu_opens_nothing() {
    let ui = main_window();
    install(vec![tool(vec![])]);
    open_tool(&ui, 3);
    assert!(newest_tool_window().is_none());
}

#[test]
fn the_menu_entry_opens_the_tool_through_the_callback() {
    let ui = main_window();
    wire_tools(&ui);
    install(vec![tool(vec![])]);
    ui.invoke_open_tool(0);
    assert!(newest_tool_window().is_some());
}

#[test]
fn a_changed_field_keeps_the_window_open_and_its_inputs_editable() {
    let ui = main_window();
    install(vec![tool(vec![field("name", FieldKind::Text, "", &[])])]);
    open_tool(&ui, 0);
    let win = newest_tool_window().expect("a tool window");
    win.invoke_changed(0, "typed".into());
    win.invoke_changed(9, "past the end".into());
    assert!(win.window().is_visible());
    assert_eq!(win.get_error(), "");
}
