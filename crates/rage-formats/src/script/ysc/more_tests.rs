use super::*;

fn op(name: &str) -> u8 {
    OPCODES.iter().position(|(n, _)| *n == name).unwrap() as u8
}

fn classic_op(name: &str) -> u8 {
    table(Table::Classic).iter().position(|(n, _)| *n == name).unwrap() as u8
}

fn script(code: Vec<u8>) -> Script {
    Script { code, ..Default::default() }
}

fn one(name: &str, operands: &[u8]) -> Instruction {
    let mut code = vec![op(name)];
    code.extend_from_slice(operands);
    let mut list = script(code).disassemble().unwrap();
    assert_eq!(list.len(), 1, "{name}");
    list.remove(0)
}

fn operands_of(name: &str, operands: &[u8]) -> String {
    one(name, operands).operands
}

#[test]
fn the_classic_table_lacks_the_static_u24_opcodes_and_is_bit_set() {
    let classic = table(Table::Classic);
    assert_eq!(classic.len(), OPCODES.len() - 4);
    assert!(classic.iter().all(|(n, _)| !n.starts_with("STATIC_U24") && *n != "IS_BIT_SET"));
    assert_eq!(table(Table::Current).len(), OPCODES.len());
}

#[test]
fn plain_operands_are_decoded_by_their_kind() {
    assert_eq!(operands_of("PUSH_CONST_U8", &[5]), "5");
    assert_eq!(operands_of("PUSH_CONST_U8_U8", &[1, 2]), "1 2");
    assert_eq!(operands_of("PUSH_CONST_U8_U8_U8", &[1, 2, 3]), "1 2 3");
    assert_eq!(operands_of("PUSH_CONST_U32", &[0xFF, 0xFF, 0xFF, 0xFF]), "-1");
    assert_eq!(operands_of("PUSH_CONST_F", &1.5f32.to_le_bytes()), "1.5");
    assert_eq!(operands_of("PUSH_CONST_S16", &[0xFE, 0xFF]), "-2");
    assert_eq!(operands_of("STATIC_U16", &[0x34, 0x12]), "4660");
    assert_eq!(operands_of("PUSH_CONST_U24", &[1, 2, 3]), "197121");
    assert_eq!(operands_of("LEAVE", &[2, 1]), "params 2, returns 1");
    assert_eq!(operands_of("IADD", &[]), "");
}

#[test]
fn calls_and_jumps_record_their_targets() {
    let call = one("CALL", &[0x10, 0x02, 0x00]);
    assert_eq!((call.operands.as_str(), call.targets), ("@0x210", vec![0x210]));
    let back = script(vec![0, 0, 0, op("J"), 0xFD, 0xFF]).disassemble().unwrap();
    assert_eq!(back[3].targets, vec![3]);
    assert_eq!(back[3].operands, "@0x3");
}

#[test]
fn a_native_shows_its_hash_and_counts() {
    let mut s = script(vec![op("NATIVE"), (3 << 2) | 1, 0, 1, op("NATIVE"), 0, 0, 9]);
    s.natives = vec![0xAA, 0xBB];
    let code = s.disassemble().unwrap();
    assert_eq!(code[0].operands, "0x00000000000000BB  args 3, returns 1");
    assert_eq!(code[1].operands, "0x0000000000000000  args 0, returns 0");
}

#[test]
fn enter_carries_the_function_name_without_its_terminator() {
    let named = one("ENTER", &[1, 4, 0, 4, b'a', b'b', b'c', 0]);
    assert_eq!(named.operands, "params 1, locals 4");
    assert_eq!(named.function.as_deref(), Some("abc"));
    let unnamed = one("ENTER", &[0, 0, 0, 0]);
    assert_eq!(unnamed.function, None);
    let only_nul = one("ENTER", &[0, 0, 0, 1, 0]);
    assert_eq!(only_nul.function, None);
}

