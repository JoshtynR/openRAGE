use super::*;

fn object(model: u32, x: f32) -> Object {
    Object { model, position: [x, 0.0, 0.0], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 2] }
}

fn node(key: (u32, u32), parent: Option<(u32, u32)>, level: u8, model: u32) -> Node {
    Node { key, parent, level, reach: 100.0, object: object(model, 0.0) }
}

fn lod(nodes: Vec<Node>, models: &[u32]) -> Lod {
    let children = models.iter().map(|m| (*m, (String::new(), 0))).collect();
    Lod::new(Path::new(""), Arc::new(Map { files: Vec::new(), nodes, children }), HashMap::new())
}

#[test]
fn text_between_two_markers_is_found_only_at_the_start() {
    assert_eq!(between("<name>abc</name>", "<name>", "<"), Some("abc"));
    assert_eq!(between("<name>abc", "<name>", "<"), Some("abc"));
    assert_eq!(between("x<name>abc</name>", "<name>", "<"), None);
}

#[test]
fn attributes_are_read_by_name_in_the_order_asked() {
    let line = "<position x=\"1.5\" y=\"-2\" z=\"3\" />";
    assert_eq!(attributes(line, ["z", "x"]), Some([3.0, 1.5]));
    assert_eq!(attributes(line, ["x", "y", "z"]), Some([1.5, -2.0, 3.0]));
    assert_eq!(attributes(line, ["w"]), None);
    assert_eq!(attributes("<a x=\"nope\" />", ["x"]), None);
    assert_eq!(value("<scaleZ value=\"4\" />"), Some(4.0));
    assert_eq!(value("<scaleZ />"), None);
}

#[test]
fn a_name_is_hashed_unless_it_already_is_a_hash() {
    assert_eq!(name_hash("hash_0000ABCD"), 0xABCD);
    assert_eq!(name_hash("Prop_A"), joaat("prop_a"));
    assert_eq!(name_hash("hash_ABCD"), joaat("hash_ABCD"));
    assert_eq!(name_hash("hash_0000ABCG"), joaat("hash_0000ABCG"));
}

#[test]
fn the_quality_sets_the_texture_size() {
    assert_eq!([Quality::Far, Quality::Near, Quality::Close].map(Quality::side), [256, 512, 1024]);
}

#[test]
fn files_are_grouped_by_the_archive_they_are_in() {
    let list = |v: &[&str]| v.iter().map(|p| (String::new(), p.to_string())).collect::<Vec<_>>();
    let files = list(&["a.rpf/x.#map", "a.rpf/y.#map", "b.rpf/z.#map", "loose.#map", "c.rpf/inner.rpf/w.#map"]);
    let found = by_archive(files, |v| !v.starts_with("b."));
    assert_eq!(found.len(), 2);
    assert_eq!(found["a.rpf"], ["x.#map", "y.#map"]);
    assert_eq!(found["c.rpf/inner.rpf"], ["w.#map"]);
}

const MAP: &str = "<CMapData>\n<name>hash_00000077</name>\n<name>second</name>\n<hash_75D16ADF>\n<Item>hash_00000099</Item>\n\
    <Item>hash_000000AA</Item>\n</hash_75D16ADF>\n<Item>outside</Item>\n<entities>\n";

fn entities(body: &str) -> Placements {
    read_map(&format!("{MAP}{body}\n</entities>\n</CMapData>"))
}

#[test]
fn only_the_first_name_of_a_map_file_counts() {
    let map = entities("");
    assert_eq!(map.name, 0x77);
    assert!(map.entries.is_empty());
    assert_eq!(map.extent, None);
}

