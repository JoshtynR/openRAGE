use super::*;

fn model(index: u32, name: &str, anim: &str) -> CutModel {
    CutModel { index, model: name.into(), anim: anim.into(), face: None }
}

fn variation(model: u32, component: u32, drawable: u32, texture: u32, time: f32) -> Variation {
    Variation { model, component, drawable, texture, time }
}

#[test]
fn the_actor_key_drops_only_a_numeric_section_suffix() {
    assert_eq!(actor_key("CS_PhilB_0"), "cs_philb");
    assert_eq!(actor_key("A_1_2"), "a_1");
    assert_eq!(actor_key("CS_Phil_B"), "cs_phil_b");
    assert_eq!(actor_key("name"), "name");
    assert_eq!(actor_key("_5"), "_5");
    assert_eq!(actor_key("abc_"), "abc_");
    assert_eq!(model(0, "X", "Prop-2_7").actor(), "prop-2");
}

#[test]
fn prop_names_and_bones_follow_the_anchor() {
    let prop = |anchor| PropChoice { model: 0, anchor, variant: 12 };
    assert_eq!(prop(0).name().as_deref(), Some("p_head_012"));
    assert_eq!(prop(8).name().as_deref(), Some("p_hip_012"));
    assert_eq!(prop(9).name(), None);
    let bones: Vec<&str> = (0..9).map(|a| prop(a).bone()).collect();
    assert_eq!(
        bones,
        [
            "Char_Head",
            "Char_Head",
            "Char_Head",
            "Char_Head",
            "Char_L_Hand",
            "Char_R_Hand",
            "Char_L_Forearm",
            "Char_R_Forearm",
            "Char_Pelvis"
        ]
    );
}

#[test]
fn component_names_cover_eleven_parts() {
    assert_eq!(variation(0, 0, 0, 0, 0.0).component_name(), Some("head"));
    assert_eq!(variation(0, 6, 0, 0, 0.0).component_name(), Some("jckt"));
    assert_eq!(variation(0, 10, 0, 0, 0.0).component_name(), Some("face"));
    assert_eq!(variation(0, 11, 0, 0, 0.0).component_name(), None);
}

#[test]
fn archives_and_file_types_are_ranked() {
    assert_eq!(archive_rank(Path::new("g/pc/anim/CutsProps.IMG")), 0);
    assert_eq!(archive_rank(Path::new("g/componentpeds.img")), 1);
    assert_eq!(archive_rank(Path::new("g/vehicles.img")), 2);
    assert_eq!(archive_rank(Path::new("g/other.img")), 3);
    assert_eq!(archive_rank(Path::new("")), 3);
    assert_eq!([ext_rank("a.WDD"), ext_rank("a.wft"), ext_rank("a.wdr"), ext_rank("a.bin")], [0, 1, 2, 3]);
}

#[test]
fn an_archive_belongs_to_the_base_game_or_an_episode() {
    let game = Path::new("game");
    let base = game.join("pc").join("models").join("vehicles.img");
    let tlad = game.join("TLAD").join("pc").join("vehicles.img");
    assert!(in_episode(game, "", &base));
    assert!(!in_episode(game, "", &tlad));
    assert!(in_episode(game, "tlad/", &tlad));
    assert!(!in_episode(game, "tlad/", &base));
    assert!(!in_episode(game, "tbogt/", &tlad));
    assert!(in_episode(game, "", Path::new("elsewhere").join("x.img").as_path()));
}

