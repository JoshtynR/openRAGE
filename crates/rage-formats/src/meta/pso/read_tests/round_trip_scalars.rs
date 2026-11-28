use super::support::{be, lines, parse_spec};
use super::*;

#[test]
fn scalar_fields_are_read_and_written_back_byte_for_byte() {
    let mut def = Def::new("tsscalars");
    let mut d = Vec::new();
    let mut at = |def: &mut Def, name, kind, sub, size, bytes: &[u8]| {
        let o = def.add(name, kind, sub, size, 0);
        put(&mut d, o, bytes);
    };
    at(&mut def, "fbool", BOOL, 0, 1, &[1]);
    at(&mut def, "fsbyte", SBYTE, 0, 1, &[0xFD]);
    at(&mut def, "fubyte", UBYTE, 0, 1, &[200]);
    at(&mut def, "fsshort", SSHORT, 0, 2, &(-300i16).to_be_bytes());
    at(&mut def, "fushort", USHORT, 0, 2, &60000u16.to_be_bytes());
    at(&mut def, "fsint", SINT, 0, 4, &(-70000i32).to_be_bytes());
    // An unsigned integer of subtype 0 is shown as a signed number.
    at(&mut def, "fuint", UINT, 0, 4, &be(4_000_000_000));
    at(&mut def, "fcolor", UINT, 1, 4, &be(0xFF80_00FF));
    at(&mut def, "ffloat", FLOAT, 0, 4, &2.5f32.to_be_bytes());
    at(&mut def, "fhalf", HFLOAT, 0, 2, &(-2i16).to_be_bytes());
    at(&mut def, "fulong", ULONG, 0, 8, &12_345_678_901_234u64.to_be_bytes());
    at(&mut def, "flong", LONG, 0, 8, &5u64.to_be_bytes());
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_be_bytes()).collect::<Vec<u8>>();
    at(&mut def, "fv2", FLOAT2, 0, 8, &floats(&[1.0, 2.0]));
    at(&mut def, "fv3", FLOAT3, 0, 16, &floats(&[1.0, 2.0, 3.0]));
    at(&mut def, "fv4", FLOAT4, 0, 16, &floats(&[1.0, 2.0, 3.0, 4.0]));
    at(&mut def, "fv4v", VEC4V, 0, 16, &floats(&[0.5, 0.25, 0.125, 8.0]));
    let identity: Vec<f32> = (0..16).map(|i| if i % 5 == 0 { 1.0 } else { 0.0 }).collect();
    at(&mut def, "fmat", MATRIX44, 0, 64, &floats(&identity));
    let opaque: Vec<u8> = (0..16).map(|i| i * 17).collect();
    at(&mut def, "fopq", OPAQUE16, 0, 16, &opaque);
    d.resize(def.length(), 0);
    let mut spec = Spec::new(false);
    spec.blocks.push((def.name, d));
    spec.structs.push(def);
    let file = spec.build();
    let pso = parse(&file).unwrap();
    let (xml, errors) = pso.to_xml();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        lines(&[
            "<tsscalars>",
            " <fbool value=\"true\" />",
            " <fsbyte value=\"-3\" />",
            " <fubyte value=\"200\" />",
            " <fsshort value=\"-300\" />",
            " <fushort value=\"60000\" />",
            " <fsint value=\"-70000\" />",
            " <fuint value=\"-294967296\" />",
            " <fcolor value=\"0xFF8000FF\" />",
            " <ffloat value=\"2.5\" />",
            " <fhalf value=\"-2\" />",
            " <fulong value=\"12345678901234\" />",
            " <flong value=\"5\" />",
            " <fv2 x=\"1\" y=\"2\" />",
            " <fv3 x=\"1\" y=\"2\" z=\"3\" />",
            " <fv4 x=\"1\" y=\"2\" z=\"3\" w=\"4\" />",
            " <fv4v x=\"0.5\" y=\"0.25\" z=\"0.125\" w=\"8\" />",
            " <fmat>",
            "  1 0 0 0",
            "  0 1 0 0",
            "  0 0 1 0",
            "  0 0 0 1",
            " </fmat>",
            " <fopq value=\"00112233445566778899AABBCCDDEEFF\" />",
            "</tsscalars>",
        ])
    );
    assert_eq!(pso.from_xml(&xml).unwrap(), file);
    assert_eq!(pso.root_type().as_deref(), Some("tsscalars"));
}

