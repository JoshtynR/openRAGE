use super::support::{array_spec, lines, parse_spec};
use super::*;

const ARRAYS_XML: &[&str] = &[
    "<tsarrays>",
    " <nums>",
    "  1 2 3 4 5 6 7 8 9 10",
    "  11 12",
    " </nums>",
    " <inl>1 2 3</inl>",
    " <floats>0.5 -1.25</floats>",
    " <vecs>",
    "  1, 2, 3",
    "  4, 5, 6",
    " </vecs>",
    " <uvs>1, 2</uvs>",
    " <quads>1, 2, 3, 4</quads>",
    " <bytes>1 255</bytes>",
    " <longs>8589934592</longs>",
    " <strs>",
    "  <Item>alpha</Item>",
    "  <Item></Item>",
    " </strs>",
    " <hashes>",
    "  <Item>tsname1</Item>",
    "  <Item>tsname2</Item>",
    " </hashes>",
    " <cstrs>",
    "  <Item>counted</Item>",
    " </cstrs>",
    " <enums>",
    "  <Item>eb</Item>",
    "  <Item>ec</Item>",
    " </enums>",
    " <items itemType=\"tsitem\">",
    "  <Item>",
    "   <ival value=\"1\" />",
    "  </Item>",
    "  <Item>",
    "   <ival value=\"2\" />",
    "  </Item>",
    " </items>",
    " <ptrs>",
    "  <Item type=\"tsitem\">",
    "   <ival value=\"3\" />",
    "  </Item>",
    "  <Item />",
    " </ptrs>",
    " <nested>",
    "  <Item>1 2</Item>",
    "  <Item>3</Item>",
    " </nested>",
    " <nothing />",
    "</tsarrays>",
];

fn arrays_xml() -> String {
    lines(ARRAYS_XML)
}

#[test]
fn arrays_of_every_kind_survive_a_round_trip() {
    nm("tsname1");
    nm("tsname2");
    for rdr2 in [false, true] {
        let spec = array_spec(rdr2);
        let pso = parse_spec(&spec);
        let written = pso.from_xml(&arrays_xml()).unwrap_or_else(|e| panic!("rdr2 {rdr2}: {e}"));
        let again = if rdr2 { parse_rdr2(&written) } else { parse(&written) }.unwrap();
        let (xml, errors) = again.to_xml();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(xml, arrays_xml(), "rdr2: {rdr2}");
        assert_eq!(again.from_xml(&xml).unwrap(), written, "rdr2: {rdr2}");
    }
}

fn map_spec(rdr2: bool) -> Spec {
    let mut item = Def::new("tsitem");
    item.add("ival", UINT, 0, 4, 0);
    let mut spec = Spec::new(rdr2);
    let mut owner = Def::new("tsmaps");
    let (uint, sint) = (owner.info(UINT, 0, 0), owner.info(SINT, 0, 0));
    owner.add("themap", MAP, 1, 24, uint << 16 | sint);
    owner.add("emptymap", MAP, 1, 24, uint << 16 | sint);
    if !rdr2 {
        let mut pair = Def::new("tspair");
        pair.add_named(exact("Key"), UINT, 0, 4, 0);
        pair.add_named(exact("Item"), SINT, 0, 4, 0);
        let mut pair2 = Def::new("tspair2");
        pair2.add_named(exact("Key"), STRING, 2, 8, 0);
        pair2.add_named(exact("Item"), STRING, 2, 8, 0);
        let mut pair3 = Def::new("tspair3");
        pair3.add_named(exact("Key"), UINT, 0, 4, 0);
        pair3.add_named(exact("Item"), STRUCTURE, 0, 4, nm("tsitem"));
        let mut pair4 = Def::new("tspair4");
        pair4.add_named(exact("Key"), USHORT, 0, 4, 0);
        pair4.add_named(exact("Item"), STRUCTURE, 3, 8, nm("tsitem"));
        let s = owner.info(STRING, 2, 0);
        owner.add("strmap", MAP, 1, 24, s << 16 | s);
        let st = owner.info(STRUCTURE, 0, nm("tsitem"));
        owner.add("structmap", MAP, 1, 24, uint << 16 | st);
        let us = owner.info(USHORT, 0, 0);
        let sp = owner.info(STRUCTURE, 3, nm("tsitem"));
        owner.add("ptrmap", MAP, 1, 24, us << 16 | sp);
        spec.structs.extend([pair, pair2, pair3, pair4]);
    }
    spec.blocks = vec![(owner.name, vec![0; owner.length()])];
    spec.structs.extend([item, owner]);
    spec
}

#[test]
fn maps_survive_a_round_trip() {
    nm("mapkeya");
    nm("mapkeyb");
    nm("mapkeyc");
    let themap = [
        " <themap>",
        "  <Item key=\"mapkeya\">",
        "   <Value value=\"5\" />",
        "  </Item>",
        "  <Item key=\"mapkeyb\">",
        "   <Value value=\"-6\" />",
        "  </Item>",
        " </themap>",
        " <emptymap />",
    ];
    let gta_only = [
        " <strmap>",
        "  <Item type=\"String\" key=\"k1\">v1</Item>",
        "  <Item type=\"String\" key=\"k2\"></Item>",
        " </strmap>",
        " <structmap>",
        "  <Item type=\"tsitem\" key=\"mapkeyc\">",
        "   <ival value=\"9\" />",
        "  </Item>",
        " </structmap>",
        " <ptrmap>",
        "  <Item type=\"tsitem\" key=\"0x10\">",
        "   <ival value=\"4\" />",
        "  </Item>",
        " </ptrmap>",
    ];
    for rdr2 in [false, true] {
        let mut body = vec!["<tsmaps>"];
        body.extend(themap);
        if !rdr2 {
            body.extend(gta_only);
        }
        body.push("</tsmaps>");
        let expected = lines(&body);
        let pso = parse_spec(&map_spec(rdr2));
        let written = pso.from_xml(&expected).unwrap_or_else(|e| panic!("rdr2 {rdr2}: {e}"));
        let again = if rdr2 { parse_rdr2(&written) } else { parse(&written) }.unwrap();
        let (xml, errors) = again.to_xml();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(xml, expected, "rdr2: {rdr2}");
        assert_eq!(again.from_xml(&xml).unwrap(), written, "rdr2: {rdr2}");
    }
}
