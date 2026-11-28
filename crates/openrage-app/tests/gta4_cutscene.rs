//! GTA IV cutscenes on a synthetic game folder: model lookup, loading a `.cut`, subtitles of part cutscenes.

mod common;

use common::{Scratch, write_img};
use openrage_app::cutscene::Kind;
use openrage_app::gta4::ModelSource;
use openrage_app::gta4_cutscene::{self as cut, ModelLocation};
use rage_formats::gxt::{self, Table};

const CUT: &str = "[MISSION_TEXT_NAME]\nB1AUD\n[/MISSION_TEXT_NAME]\n[TEXT]\n204 696 B1_CUT1_1\n[/TEXT]\n\
[SECTION_START]\n[MODELS]\n0 taxi taxi_0\n1 Lamp Lamp_0\n2 player player_0 player_head_0\n[/MODELS]\n\
[DURATION]\n4000\n[/DURATION]\n[AUDIO]\nB_1\n[/AUDIO]\n[ANIM]\nB_1_0\n[/ANIM]\n[SECTION_END]\n";

fn game(name: &str) -> Scratch {
    let s = Scratch::new(name);
    s.write("GTAIV.exe", b"");
    s.write("common/data/default.ide", b"objs\nLamp, lamp_txd, 100, 0\nend\n");
    s.write("pc/models/cdimages/playerped.rpf", b"");
    write_img(&s, "pc/models/cdimages/vehicles.img", &[("taxi.wft", b"base taxi")]);
    write_img(&s, "TLAD/pc/models/cdimages/vehicles.img", &[("taxi.wft", b"episode taxi")]);
    write_img(&s, "pc/models/cdimages/props.img", &[("lamp.wdr", b"lamp")]);
    write_img(&s, "pc/models/cdimages/componentpeds.img", &[("lamp.WDD", b"ped")]);
    s
}

fn text(table: &str, entries: &[(&str, &str)]) -> Vec<u8> {
    let entries = entries.iter().map(|(k, v)| (rage_core::hash::joaat(k), (*v).to_owned())).collect();
    gxt::write(&[Table { name: table.into(), entries }])
}

#[test]
fn the_players_model_is_in_the_episodes_player_archive() {
    let g = game("player");
    let found = cut::find_model(g.path(), "pc/anim/cuts.img/a.cut", "Player").unwrap();
    assert_eq!(found.source, ModelSource::File("pc/models/cdimages/playerped.rpf/player.wft".into()));
    assert_eq!(found.kind, Kind::Ped);
    assert!(cut::find_model(g.path(), "TLAD/pc/anim/cuts.img/a.cut", "player").is_none(), "the episode has none");
}

#[test]
fn a_model_is_looked_up_in_the_episode_first() {
    let g = game("models");
    let base = cut::find_model(g.path(), "pc/anim/cuts.img/a.cut", "TAXI").unwrap();
    assert_eq!(
        base,
        ModelLocation {
            source: ModelSource::File("pc/models/cdimages/vehicles.img/taxi.wft".into()),
            kind: Kind::Vehicle
        }
    );
    let episode = cut::find_model(g.path(), "TLAD/pc/anim/cuts.img/a.cut", "taxi").unwrap();
    assert_eq!(episode.source, ModelSource::File("TLAD/pc/models/cdimages/vehicles.img/taxi.wft".into()));
    assert!(cut::find_model(g.path(), "pc/anim/cuts.img/a.cut", "nothing").is_none());
}

#[test]
fn a_dictionary_is_preferred_to_a_single_drawable_and_is_a_person() {
    let g = game("dictionary");
    let found = cut::find_model(g.path(), "pc/anim/cuts.img/a.cut", "lamp").unwrap();
    assert_eq!(found.source, ModelSource::File("pc/models/cdimages/componentpeds.img/lamp.WDD".into()));
    assert_eq!(found.kind, Kind::Ped);
}

#[test]
fn a_cutscene_is_loaded_with_its_cast_and_the_problems_found() {
    let g = game("load");
    write_img(&g, "pc/anim/cuts.img", &[("test.cut", CUT.as_bytes())]);
    let scene = cut::load(g.path(), "pc/anim/cuts.img/test.cut").unwrap();
    assert_eq!(scene.cut.sections.len(), 1);
    assert_eq!(scene.cutscene.duration, 4.0);
    let cast: Vec<(&str, Kind)> = scene.cutscene.actors.iter().map(|a| (a.name.as_str(), a.kind)).collect();
    assert_eq!(cast, [("taxi", Kind::Vehicle), ("Lamp", Kind::Ped), ("player", Kind::Ped)]);
    assert_eq!(scene.animated.problems, ["section 0: no b_1_0.wad"]);
    let clips: Vec<&str> = scene.animated.dict.clips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(clips, ["taxi", "lamp", "player", "exportcamera"]);
    assert!(scene.animated.lights.is_empty());
    assert_eq!(scene.models.iter().filter(|m| m.is_some()).count(), 3);
    assert_eq!(scene.paints, [None, None, None]);
    assert!(scene.subtitles.is_empty(), "the game has no text table");
    assert!(scene.audio.is_none());
    assert_eq!(scene.missing_audio, ["b_1"]);
    assert!(scene.effects.is_empty() && scene.effect_problems.is_empty());
}

