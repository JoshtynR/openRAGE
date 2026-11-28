use rage_formats::clip::{Animation, BoneTrack, ClipPart};

use super::*;

fn parse(items: &str) -> Cutscene {
    from_xml(&format!(
        "<rage__cutfCutsceneFile2><pCutsceneObjects>{items}</pCutsceneObjects></rage__cutfCutsceneFile2>"
    ))
    .unwrap()
}

fn light(extra: &str) -> String {
    format!(r#"<Item type="rage__cutfLightObject"><cName>l</cName>{extra}</Item>"#)
}

#[test]
fn object_types_become_kinds() {
    let kinds: Vec<Kind> = [
        "rage__cutfPedModelObject",
        "rage__cutfVehicleModelObject",
        "rage__cutfPropModelObject",
        "rage__cutfWeaponModelObject",
        "rage__cutfHiddenModelObject",
        "rage__cutfCameraObject",
        "rage__cutfLightObject",
        "rage__cutfAudioObject",
        "rage__cutfOverlayObject",
        "",
    ]
    .iter()
    .map(|t| Kind::of(t))
    .collect();
    use Kind::*;
    assert_eq!(kinds, [Ped, Vehicle, Prop, Prop, Prop, Camera, Light, Audio, Other, Other]);
    assert_eq!(Kind::of("RAGE__CUTFPEDMODELOBJECT"), Ped, "case does not matter");
}

#[test]
fn kinds_have_labels_and_model_types() {
    let labels: Vec<&str> = [Kind::Ped, Kind::Vehicle, Kind::Prop, Kind::Camera, Kind::Light, Kind::Audio, Kind::Other]
        .iter()
        .map(|k| k.label())
        .collect();
    assert_eq!(labels, ["Person", "Vehicle", "Prop", "Camera", "Light", "Audio", "Other"]);
    assert_eq!(Kind::Ped.model_extensions(), [".ydd", ".yft"]);
    assert_eq!(Kind::Vehicle.model_extensions(), [".yft"]);
    assert_eq!(Kind::Prop.model_extensions(), [".ydr", ".yft", ".ydd"]);
    assert!(Kind::Camera.model_extensions().is_empty() && Kind::Other.model_extensions().is_empty());
}

#[test]
fn an_actor_is_named_by_its_streaming_name_first() {
    let c = parse(
        r#"<Item type="rage__cutfPedModelObject"><cName> hash_1 </cName><StreamingName> csb_x </StreamingName></Item>
           <Item type="rage__cutfPedModelObject"><cName>only_name</cName></Item>
           <Item type="rage__cutfPedModelObject"><StreamingName>  </StreamingName><cName>blank_streaming</cName></Item>
           <Item type="rage__cutfPedModelObject"/>"#,
    );
    let names: Vec<&str> = c.actors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["csb_x", "only_name", "blank_streaming"]);
    assert_eq!(c.actors[0].object_type, "rage__cutfPedModelObject");
}

#[test]
fn objects_of_unknown_types_or_without_names_are_not_actors() {
    let c = parse(
        r#"<Item type="rage__cutfAssetManagerObject"><cName>manager</cName></Item>
           <Item><cName>no_type</cName></Item>
           <Item type="rage__cutfCameraObject"/>"#,
    );
    assert!(c.actors.is_empty());
}

#[test]
fn a_prop_names_its_archetype_file() {
    let c = parse(
        r#"<Item type="rage__cutfPropModelObject"><StreamingName>p</StreamingName><typeFile> v_cut </typeFile></Item>
           <Item type="rage__cutfPropModelObject"><StreamingName>q</StreamingName><typeFile></typeFile></Item>"#,
    );
    assert_eq!(c.actors[0].type_file.as_deref(), Some("v_cut"));
    assert_eq!(c.actors[1].type_file, None);
}

