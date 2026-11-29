use super::*;
use crate::texture::{Dimension, Format};
use crate::ytd::{Stored, TextureDictionary};

fn texture(name: &str, size: u32, format: Format, fill: u8) -> Texture {
    let t = Texture {
        name: name.into(),
        width: size,
        height: size,
        depth: 1,
        levels: 1,
        format,
        dimension: Dimension::Texture2D,
        usage: 20,
        data: Vec::new(),
    };
    let n = t.expected_size().unwrap();
    Texture { data: vec![fill; n], ..t }
}

/// A dictionary resource standing in for a model, with its page flags.
fn model_of(layout: Layout, textures: Vec<Texture>) -> (Resource, u32, u32) {
    let mut root = vec![0u8; 64];
    root[8] = 1;
    let dict = TextureDictionary {
        stored: textures.iter().map(|_| Stored { template: vec![0; layout.texture_size()], data_ptr: 0 }).collect(),
        textures,
        errors: Vec::new(),
        layout,
        version: if layout == Layout::Enhanced { 5 } else { 13 },
        root,
    };
    let file = crate::ytd_write::rebuild(&dict).unwrap();
    let word = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap());
    (Resource::from_rsc7(&file).unwrap(), word(8), word(12))
}

fn model(layout: Layout) -> (Resource, u32, u32) {
    model_of(layout, vec![texture("alpha", 64, Format::BC1_UNORM, 1), texture("beta", 16, Format::BC1_UNORM, 2)])
}

fn read(file: &[u8], enhanced: bool) -> Vec<Texture> {
    let res = Resource::from_rsc7(file).unwrap();
    let mut t = ytd::parse_at(&res, Resource::ROOT, enhanced).unwrap().textures;
    t.sort_by(|a, b| a.name.cmp(&b.name));
    t
}

const ROOT: [u64; 1] = [Resource::ROOT];

fn run(layout: Layout, dicts: &[u64], edits: &[Edit]) -> Result<EditResult, ResourceError> {
    let (res, sf, gf) = model(layout);
    apply(&res, sf, gf, layout == Layout::Enhanced, dicts, edits)
}