#[test]
fn a_file_outside_an_archive_is_not_a_cutscene() {
    let g = game("loose");
    g.write("pc/anim/loose.cut", CUT.as_bytes());
    let error = cut::load(g.path(), "pc/anim/loose.cut").err().unwrap();
    assert_eq!(error.to_string(), "pc/anim/loose.cut is not inside a GTA IV archive");
    assert!(cut::animation(g.path(), "pc/anim/loose.cut", &cut::parse(CUT.as_bytes()).unwrap()).is_err());
}

#[test]
fn a_damaged_cutscene_file_is_an_error() {
    let g = game("damaged");
    write_img(&g, "pc/anim/cuts.img", &[("bad.cut", b"[SECTION_START]\n[SECTION_START]\n")]);
    let error = cut::load(g.path(), "pc/anim/cuts.img/bad.cut").err().unwrap();
    assert_eq!(error.to_string(), "line 2: a section starts inside another one");
}

#[test]
fn subtitles_are_the_texts_of_the_games_table_without_markup() {
    let g = game("subtitles");
    g.write("common/text/american.gxt", &text("B1AUD", &[("B1_CUT1_1", "~z~Hello ~n~Niko")]));
    write_img(&g, "pc/anim/cuts.img", &[("test.cut", CUT.as_bytes())]);
    let parsed = cut::parse(CUT.as_bytes()).unwrap();
    let found = cut::subtitles(g.path(), "pc/anim/cuts.img/test.cut", &parsed);
    assert_eq!(found.len(), 1);
    assert!((found[0].0 - 0.204).abs() < 1e-6 && (found[0].1 - 0.9).abs() < 1e-5, "{found:?}");
    assert_eq!(found[0].2, "Hello \nNiko");
}

#[test]
fn a_text_of_another_table_is_found_when_the_named_table_lacks_it() {
    let g = game("subtitles-other");
    g.write("common/text/american.gxt", &text("OTHER", &[("B1_CUT1_1", "elsewhere")]));
    let parsed = cut::parse(CUT.as_bytes()).unwrap();
    let found = cut::subtitles(g.path(), "pc/anim/cuts.img/test.cut", &parsed);
    assert_eq!(found.iter().map(|s| s.2.as_str()).collect::<Vec<_>>(), ["elsewhere"]);
}

#[test]
fn a_part_cutscene_shows_the_subtitles_of_the_whole_it_belongs_to() {
    let g = game("subtitles-whole");
    g.write("common/text/american.gxt", &text("TBL", &[("K1", "second part"), ("K2", "first part")]));
    let whole = "[MISSION_TEXT_NAME]\nTBL\n[/MISSION_TEXT_NAME]\n[TEXT]\n12000 1000 K1\n3000 500 K2\n[/TEXT]\n\
        [SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[ANIM]\nR_0\n[/ANIM]\n[SECTION_END]\n\
        [SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[ANIM]\nR_1\n[/ANIM]\n[SECTION_END]\n";
    let part = "[MISSION_TEXT_NAME]\nTBL\n[/MISSION_TEXT_NAME]\n[TEXT]\n100 100 GONE1\n200 100 GONE2\n[/TEXT]\n\
        [SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[ANIM]\nR_1\n[/ANIM]\n[SECTION_END]\n";
    write_img(&g, "pc/anim/cuts.img", &[("rb03.cut", whole.as_bytes()), ("rb03p2.cut", part.as_bytes())]);
    let parsed = cut::parse(part.as_bytes()).unwrap();
    let found = cut::subtitles(g.path(), "pc/anim/cuts.img/rb03p2.cut", &parsed);
    assert_eq!(found, [(2.0, 3.0, "second part".to_owned())]);
    let whole_parsed = cut::parse(whole.as_bytes()).unwrap();
    assert_eq!(cut::subtitles(g.path(), "pc/anim/cuts.img/rb03.cut", &whole_parsed).len(), 2);
}

#[test]
fn a_missing_sound_is_reported_for_a_part_and_for_its_whole() {
    let g = game("audio-whole");
    let whole = "[SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[AUDIO]\nRB\n[/AUDIO]\n[ANIM]\nR_0\n[/ANIM]\n[SECTION_END]\n\
        [SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[ANIM]\nR_1\n[/ANIM]\n[SECTION_END]\n";
    let part = "[SECTION_START]\n[DURATION]\n10000\n[/DURATION]\n[AUDIO]\nRB_P2\n[/AUDIO]\n[ANIM]\nR_1\n[/ANIM]\n[SECTION_END]\n";
    write_img(&g, "pc/anim/cuts.img", &[("rb03.cut", whole.as_bytes()), ("rb03p2.cut", part.as_bytes())]);
    let parsed = cut::parse(part.as_bytes()).unwrap();
    let (pcm, missing) = cut::audio(g.path(), "pc/anim/cuts.img/rb03p2.cut", &parsed);
    assert!(pcm.is_none());
    assert_eq!(missing, ["rb_p2"]);
}
