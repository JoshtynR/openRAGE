use super::*;

const BASE: u64 = 0x5000_0000;

fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn run(d1: &[u8], d2: &[u8], codes: &[u8]) -> Vec<Op> {
    read_ops(d1, d2, codes).unwrap()
}

fn message(r: Result<Vec<Op>, ResourceError>) -> String {
    r.unwrap_err().to_string()
}

#[test]
fn a_reader_stops_at_the_end_of_its_data() {
    let mut r = Reader { data: &[1, 2, 3, 4, 5, 6, 7], at: 0 };
    assert_eq!(r.u8().unwrap(), 1);
    assert_eq!(r.u16().unwrap(), 0x0302);
    assert_eq!(r.u32().unwrap(), 0x0706_0504);
    assert_eq!(r.u8().unwrap_err().to_string(), "expression operand data too short");
    let mut short = Reader { data: &[0; 15], at: 0 };
    assert!(short.vec4().is_err());
    assert!(Reader { data: &[], at: 0 }.take(usize::MAX).is_err());
}

#[test]
fn operations_without_operands_are_named_by_their_code() {
    let ops = run(&[], &[], &[0x00, 0x01, 0x02, 0x03, 0x04, 0x10, 0xFF]);
    assert_eq!(
        ops,
        [Op::End, Op::Pop, Op::Dup, Op::Push([0.0; 4]), Op::Push([1.0; 4]), Op::Simple(0x10), Op::Simple(0xFF)]
    );
    assert!(run(&[], &[], &[]).is_empty());
}

#[test]
fn every_track_operation_reads_the_same_operands() {
    for code in [0x06, 0x07, 0x08, 0x09, 0x0A, 0x20, 0x23, 0x26, 0x27, 0x28, 0x29, 0x2A] {
        let d2 = [9, 0, 0x34, 0x12, 24, 2, 3, 1];
        assert_eq!(
            run(&[], &d2, &[code]),
            [Op::Track { kind: code, track: 9, component: 3, defaults: true }],
            "{code:#x}"
        );
    }
}

#[test]
fn variables_and_jumps_skip_their_hashes() {
    let mut d2 = words(&[0xDEAD, 7, 0xBEEF, 8]);
    d2.extend(words(&[1, 2, 3, 4, 5, 6, 7, 8, 9]));
    let ops = run(&[], &d2, &[0x42, 0x43, 0x2B, 0x2C, 0x2D]);
    assert_eq!(ops[..2], [Op::GetVariable(7), Op::SetVariable(8)]);
    assert_eq!(
        ops[2..],
        [Op::Jump { kind: 0x2B, target: 3 }, Op::Jump { kind: 0x2C, target: 6 }, Op::Jump { kind: 0x2D, target: 9 }]
    );
}

#[test]
fn a_spring_takes_176_bytes_of_vector_data() {
    assert_eq!(run(&[0; 176], &[], &[0x0E]), [Op::Spring]);
    assert!(read_ops(&[0; 175], &[], &[0x0E]).is_err());
}

#[test]
fn a_look_at_names_its_axes() {
    let mut d1 = floats(&[1.0, 2.0, 3.0, 4.0]);
    d1.extend(words(&[2, 4, 0, 0]));
    assert_eq!(run(&d1, &[], &[0x3E]), [Op::LookAt { look_axis: 2, up_axis: 4 }]);
    assert!(read_ops(&d1[..31], &[], &[0x3E]).is_err());
}

#[test]
fn operations_cut_off_are_errors() {
    for code in [0x05, 0x0B, 0x06, 0x42, 0x2B, 0x44] {
        assert_eq!(message(read_ops(&[], &[], &[code])), "expression operand data too short", "{code:#x}");
    }
}

/// Values of a blend: vector `k` has `k * 10 + lane` in each lane.
fn blend_values(vectors: usize) -> Vec<u8> {
    let v: Vec<f32> = (0..vectors).flat_map(|k| (0..4).map(move |l| (k * 10 + l) as f32)).collect();
    floats(&v)
}

fn blend(count: u32, weights: u32, infos: &[(u16, u16)], vectors: usize) -> Vec<u8> {
    let mut d = words(&[0, count, weights, 0]);
    infos.iter().for_each(|(t, o)| d.extend([t.to_le_bytes(), o.to_le_bytes()].concat()));
    d.extend(blend_values(vectors));
    d
}

