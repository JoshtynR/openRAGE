use super::*;

fn index_of(ide: &str) -> TextureIndex {
    let mut index = TextureIndex::default();
    index.add_ide(ide);
    index
}

fn names(index: &TextureIndex, model: &str) -> Vec<String> {
    index.dictionaries_for(model)
}

#[test]
fn comments_and_blank_lines_in_an_ide_file_are_skipped() {
    let index = index_of("# a comment\n\n   \nobjs\n  # indented comment\nlamp, lamp_txd, 100, 0\nend\n");
    assert_eq!(names(&index, "lamp"), ["lamp_txd"]);
}

#[test]
fn section_names_are_case_insensitive_and_end_resets_them() {
    let index = index_of("OBJS\nLamp, a, 1\nEND\nlamp2, b, 1\n");
    assert_eq!(names(&index, "lamp"), ["a"]);
    assert!(names(&index, "lamp2").is_empty(), "a record outside a section is not read");
}

#[test]
fn every_model_section_gives_a_dictionary() {
    let index = index_of(
        "objs\nA, ta, 1\nend\ntobj\nB, tb, 1\nend\nanim\nC, tc, 1\nend\ncars\nD, td, car\nend\nweap\nE, te, 1\nend\n",
    );
    let found: Vec<Vec<String>> = ["a", "b", "c", "d", "e"].iter().map(|m| names(&index, m)).collect();
    assert_eq!(found, [vec!["ta"], vec!["tb"], vec!["tc"], vec!["td"], Vec::<&str>::new()]);
}

#[test]
fn peds_and_weapons_only_give_names() {
    let index = index_of("peds\nNiko, niko_txd, 1\nend\nweap\nGun, gun_txd, 1\nend\n");
    assert_eq!(index.model_name(rage_core::hash::joaat("niko")).as_deref(), Some("Niko"));
    assert_eq!(index.model_name(rage_core::hash::joaat("gun")).as_deref(), Some("Gun"));
    assert!(names(&index, "niko").is_empty() && names(&index, "gun").is_empty());
}

#[test]
fn a_null_or_empty_dictionary_is_not_one() {
    let index = index_of("objs\nA, null, 1\nB, , 1\n, c, 1\nD\nend\n");
    assert!(["a", "b", "d"].iter().all(|m| names(&index, m).is_empty()));
    assert_eq!(index.model_name(rage_core::hash::joaat("a")).as_deref(), Some("A"));
    assert_eq!(index.model_name(rage_core::hash::joaat("")), None, "a record without a model has no name");
}

#[test]
fn the_first_definition_of_a_model_wins() {
    let index = index_of("objs\nA, first, 1\nA, second, 1\nend\n");
    assert_eq!(names(&index, "a"), ["first"]);
}

#[test]
fn dictionaries_follow_their_parents_and_stop_at_a_cycle() {
    let index = index_of("objs\nA, one, 1\nend\ntxdp\none, two\ntwo, three\nthree, one\nend\n");
    assert_eq!(names(&index, "a"), ["one", "two", "three"]);
}

#[test]
fn a_chain_of_parents_is_cut_after_seventeen() {
    let mut text = String::from("objs\nA, d0, 1\nend\ntxdp\n");
    for i in 0..40 {
        text.push_str(&format!("d{i}, d{}\n", i + 1));
    }
    text.push_str("end\n");
    assert_eq!(names(&index_of(&text), "a").len(), 17);
}

#[test]
fn an_interior_collects_its_objects_until_its_rooms() {
    let index = index_of(
        "mlo\nHall, 1, 2, 3, 4, -1, -1, -1\n  Chair, 1, 2, 3, 0, 0, 0, 1, 0, 384,\n\
         , 1, 2, 3, 0, 0, 0, 1\n  Short, 1, 2, 3\n  Odd, a, 2, 3, 0, 0, 0, 1\n\
         mloroomstart\n  Late, 5, 5, 5, 0, 0, 0, 1\nroomend\nMLOEND\nend\n",
    );
    let inside = index.mlo_entities(rage_core::hash::joaat("hall")).unwrap();
    assert_eq!(
        inside,
        [MloEntity { model: "Chair".into(), position: [1.0, 2.0, 3.0], rotation: [0.0, 0.0, 0.0, 1.0] }]
    );
    assert!(index.mlo_entities(rage_core::hash::joaat("chair")).is_none());
}

#[test]
fn a_second_interior_of_the_same_name_replaces_the_first() {
    let index =
        index_of("mlo\nHall, 1\nOne, 0, 0, 0, 0, 0, 0, 1\nmloend\nHall, 1\nTwo, 0, 0, 0, 0, 0, 0, 1\nmloend\nend\n");
    let inside = index.mlo_entities(rage_core::hash::joaat("hall")).unwrap();
    assert_eq!(inside.iter().map(|e| e.model.as_str()).collect::<Vec<_>>(), ["Two"]);
}

#[test]
fn portals_end_the_objects_of_an_interior() {
    let index = index_of("mlo\nHall, 1\nmloportalstart\nGhost, 0, 0, 0, 0, 0, 0, 1\nmloend\nend\n");
    assert!(index.mlo_entities(rage_core::hash::joaat("hall")).unwrap().is_empty());
}

