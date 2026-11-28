use rage_formats::clip::{BoneTrack, Clip, ClipPart};

use super::*;

fn set(tags: &[u16]) -> HashSet<u16> {
    tags.iter().copied().collect()
}

fn names(list: &[&str]) -> HashSet<u16> {
    list.iter().map(|n| bone_tag(n)).collect()
}

fn track(bone: u16, track: u8) -> BoneTrack {
    BoneTrack { bone, track, ..Default::default() }
}

fn animation(tracks: Vec<BoneTrack>) -> Animation {
    let mut animation = Animation::empty();
    animation.tracks = tracks;
    animation
}

fn clip(name: &str, animation: usize) -> Clip {
    let part = ClipPart { animation, start: 0.0, end: 1.0, rate: 1.0 };
    Clip { name: name.into(), parts: vec![part], sequential: false }
}

#[test]
fn bone_tags_ignore_case_and_an_empty_name_is_the_lowest_tag() {
    assert_eq!(bone_tag("Door_DSide_F"), bone_tag("door_dside_f"));
    assert_eq!(bone_tag(""), 0x170);
    assert!(bone_tag("anything at all") >= 0x170);
}

#[test]
fn only_translation_rotation_and_scale_of_real_bones_count() {
    let a = animation(vec![
        track(0, TRACK_BONE_ROTATION),
        track(10, TRACK_BONE_TRANSLATION),
        track(11, TRACK_BONE_ROTATION),
        track(12, TRACK_BONE_SCALE),
        track(13, 5),
        track(14, 24),
        track(10, TRACK_BONE_ROTATION),
    ]);
    assert_eq!(animation_tags(&a), set(&[10, 11, 12]));
    assert!(animation_tags(&Animation::empty()).is_empty());
}

#[test]
fn the_kind_follows_the_share_of_bones() {
    // One human bone of two: half is enough.
    assert_eq!(classify(&set(&[0x2E28, 1])), Some(Kind::Ped));
    // Three main body bones among many others.
    let mut many: HashSet<u16> = (1000..1100).collect();
    assert_eq!(classify(&many), Some(Kind::Prop));
    many.extend([0x2E28, 0xE39F, 0xF9BB]);
    assert_eq!(classify(&many), Some(Kind::Ped));
    // A quarter of the bones are vehicle bones, and more than human ones.
    let mut car = names(&["wheel_lf", "wheel_rf"]);
    car.extend([1, 2, 3, 4, 5, 6]);
    assert_eq!(classify(&car), Some(Kind::Vehicle));
    car.extend([7, 8]);
    assert_eq!(classify(&car), Some(Kind::Prop));
}

#[test]
fn the_skeleton_of_the_human_is_shared() {
    assert_eq!(ped_skeleton().len(), PED_TAGS.len());
    assert!(Arc::ptr_eq(&ped_skeleton(), &ped_skeleton()));
}

#[test]
fn a_cutscene_clip_names_its_model() {
    assert_eq!(clip_model("S_M_Y_Cop_01^2_dual-12").as_deref(), Some("s_m_y_cop_01"));
    assert_eq!(clip_model("zion2-0").as_deref(), Some("zion2"));
    assert_eq!(clip_model("zion2-"), None);
    assert_eq!(clip_model("zion2-a1"), None);
    assert_eq!(clip_model("ab-0"), None);
    assert_eq!(clip_model("no_number"), None);
    assert_eq!(clip_model(""), None);
}

#[test]
fn a_clip_named_like_an_object_names_it() {
    assert_eq!(prop_clip("P_Door_01x").as_deref(), Some("p_door_01x"));
    assert_eq!(prop_clip("prop_bin").as_deref(), Some("prop_bin"));
    assert_eq!(prop_clip("des_brt3_door_01").as_deref(), Some("des_brt3_door_01"));
    assert_eq!(prop_clip("s_chair"), Some("s_chair".to_owned()));
    assert_eq!(prop_clip("idle"), None);
    assert_eq!(prop_clip("p_door@open"), None);
    assert_eq!(prop_clip("p_door open"), None);
    assert_eq!(prop_clip("p_a/b"), None);
}

