use super::*;

fn error(data: &str) -> String {
    parse(data.as_bytes()).unwrap_err().to_string()
}

/// A section whose only content is `line` inside the block `[name]`; the line is on line 3.
fn in_section(name: &str, line: &str) -> String {
    format!("[SECTION_START]\n[{name}]\n{line}\n[/{name}]\n[SECTION_END]\n")
}

fn section_error(name: &str, line: &str) -> String {
    error(&in_section(name, line))
}

#[test]
fn a_section_inside_a_section_is_an_error() {
    assert_eq!(error("[SECTION_START]\n[SECTION_START]\n"), "line 2: a section starts inside another one");
}

#[test]
fn a_section_end_without_a_start_is_an_error() {
    assert_eq!(error("\n[SECTION_END]\n"), "line 2: a section ends that never started");
}

#[test]
fn a_file_without_sections_is_an_error() {
    assert_eq!(error(""), "no sections ([SECTION_START] … [SECTION_END])");
    assert_eq!(error("[FLAGS]\nX\n[/FLAGS]\n"), "no sections ([SECTION_START] … [SECTION_END])");
}

#[test]
fn an_unfinished_section_is_an_error() {
    assert_eq!(error("[SECTION_START]\n[ANIM]\nb\n[/ANIM]\n"), "the last section has no [SECTION_END]");
}

#[test]
fn a_player_start_needs_three_numbers() {
    let text = "[PLAYER_START]\n1 2\n[/PLAYER_START]\n";
    assert_eq!(error(text), "line 2: unexpected [PLAYER_START] line: 1 2");
    assert_eq!(error("[PLAYER_START]\n1 2 x\n[/PLAYER_START]\n"), "line 2: unexpected [PLAYER_START] line: 1 2 x");
}

#[test]
fn a_subtitle_needs_start_length_and_key() {
    assert_eq!(error("[TEXT]\n1 2\n[/TEXT]\n"), "line 2: unexpected [TEXT] line: 1 2");
    assert_eq!(error("[TEXT]\n1 2 K extra\n[/TEXT]\n"), "line 2: unexpected [TEXT] line: 1 2 K extra");
    assert_eq!(error("[TEXT]\nsoon 2 K\n[/TEXT]\n"), "line 2: unexpected [TEXT] line: soon 2 K");
    assert_eq!(error("[TEXT]\n1 long K\n[/TEXT]\n"), "line 2: unexpected [TEXT] line: 1 long K");
}

#[test]
fn damaged_section_lines_name_the_block_and_the_line() {
    let cases = [
        ("OFFSET", "1 2"),
        ("OFFSET", "1 2 three"),
        ("ORIENT", "turn"),
        ("DURATION", "long"),
        ("MODELS", "0 CS_PhilB"),
        ("MODELS", "x CS_PhilB CS_PhilB_0"),
        ("EFFECTS", "FX_a:b 1 2 3"),
        ("EFFECTS", "FX_a:b 0 0 1 2 0 0 0 0 0 x"),
        ("VEHICLE_DETAILS", "1 2 3"),
        ("VEHICLE_DETAILS", "1 2 3 4 x"),
        ("REMOVE", "nothing"),
        ("REMOVE", "1 2 Model"),
        ("VARIATION", "0 1 2"),
        ("VARIATION", "a b c d"),
        ("PROPS", "1 2"),
        ("PROPS", "1 2 3 4"),
    ];
    for (block, line) in cases {
        assert_eq!(section_error(block, line), format!("line 3: unexpected [{block}] line: {line}"), "{block}");
    }
}

