use openrage_app::suggest::Profile;

use super::support::index_of;
use crate::model_ui::*;

fn profile(hints: &[&str], female: bool) -> Profile {
    let mut p = Profile::from_tags("anims/test.ycd", Vec::new(), &[]);
    p.hints = hints.iter().map(|h| (*h).to_owned()).collect();
    p.female = female;
    p
}

const PEDS: &str = "x64/models/cdimages/peds";
const VEHICLES: &str = "x64/models/cdimages/vehicles";

#[test]
fn only_drawables_and_fragments_are_models_and_high_detail_fragments_are_not() {
    assert!(is_model("a/b/car.yft"));
    assert!(is_model("a/b/ped.YDD"));
    assert!(is_model("prop.ydr"));
    assert!(!is_model("car_hi.yft"));
    assert!(!is_model("CAR_HI.YFT"));
    assert!(!is_model("a.ytd"));
    assert!(!is_model("ydr"));
}

#[test]
fn a_search_returns_the_paths_of_the_hits_up_to_the_limit() {
    let (index, _dir) =
        index_of(&[&format!("{PEDS}/one.ydd"), &format!("{PEDS}/two.ydd"), &format!("{PEDS}/three.ydd")]);
    let mut all = search_paths(&index, ".ydd", 10);
    all.sort();
    assert_eq!(all, [format!("{PEDS}/one.ydd"), format!("{PEDS}/three.ydd"), format!("{PEDS}/two.ydd")]);
    assert_eq!(search_paths(&index, ".ydd", 2).len(), 2);
    assert!(search_paths(&index, "", 10).is_empty());
    assert!(search_paths(&index, "nothing_like_it", 10).is_empty());
}

#[test]
fn a_model_named_exactly_like_a_hint_is_found_and_other_names_are_not() {
    let (index, _dir) = index_of(&[
        &format!("{VEHICLES}/adder.yft"),
        &format!("{VEHICLES}/adder_hi.yft"),
        &format!("{VEHICLES}/adder2.yft"),
        &format!("{VEHICLES}/readme.txt"),
    ]);
    assert_eq!(named_models(&index, &profile(&["adder"], false)), [format!("{VEHICLES}/adder.yft")]);
    assert!(named_models(&index, &profile(&["unknown"], false)).is_empty());
    assert!(named_models(&index, &profile(&[], false)).is_empty());
}

#[test]
fn a_named_ped_is_taken_as_its_drawable_dictionary_only() {
    let (index, _dir) = index_of(&[&format!("{PEDS}/a_m_y_test.ydd"), &format!("{PEDS}/a_m_y_test.yft")]);
    assert_eq!(named_models(&index, &profile(&["a_m_y_test"], false)), [format!("{PEDS}/a_m_y_test.ydd")]);
}

#[test]
fn every_hint_adds_its_models_in_hint_order() {
    let (index, _dir) = index_of(&[&format!("{VEHICLES}/zentorno.yft"), &format!("{VEHICLES}/adder.yft")]);
    let named = named_models(&index, &profile(&["zentorno", "adder"], false));
    assert_eq!(named, [format!("{VEHICLES}/zentorno.yft"), format!("{VEHICLES}/adder.yft")]);
}

fn ped_files() -> Vec<String> {
    [
        "x64/models/cdimages/peds/a_m_y_test.ydd",
        "x64/models/cdimages/peds/a_m_y_test_p.ydd",
        "x64/models/cdimages/peds/a_f_y_lady.ydd",
        "x64/models/cdimages/peds/cs_hero.ydd",
        "x64/models/cdimages/peds/random_thing.ydd",
        "x64/models/cdimages/cars/a_m_y_elsewhere.ydd",
    ]
    .map(String::from)
    .to_vec()
}

#[test]
fn peds_are_chosen_by_prefix_from_the_peds_folders_and_males_come_first_for_male_clips() {
    let files = ped_files();
    let (index, _dir) = index_of(&files.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(
        ped_models(&index, &profile(&[], false)),
        [format!("{PEDS}/a_m_y_test.ydd"), format!("{PEDS}/cs_hero.ydd"), format!("{PEDS}/a_f_y_lady.ydd"),]
    );
}

#[test]
fn female_clips_list_the_female_peds_first() {
    let files = ped_files();
    let (index, _dir) = index_of(&files.iter().map(String::as_str).collect::<Vec<_>>());
    let peds = ped_models(&index, &profile(&[], true));
    assert_eq!(peds[0], format!("{PEDS}/a_f_y_lady.ydd"));
    assert_eq!(peds.len(), 3);
}

#[test]
fn a_ped_that_an_update_folder_repeats_is_listed_once_with_the_base_game_copy() {
    let (index, _dir) = index_of(&[&format!("{PEDS}/a_m_y_test.ydd"), &format!("update/{PEDS}/a_m_y_test.ydd")]);
    assert_eq!(ped_models(&index, &profile(&[], false)), [format!("{PEDS}/a_m_y_test.ydd")]);
}

#[test]
fn a_ped_is_listed_once_with_its_base_game_copy_when_another_ped_sorts_between_the_copies() {
    let (index, _dir) = index_of(&[
        &format!("{PEDS}/a_m_y_test.ydd"),
        &format!("{PEDS}/cs_hero.ydd"),
        &format!("update/{PEDS}/a_m_y_test.ydd"),
        &format!("update/{PEDS}/a_m_y_new.ydd"),
    ]);
    assert_eq!(
        ped_models(&index, &profile(&[], false)),
        [format!("{PEDS}/a_m_y_test.ydd"), format!("{PEDS}/cs_hero.ydd"), format!("update/{PEDS}/a_m_y_new.ydd")]
    );
}

#[test]
fn vehicles_are_listed_once_by_name_with_the_base_game_copy_and_without_mods_or_high_detail_files() {
    let (index, _dir) = index_of(&[
        &format!("{VEHICLES}/zentorno.yft"),
        &format!("{VEHICLES}/adder.yft"),
        &format!("update/{VEHICLES}/adder.yft"),
        &format!("{VEHICLES}/adder_hi.yft"),
        "x64/models/cdimages/vehiclemods/adder_mods.yft",
        "x64/models/cdimages/other/tractor.yft",
    ]);
    assert_eq!(vehicle_models(&index), [format!("{VEHICLES}/adder.yft"), format!("{VEHICLES}/zentorno.yft")]);
}

#[test]
fn props_are_looked_for_by_the_longest_hint_first() {
    let (index, _dir) = index_of(&["props/prop_bench_01.ydr", "props/bench.ydr", "props/prop_bench_01.ytd"]);
    assert_eq!(prop_models(&index, &profile(&["bench", "prop_bench_01"], false)), ["props/prop_bench_01.ydr"]);
}

#[test]
fn props_fall_back_to_a_shorter_hint_and_skip_cutscene_names() {
    let (index, _dir) = index_of(&["props/bench.ydr"]);
    assert_eq!(prop_models(&index, &profile(&["prop_bench_01", "bench"], false)), ["props/bench.ydr"]);
    assert!(prop_models(&index, &profile(&["a@b", "bench@x"], false)).is_empty());
    assert!(prop_models(&index, &profile(&[], false)).is_empty());
}