#[test]
fn strings_of_every_subtype_are_read_and_written_back_byte_for_byte() {
    for rdr2 in [false, true] {
        let mut def = Def::new("tsstr");
        let mut d = Vec::new();
        let mut field = |def: &mut Def, name, sub, size, key: u32, bytes: &[u8]| {
            let o = def.add(name, STRING, sub, size, key);
            put(&mut d, o, bytes);
        };
        field(&mut def, "s0", 0, 8, 8 << 16, b"abc");
        field(&mut def, "s1", 1, 8, 0, &pointer(1, 0, rdr2));
        field(&mut def, "s1empty", 1, 8, 0, &[]);
        field(&mut def, "s2", 2, 8, 0, &pointer(1, 6, rdr2));
        field(&mut def, "s2empty", 2, 8, 0, &pointer(1, 12, rdr2));
        let mut counted = pointer(1, 13, rdr2).to_vec();
        // GTA V writes the size with the terminator first, RDR2 the length.
        counted.extend(if rdr2 { [0, 7, 0, 8] } else { [0, 8, 0, 7] });
        field(&mut def, "s3", 3, 16, 0, &counted);
        field(&mut def, "s3empty", 3, 16, 0, &[]);
        field(&mut def, "s7", 7, 4, 0, &be(nm("somemodel")));
        d.resize(def.length(), 0);
        nm("somemodel");
        let mut spec = Spec::new(rdr2);
        spec.blocks.push((1, b"hello\0world\0\0counted\0".to_vec()));
        spec.blocks.push((def.name, d));
        spec.root = 2;
        spec.structs.push(def);
        let file = spec.build();
        let pso = if rdr2 { parse_rdr2(&file) } else { parse(&file) }.unwrap();
        let (xml, errors) = pso.to_xml();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            xml,
            lines(&[
                "<tsstr>",
                " <s0>abc</s0>",
                " <s1>hello</s1>",
                " <s1empty />",
                " <s2>world</s2>",
                " <s2empty />",
                " <s3>counted</s3>",
                " <s3empty />",
                " <s7>somemodel</s7>",
                "</tsstr>",
            ]),
            "rdr2: {rdr2}"
        );
        assert_eq!(pso.from_xml(&xml).unwrap(), file, "rdr2: {rdr2}");
    }
}

fn enum_spec(rdr2: bool) -> Spec {
    // RDR2 counts the enum subtypes one higher.
    let sub = |s: u8| if rdr2 { s + 1 } else { s };
    let mut def = Def::new("tsenum");
    let mut d = Vec::new();
    let mut put_field = |def: &mut Def, name, kind, sub, size, key, bytes: &[u8]| {
        let o = def.add(name, kind, sub, size, key);
        put(&mut d, o, bytes);
    };
    let (e, f) = (nm("tenum"), nm("tflag"));
    put_field(&mut def, "e32", ENUM, sub(0), 4, e, &be(2));
    put_field(&mut def, "e16", ENUM, sub(1), 2, e, &1u16.to_be_bytes());
    put_field(&mut def, "e8", ENUM, sub(2), 1, e, &[0]);
    put_field(&mut def, "eunk", ENUM, sub(0), 4, e, &be(9));
    let flags = def.info(0, 0, f);
    put_field(&mut def, "fl32", FLAGS, 0, 4, flags, &be(0x21));
    put_field(&mut def, "fl16", FLAGS, 1, 2, flags, &2u16.to_be_bytes());
    put_field(&mut def, "fl8", FLAGS, 2, 1, flags, &[0]);
    let mut wide = be(2).to_vec();
    wide.extend(be(0x20));
    put_field(&mut def, "flwide", FLAGS, 4, 8, 40 << 16 | flags, &wide);
    put_field(&mut def, "flplain", FLAGS, 0, 4, 0xFFF, &be(5));
    put_field(&mut def, "flplain0", FLAGS, 0, 4, 0xFFF, &be(0));
    let mut hex = be(1).to_vec();
    hex.extend(be(0));
    put_field(&mut def, "flhex", FLAGS, 4, 8, 64 << 16 | 0xFFF, &hex);
    d.resize(def.length(), 0);
    let mut spec = Spec::new(rdr2);
    spec.enums.push((e, vec![(nm("ea"), 0), (nm("eb"), 1), (nm("ec"), 2)]));
    spec.enums.push((f, vec![(nm("fa"), 0), (nm("fb"), 1), (nm("fc"), 5), (nm("fhigh"), 37)]));
    spec.blocks.push((def.name, d));
    spec.structs.push(def);
    spec
}