#[test]
fn an_object_takes_the_values_given_before_its_level() {
    let map = entities(
        "<position x=\"1\" y=\"2\" z=\"3\" />\n<rotation x=\"0\" y=\"0\" z=\"0.5\" w=\"0.5\" />\n<archetypeName>Tree</archetypeName>\n\
         <scaleXY value=\"2\" />\n<scaleZ value=\"4\" />\n<childLodDist value=\"30\" />\n<lodLevel value=\"0\" />",
    );
    let e = &map.entries[0];
    assert_eq!(e.level, 0);
    assert_eq!(e.reach, 30.0);
    let expected =
        Object { model: joaat("tree"), position: [1.0, 2.0, 3.0], rotation: [0.0, 0.0, 0.5, 0.5], scale: [2.0, 4.0] };
    assert_eq!(e.object, expected);
}

#[test]
fn a_parent_needs_an_index_and_a_file_in_the_list() {
    let level = |parent: &str, file: &str| {
        let map = entities(&format!(
            "<archetypeName>a</archetypeName>\n<parentIndex value=\"{parent}\" />\n<lodLevel value=\"2\" />\n\
             <hash_84799847 value=\"{file}\" />"
        ));
        map.entries[0].parent
    };
    assert_eq!(level("7", "1"), Some((0xAA, 7)));
    assert_eq!(level("7", "0"), Some((0x99, 7)));
    assert_eq!(level("-1", "0"), None);
    assert_eq!(level("7", "-1"), None);
    assert_eq!(level("7", "5"), None);
}

#[test]
fn a_level_without_a_number_is_beyond_all_levels() {
    let map = entities("<archetypeName>a</archetypeName>\n<lodLevel />");
    assert_eq!(map.entries[0].level, u8::MAX);
    assert!(!map.has_close());
}

#[test]
fn only_the_close_levels_are_close() {
    let at = |level: u8| format!("<archetypeName>m{level}</archetypeName>\n<lodLevel value=\"{level}\" />\n");
    let map = entities(&(0..=6).map(at).collect::<String>());
    assert!(map.has_close());
    let close: Vec<u32> = map.close().map(|o| o.model).collect();
    assert_eq!(close, [joaat("m0"), joaat("m5")]);
}

#[test]
fn extensions_and_other_sections_do_not_disturb_the_objects() {
    let map = entities(
        "<extensions>\n<position x=\"9\" y=\"9\" z=\"9\" />\n<lodLevel value=\"0\" />\n</extensions>\n\
         <extensions />\n<archetypeName>a</archetypeName>\n<lodLevel value=\"5\" />",
    );
    assert_eq!(map.entries.len(), 1);
    assert_eq!(map.entries[0].level, 5);
    assert_eq!(map.entries[0].object.position, [0.0; 3]);
}

#[test]
fn a_self_closing_entity_list_holds_no_objects() {
    let map = read_map("<entities />\n<archetypeName>x</archetypeName>\n<lodLevel value=\"0\" />");
    assert!(map.entries.is_empty());
}

#[test]
fn the_extent_needs_both_corners() {
    let both =
        read_map("<entitiesExtentsMin x=\"-1\" y=\"-2\" z=\"-3\" />\n<entitiesExtentsMax x=\"1\" y=\"2\" z=\"3\" />");
    assert_eq!(both.extent, Some([[-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]]));
    assert_eq!(read_map("<entitiesExtentsMin x=\"-1\" y=\"-2\" z=\"-3\" />").extent, None);
    assert_eq!(read_map("").name, 0);
}

fn dictionary_bytes(list_at: u64, count: u16, hashes: &[u32]) -> Vec<u8> {
    let mut system = vec![0u8; 64];
    system[32..40].copy_from_slice(&list_at.to_le_bytes());
    system[40..42].copy_from_slice(&count.to_le_bytes());
    hashes.iter().for_each(|h| system.extend(h.to_le_bytes()));
    system
}

#[test]
fn a_dictionary_lists_the_hashes_of_its_models() {
    let system = dictionary_bytes(0x5000_0040, 3, &[11, 22, 33]);
    assert_eq!(dictionary(&system), [11, 22, 33]);
}

