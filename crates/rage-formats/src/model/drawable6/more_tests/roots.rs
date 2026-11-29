use super::super::{ModelError, Root, name, parse, root};
use super::support::{NAME, f32s, inside, put, resource, sys_pointer};

const DRAWABLE: usize = 0x800;

fn fragment() -> (Vec<u8>, Vec<u8>) {
    let (s, g) = resource();
    let mut s = inside(s, DRAWABLE);
    sys_pointer(&mut s, 24, DRAWABLE);
    put(&mut s, 48, &[1, 0]);
    sys_pointer(&mut s, 168, NAME);
    (s, g)
}

fn dictionary(count: usize) -> (Vec<u8>, Vec<u8>) {
    let (s, g) = resource();
    let mut s = inside(s, DRAWABLE);
    s.resize(0xB00, 0);
    for i in 1..count {
        let copy = s[DRAWABLE..DRAWABLE + 176].to_vec();
        put(&mut s, DRAWABLE + i * 0x100, &copy);
    }
    sys_pointer(&mut s, 32, 0x400);
    sys_pointer(&mut s, 48, 0x700);
    for at in [40, 42, 56, 58] {
        put(&mut s, at, &(count as u16).to_le_bytes());
    }
    for i in 0..count {
        sys_pointer(&mut s, 0x700 + i * 8, DRAWABLE + i * 0x100);
    }
    (s, g)
}

#[test]
fn a_drawable_is_recognised_and_named() {
    let (s, _) = resource();
    assert_eq!(root(&s), Some(Root::Drawable));
    assert_eq!(name(&s).as_deref(), Some("square"));
}

#[test]
fn a_fragment_is_recognised_and_named_after_itself() {
    let (s, g) = fragment();
    assert_eq!(root(&s), Some(Root::Fragment));
    assert_eq!(name(&s).as_deref(), Some("square.#ft"));
    let drawables = parse(&s, &g).unwrap();
    assert_eq!((drawables.len(), drawables[0].name.as_str(), drawables[0].meshes.len()), (1, "square", 1));
}

#[test]
fn a_fragment_whose_drawable_has_a_name_uses_it() {
    let (mut s, _) = fragment();
    sys_pointer(&mut s, DRAWABLE + 168, NAME);
    assert_eq!(name(&s).as_deref(), Some("square"));
}

#[test]
fn a_dictionary_is_recognised_and_has_no_name() {
    let (s, _) = dictionary(2);
    assert_eq!(root(&s), Some(Root::Dictionary));
    assert_eq!(name(&s), None);
}

#[test]
fn a_dictionary_lists_its_drawables_with_numbered_fallback_names() {
    let (s, g) = dictionary(2);
    let drawables = parse(&s, &g).unwrap();
    let names: Vec<_> = drawables.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["drawable 0", "drawable 1"]);
    assert_eq!(drawables[1].meshes[0].indices, [0, 1, 2, 0, 2, 3]);
}

#[test]
fn a_dictionary_with_disagreeing_counts_is_no_model() {
    let (mut s, _) = dictionary(2);
    put(&mut s, 42, &[1, 0]);
    assert_eq!(root(&s), None);
}

#[test]
fn a_dictionary_drawable_that_cannot_be_read_costs_only_itself() {
    let (mut s, g) = dictionary(2);
    s[DRAWABLE + 0x100 + 80..DRAWABLE + 0x100 + 88].fill(0);
    sys_pointer(&mut s, DRAWABLE + 0x100 + 80, 0x1F0);
    let drawables = parse(&s, &g).unwrap();
    assert_eq!(drawables.len(), 1);
    assert_eq!(drawables[0].name, "drawable 0");
}

#[test]
fn a_dictionary_of_unreadable_drawables_reports_the_first_error() {
    let (mut s, g) = dictionary(2);
    for i in 0..2 {
        sys_pointer(&mut s, DRAWABLE + i * 0x100 + 80, 0x1F0);
    }
    assert_eq!(parse(&s, &g).unwrap_err(), ModelError::Bad("an impossible number of models".into()));
}

#[test]
fn a_dictionary_needing_more_graphics_data_says_so() {
    let (s, g) = dictionary(2);
    assert_eq!(parse(&s, &g[..0x80]).unwrap_err(), ModelError::Graphics(0x100));
}

#[test]
fn a_dictionary_entry_that_is_no_drawable_makes_it_no_model() {
    let (mut s, g) = dictionary(2);
    f32s(&mut s, DRAWABLE + 0x100 + 48, &[5.0]);
    assert_eq!(parse(&s, &g).unwrap_err(), ModelError::NotAModel);
}

#[test]
fn bounds_and_radius_must_make_sense_for_a_drawable() {
    let (s, _) = resource();
    let check = |edit: &dyn Fn(&mut Vec<u8>)| {
        let mut s = s.clone();
        edit(&mut s);
        root(&s)
    };
    assert_eq!(check(&|s| f32s(s, 48, &[2.0])), None, "minimum above maximum");
    assert_eq!(check(&|s| f32s(s, 44, &[-1.0])), None, "negative radius");
    assert_eq!(check(&|s| f32s(s, 44, &[f32::NAN])), None, "radius not a number");
    assert_eq!(check(&|s| f32s(s, 64, &[f32::INFINITY])), None, "infinite bound");
    assert_eq!(check(&|s| put(s, 168, &[0; 8])), None, "no name pointer");
    assert_eq!(check(&|s| put(s, 16, &[0; 8])), None, "no shader group");
    assert_eq!(check(&|s| put(s, 80, &[0; 8])), None, "no levels of detail");
}

#[test]
fn something_that_is_no_model_has_no_root() {
    let (s, _) = resource();
    assert_eq!(root(&s[..4]), None);
    assert_eq!(root(&s[..100]), None);
    let mut other = s.clone();
    other[0] = 1;
    assert_eq!(root(&other), None);
    let mut no_pages = s.clone();
    put(&mut no_pages, 8, &[0; 8]);
    assert_eq!(root(&no_pages), None);
    assert_eq!(name(&other), None);
}

#[test]
fn a_fragment_with_a_drawable_that_is_not_one_is_no_fragment() {
    let (mut s, _) = fragment();
    f32s(&mut s, DRAWABLE + 44, &[-5.0]);
    assert_eq!(root(&s), None);
}

#[test]
fn page_counts_outside_one_to_thirty_two_make_it_no_model() {
    let (s, g) = resource();
    for (at, value) in [(8, 0), (8, 33), (9, 0), (9, 40)] {
        let mut broken = s.clone();
        broken[super::support::PAGES + at] = value;
        assert_eq!(parse(&broken, &g).unwrap_err(), ModelError::NotAModel, "byte {at} = {value}");
    }
    assert_eq!(parse(&vec![0u8; 0x400], &g).unwrap_err(), ModelError::NotAModel);
}

#[test]
fn the_name_must_be_text_that_ends_inside_the_bytes() {
    let (s, _) = resource();
    let mut control = s.clone();
    put(&mut control, NAME, b"sq\x01\0");
    assert_eq!(name(&control), None);
    let mut empty = s.clone();
    empty[NAME] = 0;
    assert_eq!(name(&empty), None);
    let mut invalid = s.clone();
    put(&mut invalid, NAME, &[0xFF, 0xFE, 0]);
    assert_eq!(name(&invalid), None);
    assert_eq!(name(&s[..NAME + 4]), None);
}