#[test]
fn a_blend_reads_one_lane_per_source_and_each_segment_of_each_axis() {
    let d1 = blend(2, 2, &[(5, 8), (6, 13)], 15);
    let Op::Blend { quaternion, sources } = &run(&d1, &[], &[0x44])[0] else { panic!() };
    assert!(!quaternion);
    assert_eq!(sources.len(), 2);
    let second = &sources[1];
    assert_eq!((second.track, second.component), (6, 3));
    let x = &second.axes[0];
    assert_eq!(x.weights, [1.0, 91.0]);
    assert_eq!(x.offsets, [31.0, 121.0]);
    assert_eq!(x.thresholds, [61.0]);
    let z = &sources[0].axes[2];
    assert_eq!(
        (z.weights.clone(), z.offsets.clone(), z.thresholds.clone()),
        (vec![20.0, 110.0], vec![50.0, 140.0], vec![80.0])
    );
    assert_eq!(sources[0].component, 2);
}

#[test]
fn the_euler_blend_is_a_quaternion() {
    let d1 = blend(1, 1, &[(1, 0)], 6);
    let Op::Blend { quaternion, sources } = &run(&d1, &[], &[0x45])[0] else { panic!() };
    assert!(quaternion);
    assert!(sources[0].axes.iter().all(|a| a.thresholds.is_empty() && a.weights.len() == 1));
}

#[test]
fn a_blend_without_weights_has_one_segment() {
    let d1 = blend(1, 0, &[(1, 4)], 6);
    let Op::Blend { sources, .. } = &run(&d1, &[], &[0x44])[0] else { panic!() };
    assert_eq!(sources[0].axes[1].weights, [10.0]);
    assert_eq!(sources[0].axes[1].offsets, [40.0]);
}

#[test]
fn five_sources_need_two_groups_of_values() {
    let infos: Vec<(u16, u16)> = (0..5).map(|i| (i, 0)).collect();
    let d1 = blend(5, 1, &infos, 12);
    let Op::Blend { sources, .. } = &run(&d1, &[], &[0x44])[0] else { panic!() };
    assert_eq!(sources[4].axes[0].weights, [60.0]);
    assert!(read_ops(&blend(5, 1, &infos, 11), &[], &[0x44]).is_err());
}

#[test]
fn oversized_blends_are_refused() {
    assert_eq!(message(read_ops(&blend(4097, 1, &[], 0), &[], &[0x44])), "expression blend too large");
    assert_eq!(message(read_ops(&blend(1, 17, &[(0, 0)], 0), &[], &[0x44])), "expression blend too large");
}

#[test]
fn an_axis_picks_the_segment_after_the_last_threshold_passed() {
    let axis = BlendAxis { weights: vec![1.0, 2.0, 3.0], offsets: vec![0.0, 1.0, 2.0], thresholds: vec![0.0, 10.0] };
    assert_eq!(axis.eval(-1.0), -1.0);
    assert_eq!(axis.eval(0.0), 1.0);
    assert_eq!(axis.eval(10.0), 32.0);
    assert_eq!(BlendAxis::default().eval(5.0), 0.0);
    let short = BlendAxis { weights: vec![1.0], offsets: vec![], thresholds: vec![0.0] };
    assert_eq!(short.eval(3.0), 0.0);
}

fn rdr(d1: &[u8], d2: &[u8], codes: &[u8]) -> Vec<Op> {
    read_ops_rdr2(d1, d2, codes).unwrap()
}

#[test]
fn rdr2_operations_of_unknown_meaning_skip_their_operands() {
    let shapes: [(u8, usize, usize, u8, u8); 17] = [
        (0x0C, 0, 0, 1, 1),
        (0x0E, 0, 0, 1, 1),
        (0x14, 0, 0, 1, 1),
        (0x24, 0, 8, 1, 1),
        (0x3E, 0, 0, 3, 1),
        (0x4A, 0, 0, 0, 0),
        (0x4F, 0, 0, 2, 1),
        (0x45, 0, 8, 0, 1),
        (0x57, 0, 8, 0, 1),
        (0x46, 0, 0, 0, 1),
        (0x60, 0, 12, 0, 1),
        (0x62, 80, 0, 0, 1),
        (0x65, 0, 16, 0, 1),
        (0x59, 0, 4, 1, 0),
        (0x5F, 0, 0, 1, 0),
        (0x5E, 0, 12, 0, 0),
        (0x5C, 32, 0, 4, 1),
    ];
    for (code, n1, n2, pops, pushes) in shapes {
        let (mut r1, mut r2) = (Reader { data: &[0; 100], at: 0 }, Reader { data: &[0; 100], at: 0 });
        let op = read_op_rdr2(code, &mut r1, &mut r2).unwrap();
        assert_eq!((op, r1.at, r2.at), (Op::Unknown { code, pops, pushes }, n1, n2), "{code:#x}");
    }
}