#[test]
fn enums_and_flags_are_read_and_written_back_byte_for_byte() {
    for rdr2 in [false, true] {
        let spec = enum_spec(rdr2);
        let file = spec.build();
        let pso = parse_spec(&spec);
        let (xml, errors) = pso.to_xml();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            xml,
            lines(&[
                "<tsenum>",
                " <e32>ec</e32>",
                " <e16>eb</e16>",
                " <e8>ea</e8>",
                " <eunk>9</eunk>",
                " <fl32>fa fc</fl32>",
                " <fl16>fb</fl16>",
                " <fl8 />",
                " <flwide>fb fhigh</flwide>",
                " <flplain value=\"5\" />",
                " <flplain0 />",
                " <flhex value=\"00000001 00000000\" />",
                "</tsenum>",
            ]),
            "rdr2: {rdr2}"
        );
        assert_eq!(pso.from_xml(&xml).unwrap(), file, "rdr2: {rdr2}");
    }
}

#[test]
fn nested_structures_are_read_inline_and_through_pointers() {
    let mut inner = Def::new("tsinner");
    inner.add("iname", STRING, 7, 4, 0);
    inner.add("ival", SINT, 0, 4, 0);
    let mut derived = Def::new("tsderived");
    derived.add("dval", UINT, 0, 4, 0);
    let mut outer = Def::new("tsouter");
    let (o_inl, o_ptr, o_ptr2, o_null) = (
        outer.add("inl", STRUCTURE, 0, 8, nm("tsinner")),
        outer.add("ptr", STRUCTURE, 3, 8, nm("tsinner")),
        outer.add("ptr2", STRUCTURE, 4, 8, nm("tsinner")),
        outer.add("nullptr", STRUCTURE, 3, 8, nm("tsinner")),
    );
    let mut root = vec![0u8; outer.length()];
    nm("somemodel");
    put(&mut root, o_inl, &be(nm("somemodel")));
    put(&mut root, o_inl + 4, &be(7));
    put(&mut root, o_ptr, &pointer(1, 0, false));
    put(&mut root, o_ptr2, &pointer(2, 0, false));
    let _ = o_null;
    let mut inner_data = be(0).to_vec();
    inner_data.extend((-1i32).to_be_bytes());
    let mut spec = Spec::new(false);
    spec.blocks = vec![(inner.name, inner_data), (derived.name, be(33).to_vec()), (outer.name, root)];
    spec.root = 3;
    spec.structs = vec![inner, derived, outer];
    let file = spec.build();
    let pso = parse(&file).unwrap();
    let (xml, errors) = pso.to_xml();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        lines(&[
            "<tsouter>",
            " <inl>",
            "  <iname>somemodel</iname>",
            "  <ival value=\"7\" />",
            " </inl>",
            " <ptr type=\"tsinner\">",
            "  <iname />",
            "  <ival value=\"-1\" />",
            " </ptr>",
            " <ptr2 type=\"tsderived\">",
            "  <dval value=\"33\" />",
            " </ptr2>",
            " <nullptr />",
            "</tsouter>",
        ])
    );
    assert_eq!(pso.from_xml(&xml).unwrap(), file);
}