#[test]
fn dictionary_names_give_the_model_first_and_never_generic_words() {
    assert_eq!(name_hints("va_zion2.ycd"), ["zion2", "va_zion2"]);
    assert_eq!(
        name_hints("anim@veh@armordillo@turret@base"),
        ["anim@veh@armordillo@turret@base", "armordillo", "turret"]
    );
    assert_eq!(name_hints("x/y/Missheist_jewel.ycd"), ["missheist_jewel", "jewel"]);
    assert!(name_hints("idle").is_empty());
    assert!(name_hints("123456").is_empty());
    assert!(name_hints("ab").is_empty());
}

#[test]
fn a_dictionary_of_vehicle_clips_without_vehicle_bones_still_names_vehicles() {
    let p = Profile::from_tags("va_cutter.ycd", vec![set(&[0x2E28, 0xE39F])], &[]);
    assert_eq!(p.kinds, [Kind::Vehicle, Kind::Ped]);
    assert_eq!(p.hints[0], "cutter");
}

#[test]
fn the_kinds_are_ordered_by_how_many_animations_have_them() {
    let ped = set(&[0x2E28, 0xE39F]);
    let car = names(&["wheel_lf", "wheel_rf"]);
    let p = Profile::from_tags("x", vec![car.clone(), ped.clone(), car.clone()], &[]);
    assert_eq!(p.kinds, [Kind::Vehicle, Kind::Ped]);
    let tie = Profile::from_tags("x", vec![car, ped], &[]);
    assert_eq!(tie.kinds, [Kind::Ped, Kind::Vehicle]);
    assert_eq!(tie.animations.len(), 2);
}

#[test]
fn animations_without_bones_make_a_ped_dictionary() {
    let p = Profile::from_tags("facials@gen_male", vec![HashSet::new()], &[]);
    assert!(p.animations.is_empty());
    assert_eq!(p.kinds, [Kind::Ped]);
}

#[test]
fn animals_and_female_peds_are_told_by_the_dictionary_name() {
    let animal = Profile::from_tags("creatures@cow@move.ycd", Vec::new(), &[]);
    assert_eq!(animal.animal.as_deref(), Some("cow"));
    assert_eq!(animal.describe(), "Animal animation (cow)");
    assert_eq!(Profile::from_tags("creatures@dog", Vec::new(), &[]).animal.as_deref(), Some("dog"));
    assert_eq!(Profile::from_tags("anim@move_f@x", Vec::new(), &[]).animal, None);
    for (name, female) in [("anim@amb@_f@x", true), ("female_idles", true), ("move_f@gen", true), ("move_m@gen", false)]
    {
        assert_eq!(Profile::from_tags(name, Vec::new(), &[]).female, female, "{name}");
    }
}

#[test]
fn hints_come_from_clips_first_without_repeats() {
    let p = Profile::from_tags("tun_meet-0.ycd", Vec::new(), &["zion2-0", "p_door_a", "zion2-1", "get_in"]);
    assert_eq!(&p.hints[..2], ["zion2", "p_door_a"]);
    assert_eq!(p.hints.iter().filter(|h| *h == "zion2").count(), 1);
    assert!(p.hints.contains(&"tun_meet-0".to_owned()) || p.hints.contains(&"tun".to_owned()));
}

#[test]
fn a_profile_says_what_it_is_for() {
    let ped = set(&[0x2E28, 0xE39F]);
    let car = names(&["wheel_lf", "wheel_rf"]);
    let prop = names(&["lever", "handle_base"]);
    let describe = |tags: Vec<HashSet<u16>>| Profile::from_tags("x", tags, &[]).describe();
    assert_eq!(describe(vec![ped.clone()]), "Human animation — fits all peds");
    assert_eq!(describe(vec![car.clone()]), "Vehicle animation");
    assert_eq!(describe(vec![prop.clone()]), "Object animation");
    assert_eq!(describe(vec![ped, car, prop]), "Animates peds, vehicles, objects");
}