#[test]
fn a_model_file_gets_its_kind_from_its_type_and_archive() {
    let game = Path::new("game");
    let at = |archive: &str| game.join("pc").join(archive);
    let located = |archive: &str, entry: &str| model_file_location(game, &at(archive), entry).unwrap();
    let car = located("vehicles.img", "taxi.wft");
    assert_eq!(car.source, ModelSource::File("pc/vehicles.img/taxi.wft".into()));
    assert_eq!(car.kind, Kind::Vehicle);
    assert_eq!(located("componentpeds.img", "player.WDD").kind, Kind::Ped);
    assert_eq!(located("vehicles.img", "x.wdd").kind, Kind::Ped, "a dictionary is a person");
    assert_eq!(located("cutsprops.img", "phone.wdr").kind, Kind::Prop);
    assert!(model_file_location(game, Path::new("outside").join("a.img").as_path(), "a.wdr").is_none());
}

#[test]
fn the_episode_needs_a_folder_separator() {
    assert_eq!(episode("TLAD"), "");
    assert_eq!(episode("TBoGT/x"), "TBoGT/");
    assert_eq!(episode("TLADX/x"), "");
}

fn actor_cut() -> Gta4Cutscene {
    let mut first = Section { duration: 10.0, models: vec![model(0, "CS_A", "CS_A_0")], ..Section::default() };
    first.variations = vec![
        variation(0, 1, 5, 0, 0.0),
        variation(0, 0, 2, 1, 4.0),
        variation(0, 2, 7, 0, 15.0),
        variation(0, 4, 1, 0, 50.0),
        variation(0, 99, 1, 0, 3.0),
        variation(3, 0, 8, 0, 6.0),
    ];
    let mut second = Section { duration: 10.0, models: vec![model(0, "CS_A", "CS_A_1")], ..Section::default() };
    second.variations = vec![variation(0, 0, 9, 0, 0.0), variation(0, 1, 6, 0, 0.0)];
    Gta4Cutscene { sections: vec![first, second], ..Default::default() }
}

#[test]
fn outfit_changes_are_timed_in_the_section_or_the_cutscene() {
    let cut = actor_cut();
    assert_eq!(cut.outfit("cs_a"), [("uppr", 5, 0)]);
    assert_eq!(
        cut.outfit_changes("cs_a"),
        [
            (4.0, vec![("uppr", 5, 0), ("head", 2, 1)]),
            (10.0, vec![("uppr", 6, 0), ("head", 9, 0)]),
            (15.0, vec![("uppr", 6, 0), ("head", 9, 0), ("lowr", 7, 0)]),
        ]
    );
    assert!(cut.outfit_changes("nobody").is_empty());
    assert!(cut.outfit("nobody").is_empty());
}

#[test]
fn an_outfit_part_that_does_not_change_is_not_a_change() {
    let mut cut = actor_cut();
    cut.sections[1].variations = vec![variation(0, 1, 5, 0, 0.0)];
    cut.sections[0].variations.truncate(1);
    assert!(cut.outfit_changes("cs_a").is_empty());
}

#[test]
fn props_and_vehicle_colours_belong_to_the_first_section_of_the_actor() {
    let mut cut = actor_cut();
    cut.sections[0].props =
        vec![PropChoice { model: 0, anchor: 1, variant: 0 }, PropChoice { model: 5, anchor: 0, variant: 0 }];
    cut.sections[1].props = vec![PropChoice { model: 0, anchor: 2, variant: 0 }];
    assert_eq!(cut.props("cs_a"), [PropChoice { model: 0, anchor: 1, variant: 0 }]);
    assert!(cut.props("nobody").is_empty());
    cut.sections[0].vehicles = vec![(0, [0; 4])];
    cut.sections[1].vehicles = vec![(0, [1, 2, 3, 4])];
    assert_eq!(cut.vehicle_colours("cs_a"), Some([1, 2, 3, 4]));
    assert_eq!(cut.vehicle_colours("nobody"), None);
}

#[test]
fn lights_are_listed_once_in_order_of_appearance() {
    let section =
        |names: &[&str]| Section { lights: names.iter().map(|n| (*n).to_owned()).collect(), ..Section::default() };
    let cut = Gta4Cutscene {
        sections: vec![section(&["FillLight1_0", "Key_0"]), section(&["Key_1", "FillLight1_1", "Rim_1"])],
        ..Default::default()
    };
    assert_eq!(cut.lights(), ["filllight1", "key", "rim"]);
}

