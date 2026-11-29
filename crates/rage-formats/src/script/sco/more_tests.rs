use super::*;
use std::cell::Cell;

fn file(magic: &[u8; 4], statics: u32, globals: u32, body: &[u8], code_len: usize) -> Vec<u8> {
    let mut d = magic.to_vec();
    for w in [code_len as u32, statics, globals, 0, 0x1234] {
        d.extend(w.to_le_bytes());
    }
    d.extend_from_slice(body);
    d
}

fn sco(code: &[u8]) -> Sco {
    let d = file(b"SCR\x0D", 0, 0, code, code.len());
    parse(&d, None).unwrap()
}

fn disassemble(code: &[u8]) -> Vec<Instruction> {
    sco(code).disassemble().unwrap()
}

fn operands(code: &[u8]) -> String {
    let list = disassemble(code);
    assert_eq!(list.len(), 1, "{code:?}");
    list[0].operands.clone()
}

#[test]
fn headers_need_a_known_magic_and_24_bytes() {
    assert!(header(b"SCR").is_none());
    assert!(header(b"XXXX0123456789012345678901234567").is_none());
    let short = file(b"SCR\x0D", 0, 0, &[], 0);
    assert!(header(&short[..23]).is_none());
    let h = header(&short).unwrap();
    assert_eq!(h.format_name(), "SCR 0x0D");
    assert_eq!((h.code_size, h.statics, h.globals, h.flags, h.signature), (0, 0, 0, 0, 0x1234));
}

#[test]
fn parse_rejects_foreign_data_and_truncated_files() {
    assert_eq!(parse(b"nope", None).unwrap_err(), ScriptError::NotScript);
    let mut d = file(b"SCR\x0D", 1, 2, &[0; 10], 4);
    assert_eq!(parse(&d, None).unwrap_err(), ScriptError::Truncated { need: 24 + 4 + 12, have: 34 });
    d.extend([0; 6]);
    assert!(parse(&d, None).is_ok());
}

#[test]
fn code_statics_and_globals_are_split() {
    let mut body = vec![0u8, 1, 2, 3];
    body.extend(10u32.to_le_bytes());
    body.extend(20u32.to_le_bytes());
    body.extend(30u32.to_le_bytes());
    let s = parse(&file(b"SCR\x0D", 2, 1, &body, 4), None).unwrap();
    assert_eq!(s.code, [0, 1, 2, 3]);
    assert_eq!(s.statics, [10, 20]);
    assert_eq!(s.globals, [30]);
}

#[test]
fn an_encrypted_script_is_decrypted_block_by_block() {
    let mut body = vec![0x55u8; 4];
    body.extend((7u32 ^ 0x5555_5555).to_le_bytes());
    body.extend((9u32 ^ 0x5555_5555).to_le_bytes());
    let calls = Cell::new(0);
    let xor = |b: &mut [u8]| {
        calls.set(calls.get() + 1);
        b.iter_mut().for_each(|x| *x ^= 0x55);
    };
    let s = parse(&file(b"scr\x0E", 1, 1, &body, 4), Some(&xor)).unwrap();
    assert_eq!(s.code, [0, 0, 0, 0]);
    assert_eq!((s.statics, s.globals), (vec![7], vec![9]));
    assert_eq!(calls.get(), 3);
    let no_key = parse(&file(b"scr\x0E", 0, 0, &[0], 1), None).unwrap_err();
    assert_eq!(no_key, ScriptError::NoKey);
}

#[test]
fn a_plain_script_is_not_passed_to_the_decryption() {
    let boom = |_: &mut [u8]| panic!("must not decrypt");
    assert!(parse(&file(b"SCR\x0D", 0, 0, &[0], 1), Some(&boom)).is_ok());
}

#[test]
fn simple_opcodes_are_named_and_one_byte_long() {
    let list = disassemble(&[0, 1, 33, 68, 73, 79, 54]);
    let names: Vec<&str> = list.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["NOP", "ADD", "XOR", "NULL", "CATCH", "ABORT", "LOCAL_0"]);
    assert!(list.iter().all(|i| i.operands.is_empty() && i.targets.is_empty()));
}

#[test]
fn opcodes_from_80_push_the_opcode_minus_96() {
    assert_eq!(disassemble(&[80])[0].name, "PUSH_CONST");
    assert_eq!(operands(&[80]), "-16");
    assert_eq!(operands(&[96]), "0");
    assert_eq!(operands(&[255]), "159");
}

#[test]
fn jumps_and_calls_take_an_absolute_address() {
    for (op, name) in [(34u8, "JUMP"), (35, "JUMP_FALSE"), (36, "JUMP_TRUE"), (46, "CALL")] {
        let list = disassemble(&[op, 0x10, 0x01, 0, 0]);
        assert_eq!(list[0].name, name);
        assert_eq!((list[0].operands.as_str(), list[0].targets.clone()), ("@0x110", vec![0x110]));
    }
}

#[test]
fn fixed_operands_are_shown_by_kind() {
    assert_eq!(operands(&[40, 0xFE, 0xFF]), "-2");
    assert_eq!(operands(&[41, 5, 0, 0, 0]), "5");
    assert_eq!(operands(&[41, 0xFF, 0xFF, 0xFF, 0xFF]), "4294967295");
    let mut float = vec![42];
    float.extend(1.5f32.to_le_bytes());
    assert_eq!(operands(&float), "1.5");
    assert_eq!(operands(&[45, 3, 1, 0xCA, 0x1E, 0xCD, 0x2B]), "0x2BCD1ECA 3 1");
    assert_eq!(operands(&[47, 2, 0x34, 0x12]), "2 4660");
    assert_eq!(operands(&[48, 2, 1]), "2 1");
    assert_eq!(disassemble(&[45, 0, 0, 0, 0, 0, 0]).len(), 1);
}