#[test]
fn a_profile_is_built_from_a_dictionary() {
    let dict = ClipDictionary {
        clips: vec![clip("zion2-0", 0), clip("unrelated", 1)],
        animations: vec![
            animation(vec![track(bone_tag("wheel_lf"), 1), track(bone_tag("wheel_rf"), 1)]),
            animation(vec![track(0x2E28, 1), track(0xE39F, 1)]),
        ],
    };
    let p = Profile::new("x64/zion2.ycd", &dict);
    assert_eq!(p.animations.len(), 2);
    assert_eq!(p.hints[0], "zion2");
    assert_eq!(p.kinds, [Kind::Ped, Kind::Vehicle]);
}

#[test]
fn a_skeleton_fits_by_the_share_of_the_best_animations_bones() {
    let p = Profile::from_tags("x", vec![set(&[1, 2, 3, 4]), set(&[0x2E28, 0xE39F])], &[]);
    assert_eq!(p.fit(&set(&[1, 2, 3])), (750, 3, Some(Kind::Prop)));
    assert_eq!(p.fit(&set(&[0x2E28, 0xE39F, 1])), (1000, 2, Some(Kind::Ped)));
    assert_eq!(p.fit(&HashSet::new()), (0, 0, Some(Kind::Prop)));
    assert_eq!(Profile::from_tags("x", Vec::new(), &[]).fit(&set(&[1])), (0, 0, None));
}

#[test]
fn model_names_are_lower_case_stems() {
    assert_eq!(model_stem("x64e.rpf/vehicles.rpf/Adder.YFT"), "adder");
    assert_eq!(model_stem("adder+hi.yft"), "adder+hi");
    assert_eq!(model_stem("noext"), "noext");
    assert_eq!(model_stem("a/b.c.d"), "b");
}

fn candidate(vpath: &str, tags: &[&str]) -> Candidate {
    Candidate { vpath: vpath.into(), tags: Some(Arc::new(names(tags))) }
}

fn roof_profile() -> Profile {
    Profile::from_tags("va_zion2", vec![names(&["soft_1", "soft_2", "roof", "window_lf"])], &[])
}

#[test]
fn of_several_files_with_one_name_the_better_fit_stays() {
    let better = candidate("update/x/zion2.yft", &["soft_1", "soft_2", "roof", "window_lf"]);
    let worse = candidate("a/zion2.yft", &["soft_1"]);
    assert_eq!(rank(&roof_profile(), vec![worse, better]), ["update/x/zion2.yft"]);
}

#[test]
fn of_equal_files_the_base_games_stays() {
    let tags = ["soft_1", "roof"];
    let ranked = rank(&roof_profile(), vec![candidate("update/x/zion2.yft", &tags), candidate("x64/zion2.yft", &tags)]);
    assert_eq!(ranked, ["x64/zion2.yft"]);
}

#[test]
fn models_without_any_of_the_bones_are_dropped_when_others_have_some() {
    let ranked = rank(&roof_profile(), vec![candidate("a/none.yft", &["lever"]), candidate("a/some.yft", &["roof"])]);
    assert_eq!(ranked, ["a/some.yft"]);
}

#[test]
fn when_nothing_fits_every_model_stays_but_those_of_unknown_skeletons_come_last() {
    let ranked = rank(
        &roof_profile(),
        vec![
            candidate("a/z.yft", &["lever"]),
            Candidate { vpath: "a/b.yft".into(), tags: None },
            candidate("a/a.yft", &[]),
        ],
    );
    assert_eq!(ranked, ["a/z.yft", "a/a.yft", "a/b.yft"]);
    assert!(rank(&roof_profile(), Vec::new()).is_empty());
}

#[test]
fn the_dictionarys_main_kind_comes_first_then_the_better_fit() {
    let ped = set(&[0x2E28, 0xE39F, 0xF9BB, 0x9000]);
    let car = names(&["wheel_lf", "wheel_rf", "roof", "boot"]);
    let both = Profile::from_tags("x", vec![ped.clone(), ped.clone(), car.clone()], &[]);
    let half_car = names(&["wheel_lf", "wheel_rf"]);
    let list = vec![
        Candidate { vpath: "a/car_half.yft".into(), tags: Some(Arc::new(half_car)) },
        Candidate { vpath: "a/car_full.yft".into(), tags: Some(Arc::new(car)) },
        Candidate { vpath: "a/ped.ydd".into(), tags: Some(Arc::new(ped)) },
    ];
    assert_eq!(rank(&both, list), ["a/ped.ydd", "a/car_full.yft", "a/car_half.yft"]);
}