#[test]
fn the_cutscene_description_takes_its_offset_from_the_first_section() {
    let cut = Gta4Cutscene {
        sections: vec![
            Section { duration: 1.5, offset: [1.0, 2.0, 3.0], orient: 90.0, ..Section::default() },
            Section { duration: 2.0, offset: [9.0; 3], ..Section::default() },
        ],
        ..Default::default()
    };
    let actors = vec![("a".to_owned(), "CS_A".to_owned()), ("b".to_owned(), "Biff".to_owned())];
    let car = ModelLocation { source: ModelSource::File("v".into()), kind: Kind::Vehicle };
    let c = cutscene_of(&cut, &actors, &[Some(car), None]);
    assert_eq!((c.duration, c.offset, c.rotation), (3.5, [1.0, 2.0, 3.0], 0.0));
    let cast: Vec<(&str, Kind)> = c.actors.iter().map(|a| (a.name.as_str(), a.kind)).collect();
    assert_eq!(cast, [("CS_A", Kind::Vehicle), ("Biff", Kind::Prop)]);
    assert_eq!(cutscene_of(&Gta4Cutscene::default(), &[], &[]).offset, [0.0; 3]);
}

fn light_dictionary(tracks: &[(u8, [f32; 4])]) -> (ClipDictionary, Clip) {
    use rage_formats::clip::BoneTrack;
    let list: Vec<BoneTrack> =
        tracks.iter().map(|(t, _)| BoneTrack { bone: 0, format: 0, track: *t, ..Default::default() }).collect();
    let values = tracks.iter().map(|(_, v)| vec![*v; 2]).collect();
    let animation = Animation::from_frames(2, 1.0, list, values);
    let clip = Clip {
        name: "light".into(),
        parts: vec![ClipPart { animation: 0, start: 0.0, end: 1.0, rate: 1.0 }],
        sequential: false,
    };
    (ClipDictionary { clips: vec![clip.clone()], animations: vec![animation] }, clip)
}

#[test]
fn a_light_with_only_a_position_uses_defaults() {
    let (dict, clip) = light_dictionary(&[(5, [1.0, 2.0, 3.0, 0.0])]);
    let light = light_at(&dict, &clip, 0.5).unwrap();
    assert_eq!(light.position, [1.0, 2.0, 3.0]);
    assert_eq!((light.direction, light.color), ([0.0, 0.0, -1.0], [1.0; 3]));
    assert_eq!((light.intensity, light.range, light.cone, light.spot), (1.0, 5.0, 180.0, false));
}

#[test]
fn a_light_reads_its_tracks() {
    use rage_formats::wad::{
        TRACK_LIGHT_COLOUR, TRACK_LIGHT_CONE, TRACK_LIGHT_DIRECTION, TRACK_LIGHT_INTENSITY, TRACK_LIGHT_RANGE,
    };
    let (dict, clip) = light_dictionary(&[
        (5, [1.0, 2.0, 3.0, 0.0]),
        (TRACK_LIGHT_INTENSITY, [2.5, 0.0, 0.0, 0.0]),
        (TRACK_LIGHT_CONE, [30.0, 0.0, 0.0, 0.0]),
        (TRACK_LIGHT_RANGE, [0.01, 0.0, 0.0, 0.0]),
        (TRACK_LIGHT_COLOUR, [0.5, 0.25, 0.0, 0.0]),
        (TRACK_LIGHT_DIRECTION, [0.0, 1.0, 0.0, 0.0]),
    ]);
    let light = light_at(&dict, &clip, 0.0).unwrap();
    assert_eq!((light.intensity, light.cone, light.spot), (2.5, 30.0, true));
    assert_eq!(light.range, 0.1, "never below a tenth of a metre");
    assert_eq!((light.color, light.direction), ([0.5, 0.25, 0.0], [0.0, 1.0, 0.0]));
}