#[test]
fn rdr2_operations_without_operands_are_simple() {
    for code in [0x0F, 0x12, 0x1B, 0x1F, 0x21, 0x22, 0x2E, 0x33, 0x35, 0x3D, 0x40, 0x48, 0x49] {
        assert_eq!(rdr(&[], &[], &[code]), [Op::Simple(code)], "{code:#x}");
    }
}

#[test]
fn rdr2_keeps_the_shared_operations_and_adds_its_own_jump_and_variable() {
    let d2 = [words(&[9, 0, 4]), words(&[0xAA, 6]), words(&[2, 3, 5]), words(&[77])].concat();
    let ops = rdr(&[], &d2, &[0x70, 0x67, 0x2B, 0x52]);
    assert_eq!(ops[0], Op::Jump { kind: 0x70, target: 4 });
    assert_eq!(ops[1], Op::GetVariable(6));
    assert_eq!(ops[2], Op::Jump { kind: 0x2B, target: 5 });
    assert_eq!(ops[3], Op::Store(77));
    assert!(read_ops_rdr2(&[], &[], &[0x52]).is_err());
}

fn linear_blend(groups: u32, length: u32) -> Vec<u8> {
    let mut d = words(&[length, groups, 0, 0]);
    let vectors = 1 + 3 * groups as usize;
    d.extend(floats(&(0..vectors * 4).map(|i| i as f32).collect::<Vec<_>>()));
    d.extend((0..groups.div_ceil(2) * 8).flat_map(|i| (i as u16).to_le_bytes()));
    d
}

#[test]
fn a_register_blend_reads_groups_in_pairs_of_lane_registers() {
    let Op::LinearBlend { offset, groups, registers } = &rdr(&linear_blend(3, 208), &[], &[0x50])[0] else { panic!() };
    assert_eq!(*offset, [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0][0], [4.0, 5.0, 6.0, 7.0]);
    assert_eq!(groups[2][2], [36.0, 37.0, 38.0, 39.0]);
    assert_eq!(registers, &(0..16).collect::<Vec<u16>>());
}

#[test]
fn a_register_blend_of_another_size_is_refused() {
    let wrong = read_ops_rdr2(&linear_blend(3, 200), &[], &[0x50]);
    assert_eq!(message(wrong), "expression register blend of unexpected size");
    let huge = read_ops_rdr2(&words(&[0, 1025, 0, 0]), &[], &[0x50]);
    assert_eq!(message(huge), "expression register blend of unexpected size");
    assert_eq!(message(read_ops_rdr2(&linear_blend(1, 96)[..60], &[], &[0x50])), "expression operand data too short");
}

#[test]
fn an_rdr2_operation_nobody_knows_is_refused_by_its_code() {
    assert_eq!(message(read_ops_rdr2(&[], &[], &[0x74])), "unknown RDR2 expression operation 0x74");
    assert_eq!(message(read_ops_rdr2(&[], &[], &[0x44])), "unknown RDR2 expression operation 0x44");
    assert!(read_ops_rdr2(&[0; 79], &[], &[0x62]).is_err());
}

struct Img(Vec<u8>);

impl Img {
    fn put(&mut self, at: usize, v: &[u8]) {
        self.0[at..at + v.len()].copy_from_slice(v);
    }
    fn ptr(&mut self, at: usize, to: usize) {
        self.put(at, &(BASE + to as u64).to_le_bytes());
    }
    fn list(&mut self, at: usize, to: usize, count: u16) {
        self.ptr(at, to);
        self.put(at + 8, &count.to_le_bytes());
    }
}

struct StreamSpec<'a> {
    name: u32,
    d1: &'a [u8],
    d2: &'a [u8],
    codes: &'a [u8],
}

/// An expression at `e` (RDR2's fields `shift` further on) with its tracks and streams behind it.
fn put_expression(m: &mut Img, e: usize, shift: usize, name: &str, streams: &[StreamSpec]) {
    m.list(e + 0x20 + shift, e + 0x90, streams.len() as u16);
    m.list(e + 0x30 + shift, e + 0x80, 2);
    m.list(e + 0x50 + shift, 0, 3);
    m.ptr(e + 0x60 + shift, e + 0xC0);
    m.put(e + 0xC0, name.as_bytes());
    m.put(e + 0x80, &[1, 0, 0, 0x80, 7, 0, 24, 0x82]);
    for (i, s) in streams.iter().enumerate() {
        let at = e + 0x100 + i * 0x100;
        m.ptr(e + 0x90 + i * 8, at);
        m.put(at, &s.name.to_le_bytes());
        m.put(at + 4, &(s.d1.len() as u32).to_le_bytes());
        m.put(at + 8, &(s.d2.len() as u32).to_le_bytes());
        m.put(at + 12, &(s.codes.len() as u16).to_le_bytes());
        m.put(at + 16, s.d1);
        m.put(at + 16 + s.d1.len(), s.d2);
        m.put(at + 16 + s.d1.len() + s.d2.len(), s.codes);
    }
}

