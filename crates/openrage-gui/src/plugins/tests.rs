use openrage_plugins::{Info, Level, LogLine, Manifest, Outcome, Plugin, Preview, Status, Table, TreeNode, View};

use super::*;
use crate::test_env::Scratch;

fn node(parent: Option<u32>, label: &str, value: &str) -> TreeNode {
    TreeNode { parent, label: label.into(), value: value.into() }
}

fn plugin() -> Plugin {
    let manifest = Manifest::parse(&format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"1.0\"\napi = \"{}\"\n",
        openrage_plugins::API_VERSION
    ))
    .expect("manifest");
    Plugin { dir: PathBuf::from("demo"), manifest, status: Status::Enabled, granted: Vec::new() }
}

fn log(level: Level, message: &str) -> LogLine {
    LogLine { level, message: message.into() }
}

fn outcome(view: Option<View>, log: Vec<LogLine>) -> Outcome<Preview> {
    let info = vec![Info { key: "Kind".into(), value: "demo".into() }];
    Outcome { value: Ok(Preview { info, view }), log, writes: Vec::new() }
}

#[test]
fn renders_trees_and_tables_as_text() {
    let tree = tree_text(&[node(None, "root", ""), node(Some(0), "a", "1"), node(Some(1), "b", "")]);
    assert_eq!(tree, "root\n    a: 1\n        b\n");
    let table = table_text(&["Name".into(), "Size".into()], &[vec!["x.ydr".into(), "12".into()]]);
    assert_eq!(table, "Name   Size\n─────  ────\nx.ydr  12\n");
}

#[test]
fn a_tree_node_whose_parent_is_missing_is_placed_at_the_top() {
    assert_eq!(tree_text(&[node(Some(7), "orphan", "x")]), "    orphan: x\n");
    assert_eq!(tree_text(&[]), "");
}

#[test]
fn table_cells_are_cut_at_sixty_characters_and_columns_padded() {
    let long = "x".repeat(70);
    let text = table_text(&["A".into(), "B".into()], &[vec![long, "é".into()], vec!["short".into(), "y".into()]]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], format!("A{}  B", " ".repeat(59)));
    assert_eq!(lines[1], format!("{}  ─", "─".repeat(60)));
    assert_eq!(lines[2], format!("{}  é", "x".repeat(60)));
    assert_eq!(lines[3], format!("short{}  y", " ".repeat(55)));
}

#[test]
fn only_the_last_five_log_lines_are_shown_as_notes() {
    let lines: Vec<LogLine> = (0..7).map(|i| log(Level::Info, &format!("line {i}"))).collect();
    let notes = log_lines(&lines);
    assert_eq!(notes.len(), 5);
    assert_eq!(notes[0], (String::new(), "info: line 2".to_owned()));
    assert_eq!(notes[4].1, "info: line 6");
    assert_eq!(log_lines(&[log(Level::Warn, "w"), log(Level::Error, "e"), log(Level::Debug, "d")]).len(), 3);
    assert_eq!(log_lines(&[log(Level::Warn, "w")])[0].1, "warning: w");
    assert!(log_lines(&[]).is_empty());
}

#[test]
fn a_text_preview_lists_the_plugin_its_info_and_its_log() {
    let result =
        to_result(&plugin(), outcome(Some(View::Text("body".into())), vec![log(Level::Info, "done")]), "a/b.x")
            .expect("a result");
    assert_eq!(
        result.info,
        vec![
            ("Plugin".to_owned(), "Demo".to_owned()),
            ("Kind".to_owned(), "demo".to_owned()),
            (String::new(), "info: done".to_owned()),
        ]
    );
    assert_eq!(result.text, "body");
    assert!(result.image.is_none() && result.model.is_none());
}

#[test]
fn tree_and_table_previews_become_text() {
    let tree = View::Tree(vec![node(None, "root", "")]);
    assert_eq!(to_result(&plugin(), outcome(Some(tree), vec![]), "x").expect("a result").text, "root\n");
    let table = View::Table(Table { columns: vec!["A".into()], rows: vec![vec!["1".into()]] });
    assert_eq!(to_result(&plugin(), outcome(Some(table), vec![]), "x").expect("a result").text, "A\n─\n1\n");
    assert_eq!(to_result(&plugin(), outcome(None, vec![]), "x").expect("a result").text, "");
}

#[test]
fn an_image_preview_carries_its_pixels() {
    let image = View::Image(openrage_plugins::ImageView { width: 1, height: 1, rgba: vec![1, 2, 3, 4] });
    let result = to_result(&plugin(), outcome(Some(image), vec![]), "x").expect("a result");
    assert_eq!(result.image, Some((1, 1, vec![1, 2, 3, 4])));
    assert_eq!(result.text, "");
}

#[test]
fn a_failed_preview_shows_the_error_and_the_log() {
    let failed = Outcome::<Preview> {
        value: Err(anyhow::anyhow!("trap").context("preview failed")),
        log: vec![log(Level::Error, "boom")],
        writes: Vec::new(),
    };
    let result = to_result(&plugin(), failed, "x").expect("a result");
    assert_eq!(
        result.info,
        vec![
            ("Plugin".to_owned(), "Demo".to_owned()),
            ("Plugin error".to_owned(), "preview failed: trap".to_owned()),
            (String::new(), "error: boom".to_owned()),
        ]
    );
    assert_eq!(result.text, "");
}

#[test]
fn without_loaded_plugins_nothing_is_offered() {
    assert!(file_type("a.xyz").is_none());
    assert!(previews("a.xyz").is_none());
    assert!(action_titles("a.xyz", false).is_empty());
    assert!(action_titles("folder", true).is_empty());
    assert!(action_at("a.xyz", false, 0).is_none());
    assert!(tools().is_empty());
    assert!(rows().is_empty());
    assert!(!is_enabled("demo"));
}

#[test]
fn asking_a_plugin_that_is_not_loaded_reports_it() {
    let game = GameContext { dir: None, keys: None };
    let result = preview("demo", &game, "a.xyz", b"data");
    assert_eq!(result.info, vec![("Plugin error".to_owned(), "plugins are not loaded".to_owned())]);
    assert_eq!(result.text, "");
    let tool = ToolRef {
        plugin_id: "demo".into(),
        plugin_name: "Demo".into(),
        tool: openrage_plugins::manifest::Tool {
            id: "t".into(),
            title: "T".into(),
            description: String::new(),
            fields: Vec::new(),
        },
    };
    let result = run_tool(&tool, &game, &[]);
    assert_eq!(result.error, "plugins are not loaded");
    assert!(result.text.is_empty() && result.rows.is_empty());
}

#[test]
fn a_package_that_cannot_be_read_is_refused() {
    let dir = Scratch::new("plugins-package");
    let junk = dir.write("junk.orp", b"this is not a package");
    assert!(open_package(&junk).is_err());
    assert!(open_package(&dir.path().join("missing.orp")).is_err());
}
