use super::super::text::{self, Node, Writer, num, nums};

fn root_of(text: &str) -> Node {
    text::parse(text).unwrap().root
}

fn error_of(text: &str) -> String {
    match text::parse(text) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn the_writer_indents_with_tabs_and_ends_lines_with_crlf() {
    let mut w = Writer::default();
    w.line("Version 1 2");
    w.block("Outer", |w| {
        w.line("A 1");
        w.block("Inner", |w| w.line("B 2"));
    });
    assert_eq!(w.out, "Version 1 2\r\nOuter\r\n{\r\n\tA 1\r\n\tInner\r\n\t{\r\n\t\tB 2\r\n\t}\r\n}\r\n");
}

#[test]
fn closing_more_blocks_than_were_opened_does_not_underflow() {
    let mut w = Writer::default();
    w.close();
    w.line("x");
    assert_eq!(w.out, "}\r\nx\r\n");
}

#[test]
fn numbers_are_written_with_seven_significant_digits() {
    assert_eq!(num(0.00001), "0.00001000");
    assert_eq!(num(-2.5), "-2.50000000");
    assert_eq!(num(1234567.0), "1234567.00000000");
    assert_eq!(num(0.1), "0.10000000");
    assert_eq!(num(f32::INFINITY), "inf");
    assert_eq!(num(f32::NEG_INFINITY), "-inf");
    assert_eq!(num(f32::NAN), "NaN");
}

#[test]
fn several_numbers_are_joined_by_spaces() {
    assert_eq!(nums(&[1.0, 0.5, -0.25]), "1.00000000 0.50000000 -0.25000000");
    assert_eq!(nums(&[]), "");
}

#[test]
fn a_byte_order_mark_and_blank_lines_are_ignored() {
    let doc = text::parse("\u{feff}\n\nVersion 3 4\n\n{\n\n\tKey a b\n\n}\n").unwrap();
    assert_eq!(doc.root.get("Key").unwrap().args(), ["a", "b"]);
    assert_eq!(doc.root.get("Key").unwrap().line, 7);
}

#[test]
fn keys_are_found_in_any_case_and_repeated_keys_are_listed() {
    let root = root_of("Version 1 1\n{\nBone a\nbone b\nOther\n}\n");
    assert_eq!(root.get("BONE").unwrap().arg(0).unwrap(), "a");
    let all: Vec<&str> = root.all("bone").map(|n| n.arg(0).unwrap()).collect();
    assert_eq!(all, ["a", "b"]);
    assert!(root.get("missing").is_none());
    assert_eq!(root.children().len(), 3);
}

#[test]
fn a_line_without_a_block_has_no_children() {
    let root = root_of("Version 1 1\n{\nKey 1\n}\n");
    assert!(root.get("Key").unwrap().children.is_none());
    assert!(root.get("Key").unwrap().children().is_empty());
}

#[test]
fn a_missing_value_names_the_line_and_the_key() {
    let root = root_of("Version 1 1\n{\nEmpty\n}\n");
    let err = root.get("Empty").unwrap().arg(0).unwrap_err().to_string();
    assert_eq!(err, "line 3: Empty needs a value");
}

#[test]
fn numbers_that_are_none_are_reported_with_their_line() {
    let root = root_of("Version 1 1\n{\nA 1 x\nB y\nC 1 2\nD z\n}\n");
    assert_eq!(root.get("A").unwrap().floats().unwrap_err().to_string(), "line 3: x is not a number");
    assert_eq!(root.get("B").unwrap().float().unwrap_err().to_string(), "line 4: y is not a number");
    assert_eq!(root.get("C").unwrap().vec3().unwrap_err().to_string(), "line 5: C needs three numbers");
    assert_eq!(root.get("D").unwrap().int::<u8>().unwrap_err().to_string(), "line 6: z is not a whole number");
}

#[test]
fn vectors_take_their_first_three_numbers() {
    let root = root_of("Version 1 1\n{\nV 1 2 3 4\nI 7\nT true\nF False\nX anything\n}\n");
    assert_eq!(root.get("V").unwrap().vec3().unwrap(), [1.0, 2.0, 3.0]);
    assert_eq!(root.get("I").unwrap().int::<u32>().unwrap(), 7);
    assert!(root.get("T").unwrap().bool().unwrap());
    assert!(!root.get("F").unwrap().bool().unwrap());
    assert!(!root.get("X").unwrap().bool().unwrap());
}

#[test]
fn an_integer_that_overflows_its_type_is_not_a_whole_number() {
    let root = root_of("Version 1 1\n{\nBig 300\n}\n");
    assert!(root.get("Big").unwrap().int::<u8>().is_err());
}

#[test]
fn the_parser_names_the_line_of_each_structural_error() {
    assert_eq!(error_of("Version 1 1\n{\n}\n}\n"), "line 4: a closing brace too many");
    assert_eq!(error_of("}\n"), "line 1: a closing brace too many");
    assert_eq!(error_of("{\n}\n"), "line 1: a block without a name");
    assert_eq!(error_of("Version 1 1\n{\n{\n}\n}\n"), "line 3: a block without a name");
    assert_eq!(error_of("Version 1 1\n{\nA\n"), "the file ends inside a block");
}

#[test]
fn a_file_must_start_with_a_version_line_that_has_a_block() {
    assert_eq!(error_of("Key 1 2\n{\n}\n"), "the file does not start with a Version line");
    assert_eq!(error_of(""), "the file does not start with a Version line");
    assert_eq!(error_of("Version\n{\n}\n"), "line 1: Version needs a value");
    assert_eq!(error_of("Version x 2\n{\n}\n"), "line 1: bad Version line");
    assert_eq!(error_of("Version 1 2\n"), "the Version line has no block");
}

#[test]
fn version_lines_in_any_case_are_accepted() {
    let doc = text::parse("version 165 32\n{\nA 1\n}\n").unwrap();
    assert_eq!(doc.root.get("A").unwrap().line, 3);
}