#[test]
fn section_values_are_read() {
    let cut = parse(
        in_section("OFFSET", "1, 2, 3")
            .replace("[SECTION_END]", "[DURATION]\n2500\n[/DURATION]\n[SECTION_END]")
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(cut.sections[0].offset, [1.0, 2.0, 3.0]);
    assert_eq!(cut.sections[0].duration, 2.5);
}

#[test]
fn a_variation_without_time_applies_from_the_start() {
    let cut = parse(in_section("VARIATION", "1 2 3 4").as_bytes()).unwrap();
    assert_eq!(cut.sections[0].variations, [Variation { model: 1, component: 2, drawable: 3, texture: 4, time: 0.0 }]);
    let timed = parse(in_section("VARIATION", "1 2 3 4 1500").as_bytes()).unwrap();
    assert_eq!(timed.sections[0].variations[0].time, 1.5);
}

#[test]
fn lines_of_unknown_blocks_are_ignored() {
    let cut =
        parse(b"[SOMETHING_NEW]\nwhatever\n[/SOMETHING_NEW]\n[SECTION_START]\n[DRAW]\n1 2\n[/DRAW]\n[SECTION_END]\n")
            .unwrap();
    assert_eq!(cut.sections, [Section::default()]);
}

#[test]
fn a_closing_tag_of_another_name_ends_the_block() {
    let cut = parse(b"[FLAGS]\nA\n[/TEXT]\nignored\n[SECTION_START]\n[SECTION_END]\n").unwrap();
    assert_eq!(cut.flags, ["A"]);
}

#[test]
fn text_after_the_last_section_that_is_not_text_ends_the_file() {
    let second = "[SECTION_START]\n[SECTION_END]\n";
    let ascii = parse(format!("{second}NOTE FROM A TOOL\n\t \n{second}").as_bytes()).unwrap();
    assert_eq!(ascii.sections.len(), 2);
    let backslashes = parse(format!("{second}\\\\\n{second}").as_bytes()).unwrap();
    assert_eq!(backslashes.sections.len(), 2, "a backslash is ordinary text");
    let mut bytes = second.as_bytes().to_vec();
    bytes.extend_from_slice(b"\xcd\xcd\n");
    bytes.extend_from_slice(second.as_bytes());
    assert_eq!(parse(&bytes).unwrap().sections.len(), 1);
}

#[test]
fn the_text_ends_at_the_first_nul_byte() {
    let mut bytes = b"[SECTION_START]\n[SECTION_END]\n\0".to_vec();
    bytes.extend_from_slice(b"[SECTION_START]\n[SECTION_END]\n");
    assert_eq!(parse(&bytes).unwrap().sections.len(), 1);
}

#[test]
fn padding_before_the_first_section_is_ignored() {
    let cut = parse(b"\xcd\xcd\n[SECTION_START]\n[SECTION_END]\n").unwrap();
    assert_eq!(cut.sections.len(), 1);
}

#[test]
fn header_lines_become_scenes_and_skip_words() {
    let cut =
        parse(b"[CUTSCENE_HEADER]\n100 200 x 300\n\n7\n[/CUTSCENE_HEADER]\n[SECTION_START]\n[SECTION_END]\n").unwrap();
    assert_eq!(cut.scenes, [vec![100.0, 200.0, 300.0], vec![7.0]]);
}

#[test]
fn a_block_tag_may_miss_its_bracket() {
    let cut = parse(b"[FLAGS\nONE\n[/FLAGS]\n[SECTION_START]\n[SECTION_END]\n").unwrap();
    assert_eq!(cut.flags, ["ONE"]);
}

#[test]
fn a_model_line_with_a_numeric_or_null_fourth_field_has_no_face() {
    let cut = parse(in_section("MODELS", "0 A A_0 NULL\n1 B B_0 0.5\n2 C C_0 C_head_0\n3 D D_0").as_bytes()).unwrap();
    let faces: Vec<Option<&str>> = cut.sections[0].models.iter().map(|m| m.face.as_deref()).collect();
    assert_eq!(faces, [None, None, Some("C_head_0"), None]);
}

#[test]
fn effects_without_a_model_or_bone_are_read() {
    let e = parse_effect("FX_a:effect1_0 -1 -5 1000 500 1 2 3 0.1 0.2 0.3 0 smoke 1.0").unwrap();
    assert_eq!(e.name, "FX_a");
    assert_eq!((e.model, e.bone), (None, 0));
    assert_eq!((e.start, e.end), (1.0, 0.5));
    assert_eq!((e.position, e.rotation), ([1.0, 2.0, 3.0], [0.1, 0.2, 0.3]));
    assert_eq!(parse_effect("FX_a 0 1205 0 0 0 0 0 0 0 0").unwrap().bone, 1205);
    assert!(parse_effect("").is_none());
    assert!(parse_effect("FX_a 0 0 0 0 0 0 0 0 0").is_none(), "nine numbers");
}

#[test]
fn an_effect_that_ends_before_it_starts_ends_when_it_starts() {
    let cut = parse(
        in_section("EFFECTS", "FX_a:b -1 0 3000 1000 0 0 0 0 0 0 0")
            .replace("[SECTION_END]", "[DURATION]\n9000\n[/DURATION]\n[SECTION_END]")
            .as_bytes(),
    )
    .unwrap();
    let placed = cut.effects();
    assert_eq!((placed[0].start, placed[0].end), (3.0, 3.0));
}

#[test]
fn a_cutscene_without_a_matching_header_counts_every_section_as_a_scene() {
    let section = |duration| Section { duration, ..Section::default() };
    let mut cut = Gta4Cutscene { sections: vec![section(1.0), section(2.0), section(4.0)], ..Default::default() };
    assert_eq!(cut.scene_starts(), [0.0, 1.0, 3.0]);
    cut.scenes = vec![vec![0.0, 10.0, 20.0, 30.0]];
    assert_eq!(cut.scene_starts(), [0.0, 0.0, 0.0], "one scene of three sections");
    cut.scenes = vec![vec![0.0, 10.0], vec![0.0, 10.0, 20.0]];
    assert_eq!(cut.scene_starts(), [0.0, 1.0, 1.0]);
    cut.scenes = vec![vec![0.0, 10.0]];
    assert_eq!(cut.scene_starts(), [0.0, 1.0, 3.0], "a header for a different number of sections is not used");
}
