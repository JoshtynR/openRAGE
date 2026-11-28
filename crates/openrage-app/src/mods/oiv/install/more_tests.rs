use std::io::{Cursor, Write};

use super::*;

fn package(name: &str, version: &str) -> Package {
    let assembly = format!(
        "<package version=\"2.2\" target=\"Five\"><metadata><name>{name}</name>{version}</metadata><content/></package>"
    );
    let mut buf = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut buf);
    zip.start_file("assembly.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(assembly.as_bytes()).unwrap();
    zip.finish().unwrap();
    buf.set_position(0);
    Package::read(buf).unwrap()
}

fn add(target: &str) -> Command {
    Command::Add { source: "s".into(), target: target.into() }
}

#[test]
fn a_group_is_named_after_the_package_and_its_version() {
    let versioned = package("My Mod", "<version><major>1</major><minor>2</minor><tag>Beta</tag></version>");
    assert_eq!(group_name(&versioned), "My Mod 1.2 Beta");
    assert_eq!(group_name(&package("Plain", "")), "Plain");
}

#[test]
fn paths_are_joined_with_forward_slashes_and_without_empty_parts() {
    assert_eq!(norm("a\\b//./c/"), "a/b/c");
    assert_eq!(norm(""), "");
    assert_eq!(norm("."), "");
    assert_eq!(join("", "b"), "b");
    assert_eq!(join("a", ""), "a");
    assert_eq!(join("a", "b"), "a/b");
    assert_eq!(join("", ""), "");
}

#[test]
fn commands_that_could_leave_the_game_folder_are_found() {
    let escaping: Vec<Command> = vec![
        add("..\\x.txt"),
        add("a/../../x"),
        add("C:\\Windows\\x"),
        Command::Delete { target: "../x".into() },
        Command::Archive { path: "..\\x.rpf".into(), create: true, kind: "RPF7".into(), commands: Vec::new() },
        Command::Text { path: "../../.bashrc".into(), create: true, commands: Vec::new() },
        Command::Xml { path: "../x.xml".into(), commands: Vec::new() },
        Command::Pso { path: "../x.ymt".into(), commands: Vec::new() },
    ];
    for cmd in &escaping {
        assert!(escaping_path(cmd).is_some(), "{cmd:?}");
    }
    assert_eq!(escaping_path(&add("..\\x.txt")), Some("..\\x.txt"), "the path as the package wrote it");
}

#[test]
fn ordinary_paths_do_not_escape() {
    for cmd in [add("a/b.txt"), add(".\\a"), add(""), Command::Defragment { archive: "../x".into() }] {
        assert_eq!(escaping_path(&cmd), None, "{cmd:?}");
    }
}

#[test]
fn text_is_decoded_by_its_byte_order_mark_and_encoded_the_same_way() {
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("héllo\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let (text, enc) = decode(&utf16);
    assert_eq!(text, "héllo\n");
    assert_eq!(encode(&text, enc), utf16);
    let bom = b"\xef\xbb\xbfplain\n";
    let (text, enc) = decode(bom);
    assert_eq!(text, "plain\n");
    assert_eq!(encode(&text, enc), bom);
    let (text, enc) = decode(b"caf\xc3\xa9 \xff");
    assert_eq!(text, "café \u{fffd}");
    assert_eq!(encode("é", enc), "é".as_bytes());
    assert_eq!(decode(b"").0, "");
}

#[test]
fn an_odd_trailing_byte_of_a_utf16_text_is_dropped() {
    let (text, _) = decode(&[0xFF, 0xFE, b'a', 0, b'b']);
    assert_eq!(text, "a");
}

#[test]
fn xpath_literals_are_the_quoted_parts() {
    assert_eq!(quoted("/A[@x='1' and @y=\"two\"]"), ["1", "two"]);
    assert_eq!(quoted("/A['']"), [""]);
    assert_eq!(quoted("/A['it\"s']"), ["it\"s"]);
    assert!(quoted("/A['unterminated]").is_empty());
    assert!(quoted("").is_empty());
}

#[test]
fn changed_lines_count_repeats_and_ignore_indentation() {
    assert_eq!(changed_lines("a\na\nb", "a\nb"), (0, 1));
    assert_eq!(changed_lines("a\nb", "a\na\nb"), (1, 0));
    assert_eq!(changed_lines("  a\n\tb", "a\nb"), (0, 0));
    assert_eq!(changed_lines("", "x\ny"), (2, 0));
    assert_eq!(changed_lines("x\ny", ""), (0, 2));
}

#[test]
fn a_file_that_is_not_pso_cannot_be_edited_as_pso() {
    let error = edit_pso(b"<A/>", &[]).unwrap_err().to_string();
    assert!(error.starts_with("not a PSO file"), "{error}");
}

#[test]
fn a_package_without_commands_has_an_empty_plan() {
    let pkg = package("P", "");
    let report = preview(Path::new("game"), None, &pkg).unwrap();
    assert!(report.steps.is_empty() && report.blockers.is_empty() && report.warnings.is_empty());
}
