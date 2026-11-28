use super::*;

pub(super) fn xml_header() -> String {
    format!("{}\n", xml::HEADER)
}

pub(super) fn lines(body: &[&str]) -> String {
    let mut s = xml_header();
    for l in body {
        s.push_str(l);
        s.push('\n');
    }
    s
}

pub(super) fn parse_spec(spec: &Spec) -> Pso {
    let file = spec.build();
    if spec.rdr2 { parse_rdr2(&file) } else { parse(&file) }.unwrap()
}

pub(super) fn read(spec: &Spec) -> (String, Vec<String>) {
    parse_spec(spec).to_xml()
}

/// One structure `tsone` that is the root block; `fill` adds its fields and writes their data.
pub(super) fn one(rdr2: bool, fill: impl FnOnce(&mut Def, &mut Vec<u8>)) -> Spec {
    let mut def = Def::new("tsone");
    let mut data = Vec::new();
    fill(&mut def, &mut data);
    data.resize(data.len().max(def.length()), 0);
    let mut spec = Spec::new(rdr2);
    spec.blocks.push((def.name, data));
    spec.structs.push(def);
    spec
}

pub(super) fn be(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

pub(super) fn array_spec(rdr2: bool) -> Spec {
    let mut item = Def::new("tsitem");
    item.add("ival", UINT, 0, 4, 0);
    let mut d = Def::new("tsarrays");
    let info = |d: &mut Def, kind, sub, key| d.info(kind, sub, key);
    let i = info(&mut d, UINT, 0, 0);
    d.add("nums", ARRAY, 0, 16, i);
    let i = info(&mut d, USHORT, 0, 0);
    d.add("inl", ARRAY, 1, 6, 3 << 16 | i);
    let i = info(&mut d, FLOAT, 0, 0);
    d.add("floats", ARRAY, 0, 16, i);
    let i = info(&mut d, FLOAT3, 0, 0);
    d.add("vecs", ARRAY, 0, 16, i);
    let i = info(&mut d, FLOAT2, 0, 0);
    d.add("uvs", ARRAY, 0, 16, i);
    let i = info(&mut d, FLOAT4, 0, 0);
    d.add("quads", ARRAY, 0, 16, i);
    let i = info(&mut d, UBYTE, 0, 0);
    d.add("bytes", ARRAY, 0, 16, i);
    let i = info(&mut d, ULONG, 0, 0);
    d.add("longs", ARRAY, 0, 16, i);
    let i = info(&mut d, STRING, 2, 0);
    d.add("strs", ARRAY, 0, 16, i);
    let i = info(&mut d, STRING, 7, 0);
    d.add("hashes", ARRAY, 0, 16, i);
    let i = info(&mut d, STRING, 3, 0);
    d.add("cstrs", ARRAY, 0, 16, i);
    let i = info(&mut d, ENUM, 0, nm("tsenum"));
    d.add("enums", ARRAY, 0, 16, i);
    let i = info(&mut d, STRUCTURE, 0, nm("tsitem"));
    d.add("items", ARRAY, 0, 16, i);
    let i = info(&mut d, STRUCTURE, 3, nm("tsitem"));
    d.add("ptrs", ARRAY, 0, 16, i);
    let unum = info(&mut d, UINT, 0, 0);
    let inner = info(&mut d, ARRAY, 0, unum);
    d.add("nested", ARRAY, 1, 32, 2 << 16 | inner);
    d.add("nothing", ARRAY, 0, 16, unum);
    let mut spec = Spec::new(rdr2);
    spec.enums.push((nm("tsenum"), vec![(nm("ea"), 0), (nm("eb"), 1), (nm("ec"), 2)]));
    spec.blocks = vec![(nm("tsitem"), vec![]), (d.name, vec![0; d.length()])];
    spec.root = 2;
    spec.structs = vec![item, d];
    spec
}

pub(super) fn header(block: u32, off: u32, count: u16) -> Vec<u8> {
    let mut h = pointer(block, off, false).to_vec();
    h.extend(count.to_be_bytes());
    h.extend(count.to_be_bytes());
    h
}

pub(super) fn root_only(spec: &Spec) -> Vec<String> {
    read(spec).1
}