#[test]
fn a_dictionary_list_that_does_not_fit_is_cut_short_or_empty() {
    assert_eq!(dictionary(&dictionary_bytes(0x5000_0040, 5, &[11, 22])), [11, 22]);
    assert!(dictionary(&dictionary_bytes(0x4FFF_FFFF, 2, &[1, 2])).is_empty());
    assert!(dictionary(&dictionary_bytes(0x5000_0040, 0, &[1, 2])).is_empty());
    assert!(dictionary(&[0; 16]).is_empty());
    assert!(dictionary(&dictionary_bytes(u64::MAX, 2, &[])).is_empty());
}

#[test]
fn an_empty_map_is_encoded_as_its_header_and_three_zero_counts() {
    let data = encode(&Map::default(), 7);
    let mut expected = b"ORG6MAP2".to_vec();
    expected.extend(7i64.to_le_bytes());
    expected.extend([0u8; 12]);
    assert_eq!(data, expected);
    assert_eq!(decode(&data, 7), Some(Map::default()));
}

#[test]
fn a_cache_of_another_kind_or_time_is_not_read() {
    let data = encode(&Map::default(), 7);
    assert!(decode(&data, -7).is_none());
    let mut other = data.clone();
    other[0] = b'X';
    assert!(decode(&other, 7).is_none());
    assert!(decode(b"", 0).is_none());
    assert!(decode(b"ORG6MAP2", 0).is_none());
}

#[test]
fn a_cache_whose_text_is_not_utf8_is_not_read() {
    let map = Map { files: vec![("ab".into(), [0.0; 3], [0.0; 3])], ..Map::default() };
    let mut data = encode(&map, 1);
    let at = data.windows(2).position(|w| w == b"ab").unwrap();
    data[at] = 0xFF;
    assert!(decode(&data, 1).is_none());
}

#[test]
fn dictionaries_of_a_cache_come_back_with_all_their_models() {
    let children = HashMap::from([
        (1, ("a.rpf/x.#dd".to_owned(), 0)),
        (2, ("a.rpf/x.#dd".to_owned(), 5)),
        (3, ("b.rpf/y.#dd".to_owned(), 1)),
    ]);
    let map = Map { children, ..Map::default() };
    assert_eq!(decode(&encode(&map, 3), 3), Some(map));
}

#[test]
fn a_node_without_a_parent_is_stored_with_a_marker() {
    let map = Map { nodes: vec![node((1, 2), None, 3, 9), node((4, 5), Some((1, 2)), 0, 8)], ..Map::default() };
    let back = decode(&encode(&map, 0), 0).unwrap();
    assert_eq!(back.nodes[0].parent, None);
    assert_eq!(back.nodes[1].parent, Some((1, 2)));
    assert_eq!((back.nodes[1].level, back.nodes[1].object.model, back.nodes[1].reach), (0, 8, 100.0));
}

#[test]
fn distance_to_a_box_is_zero_inside_and_measured_to_the_nearest_point_outside() {
    let (lo, hi) = ([0.0; 3], [10.0, 10.0, 10.0]);
    assert_eq!(distance_to_box(&[5.0, 5.0, 5.0], &lo, &hi), 0.0);
    assert_eq!(distance_to_box(&[13.0, 4.0, 5.0], &lo, &hi), 3.0);
    assert_eq!(distance_to_box(&[13.0, 14.0, 5.0], &lo, &hi), 5.0);
    assert_eq!(distance(&[0.0; 3], &[1.0, 2.0, 2.0]), 3.0);
}

#[test]
fn nodes_hang_below_parents_of_a_higher_level_only() {
    let nodes = vec![
        node((1, 0), None, 3, 10),
        node((2, 0), Some((1, 0)), 2, 20),
        node((3, 0), Some((3, 0)), 2, 30),
        node((4, 0), Some((9, 9)), 1, 40),
        node((5, 0), Some((2, 0)), 2, 50),
    ];
    let lod = lod(nodes, &[]);
    assert_eq!(lod.roots, [0, 2, 3, 4]);
    assert_eq!(lod.children[0], [1]);
    assert!(lod.children[1].is_empty());
    assert_eq!(lod.by_key[&(5, 0)], 4);
}

