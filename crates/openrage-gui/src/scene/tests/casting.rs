use openrage_app::cutscene::{Cutscene, Kind};
use rage_formats::clip::ClipPart;

use super::super::*;
use super::support::*;

fn paint_free() -> ActorExtras {
    ActorExtras { costumes: Vec::new(), worn: Vec::new(), paint: None }
}

fn dict() -> ClipDictionary {
    dictionary(vec![standing([0.0; 3], 1.0), standing([5.0, 0.0, 0.0], 1.0)])
}

#[test]
fn only_actors_with_a_model_and_a_clip_are_cast() {
    let cut = Cutscene {
        actors: vec![
            actor(Kind::Ped, "a"),
            actor(Kind::Ped, "no_model"),
            actor(Kind::Vehicle, "no_clip"),
            actor(Kind::Camera, "camera"),
            actor(Kind::Prop, "e"),
        ],
        ..Cutscene::default()
    };
    let inputs = ActorInputs {
        previews: vec![
            Some(model("a", false, 0.0)),
            None,
            Some(model("c", false, 0.0)),
            None,
            Some(model("e", false, 0.0)),
        ],
        clips: vec![Some(0), Some(0), None, Some(0), Some(1)],
        costumes: vec![Vec::new(), vec![(1.0, model("ignored", false, 0.0))], Vec::new(), Vec::new(), Vec::new()],
        props: Vec::new(),
        paints: Vec::new(),
    };
    let cast = cast_actors(&cut, &dict(), inputs);
    assert_eq!(cast.actors.len(), 2);
    assert_eq!(cast.actor_of, [Some(0), None, None, None, Some(1)]);
    assert_eq!((cast.missing.model, cast.missing.clip), (1, 1));
    assert_eq!((cast.actors[0].clip, cast.actors[1].clip), (0, 1));
    assert_eq!(cast.actors[1].preview.name, "e");
}

#[test]
fn each_actor_gets_the_extras_listed_at_its_own_place() {
    let cut = Cutscene { actors: vec![actor(Kind::Ped, "skipped"), actor(Kind::Ped, "kept")], ..Cutscene::default() };
    let inputs = ActorInputs {
        previews: vec![None, Some(model("kept", false, 0.0))],
        clips: vec![Some(0), Some(0)],
        costumes: vec![vec![(1.0, model("wrong", false, 0.0))], vec![(2.0, model("right", false, 0.0))]],
        props: Vec::new(),
        paints: Vec::new(),
    };
    let cast = cast_actors(&cut, &dict(), inputs);
    assert_eq!(cast.actors.len(), 1);
    assert_eq!(cast.actors[0].costumes.len(), 1);
    assert_eq!((cast.actors[0].costumes[0].0, cast.actors[0].costumes[0].1.name.as_str()), (2.0, "right"));
}

#[test]
fn nobody_is_cast_for_an_empty_cutscene() {
    let cast = cast_actors(
        &Cutscene::default(),
        &dict(),
        ActorInputs {
            previews: Vec::new(),
            clips: Vec::new(),
            costumes: Vec::new(),
            props: Vec::new(),
            paints: Vec::new(),
        },
    );
    assert!(cast.actors.is_empty() && cast.actor_of.is_empty());
    assert_eq!((cast.missing.model, cast.missing.clip), (0, 0));
}

#[test]
fn a_ped_loses_its_oversized_helper_surfaces() {
    let big = model("ped", false, 6.0);
    assert_eq!(dressed_look(&actor(Kind::Ped, "p"), &big).parts, [false]);
    assert_eq!(dressed_look(&actor(Kind::Vehicle, "v"), &big).parts, [true]);
    assert_eq!(dressed_look(&actor(Kind::Ped, "p"), &model("ped", false, 5.0)).parts, [true]);
    assert_eq!(dressed_look(&actor(Kind::Ped, "p"), &model("ped", false, 0.0)).parts, [true]);
}

#[test]
fn a_scene_actor_is_bound_to_its_clip_and_dressed() {
    let extras = ActorExtras { costumes: vec![(3.0, model("late", false, 6.0))], ..paint_free() };
    let sa = scene_actor(&actor(Kind::Ped, "p"), &dict(), model("p", true, 0.0), 1, extras);
    assert_eq!((sa.clip, sa.bindings.len()), (1, 1));
    assert!(sa.bindings[0].is_some());
    assert_eq!(sa.costumes[0].2.parts, [false], "the later outfit is dressed like a ped, too");
}

#[test]
fn bindings_follow_the_parts_of_a_clip_and_need_a_skeleton() {
    let mut d = dict();
    d.clips[0].parts.push(ClipPart { animation: 9, start: 0.0, end: 1.0, rate: 1.0 });
    let with = clip_bindings(&d, &model("p", true, 0.0), 0);
    assert_eq!(with.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false]);
    assert!(clip_bindings(&d, &model("p", false, 0.0), 0).is_empty());
}

#[test]
fn accessories_sit_on_the_bones_of_the_skeleton_that_exist() {
    let worn = vec![(model("hat", false, 0.0), "HEAD"), (model("glasses", false, 0.0), "no_such_bone")];
    let attached = worn_attachments(&model("p", true, 0.0), worn);
    assert_eq!(attached.len(), 1);
    let (hat, _, bone, rest) = &attached[0];
    assert_eq!((hat.name.as_str(), *bone), ("hat", 1));
    assert_eq!(&rest[12..15], &[0.0, 0.0, 1.7]);
}

#[test]
fn without_a_skeleton_nothing_is_worn() {
    assert!(worn_attachments(&model("p", false, 0.0), vec![(model("hat", false, 0.0), "head")]).is_empty());
}

#[test]
fn an_actor_is_dressed_in_the_latest_outfit_that_has_begun() {
    let extras =
        ActorExtras { costumes: vec![(5.0, model("a", false, 0.0)), (10.0, model("b", false, 0.0))], ..paint_free() };
    let sa = scene_actor(&actor(Kind::Ped, "p"), &dict(), model("base", false, 0.0), 0, extras);
    let name = |t: f32| sa.dressed(t).0.name.clone();
    assert_eq!(
        [name(0.0), name(4.9), name(5.0), name(9.0), name(10.0), name(99.0)],
        ["base", "base", "a", "a", "b", "b"]
    );
}