#[test]
fn text_label_opcodes_take_a_byte() {
    let list = disassemble(&[69, 8, 72, 16]);
    assert_eq!((list[0].name.as_str(), list[0].operands.as_str()), ("TEXT_LABEL_ASSIGN_STRING", "8"));
    assert_eq!((list[1].name.as_str(), list[1].operands.as_str()), ("TEXT_LABEL_APPEND_INT", "16"));
}

#[test]
fn a_switch_lists_value_and_address_of_each_case() {
    let mut code = vec![66, 2];
    for (v, a) in [(1u32, 0x20u32), (7, 0x30)] {
        code.extend(v.to_le_bytes());
        code.extend(a.to_le_bytes());
    }
    code.push(0);
    let list = disassemble(&code);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].operands, "1:@0x20 7:@0x30");
    assert_eq!(list[0].targets, vec![0x20, 0x30]);
    assert_eq!(list[1].offset, 18);
}

#[test]
fn a_string_loses_its_terminators_and_escapes_what_needs_it() {
    assert_eq!(operands(&[67, 6, b'a', b'"', b'\n', b'b', 0, 0]), "\"a\\\"\\nb\"");
    assert_eq!(operands(&[67, 0]), "\"\"");
    assert_eq!(disassemble(&[67, 2, b'h', 0, 0])[1].name, "NOP");
}

#[test]
fn instructions_cut_off_by_the_end_are_errors() {
    let cuts: [&[u8]; 8] =
        [&[34, 1, 2], &[40, 1], &[41, 1, 2, 3], &[45, 1, 2, 3, 4, 5], &[47, 1, 2], &[66], &[66, 1, 0, 0], &[67]];
    for code in cuts {
        let err = sco(code).disassemble().unwrap_err();
        assert_eq!(err, ScriptError::PastEnd { name: "instruction".into(), at: 0 }, "{code:?}");
    }
    assert_eq!(sco(&[67, 5, b'a']).disassemble().unwrap_err().to_string(), "instruction at 0x0 runs past the end");
    assert_eq!(sco(&[0, 0, 69]).disassemble().unwrap_err(), ScriptError::PastEnd { name: "instruction".into(), at: 2 });
}

#[test]
fn the_check_finds_a_jump_into_an_instruction() {
    let err = sco(&[34, 2, 0, 0, 0]).check().unwrap_err();
    assert_eq!(err, ScriptError::BadTarget { name: "JUMP".into(), at: 0, target: 2 });
    assert_eq!(err.to_string(), "JUMP at 0x0 points into an instruction (0x2)");
}

#[test]
fn the_check_accepts_targets_on_instructions_and_at_the_end() {
    assert_eq!(sco(&[34, 5, 0, 0, 0, 0]).check(), Ok(2));
    assert_eq!(sco(&[34, 5, 0, 0, 0]).check(), Ok(1));
    assert!(sco(&[34, 6, 0, 0, 0]).check().is_err());
}

#[test]
fn the_listing_numbers_functions_and_labels_targets() {
    let s = sco(&[47, 0, 2, 0, 35, 10, 0, 0, 0, 0, 0, 47, 1, 0, 0]);
    let text = s.listing().unwrap();
    assert_eq!(
        text,
        "\nfunc_0:  // @0x0\n    000000  ENTER                     0 2\n    000004  JUMP_FALSE                @0xa\n    \
         000009  NOP\n  @0xa:\n    00000a  NOP\n\nfunc_1:  // @0xb\n    00000b  ENTER                     1 0\n"
    );
}

#[test]
fn the_listing_of_undecodable_code_is_an_error() {
    assert!(sco(&[34]).listing().is_err());
}

#[test]
fn natives_are_counted_by_hash_in_order() {
    let native = |hash: u32| {
        let mut n = vec![45, 0, 0];
        n.extend(hash.to_le_bytes());
        n
    };
    let code = [native(0xFF), native(0x1), native(0xFF), vec![0]].concat();
    assert_eq!(sco(&code).natives(), [(0x1, 1), (0xFF, 2)]);
    assert!(sco(&[34]).natives().is_empty());
}

#[test]
fn strings_are_listed_once_in_order_of_first_use() {
    let s = |t: &[u8]| {
        let mut v = vec![67, t.len() as u8 + 1];
        v.extend(t);
        v.push(0);
        v
    };
    let code = [s(b"zeta"), s(b""), s(b"alpha"), s(b"zeta"), vec![0]].concat();
    assert_eq!(sco(&code).strings(), ["zeta", "alpha"]);
    assert!(sco(&[34]).strings().is_empty());
}

#[test]
fn a_string_that_ends_in_a_quote_keeps_it() {
    // The strings are listed as the disassembly writes them: escaped, without the enclosing quotes.
    let text = b"say \"hi\"";
    let mut code = vec![67, text.len() as u8 + 1];
    code.extend(text);
    code.extend([0, 0]);
    assert_eq!(sco(&code).strings(), [r#"say \"hi\""#]);
}
