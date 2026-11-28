use std::collections::HashSet;

use slint::Model;

use super::support::MAP;
use crate::xmlview::*;

fn state() -> State {
    let tree = xmltree::parse(MAP).expect("parses");
    let mut entries = Vec::new();
    flatten(&tree, 0, &mut entries);
    State { entries, expanded: HashSet::from([0]), shown: Vec::new(), filter: String::new() }
}

fn labels(rows: &[XmlNodeRow]) -> Vec<(String, i32)> {
    rows.iter().map(|r| (r.label.to_string(), r.depth)).collect()
}

#[test]
fn flattening_numbers_the_nodes_in_document_order_and_links_the_children() {
    let s = state();
    let names: Vec<&str> = s.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(names, ["CMapData · test map", "Entities (2)", "#1 · alpha", "#2 · beta"]);
    assert_eq!(s.entries[0].children, [1]);
    assert_eq!(s.entries[1].children, [2, 3]);
    assert_eq!(s.entries.iter().map(|e| e.depth).collect::<Vec<_>>(), [0, 1, 2, 2]);
}

#[test]
fn an_entry_keeps_its_fields_range_and_a_lowercase_haystack() {
    let s = state();
    let alpha = &s.entries[2];
    assert!(alpha.fields.iter().any(|(k, v)| k == "Flags" && v == "16  (0x10)"), "{:?}", alpha.fields);
    assert_eq!(&MAP[alpha.range.clone()][..6], "<Item>");
    assert!(alpha.haystack.starts_with("#1 · alpha\n"));
    assert!(alpha.haystack.contains("\nflags\t16  (0x10)"));
}

#[test]
fn only_the_expanded_branches_are_listed() {
    let mut s = state();
    let rows = s.rows();
    assert_eq!(labels(&rows), [("CMapData · test map".to_owned(), 0), ("Entities (2)".to_owned(), 1)]);
    assert!(rows[0].expanded && rows[0].expandable);
    assert!(!rows[1].expanded && rows[1].expandable);
    assert!(!rows[0].hit && !rows[1].hit);
    assert_eq!(s.shown, [0, 1]);
}

#[test]
fn expanding_a_node_lists_its_children_below_it() {
    let mut s = state();
    s.expanded.insert(1);
    let rows = s.rows();
    assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert!(!rows[2].expandable && !rows[2].expanded);
    assert_eq!(s.shown, [0, 1, 2, 3]);
}

#[test]
fn a_collapsed_root_lists_only_itself() {
    let mut s = state();
    s.expanded.clear();
    assert_eq!(s.rows().len(), 1);
}

#[test]
fn the_filter_keeps_matching_nodes_and_their_ancestors_and_opens_every_branch() {
    let mut s = state();
    s.filter = "alpha".into();
    let rows = s.rows();
    assert_eq!(
        rows.iter().map(|r| (r.id, r.hit, r.expanded)).collect::<Vec<_>>(),
        [(0, false, true), (1, false, true), (2, true, false)]
    );
    assert_eq!(s.shown, [0, 1, 2]);
}

#[test]
fn the_filter_also_searches_the_field_values() {
    let mut s = state();
    s.filter = "0x10".into();
    s.rows();
    assert_eq!(s.shown, [0, 1, 2]);
    s.filter = "test map".into();
    let rows = s.rows();
    assert_eq!(s.shown, [0]);
    assert!(rows[0].hit);
}

#[test]
fn a_filter_nothing_matches_leaves_no_rows() {
    let mut s = state();
    s.filter = "zzz".into();
    assert!(s.rows().is_empty());
    assert!(s.shown.is_empty());
}

#[test]
fn matches_is_remembered_per_node() {
    let s = State { filter: "beta".into(), ..state() };
    let mut memo = vec![None; s.entries.len()];
    assert!(s.matches(0, &mut memo));
    assert_eq!(memo, [Some(true), Some(true), Some(false), Some(true)]);
}

#[test]
fn the_lines_model_numbers_the_rows_from_one_and_colors_the_spans() {
    let model = Lines { lines: vec!["<a x=\"1\">hi</a>".into(), String::new()] };
    assert_eq!(model.row_count(), 2);
    let line = model.row_data(0).expect("a line");
    assert_eq!(line.number, 1);
    let spans: Vec<(i32, String)> = line.spans.iter().map(|s| (s.kind, s.text.to_string())).collect();
    assert_eq!(spans.concat_text(), "<a x=\"1\">hi</a>");
    assert_eq!(spans.first(), Some(&(0, "<".to_owned())));
    assert!(spans.contains(&(4, "hi".to_owned())));
    assert!(spans.iter().any(|(kind, _)| *kind == 1));
    assert!(spans.iter().any(|(kind, _)| *kind == 2));
    assert!(spans.iter().any(|(kind, _)| *kind == 3));
    let empty = model.row_data(1).expect("an empty line");
    assert_eq!((empty.number, empty.spans.row_count()), (2, 0));
    assert!(model.row_data(2).is_none());
}

trait ConcatText {
    fn concat_text(&self) -> String;
}

impl ConcatText for Vec<(i32, String)> {
    fn concat_text(&self) -> String {
        self.iter().map(|(_, t)| t.as_str()).collect()
    }
}
