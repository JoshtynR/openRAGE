use rage_formats::drawable::{Drawable, Mesh};

use super::*;
use crate::models::LoadedModel;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn types(items: &str) -> String {
    format!("<CMapTypes><archetypes>{items}</archetypes></CMapTypes>")
}

#[test]
fn archetype_names_are_trimmed_and_lower_case_and_an_empty_dictionary_is_none() {
    let xml = types(
        "<Item type=\"CBaseArchetypeDef\"><name> Prop_Chair </name><textureDictionary> TX_Chair </textureDictionary></Item>\
         <Item type=\"CBaseArchetypeDef\"><name>prop_b</name><textureDictionary>  </textureDictionary></Item>",
    );
    let a = read_ytyp(&xml);
    assert_eq!(a[0].0, "prop_chair");
    assert_eq!(a[0].1.textures.as_deref(), Some("tx_chair"));
    assert_eq!((a[1].0.as_str(), a[1].1.textures.clone()), ("prop_b", None));
    assert!(a.iter().all(|(_, a)| a.interior.is_empty()));
}

#[test]
fn an_archetype_without_a_name_is_skipped() {
    let a = read_ytyp(&types("<Item><textureDictionary>x</textureDictionary></Item><Item><name>ok</name></Item>"));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].0, "ok");
}

