use rage_resource::Resource;

use super::support::Mem;
use crate::texture::Format;
use crate::texture::ytd::{Layout, gta4_texture_name, parse_gta4, parse_gta4_at};

const DXT1: u32 = 0x3154_5844;

struct Tex {
    name: &'static str,
    format: u32,
    levels: u8,
    data: Vec<u8>,
}

/// A GTA IV dictionary (32-bit pointers): texture structures at 0x100.., names at 0x800.., data in graphics memory.
fn dictionary(textures: &[Tex]) -> Resource {
    let mut m = Mem::new(0x1000);
    m.u32(0x18, 0x5000_0040);
    m.u16(0x1C, textures.len() as u16);
    for (i, t) in textures.iter().enumerate() {
        let at = 0x100 + i * 0x80;
        m.u32(0x40 + i * 4, 0x5000_0000 + at as u32);
        m.u32(at + 0x14, 0x5000_0800 + (i * 0x40) as u32);
        m.text(0x800 + i * 0x40, t.name);
        m.u16(at + 0x1C, 4);
        m.u16(at + 0x1E, 4);
        m.u32(at + 0x20, t.format);
        m.sys[at + 0x27] = t.levels;
        let ptr = m.push_gfx(&t.data);
        m.u32(at + 0x48, ptr as u32);
    }
    m.resource(8)
}

fn tex(name: &'static str) -> Tex {
    Tex { name, format: DXT1, levels: 1, data: vec![3; 8] }
}

#[test]
fn several_textures_are_read_in_order() {
    let dict = parse_gta4(&dictionary(&[tex("pack:/a.dds"), tex("b")])).unwrap();
    assert!(dict.errors.is_empty(), "{:?}", dict.errors);
    assert_eq!((dict.layout, dict.version, dict.root.len()), (Layout::Gta4, 8, 32));
    let names: Vec<_> = dict.textures.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
    assert_eq!(dict.stored[1].template.len(), 0x50);
    assert_eq!(dict.stored[1].data_ptr, 0x6000_0008);
}

#[test]
fn levels_of_zero_count_as_one_and_the_format_is_mapped() {
    let t = Tex { levels: 0, format: 21, data: vec![0; 64], ..tex("x") };
    let dict = parse_gta4_at(&dictionary(&[t]), Resource::ROOT).unwrap();
    assert!(dict.errors.is_empty(), "{:?}", dict.errors);
    assert_eq!((dict.textures[0].levels, dict.textures[0].format), (1, Format::B8G8R8A8_UNORM));
}

#[test]
fn an_unknown_format_is_reported_with_the_texture_name() {
    let t = Tex { format: 0x1234, ..tex("pack:/odd.dds") };
    let dict = parse_gta4(&dictionary(&[t])).unwrap();
    assert_eq!(dict.errors, ["texture #0: odd: unknown D3D9 format 0x1234"]);
}

#[test]
fn a_data_pointer_outside_graphics_memory_is_an_error() {
    let mut res = dictionary(&[tex("a")]);
    res.system[0x148..0x14C].copy_from_slice(&0x5000_0000u32.to_le_bytes());
    let dict = parse_gta4(&res).unwrap();
    assert_eq!(dict.errors, ["texture #0: pointer 0x0 is not a valid resource address"]);
}

#[test]
fn an_implausible_count_is_refused() {
    let mut res = dictionary(&[]);
    res.system[0x1C..0x1E].copy_from_slice(&4097u16.to_le_bytes());
    assert_eq!(parse_gta4(&res).unwrap_err().to_string(), "implausible texture count 4097");
}

#[test]
fn a_bad_list_entry_is_an_error_for_that_texture() {
    let mut res = dictionary(&[tex("a")]);
    res.system[0x40..0x44].copy_from_slice(&7u32.to_le_bytes());
    let dict = parse_gta4(&res).unwrap();
    assert_eq!(dict.errors, ["texture #0: pointer 0x1b is not a valid resource address"]);
}

#[test]
fn texture_names_lose_their_prefix_and_suffix() {
    assert_eq!(gta4_texture_name("pack:/rock.dds"), "rock");
    assert_eq!(gta4_texture_name("rock.DDS"), "rock");
    assert_eq!(gta4_texture_name("rock"), "rock");
    assert_eq!(gta4_texture_name(".dds"), ".dds");
    assert_eq!(gta4_texture_name("pack:/.dds"), ".dds");
    assert_eq!(gta4_texture_name("a.ddsx"), "a.ddsx");
}
