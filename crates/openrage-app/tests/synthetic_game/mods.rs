use openrage_app::vehicle_mods::{ModPart, mod_parts};

use crate::support::{Game, build};

const CARCOLS: &str = "<CVehicleModelInfoVarGlobal><Kits><Item><visibleMods>\
    <Item><modelName>sultan_hood_1</modelName><type>VMT_BONNET</type><bone>bonnet</bone></Item>\
    <Item><modelName>sultan_wing_1</modelName><type>VMT_SPOILER</type><bone>boot</bone></Item>\
    </visibleMods></Item></Kits></CVehicleModelInfoVarGlobal>";

fn mods_archive(parts: &[&str]) -> Vec<u8> {
    let files: Vec<(&str, &[u8])> = parts.iter().map(|p| (*p, &b"fragment"[..])).collect();
    build(&files, &[])
}

#[test]
fn a_vehicles_mod_parts_are_found_with_the_bone_and_kind_carcols_gives() {
    let game = Game::new();
    let mods = mods_archive(&["sultan_hood_1.yft", "sultan_wing_1.yft", "sultan_plain.yft"]);
    let outer =
        build(&[("data/carcols.meta", CARCOLS.as_bytes()), ("other/readme.txt", b"x")], &[("sultan_mods.rpf", mods)]);
    game.put("x64.rpf", &outer);
    let parts = mod_parts(&game.root, None, "Sultan");
    let summary: Vec<(&str, Option<&str>, Option<&str>)> =
        parts.iter().map(|p| (p.name.as_str(), p.bone.as_deref(), p.kind.as_deref())).collect();
    assert_eq!(
        summary,
        [
            ("sultan_hood_1", Some("bonnet"), Some("VMT_BONNET")),
            ("sultan_plain", None, None),
            ("sultan_wing_1", Some("boot"), Some("VMT_SPOILER")),
        ]
    );
    assert_eq!(parts[0].vpath, "x64.rpf/sultan_mods.rpf/sultan_hood_1.yft");
    assert!(mod_parts(&game.root, None, "adder").is_empty());
}

#[test]
fn an_update_replaces_the_part_of_the_base_game() {
    let game = Game::new();
    let base = build(&[], &[("sultan_mods.rpf", mods_archive(&["sultan_hood_1.yft"]))]);
    let update = build(&[], &[("sultan_mods.rpf", mods_archive(&["sultan_hood_1.yft", "sultan_bumper.yft"]))]);
    game.put("x64.rpf", &base);
    game.put("update/update.rpf", &update);
    let parts: Vec<ModPart> = mod_parts(&game.root, None, "sultan");
    let paths: Vec<(&str, &str)> = parts.iter().map(|p| (p.name.as_str(), p.vpath.as_str())).collect();
    assert_eq!(
        paths,
        [
            ("sultan_bumper", "update/update.rpf/sultan_mods.rpf/sultan_bumper.yft"),
            ("sultan_hood_1", "update/update.rpf/sultan_mods.rpf/sultan_hood_1.yft"),
        ]
    );
}

#[test]
fn only_yft_files_in_a_mods_archive_are_parts() {
    let game = Game::new();
    let mods = build(&[("sultan_hood_1.yft", b"x"), ("sultan_hood_1.ytd", b"x"), ("sultan_hood_1+hi.yft", b"x")], &[]);
    game.put("x64.rpf", &build(&[("sultan_hood_1.yft", b"outside a mods archive")], &[("sultan_mods.rpf", mods)]));
    let names: Vec<String> = mod_parts(&game.root, None, "sultan").into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["sultan_hood_1", "sultan_hood_1+hi"]);
}