#[test]
fn an_interior_holds_its_own_entities_and_those_of_its_entity_sets() {
    let entity = |name: &str, x: i32| {
        format!(
            "<Item><archetypeName>{name}</archetypeName><position x=\"{x}\" y=\"0\" z=\"0\" />\
             <rotation x=\"0\" y=\"0\" z=\"0\" w=\"1\" /></Item>"
        )
    };
    let xml = types(&format!(
        "<Item type=\"CMloArchetypeDef\"><name>int_a</name><entities>{}</entities>\
         <entitySets><Item><entities>{}{}</entities></Item><Item><entities>{}</entities></Item></entitySets></Item>",
        entity("wall", 1),
        entity("sofa", 2),
        "<Item><archetypeName>no_position</archetypeName></Item>",
        entity("lamp", 3),
    ));
    let a = read_ytyp(&xml);
    let inside: Vec<(&str, f32)> = a[0].1.interior.iter().map(|o| (o.archetype.as_str(), o.position[0])).collect();
    assert_eq!(inside, [("wall", 1.0), ("sofa", 2.0), ("lamp", 3.0)]);
    assert_eq!(a[0].1.interior[0].rotation, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn only_interiors_have_objects_inside() {
    let xml = types(
        "<Item type=\"CBaseArchetypeDef\"><name>a</name><entities><Item><archetypeName>x</archetypeName>\
         <position x=\"0\" y=\"0\" z=\"0\" /><rotation x=\"0\" y=\"0\" z=\"0\" w=\"1\" /></Item></entities></Item>",
    );
    assert!(read_ytyp(&xml)[0].1.interior.is_empty());
}

#[test]
fn damaged_or_unexpected_type_files_have_no_archetypes() {
    assert!(read_ytyp("").is_empty());
    assert!(read_ytyp("<CMapTypes><archetypes><Item>").is_empty());
    assert!(read_ytyp("<CMapTypes />").is_empty());
    assert!(read_ytyp("<!DOCTYPE a [<!ENTITY b \"c\">]><a><archetypes /></a>").is_empty());
}

#[test]
fn map_extents_need_both_corners_with_numbers() {
    let min = "<streamingExtentsMin x=\"1\" y=\"2\" z=\"3\" />";
    assert!(ymap_extents(&format!("<CMapData>{min}</CMapData>")).is_none());
    let bad = "<streamingExtentsMax x=\"1\" y=\"two\" z=\"3\" />";
    assert!(ymap_extents(&format!("<CMapData>{min}{bad}</CMapData>")).is_none());
    assert!(ymap_extents("not xml").is_none());
}

fn entity(extra: &str, name: &str, lod: &str) -> String {
    format!(
        "<Item type=\"CEntityDef\"><archetypeName>{name}</archetypeName><lodLevel>{lod}</lodLevel>\
         <position x=\"1\" y=\"2\" z=\"3\" /><rotation x=\"0\" y=\"0\" z=\"0\" w=\"1\" />{extra}</Item>"
    )
}

fn map(items: &[String]) -> String {
    format!("<CMapData><entities>{}</entities></CMapData>", items.concat())
}

#[test]
fn an_entity_is_placed_with_its_scales_and_conjugated_rotation() {
    let item = "<Item type=\"CEntityDef\"><archetypeName>Rock</archetypeName><lodLevel>LODTYPES_DEPTH_HD</lodLevel>\
        <position x=\"5\" y=\"6\" z=\"7\" /><rotation x=\"0\" y=\"0\" z=\"0.70710677\" w=\"0.70710677\" />\
        <scaleXY value=\"2\" /><scaleZ value=\"3\" /></Item>";
    let all = map_entities(&World::default(), &map(&[item.to_owned()]));
    let t = all[0].placed.transform;
    assert_eq!(all[0].placed.archetype, "rock");
    assert_eq!((t[12], t[13], t[14]), (5.0, 6.0, 7.0));
    // The file's rotation is inverted: a quarter turn the other way round.
    assert!(near(t[0], 0.0) && near(t[1], -2.0), "{t:?}");
    assert!(near(t[4], 2.0) && near(t[5], 0.0), "{t:?}");
    assert!(near(t[10], 3.0));
}

#[test]
fn an_entity_without_scale_is_not_scaled() {
    let all = map_entities(&World::default(), &map(&[entity("", "a", "LODTYPES_DEPTH_HD")]));
    let t = all[0].placed.transform;
    assert!(near(t[0], 1.0) && near(t[5], 1.0) && near(t[10], 1.0));
}

#[test]
fn only_the_high_detail_levels_are_high_detail() {
    let levels = ["LODTYPES_DEPTH_HD", "LODTYPES_DEPTH_ORPHANHD", "LODTYPES_DEPTH_LOD", "LODTYPES_DEPTH_SLOD1", ""];
    let items: Vec<String> = levels.iter().map(|l| entity("", "a", l)).collect();
    let flags: Vec<bool> = map_entities(&World::default(), &map(&items)).iter().map(|e| e.high_detail).collect();
    assert_eq!(flags, [true, true, false, false, false]);
}

#[test]
fn entities_missing_a_name_position_or_rotation_are_skipped() {
    let items = [
        "<Item><lodLevel>LODTYPES_DEPTH_HD</lodLevel><position x=\"1\" y=\"1\" z=\"1\" />\
         <rotation x=\"0\" y=\"0\" z=\"0\" w=\"1\" /></Item>"
            .to_owned(),
        "<Item><archetypeName>a</archetypeName><rotation x=\"0\" y=\"0\" z=\"0\" w=\"1\" /></Item>".to_owned(),
        "<Item><archetypeName>b</archetypeName><position x=\"1\" y=\"1\" z=\"1\" /></Item>".to_owned(),
        entity("", "kept", "LODTYPES_DEPTH_HD"),
    ];
    let all = map_entities(&World::default(), &map(&items));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].placed.archetype, "kept");
}

#[test]
fn a_map_without_entities_or_with_damaged_xml_has_none() {
    assert!(map_entities(&World::default(), "<CMapData />").is_empty());
    assert!(map_entities(&World::default(), "<CMapData><entities>").is_empty());
    assert!(map_entities(&World::default(), "").is_empty());
}

fn room() -> World {
    let mut world = World::default();
    let object = InteriorObject { archetype: "wall".into(), position: [1.0, 0.0, 0.0], rotation: [0.0, 0.0, 0.0, 1.0] };
    world.archetypes.insert("int_room".into(), Archetype { textures: None, interior: vec![object] });
    world
}

#[test]
fn interior_objects_turn_with_their_instance() {
    let item = "<Item type=\"CMloInstanceDef\"><archetypeName>int_room</archetypeName>\
        <lodLevel>LODTYPES_DEPTH_HD</lodLevel><position x=\"10\" y=\"20\" z=\"30\" />\
        <rotation x=\"0\" y=\"0\" z=\"0.70710677\" w=\"0.70710677\" /></Item>";
    let all = map_entities(&room(), &map(&[item.to_owned()]));
    assert_eq!(all.len(), 1);
    assert!(all[0].in_interior && all[0].high_detail);
    let t = all[0].placed.transform;
    assert!(near(t[12], 10.0) && near(t[13], 19.0) && near(t[14], 30.0), "{t:?}");
}

