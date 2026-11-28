use rage_core::hash::joaat;
use rage_formats::names;

use super::support::{dictionary, drawable, shader, texture};
use crate::metaped::{Asset, DrawableAt, TintedAlbedos};
use crate::models::{bake_tinted, outfit_part_label, tint_source, use_tinted};
use crate::rdr2::{Location, TextureIndex};

fn at(chain: Vec<u32>, index: u16) -> DrawableAt {
    DrawableAt { file: Location { archive: "a.rpf".into(), chain }, index }
}

#[test]
fn a_part_with_a_known_drawable_name_is_labelled_with_it() {
    names::register(["zz_outfit_part", "zz_outfit_file"]);
    let label = outfit_part_label(joaat("zz_outfit_part"), &at(vec![1, joaat("zz_outfit_file")], 3));
    assert_eq!(label, "zz_outfit_part");
}

#[test]
fn a_part_without_a_known_name_is_labelled_by_its_file_and_index() {
    names::register(["zz_outfit_file"]);
    assert_eq!(outfit_part_label(0x7e57_ab1e, &at(vec![1, joaat("zz_outfit_file")], 3)), "zz_outfit_file#3");
    assert_eq!(outfit_part_label(0x7e57_ab1e, &at(vec![0x0000_00ff], 0)), "hash_000000FF#0");
    assert_eq!(outfit_part_label(0x7e57_ab1e, &at(Vec::new(), 9)), "#9");
}

fn index() -> TextureIndex {
    let text = "openrage-rdr2-textures 1\nD\ta.rpf\t00000001\nT\tpant_c3_999_ab\t0\nT\tpant_c3_000_ab\t0\n";
    TextureIndex::from_text(text).unwrap()
}

fn palettes() -> rage_formats::ytd::TextureDictionary {
    dictionary(vec![texture("Palette_A", 2, 1, &[0; 8])])
}

fn asset(albedo: &str, palette: &str) -> Asset {
    Asset { albedo: joaat(albedo), palette: if palette.is_empty() { 0 } else { joaat(palette) }, ..Default::default() }
}

#[test]
fn a_tinted_colour_texture_is_paired_with_its_palette() {
    let dict = palettes();
    let (index, none) = (index(), TintedAlbedos::default());
    let found = tint_source(&asset("pant_c3_999_ab", "palette_a"), Some(&index), &none, &dict);
    let (name, palette) = found.unwrap();
    assert_eq!((name, palette.name.as_str()), ("pant_c3_999_ab", "Palette_A"));
}

#[test]
fn an_entry_of_the_albedo_list_decides_before_the_texture_name() {
    let xml = format!("<guid>hash_{:08X}</guid>\n<hash_B03B6E39 value=\"false\" />\n", joaat("pant_c3_999_ab"));
    let tinted = TintedAlbedos::from_xml(&xml);
    assert!(tint_source(&asset("pant_c3_999_ab", "palette_a"), Some(&index()), &tinted, &palettes()).is_none());
}

#[test]
fn a_part_is_not_tinted_without_a_palette_a_tinted_texture_a_name_or_a_matching_palette() {
    let dict = palettes();
    let none = TintedAlbedos::default();
    assert!(tint_source(&asset("pant_c3_999_ab", ""), Some(&index()), &none, &dict).is_none());
    assert!(tint_source(&asset("pant_c3_000_ab", "palette_a"), Some(&index()), &none, &dict).is_none());
    assert!(tint_source(&asset("pant_c3_999_ab", "palette_a"), None, &none, &dict).is_none());
    assert!(tint_source(&asset("pant_c3_999_ab", "palette_b"), Some(&index()), &none, &dict).is_none());
}

fn pixels(texture: &rage_formats::texture::Texture) -> Vec<u8> {
    texture.to_rgba().unwrap()
}

#[test]
fn baking_without_palette_rows_greys_the_texture_by_its_green_channel() {
    let mut d = drawable(Vec::new(), Vec::new());
    d.textures = Some(dictionary(vec![texture("Pant_C3_999_AB", 2, 1, &[10, 200, 30, 77, 1, 2, 3, 255])]));
    let palette = texture("palette_a", 2, 1, &[0; 8]);
    let baked = bake_tinted(&d, &[], "pant_c3_999_ab", &palette, ("pant_c3_999_ab+255_255_255", [255; 3])).unwrap();
    assert_eq!(baked.name, "pant_c3_999_ab+255_255_255");
    assert_eq!((baked.width, baked.height, baked.depth, baked.levels), (2, 1, 1, 1));
    assert_eq!(pixels(&baked), [200, 200, 200, 77, 2, 2, 2, 255]);
}

#[test]
fn the_colour_texture_may_come_from_a_dictionary_next_to_the_drawable() {
    let d = drawable(Vec::new(), Vec::new());
    let external = vec![("x.ytd".to_owned(), dictionary(vec![texture("a_ab", 1, 1, &[0, 90, 0, 255])]))];
    let palette = texture("p", 1, 1, &[0; 4]);
    let baked = bake_tinted(&d, &external, "A_AB", &palette, ("n", [255; 3])).unwrap();
    assert_eq!(pixels(&baked), [90, 90, 90, 255]);
}

#[test]
fn nothing_is_baked_for_a_missing_or_undecodable_texture() {
    let palette = texture("p", 1, 1, &[0; 4]);
    let d = drawable(Vec::new(), Vec::new());
    assert!(bake_tinted(&d, &[], "a_ab", &palette, ("n", [0; 3])).is_none());
    let broken = vec![("x".to_owned(), dictionary(vec![texture("a_ab", 4, 4, &[0; 3])]))];
    assert!(bake_tinted(&d, &broken, "a_ab", &palette, ("n", [0; 3])).is_none());
    let ok = vec![("x".to_owned(), dictionary(vec![texture("a_ab", 1, 1, &[0; 4])]))];
    assert!(bake_tinted(&d, &ok, "a_ab", &texture("p", 4, 4, &[0; 2]), ("n", [0; 3])).is_none());
}

#[test]
fn shaders_switch_to_the_baked_texture_by_name_in_any_case() {
    let mut d = drawable(vec![shader(1, &["Pant_AB", "pant_nm"]), shader(2, &["other"])], Vec::new());
    use_tinted(&mut d, "pant_ab", "pant_ab+1_2_3");
    assert_eq!(d.shaders[0].textures, ["pant_ab+1_2_3", "pant_nm"]);
    assert_eq!(d.shaders[0].samplers[0].1, "pant_ab+1_2_3");
    assert_eq!(d.shaders[0].samplers[1].1, "pant_nm");
    assert_eq!(d.shaders[1].textures, ["other"]);
}