#[test]
fn the_far_models_are_those_of_the_farthest_level_once_each() {
    let nodes = vec![
        node((1, 0), None, 3, 10),
        node((2, 0), None, 3, 10),
        node((3, 0), None, 2, 20),
        node((4, 0), None, 3, 11),
    ];
    let mut far = lod(nodes, &[]).far();
    far.sort_unstable();
    assert_eq!(far, [10, 11]);
}

#[test]
fn a_model_is_known_from_the_files_or_the_dictionaries() {
    let mut lod = lod(Vec::new(), &[5]);
    lod.files.insert(6, "x.#dr".into());
    assert!(lod.has_model(5) && lod.has_model(6));
    assert!(!lod.has_model(7));
}

#[test]
fn map_files_are_near_when_their_box_is_within_the_range() {
    let files = vec![
        ("a".to_owned(), [0.0; 3], [10.0; 3]),
        ("b".to_owned(), [500.0, 0.0, 0.0], [510.0, 10.0, 10.0]),
        ("c".to_owned(), [-150.0, 0.0, 0.0], [-100.0, 10.0, 10.0]),
    ];
    let lod = Lod::new(Path::new(""), Arc::new(Map { files, ..Map::default() }), HashMap::new());
    let mut near: Vec<u32> = lod.near(&[5.0, 5.0, 5.0], 1.0).into_iter().collect();
    near.sort_unstable();
    assert_eq!(near, [0, 2]);
    let mut wider: Vec<u32> = lod.near(&[5.0, 5.0, 5.0], 2.5).into_iter().collect();
    wider.sort_unstable();
    assert_eq!(wider, [0, 1, 2]);
}

fn cut_of(lod: &Lod, eye: f32, loaded: &[u32], unreadable: &[u32], close: &Close) -> Cut {
    lod.cut(&[eye, 0.0, 0.0], 1.0, &|m| loaded.contains(&m), &|m| unreadable.contains(&m), std::iter::once(close))
}

#[test]
fn a_close_object_is_drawn_once_its_model_is_loaded() {
    let lod = lod(Vec::new(), &[5]);
    let close = Close { objects: vec![(None, object(5, 50.0))] };
    let cut = cut_of(&lod, 0.0, &[5], &[], &close);
    assert_eq!(cut.draw[&5].len(), 1);
    assert_eq!(cut.draw[&5][0][12], 50.0);
    assert!(cut.wanted.is_empty());
}

#[test]
fn a_close_object_beyond_reach_is_left_out() {
    let lod = lod(Vec::new(), &[5]);
    let close = Close { objects: vec![(None, object(5, 300.0))] };
    let cut = cut_of(&lod, 0.0, &[5], &[], &close);
    assert!(cut.draw.is_empty() && cut.wanted.is_empty());
}

#[test]
fn missing_models_are_wanted_nearest_first_unless_unreadable_or_unknown() {
    let lod = lod(Vec::new(), &[1, 2, 3]);
    let objects = [(1, 80.0), (2, 20.0), (3, 50.0), (4, 10.0), (2, 90.0)];
    let close = Close { objects: objects.iter().map(|(m, x)| (None, object(*m, *x))).collect() };
    assert_eq!(cut_of(&lod, 0.0, &[], &[], &close).wanted, [2, 3, 1]);
    assert_eq!(cut_of(&lod, 0.0, &[], &[3], &close).wanted, [2, 1]);
}

#[test]
fn a_far_standing_node_shows_only_up_close_enough() {
    let mut far = node((1, 0), None, 2, 10);
    far.object.position = [5000.0, 0.0, 0.0];
    let lod = lod(vec![far], &[10]);
    let none = Close::default();
    assert!(cut_of(&lod, 0.0, &[10], &[], &none).draw.is_empty());
    let cut = cut_of(&lod, 3000.0, &[10], &[], &none);
    assert_eq!(cut.draw[&10].len(), 1);
    assert!(cut_of(&lod, 3000.0, &[], &[], &none).wanted == [10]);
}