#[test]
fn an_instance_of_an_interior_nobody_described_places_nothing() {
    let item = entity("", "unknown_room", "LODTYPES_DEPTH_HD").replace("CEntityDef", "CMloInstanceDef");
    assert!(map_entities(&room(), &map(&[item])).is_empty());
}

#[test]
fn an_ordinary_entity_of_an_interior_archetype_is_expanded_too() {
    let all = map_entities(&room(), &map(&[entity("", "int_room", "LODTYPES_DEPTH_HD")]));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].placed.archetype, "wall");
    assert!(all[0].in_interior);
}

#[test]
fn scenes_leave_out_proxies_stand_ins_and_unnamed_archetypes() {
    assert!(shown_in_scenes("prop_chair"));
    assert!(!shown_in_scenes("dt1_proxy_01"));
    assert!(!shown_in_scenes("dt1_01_lod"));
    assert!(!shown_in_scenes("hash_1234ABCD"));
}

#[test]
fn a_scene_of_stand_ins_only_keeps_the_named_ones() {
    let xml = map(&[entity("", "dt1_lod_a", "LODTYPES_DEPTH_LOD"), entity("", "hash_00000001", "LODTYPES_DEPTH_LOD")]);
    let shown: Vec<String> = scene_entities(&World::default(), &xml).into_iter().map(|p| p.archetype).collect();
    assert_eq!(shown, ["dt1_lod_a"]);
}

#[test]
fn a_detailed_scene_leaves_out_unnamed_proxies_and_stand_ins() {
    let xml = map(&[
        entity("", "tree", "LODTYPES_DEPTH_HD"),
        entity("", "tree_proxy", "LODTYPES_DEPTH_HD"),
        entity("", "hash_00000001", "LODTYPES_DEPTH_ORPHANHD"),
        entity("", "tree_lod", "LODTYPES_DEPTH_LOD"),
    ]);
    let shown: Vec<String> = scene_entities(&World::default(), &xml).into_iter().map(|p| p.archetype).collect();
    assert_eq!(shown, ["tree"]);
}

#[test]
fn cache_lines_hold_space_separated_numbers() {
    assert_eq!(floats::<3>("1 2.5 -3"), Some([1.0, 2.5, -3.0]));
    assert_eq!(floats::<4>("0 0 0 1"), Some([0.0, 0.0, 0.0, 1.0]));
    assert_eq!(floats::<3>("1 2"), None);
    assert_eq!(floats::<3>("1 2 3 4"), None);
    assert_eq!(floats::<3>(""), None);
}

#[test]
fn the_cache_header_names_the_format_and_the_index_state() {
    assert_eq!(cache_header(Some(1234)), "openrage-world 3\t1234");
    assert_eq!(cache_header(None), "openrage-world 3\t0");
}

fn model_with_triangle() -> LoadedModel {
    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    LoadedModel::from_drawables(vec![("t".into(), Drawable { meshes: vec![mesh], ..Default::default() })])
}

fn at(x: f32) -> Mat4 {
    math::from_trs([x, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
}

#[test]
fn scene_bounds_cover_every_placement_of_every_shown_model() {
    let model = model_with_triangle();
    let look = model.default_look();
    let placements = [at(10.0), at(20.0)];
    let bounds = scene_bounds(&[(&model, &look, &placements)]).unwrap();
    assert_eq!(bounds, ([10.0, 0.0, 0.0], [21.0, 2.0, 0.0]));
}

#[test]
fn scene_bounds_ignore_hidden_models_and_empty_scenes() {
    let model = model_with_triangle();
    let mut hidden = model.default_look();
    hidden.parts = vec![false];
    assert!(scene_bounds(&[(&model, &hidden, &[at(0.0)])]).is_none());
    assert!(scene_bounds(&[]).is_none());
    let look = model.default_look();
    assert!(scene_bounds(&[(&model, &look, &[])]).is_none());
}