#[test]
fn a_switch_lists_its_cases_with_targets_relative_to_each_case() {
    let mut code = vec![op("SWITCH"), 2];
    code.extend(10i32.to_le_bytes());
    code.extend(6i16.to_le_bytes());
    code.extend((-1i32).to_le_bytes());
    code.extend(2i16.to_le_bytes());
    code.extend([0, 0, 0]);
    let s = script(code);
    let list = s.disassemble().unwrap();
    assert_eq!(list[0].operands, "10: @0xe, -1: @0x10");
    assert_eq!(list[0].targets, vec![14, 16]);
    assert_eq!(list.len(), 4);
    assert_eq!(s.check().unwrap(), 4);
}

#[test]
fn an_unknown_opcode_names_its_position() {
    let err = script(vec![0, 0xFF]).disassemble().unwrap_err();
    assert_eq!(err, ScriptError::UnknownOpcode { opcode: 0xFF, at: 1 });
    assert_eq!(err.to_string(), "unknown opcode 255 at 0x1");
}

#[test]
fn the_classic_table_ends_before_the_current_one() {
    let past = table(Table::Classic).len() as u8;
    let s = script(vec![past]);
    assert!(s.disassemble_with(Table::Current).is_ok());
    assert_eq!(s.disassemble_with(Table::Classic), Err(ScriptError::UnknownOpcode { opcode: past, at: 0 }));
}

#[test]
fn operands_cut_off_by_the_end_of_the_code_are_an_error() {
    let cases: [(&str, Vec<u8>); 7] = [
        ("PUSH_CONST_U32", vec![1, 2]),
        ("PUSH_CONST_U8", vec![]),
        ("NATIVE", vec![1, 2]),
        ("J", vec![1]),
        ("CALL", vec![1, 2]),
        ("ENTER", vec![0, 0, 0, 5, b'a']),
        ("SWITCH", vec![2, 0, 0, 0, 0, 0, 0]),
    ];
    for (name, tail) in cases {
        let mut code = vec![op(name)];
        code.extend(tail);
        let err = script(code).disassemble().unwrap_err();
        assert_eq!(err, ScriptError::PastEnd { name: name.to_owned(), at: 0 }, "{name}");
    }
    let err = ScriptError::PastEnd { name: "J".into(), at: 16 };
    assert_eq!(err.to_string(), "J at 0x10 runs past the end");
}

#[test]
fn a_switch_without_its_count_byte_is_an_error() {
    assert_eq!(script(vec![op("SWITCH")]).disassemble(), Err(ScriptError::PastEnd { name: "SWITCH".into(), at: 0 }));
}

#[test]
fn the_table_that_decodes_the_whole_code_is_detected() {
    let mut s = script(vec![classic_op("SWITCH"), 0]);
    assert_eq!(s.detect_table(), Some(Table::Classic));
    s.table = s.detect_table();
    assert_eq!(s.disassemble().unwrap()[0].name, "SWITCH");
    assert_eq!(script(vec![op("NOP")]).detect_table(), Some(Table::Current));
    assert_eq!(script(vec![0xFF]).detect_table(), None);
}

#[test]
fn a_jump_into_an_instruction_fails_the_check() {
    let mut code = vec![op("J"), 2, 0, op("PUSH_CONST_U32")];
    code.extend([0; 4]);
    let err = script(code).check().unwrap_err();
    assert_eq!(err, ScriptError::BadTarget { name: "J".into(), at: 0, target: 5 });
    assert_eq!(err.to_string(), "J at 0x0 points into an instruction (0x5)");
}

#[test]
fn jumps_and_calls_may_land_on_the_end_but_not_beyond() {
    assert_eq!(script(vec![op("J"), 0, 0]).check().unwrap(), 1);
    assert!(script(vec![op("J"), 1, 0]).check().is_err());
    assert!(script(vec![op("CALL"), 9, 0, 0]).check().is_err());
}