fn simple_stream() -> StreamSpec<'static> {
    StreamSpec { name: 0xABCD, d1: &[], d2: &[2, 0, 0, 0, 24, 2, 1, 1], codes: &[0x04, 0x06, 0x00] }
}

fn gta5() -> Resource {
    let mut m = Img(vec![0; 0x1000]);
    m.list(0x30, 0x40, 1);
    m.ptr(0x40, 0x200);
    put_expression(&mut m, 0x200, 0, "Player_Zero", &[simple_stream()]);
    Resource { version: 1, system: m.0, graphics: Vec::new() }
}

#[test]
fn a_gta_v_dictionary_has_expressions_with_tracks_and_streams() {
    let dict = parse(&gta5()).unwrap();
    let e = &dict.expressions[0];
    assert_eq!((e.name.as_str(), e.variables), ("Player_Zero", 3));
    assert_eq!(e.tracks[0], Track { bone: 1, track: 0, format: 0 });
    assert_eq!(e.tracks[1], Track { bone: 7, track: 24, format: 2 });
    assert_eq!(e.streams.len(), 1);
    assert_eq!(e.streams[0].name, 0xABCD);
    assert_eq!(
        e.streams[0].ops,
        [Op::Push([1.0; 4]), Op::Track { kind: 0x06, track: 2, component: 1, defaults: true }, Op::End]
    );
}

#[test]
fn an_expression_is_found_by_its_name_in_any_case() {
    let dict = parse(&gta5()).unwrap();
    assert!(dict.find("player_zero").is_some());
    assert!(dict.find("PLAYER_ZERO").is_some());
    assert!(dict.find("player_one").is_none());
}

#[test]
fn a_damaged_gta_v_dictionary_is_an_error() {
    let mut res = gta5();
    res.system[0x200 + 0x100 + 13] = 0xFF;
    assert!(parse(&res).is_err());
    let mut res = gta5();
    res.system[0x200 + 0x100 + 16 + 8 + 2] = 0x74;
    res.system[0x200 + 0x100 + 16 + 8 + 3] = 0x00;
    assert!(parse(&res).is_ok(), "an unknown code is a simple operation in GTA V");
    assert!(parse(&Resource { version: 1, system: vec![0; 0x20], graphics: vec![] }).is_err());
}

#[test]
fn an_expression_without_a_readable_name_is_unnamed() {
    let mut res = gta5();
    res.system[0x200 + 0x60..0x200 + 0x68].copy_from_slice(&(BASE + 0x9000).to_le_bytes());
    assert_eq!(parse(&res).unwrap().expressions[0].name, "");
}

#[test]
fn an_rdr2_dictionary_follows_its_hash_chains_and_leaves_out_what_it_cannot_read() {
    let mut m = Img(vec![0; 0x2000]);
    m.ptr(0x48, 0x60);
    m.put(0x50, &1u16.to_le_bytes());
    m.ptr(0x60, 0x80);
    m.ptr(0x88, 0x300);
    m.ptr(0x90, 0xA0);
    m.ptr(0xA8, 0x700);
    m.ptr(0xB0, 0xC0);
    m.ptr(0xC8, 0xB00);
    put_expression(&mut m, 0x300, 0x10, "good", &[StreamSpec { codes: &[0x0F, 0x00], ..simple_stream() }]);
    put_expression(&mut m, 0x700, 0x10, "bad", &[StreamSpec { codes: &[0x74], ..simple_stream() }]);
    put_expression(&mut m, 0xB00, 0x10, "also_good", &[StreamSpec { codes: &[0x00], ..simple_stream() }]);
    let dict = parse_rdr2(&Resource { version: 30, system: m.0, graphics: Vec::new() }).unwrap();
    let names: Vec<&str> = dict.expressions.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["good", "also_good"]);
    assert_eq!(dict.expressions[0].streams[0].ops, [Op::Simple(0x0F), Op::End]);
    assert_eq!(dict.expressions[0].variables, 3);
}

#[test]
fn an_rdr2_dictionary_with_no_buckets_is_empty_and_a_cut_off_one_is_an_error() {
    let m = Img(vec![0; 0x60]);
    assert!(parse_rdr2(&Resource { version: 30, system: m.0, graphics: vec![] }).unwrap().expressions.is_empty());
    assert!(parse_rdr2(&Resource { version: 30, system: vec![0; 0x20], graphics: vec![] }).is_err());
}