#[test]
fn a_hinted_model_comes_first_only_if_it_has_a_quarter_of_the_bones() {
    let p = Profile::from_tags("va_zion2", vec![names(&["soft_1", "soft_2", "soft_3", "soft_4", "roof"])], &[]);
    let hinted_weak = candidate("a/zion2.yft", &["soft_1"]);
    let strong = candidate("a/other.yft", &["soft_1", "soft_2", "soft_3", "soft_4"]);
    assert_eq!(rank(&p, vec![hinted_weak, strong]), ["a/other.yft", "a/zion2.yft"]);
    let hinted_ok = candidate("a/zion2.yft", &["soft_1", "soft_2"]);
    let strong = candidate("a/other.yft", &["soft_1", "soft_2", "soft_3", "soft_4"]);
    assert_eq!(rank(&p, vec![strong, hinted_ok]), ["a/zion2.yft", "a/other.yft"]);
}

#[test]
fn a_clips_bones_are_those_of_its_first_animation() {
    let dict = ClipDictionary {
        clips: vec![
            clip("first", 0),
            clip("outside", 9),
            Clip { name: "no parts".into(), parts: Vec::new(), sequential: false },
        ],
        animations: vec![animation(vec![track(5, 1), track(6, 0)])],
    };
    let tags = clip_tags(&dict);
    let summary: Vec<(&str, usize)> = tags.iter().map(|(n, t)| (n.as_str(), t.len())).collect();
    assert_eq!(summary, [("first", 2), ("outside", 0), ("no parts", 0)]);
}

#[test]
fn the_best_clip_has_the_most_bones_of_the_model() {
    let clips = vec![("a".to_owned(), set(&[1])), ("b".to_owned(), set(&[1, 2, 3])), ("c".to_owned(), set(&[1, 2]))];
    assert_eq!(best_clip(&clips, &set(&[1, 2, 3]), "x/model.yft"), 1);
    assert_eq!(best_clip(&[], &set(&[1]), "model.yft"), 0);
}

#[test]
fn of_equally_good_clips_the_first_wins_and_a_clip_named_after_the_model_wins_if_it_moves_something() {
    let clips = vec![("a".to_owned(), set(&[1])), ("zion2^1".to_owned(), set(&[1])), ("other-0".to_owned(), set(&[1]))];
    assert_eq!(best_clip(&clips, &set(&[1]), "a/Other.yft"), 2);
    assert_eq!(best_clip(&clips, &set(&[1]), "a/zion2.yft"), 1);
    assert_eq!(best_clip(&clips, &set(&[1]), "a/nothing.yft"), 0);
    assert_eq!(best_clip(&clips, &set(&[9]), "a/zion2.yft"), 0);
}

#[test]
fn a_model_that_cannot_be_read_has_no_skeleton_tags() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-game");
    assert!(skeleton_tags(&game, None, "common.rpf/models/a_missing.yft").is_none());
    assert!(skeleton_tags(&game, None, "common.rpf/models/a_missing.yft").is_none());
}

#[test]
fn rdr2_peds_are_listed_with_the_player_first_then_story_characters_once_each() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-game");
    let files = ["a/zz.ymt", "a/cs_b.ymt", "a/player_zero.ymt", "b/cs_b.ymt", "a/aa.ymt", "a/cs_a.ymt"];
    let found = rdr2_ped_candidates(&game, files.iter().map(|f| f.to_string()).collect());
    let stems: Vec<String> = found.iter().map(|c| model_stem(&c.vpath)).collect();
    assert_eq!(stems, ["player_zero", "cs_a", "cs_b", "aa", "zz"]);
    assert!(found.iter().all(|c| c.tags.is_none()));
    assert!(rdr2_ped_candidates(&game, Vec::new()).is_empty());
}