#[test]
fn the_check_fails_when_the_code_does_not_decode() {
    assert_eq!(script(vec![0xFF]).check(), Err(ScriptError::UnknownOpcode { opcode: 0xFF, at: 0 }));
}

#[test]
fn strings_are_read_by_offset_and_listed() {
    let s = Script { strings: b"ab\0cd\0\0ef".to_vec(), ..Default::default() };
    assert_eq!(s.string(0).as_deref(), Some("ab"));
    assert_eq!(s.string(3).as_deref(), Some("cd"));
    assert_eq!(s.string(5).as_deref(), Some(""));
    assert_eq!(s.string(7), None);
    assert_eq!(s.string(99), None);
    assert_eq!(s.all_strings(), ["ab", "cd", "ef"]);
}

fn listing_script() -> Script {
    let mut code = vec![op("ENTER"), 0, 0, 0, 5, b'm', b'a', b'i', b'n', 0];
    code.extend([op("PUSH_CONST_U8"), 0, op("STRING")]);
    code.extend([op("NATIVE"), (4 << 2) | 1, 0, 0]);
    code.extend([op("PUSH_CONST_7"), op("STRING"), op("PUSH_CONST_M1"), op("STRING")]);
    code.extend([op("PUSH_CONST_U8"), 99, op("STRING"), op("LEAVE"), 0, 0]);
    let mut s = script(code);
    s.natives = vec![0x1234];
    s.strings = b"hello\n\0cd\0".to_vec();
    s
}

#[test]
fn the_listing_names_functions_strings_and_natives() {
    let text = listing_script().listing(|h| (h == 0x1234).then(|| "SOME_NATIVE".to_owned())).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "");
    assert_eq!(lines[1], "main:  // @0x0");
    assert_eq!(lines[2], "    000000  ENTER                     params 0, locals 0");
    assert_eq!(lines[4], "    00000c  STRING                      // \"hello\\n\"");
    assert_eq!(lines[5], "    00000d  NATIVE                    0x0000000000001234  args 4, returns 1  // SOME_NATIVE");
    assert_eq!(lines[7], "    000012  STRING                      // \"cd\"");
    assert_eq!(lines[9], "    000014  STRING");
    assert_eq!(lines[11], "    000017  STRING");
    assert_eq!(lines[12], "    000018  LEAVE                     params 0, returns 0");
}

#[test]
fn an_unnamed_function_is_numbered_and_unknown_natives_get_no_comment() {
    let mut s = script(vec![op("ENTER"), 0, 0, 0, 0, op("ENTER"), 0, 0, 0, 0, op("NATIVE"), 0, 0, 0]);
    s.natives = vec![7];
    let text = s.listing(|_| None).unwrap();
    assert!(text.contains("func_0:  // @0x0"), "{text}");
    assert!(text.contains("func_1:  // @0x5"), "{text}");
    assert!(text.trim_end().ends_with("0x0000000000000007  args 0, returns 0"), "{text}");
}

#[test]
fn the_listing_marks_jump_targets_with_labels() {
    let s = script(vec![op("J"), 1, 0, op("NOP"), op("NOP")]);
    let text = s.listing(|_| None).unwrap();
    assert!(text.contains("  @0x4:\n    000004  NOP"), "{text}");
}

#[test]
fn the_listing_of_undecodable_code_is_an_error() {
    assert!(script(vec![0xFF]).listing(|_| None).is_err());
}

#[test]
fn every_error_has_a_message() {
    assert_eq!(ScriptError::NotScript.to_string(), "not a GTA IV script");
    assert_eq!(ScriptError::Truncated { need: 10, have: 4 }.to_string(), "script needs 10 bytes, the file has 4");
    assert_eq!(ScriptError::NoKey.to_string(), "the script is encrypted and no key is loaded");
}

const BASE: u64 = 0x5000_0000;

struct Mem(Vec<u8>);