#[test]
fn a_light_is_off_without_intensity_or_position() {
    use rage_formats::wad::TRACK_LIGHT_INTENSITY;
    let (dict, clip) = light_dictionary(&[(5, [0.0; 4]), (TRACK_LIGHT_INTENSITY, [0.0; 4])]);
    assert!(light_at(&dict, &clip, 0.0).is_none());
    let (dict, clip) = light_dictionary(&[(TRACK_LIGHT_INTENSITY, [1.0; 4])]);
    assert!(light_at(&dict, &clip, 0.0).is_none(), "no position");
}

#[test]
fn a_sound_is_laid_down_after_silence() {
    use rage_formats::awc::Pcm;
    let sound = Pcm { sample_rate: 2, channels: 2, samples: vec![1, 1, 2, 2, 3, 3] };
    let mut track = Pcm { sample_rate: 2, channels: 2, samples: Vec::new() };
    append_sound(&mut track, &sound, (1.0, f32::MAX), 10.0);
    assert_eq!(track.samples, [0, 0, 0, 0, 1, 1, 2, 2, 3, 3]);
    let mut limited = Pcm { sample_rate: 2, channels: 2, samples: vec![9; 10] };
    append_sound(&mut limited, &sound, (1.0, 2.0), 10.0);
    assert_eq!(limited.samples, [9, 9, 9, 9, 1, 1, 2, 2], "replaces what ran past its start, stops at the next sound");
}

#[test]
fn a_sound_of_another_rate_is_resampled() {
    use rage_formats::awc::Pcm;
    let fast = Pcm { sample_rate: 4, channels: 2, samples: vec![1, 1, 2, 2, 3, 3, 4, 4] };
    let mut track = Pcm { sample_rate: 2, channels: 2, samples: Vec::new() };
    append_sound(&mut track, &fast, (0.0, 1.0), 5.0);
    assert_eq!(track.samples, [1, 1, 3, 3]);
}

#[test]
fn sounds_start_where_their_sections_start() {
    let section = |duration: f32, audio: Option<&str>| Section {
        duration,
        audio: audio.map(str::to_owned),
        ..Section::default()
    };
    let cut = Gta4Cutscene {
        sections: vec![
            section(1.0, Some("B_1")),
            section(2.0, Some("")),
            section(3.0, None),
            section(4.0, Some("B_2")),
        ],
        ..Default::default()
    };
    assert_eq!(audio_segments(&cut), [(0.0, "b_1".to_owned()), (6.0, "b_2".to_owned())]);
}

#[test]
fn a_cutscene_without_sounds_or_subtitles_has_neither() {
    let cut = Gta4Cutscene { sections: vec![Section::default()], ..Default::default() };
    let (pcm, missing) = audio(Path::new("game"), "pc/anim/cuts.img/a.cut", &cut);
    assert!(pcm.is_none() && missing.is_empty());
    assert!(subtitles(Path::new("game"), "pc/anim/cuts.img/a.cut", &cut).is_empty());
}

#[test]
fn stereo_streams_stay_as_they_are() {
    use rage_formats::awc::Pcm;
    let stereo = Pcm { sample_rate: 22050, channels: 2, samples: vec![1, -1, 2, -2] };
    assert_eq!(to_stereo(&stereo).samples, stereo.samples);
    let loud = Pcm { sample_rate: 8000, channels: 3, samples: vec![30000, 30000, 30000] };
    assert_eq!(to_stereo(&loud).samples, [32767, 32767], "clamped to 16 bits");
}

#[test]
fn text_markup_is_removed_even_when_unterminated() {
    assert_eq!(plain_text("  plain  "), "plain");
    assert_eq!(plain_text("a~n~b~n~c"), "a\nb\nc");
    assert_eq!(plain_text("a~z~"), "a");
    assert_eq!(plain_text(""), "");
}