#[test]
fn a_light_has_defaults_for_what_it_leaves_out() {
    let c = parse(&light(r#"<vPosition x="1" y="2" z="3"/>"#));
    assert_eq!(
        c.lights,
        [Light {
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            color: [1.0; 3],
            intensity: 1.0,
            range: 5.0,
            cone: 60.0,
            spot: false,
        }]
    );
}

#[test]
fn a_light_reads_its_values() {
    let c = parse(&light(
        r#"<vPosition x="1" y="2" z="3"/><vDirection x="0" y="1" z="0"/><vColour x="0.5" y="0.25" z="0"/>
           <fIntensity value="4"/><fFallOff value="0.01"/><fConeAngle value="30"/><iLightType value="2"/>"#,
    ));
    let l = c.lights[0];
    assert_eq!((l.direction, l.color), ([0.0, 1.0, 0.0], [0.5, 0.25, 0.0]));
    assert_eq!((l.intensity, l.cone, l.spot), (4.0, 30.0, true));
    assert_eq!(l.range, 0.1, "never below a tenth of a metre");
    let point = parse(&light(r#"<vPosition x="0" y="0" z="0"/><iLightType value="1"/>"#));
    assert!(!point.lights[0].spot);
}

#[test]
fn a_light_needs_a_whole_position() {
    assert!(parse(&light("")).lights.is_empty());
    assert!(parse(&light(r#"<vPosition x="1" y="2"/>"#)).lights.is_empty());
    assert!(parse(&light(r#"<vPosition x="1" y="two" z="3"/>"#)).lights.is_empty());
    let not_a_light = r#"<Item type="rage__cutfPropModelObject"><StreamingName>p</StreamingName><vPosition x="1" y="2" z="3"/></Item>"#;
    assert!(parse(not_a_light).lights.is_empty());
    assert_eq!(parse(not_a_light).actors.len(), 1);
}

#[test]
fn the_scene_has_a_length_an_offset_and_a_turn() {
    let c = from_xml(r#"<C><fTotalDuration value="12.5"/><vOffset x="10" y="-2" z="0.5"/><fRotation value="90"/></C>"#)
        .unwrap();
    assert_eq!((c.duration, c.offset, c.rotation), (12.5, [10.0, -2.0, 0.5], 90.0));
    assert!(c.actors.is_empty() && c.lights.is_empty());
}

#[test]
fn a_scene_without_details_has_zeros() {
    let c = from_xml("<C/>").unwrap();
    assert_eq!((c.duration, c.offset, c.rotation), (0.0, [0.0; 3], 0.0));
    let bad = from_xml(r#"<C><fTotalDuration value="long"/><vOffset x="1" y="2"/><fRotation/></C>"#).unwrap();
    assert_eq!((bad.duration, bad.offset, bad.rotation), (0.0, [0.0; 3], 0.0));
}

#[test]
fn damaged_xml_is_an_error() {
    assert!(from_xml("<C>").is_err());
    assert!(from_xml("").is_err());
    let dtd = r#"<!DOCTYPE C [<!ENTITY a "b">]><C/>"#;
    assert!(from_xml(dtd).is_err(), "a document type is refused");
}

fn track(bone: u16, track: u8) -> BoneTrack {
    BoneTrack { bone, format: 0, track, ..Default::default() }
}

/// A one-second clip of two frames with a constant value per track.
fn dictionary(tracks: &[(u8, [f32; 4])]) -> (ClipDictionary, Clip) {
    let list = tracks.iter().map(|(t, _)| track(0, *t)).collect();
    let values = tracks.iter().map(|(_, v)| vec![*v; 2]).collect();
    let animation = Animation::from_frames(2, 1.0, list, values);
    let clip = Clip {
        name: "c".into(),
        parts: vec![ClipPart { animation: 0, start: 0.0, end: 1.0, rate: 1.0 }],
        sequential: false,
    };
    (ClipDictionary { clips: vec![clip.clone()], animations: vec![animation] }, clip)
}

#[test]
fn a_track_is_found_by_bone_and_kind() {
    let (dict, clip) = dictionary(&[(5, [1.0, 2.0, 3.0, 0.0])]);
    assert_eq!(track_at(&dict, &clip, 0, 5, 0.5), Some([1.0, 2.0, 3.0, 0.0]));
    assert_eq!(track_at(&dict, &clip, 0, 6, 0.5), None, "no such track");
    assert_eq!(track_at(&dict, &clip, 3, 5, 0.5), None, "no such bone");
    let dangling = Clip { parts: vec![ClipPart { animation: 9, start: 0.0, end: 1.0, rate: 1.0 }], ..clip.clone() };
    assert_eq!(track_at(&dict, &dangling, 0, 5, 0.0), None);
    let empty = Clip { parts: Vec::new(), ..clip };
    assert_eq!(track_at(&dict, &empty, 0, 5, 0.0), None);
}

#[test]
fn the_mover_is_a_translation_and_a_rotation() {
    let (dict, clip) = dictionary(&[(5, [1.0, 2.0, 3.0, 0.0])]);
    let m = mover(&dict, &clip, 0.0);
    assert_eq!([m[12], m[13], m[14]], [1.0, 2.0, 3.0]);
    assert_eq!([m[0], m[5], m[10]], [1.0, 1.0, 1.0], "no rotation track: no turn");
    let (none, clip) = dictionary(&[]);
    let at_origin = mover(&none, &clip, 0.0);
    assert_eq!([at_origin[12], at_origin[13], at_origin[14]], [0.0; 3]);
}

#[test]
fn the_camera_needs_a_position_and_a_rotation() {
    let (dict, clip) = dictionary(&[(7, [1.0, 2.0, 3.0, 0.0]), (8, [0.0, 0.0, 0.0, 1.0])]);
    assert_eq!(camera(&dict, &clip, 0.0), Some(([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], 45.0)));
    let (position_only, clip) = dictionary(&[(7, [1.0, 2.0, 3.0, 0.0])]);
    assert!(camera(&position_only, &clip, 0.0).is_none());
}

#[test]
fn the_field_of_view_must_be_sensible() {
    let fov = |value: f32| {
        let (dict, clip) = dictionary(&[(7, [0.0; 4]), (8, [0.0, 0.0, 0.0, 1.0]), (27, [value, 0.0, 0.0, 0.0])]);
        camera(&dict, &clip, 0.0).unwrap().2
    };
    assert_eq!(
        [fov(60.0), fov(1.0), fov(1.5), fov(170.0), fov(169.0), fov(0.0), fov(-5.0)],
        [60.0, 45.0, 1.5, 45.0, 169.0, 45.0, 45.0]
    );
}

#[test]
fn the_camera_clip_is_the_one_named_exportcamera() {
    let named = |n: &str| Clip { name: n.into(), parts: Vec::new(), sequential: true };
    let dict = ClipDictionary { clips: vec![named("a"), named("ExportCamera")], animations: Vec::new() };
    assert_eq!(camera_clip(&dict), Some(1));
    assert_eq!(camera_clip(&ClipDictionary::default()), None);
}

#[test]
fn clips_are_matched_to_actors_by_name_and_number() {
    let named = |n: &str| Clip { name: n.into(), parts: Vec::new(), sequential: true };
    let actor = |n: &str| Actor { kind: Kind::Ped, name: n.into(), object_type: String::new(), type_file: None };
    let dict = ClipDictionary {
        clips: vec![named("Bob^2"), named("bob"), named("bob^x"), named("Alice_dual")],
        animations: Vec::new(),
    };
    let actors = [actor("BOB"), actor("alice"), actor("bob"), actor("bob"), actor("nobody")];
    assert_eq!(actor_clips(&actors, &dict), [Some(1), Some(3), None, Some(0), None]);
    assert!(actor_clips(&[], &dict).is_empty());
}