fn message(result: Result<EditResult, ResourceError>) -> String {
    match result {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn a_model_without_a_dictionary_has_no_textures_of_its_own() {
    assert_eq!(message(run(Layout::Legacy, &[], &[])), "the model has no textures of its own");
}

#[test]
fn unreadable_textures_stop_the_edit() {
    let (mut res, sf, gf) = model(Layout::Legacy);
    let list = res.u64(Resource::ROOT + 0x30).unwrap();
    let first = res.u64(list).unwrap();
    res.bytes_mut(first + 0x58, 4).unwrap().copy_from_slice(&0xDEADu32.to_le_bytes());
    let msg = message(apply(&res, sf, gf, false, &ROOT, &[]));
    assert!(msg.starts_with("the model has unreadable textures (texture #"), "{msg}");
    assert!(msg.ends_with("); refusing to change it"), "{msg}");
}

#[test]
fn replacements_with_too_little_pixel_data_are_refused() {
    let short = Texture { data: vec![0; 5], ..texture("alpha", 64, Format::BC1_UNORM, 0) };
    for layout in [Layout::Legacy, Layout::Enhanced] {
        let msg = message(run(layout, &ROOT, &[Edit::Set(short.clone())]));
        assert_eq!(msg, "alpha: pixel data is shorter than its format and size require");
    }
}

#[test]
fn legacy_models_refuse_dxgi_only_formats_and_enhanced_ones_take_them() {
    let new = texture("beta", 8, Format::BC6H_UF16, 3);
    let msg = message(run(Layout::Legacy, &ROOT, &[Edit::Set(new.clone())]));
    assert_eq!(msg, "beta: BC6H_UF16 is not available in GTA V Legacy");
    let r = run(Layout::Enhanced, &ROOT, &[Edit::Set(new)]).unwrap();
    assert_eq!(read(&r.file, true)[1].format, Format::BC6H_UF16);
}

#[test]
fn no_edits_repack_the_model_unchanged() {
    let (res, sf, gf) = model(Layout::Legacy);
    let r = apply(&res, sf, gf, false, &ROOT, &[]).unwrap();
    assert!(r.in_place);
    assert_eq!((r.replaced, r.added, r.removed), (0, 0, 0));
    let back = Resource::from_rsc7(&r.file).unwrap();
    assert!(back.system == res.system && back.graphics == res.graphics);
}

#[test]
fn a_smaller_replacement_overwrites_the_old_pixels_and_keeps_name_and_usage() {
    for layout in [Layout::Legacy, Layout::Enhanced] {
        let new = Texture { usage: 0, ..texture("ALPHA", 8, Format::BC1_UNORM, 9) };
        let r = run(layout, &ROOT, &[Edit::Set(new)]).unwrap();
        assert!(r.in_place);
        assert_eq!((r.replaced, r.added, r.removed), (1, 0, 0));
        let t = &read(&r.file, layout == Layout::Enhanced)[0];
        assert_eq!((t.name.as_str(), t.width, t.usage, t.data[0]), ("alpha", 8, 20, 9));
    }
}

#[test]
fn a_replacement_may_change_the_usage() {
    let new = Texture { usage: 22, ..texture("alpha", 8, Format::BC1_UNORM, 9) };
    let r = run(Layout::Legacy, &ROOT, &[Edit::Set(new)]).unwrap();
    assert_eq!(read(&r.file, false)[0].usage, 22);
}

#[test]
fn a_larger_replacement_goes_into_an_appended_page() {
    for layout in [Layout::Legacy, Layout::Enhanced] {
        let enhanced = layout == Layout::Enhanced;
        let r = run(layout, &ROOT, &[Edit::Set(texture("beta", 128, Format::BC1_UNORM, 5))]).unwrap();
        assert!(!r.in_place);
        assert_eq!((r.replaced, r.added, r.removed), (1, 0, 0));
        let t = read(&r.file, enhanced);
        assert_eq!((t[1].width, t[1].data.len(), t[1].data[0]), (128, 8192, 5));
        assert_eq!(t[0].data[0], 1);
    }
}

#[test]
fn an_added_texture_gets_the_given_usage_and_its_own_name() {
    for layout in [Layout::Legacy, Layout::Enhanced] {
        let new = Texture { usage: 22, ..texture("gamma", 8, Format::BC1_UNORM, 7) };
        let r = run(layout, &ROOT, &[Edit::Set(new)]).unwrap();
        assert_eq!((r.replaced, r.added, r.removed), (0, 1, 0));
        let t = read(&r.file, layout == Layout::Enhanced);
        assert_eq!(t.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["alpha", "beta", "gamma"]);
        assert_eq!((t[2].usage, t[2].data[0], t[2].format), (22, 7, Format::BC1_UNORM));
    }
}

#[test]
fn two_added_textures_both_find_their_place() {
    let edits: Vec<Edit> =
        (0..2).map(|i| Edit::Set(texture(&format!("new{i}"), 8, Format::BC1_UNORM, i as u8 + 3))).collect();
    let r = run(Layout::Legacy, &ROOT, &edits).unwrap();
    assert_eq!(r.added, 2);
    let t = read(&r.file, false);
    assert_eq!(t.len(), 4);
    assert_eq!(t.iter().find(|x| x.name == "new1").unwrap().data[0], 4);
}

#[test]
fn removing_a_texture_shortens_the_lists_in_place() {
    for layout in [Layout::Legacy, Layout::Enhanced] {
        let r = run(layout, &ROOT, &[Edit::Remove("ALPHA".into())]).unwrap();
        assert!(r.in_place);
        assert_eq!((r.replaced, r.added, r.removed), (0, 0, 1));
        let t = read(&r.file, layout == Layout::Enhanced);
        assert_eq!(t.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["beta"]);
    }
}

#[test]
fn removing_a_texture_that_is_not_there_is_an_error() {
    assert_eq!(message(run(Layout::Legacy, &ROOT, &[Edit::Remove("nope".into())])), "nope: no such texture");
}

#[test]
fn a_texture_removed_and_set_again_in_one_edit_is_added_back() {
    // Edits apply in order, as for `.ytd` files: after the removal the set adds the texture anew.
    let edits = [Edit::Remove("beta".into()), Edit::Set(texture("beta", 8, Format::BC1_UNORM, 4))];
    let r = run(Layout::Legacy, &ROOT, &edits).unwrap();
    assert_eq!((r.replaced, r.added, r.removed), (0, 1, 1));
    let t = read(&r.file, false);
    assert_eq!(t.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["alpha", "beta"]);
    assert_eq!((t[1].width, t[1].data[0]), (8, 4));
}

#[test]
fn a_texture_added_and_set_again_in_one_edit_is_listed_once() {
    let edits =
        [Edit::Set(texture("gamma", 8, Format::BC1_UNORM, 4)), Edit::Set(texture("gamma", 8, Format::BC1_UNORM, 5))];
    let r = run(Layout::Legacy, &ROOT, &edits).unwrap();
    assert_eq!((r.replaced, r.added, r.removed), (1, 1, 0));
    let t = read(&r.file, false);
    assert_eq!(t.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["alpha", "beta", "gamma"]);
    assert_eq!(t[2].data[0], 5);
}

#[test]
fn adding_to_a_model_with_several_lists_is_refused() {
    let edits = [Edit::Set(texture("gamma", 8, Format::BC1_UNORM, 1))];
    let msg = message(run(Layout::Legacy, &[Resource::ROOT, Resource::ROOT], &edits));
    assert_eq!(msg, "gamma: this model has 2 texture lists; new textures can only be added to a model with one");
}

#[test]
fn a_replacement_applies_to_every_list_with_that_name() {
    let edits = [Edit::Set(texture("beta", 8, Format::BC1_UNORM, 6))];
    let r = run(Layout::Legacy, &[Resource::ROOT, Resource::ROOT], &edits).unwrap();
    assert_eq!((r.replaced, r.in_place), (1, true));
    assert_eq!(read(&r.file, false)[1].data[0], 6);
}

#[test]
fn a_removal_applies_to_every_list() {
    let r = run(Layout::Legacy, &[Resource::ROOT, Resource::ROOT], &[Edit::Remove("beta".into())]).unwrap();
    assert_eq!(r.removed, 1);
    assert_eq!(read(&r.file, false).len(), 1);
}

#[test]
fn adding_to_an_empty_list_needs_a_template_texture() {
    let (res, sf, gf) = model_of(Layout::Legacy, Vec::new());
    let edits = [Edit::Set(texture("a", 8, Format::BC1_UNORM, 1))];
    let msg = message(apply(&res, sf, gf, false, &ROOT, &edits));
    assert_eq!(msg, "cannot add a texture to an empty texture list (no template texture)");
}

/// A texture whose pixel data is larger than any page the model could still get.
fn too_big(name: &str, room: u64) -> Texture {
    let mut size = 64;
    while (Format::BC1_UNORM.pitch(size, size).unwrap().1 as u64) <= room {
        size *= 2;
    }
    texture(name, size, Format::BC1_UNORM, 1)
}

#[test]
fn a_replacement_larger_than_any_new_page_says_what_would_fit() {
    let (res, sf, gf) = model(Layout::Legacy);
    let room = pages::largest_new_page(gf, pages::Pages::from_flags(sf).count());
    let big = too_big("beta", room);
    let size = big.data.len();
    let msg = message(apply(&res, sf, gf, false, &ROOT, &[Edit::Set(big)]));
    assert!(msg.starts_with(&format!("beta: its pixel data ({size} bytes) does not fit into the model.")), "{msg}");
    assert!(
        msg.contains(&format!(
            "The old texture's place holds 128 bytes and the model has room for at most {room} more;"
        )),
        "{msg}"
    );
}

#[test]
fn an_added_texture_larger_than_any_new_page_says_what_would_fit() {
    let (res, sf, gf) = model(Layout::Legacy);
    let room = pages::largest_new_page(gf, pages::Pages::from_flags(sf).count());
    let big = too_big("gamma", room);
    let size = big.data.len();
    let msg = message(apply(&res, sf, gf, false, &ROOT, &[Edit::Set(big)]));
    assert_eq!(
        msg,
        format!(
            "the new texture's pixel data ({size} bytes) does not fit into the model, which has room for at most \
             {room} more bytes; use a smaller texture"
        )
    );
}