#[test]
fn a_model_file_in_the_nearest_folder_is_preferred() {
    let game = Path::new("game");
    let mut index = TextureIndex::default();
    let base = game.join("pc").join("a.img");
    let episode = game.join("TLAD").join("pc").join("b.img");
    index.models.insert("taxi".into(), vec![(base, "taxi.wft".into()), (episode, "TAXI.wdr".into())]);
    let near_episode = game.join("TLAD").join("pc");
    assert_eq!(index.model_path("Taxi", &near_episode, game).as_deref(), Some("TLAD/pc/b.img/TAXI.wdr"));
    assert_eq!(index.model_path("Taxi", &game.join("pc"), game).as_deref(), Some("pc/a.img/taxi.wft"));
    assert_eq!(index.model_files("TAXI").len(), 2);
    assert!(index.model_files("bus").is_empty());
    assert_eq!(index.model_path("bus", game, game), None);
}

#[test]
fn a_model_outside_the_game_folder_has_no_path() {
    let mut index = TextureIndex::default();
    index.models.insert("taxi".into(), vec![(Path::new("elsewhere").join("a.img"), "taxi.wft".into())]);
    assert_eq!(index.model_path("taxi", Path::new("game"), Path::new("game")), None);
}

#[test]
fn a_model_without_a_file_may_be_inside_a_drawable_dictionary() {
    let game = Path::new("game");
    let mut index = TextureIndex::default();
    let hash = rage_core::hash::joaat("Prop1");
    let members = HashMap::from([(hash, (game.join("pc").join("dict.img"), "props.wdd".to_owned()))]);
    assert!(index.members.set(members).is_ok());
    assert_eq!(
        index.model_source("Prop1", game, game),
        Some(ModelSource::Member { dictionary: "pc/dict.img/props.wdd".into(), hash })
    );
    assert_eq!(index.model_source("Prop2", game, game), None);
    index.models.insert("prop2".into(), vec![(game.join("pc").join("a.img"), "prop2.wdr".into())]);
    assert_eq!(index.model_source("Prop2", game, game), Some(ModelSource::File("pc/a.img/prop2.wdr".into())));
}

#[test]
fn archives_with_a_dictionary_list_the_preferred_folder_first() {
    let mut index = TextureIndex::default();
    let (base, episode) = (PathBuf::from("g/pc/a.img"), PathBuf::from("g/TLAD/pc/a.img"));
    index.dictionaries.insert("vehshare".into(), vec![base.clone(), episode.clone()]);
    assert_eq!(index.archives_of("VehShare", Path::new("g/TLAD")), [episode, base.clone()]);
    assert_eq!(index.archives_of("vehshare", Path::new("g/other")), [base.clone(), PathBuf::from("g/TLAD/pc/a.img")]);
    assert!(index.archives_of("none", Path::new("g")).is_empty());
}

#[test]
fn resource_types_have_names() {
    let found: Vec<&str> = [1, 7, 8, 32, 110, 112, 5].iter().map(|t| resource_type_name(*t)).collect();
    assert_eq!(
        found,
        ["generic", "texture dictionary", "texture dictionary", "bounds", "drawable", "fragment", "resource"]
    );
}

#[test]
fn car_colours_skip_bad_lines_and_other_sections() {
    let colours =
        parse_car_colours("col\n1,2\n300, x, 3\n51, 102, 255, extra, 4\n  \nend\n0, 0, 0\ncol\n255, 255, 255");
    assert_eq!(colours, [[0.2, 0.4, 1.0], [1.0, 1.0, 1.0]]);
    assert!(parse_car_colours("").is_empty());
}

#[test]
fn audio_names_are_words_of_the_configuration_files() {
    let mut names = rage_rpf::gta4::AudioNames::new();
    add_audio_names(b"\0\x01BANK_One\\Sub-Bank.v2/x a \xff\xfeLong\r\n", &mut names);
    let mut found: Vec<String> = names.values().cloned().collect();
    found.sort();
    assert_eq!(found, ["bank_one", "long", "sub-bank.v2"]);
    assert_eq!(names.get(&rage_core::hash::joaat("bank_one")).map(String::as_str), Some("bank_one"));
    let long = "a".repeat(65);
    let mut none = rage_rpf::gta4::AudioNames::new();
    add_audio_names(long.as_bytes(), &mut none);
    assert!(none.is_empty(), "a run of more than 64 characters is not a name");
}

#[test]
fn a_placement_file_round_trips_through_its_text_form() {
    let bytes = wpl_from_text("inst\n1.5, 2, 3, 0, 0, 0, 1, lamp, 2, -1, 0, 0\nend\n", None).unwrap();
    let (text, records) = wpl_to_text(None, &bytes).unwrap();
    assert_eq!(records, 1);
    let hash = rage_core::hash::joaat("lamp");
    assert!(text.contains(&format!("1.5, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 0x{hash:08X}, 2, -1, 0, 0\n")), "{text}");
    assert_eq!(wpl_round_trip(None, &bytes).unwrap(), (1, 0));
    assert_eq!(wpl_from_text(&text, Some(&bytes)).unwrap(), bytes, "unchanged lines keep their bytes");
}

#[test]
fn damaged_placement_data_is_an_error() {
    assert!(wpl_to_text(None, b"too short").is_err());
    assert!(wpl_round_trip(None, b"too short").is_err());
    assert!(wpl_from_text("inst\n1, 2\nend\n", None).is_err());
    assert!(wpl_from_text("inst\n1, 2, 3, 0, 0, 0, 1, lamp, 2, -1, 0, 0\nend\n", Some(b"bad")).is_err());
}

#[test]
fn a_script_header_needs_a_known_signature() {
    assert!(sco_rows(b"nope").is_none());
    assert!(sco_listing("x.sco", b"nope").is_err());
    assert!(read_sco(&[]).is_err());
}