impl Mem {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }
    fn u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }
    fn ptr(&mut self, at: usize, to: usize) {
        self.put(at, &(BASE + to as u64).to_le_bytes());
    }
    fn res(self) -> Resource {
        Resource { version: 10, system: self.0, graphics: Vec::new() }
    }
}

/// A script of `code` bytes (all NOP) with two natives, two statics, a name and a string table.
fn resource(code: usize) -> Mem {
    let mut m = Mem(vec![0; 0x5100 + code]);
    m.ptr(0x10, 0x100);
    m.ptr(0x100, 0x1000);
    m.ptr(0x108, 0x5000);
    m.u32(0x1C, code as u32);
    m.u32(0x20, 3);
    m.u32(0x24, 2);
    m.u32(0x2C, 2);
    m.ptr(0x30, 0x300);
    m.put(0x300, &7u64.to_le_bytes());
    m.put(0x308, &(-2i64).to_le_bytes());
    m.ptr(0x40, 0x400);
    for (i, hash) in [0x1122_3344_5566_7788u64, 0xFFu64].iter().enumerate() {
        let rotated = hash.rotate_right(((code + i) % 64) as u32);
        m.put(0x400 + i * 8, &rotated.to_le_bytes());
    }
    m.u32(0x58, 0xCAFE);
    m.ptr(0x60, 0x500);
    m.put(0x500, b"my_script\0");
    m.ptr(0x68, 0x180);
    m.ptr(0x180, 0x600);
    m.u32(0x70, 6);
    m.put(0x600, b"hi\0yo\0");
    m
}

#[test]
fn a_script_resource_is_read_with_its_lists_and_strings() {
    let s = parse(&resource(0x10).res()).unwrap();
    assert_eq!((s.name.as_str(), s.name_hash, s.parameters), ("my_script", 0xCAFE, 3));
    assert_eq!(s.statics, [7, -2]);
    assert_eq!(s.natives, [0x1122_3344_5566_7788, 0xFF]);
    assert_eq!(s.code, vec![0; 0x10]);
    assert_eq!(s.all_strings(), ["hi", "yo"]);
    assert_eq!(s.table, Some(Table::Current));
}

#[test]
fn code_and_strings_may_span_several_pages() {
    let mut m = resource(0x4002);
    m.put(0x1000 + 0x3FFF, &[op("PUSH_CONST_0")]);
    m.put(0x5000, &[op("DROP"), op("NOP")]);
    let s = parse(&m.res()).unwrap();
    assert_eq!(s.code.len(), 0x4002);
    assert_eq!(s.code[0x3FFF..], [op("PUSH_CONST_0"), op("DROP"), op("NOP")]);
}

#[test]
fn a_script_without_name_or_strings_has_empty_ones() {
    let mut m = resource(0x10);
    m.put(0x60, &[0; 8]);
    m.u32(0x70, 0);
    let s = parse(&m.res()).unwrap();
    assert_eq!(s.name, "");
    assert!(s.strings.is_empty());
}

#[test]
fn implausible_headers_are_refused() {
    for (at, value) in [(0x1C, (64u32 << 20) + 1), (0x2C, (1 << 16) + 1), (0x24, (1 << 20) + 1), (0x70, (64 << 20) + 1)]
    {
        let mut m = resource(0x10);
        m.u32(at, value);
        match parse(&m.res()) {
            Err(ResourceError::Format(msg)) => assert!(msg.starts_with("implausible script header"), "{msg}"),
            other => panic!("{at:#x}: {other:?}"),
        }
    }
}

#[test]
fn a_page_outside_the_resource_is_an_error() {
    let mut m = resource(0x10);
    m.ptr(0x100, 0x8000);
    assert!(matches!(parse(&m.res()), Err(ResourceError::OutOfBounds { .. })));
    let short = Resource { version: 10, system: vec![0; 0x20], graphics: vec![] };
    assert!(parse(&short).is_err());
}
