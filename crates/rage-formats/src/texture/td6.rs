//! GTA VI texture dictionaries (`.#td`).
//!
//! Layout of the system part (pointers into it start at `0x5000_0000`, into
//! the graphics part at `0x6000_0000`): name hashes at 32 and texture
//! pointers at 48, each a pointer and a 16-bit count. A texture has, from its
//! start: at 8 the size of its data in elements (pixels, or 4×4 blocks), at 24 the pointer
//! to it, at 48 8 bytes before its name, at 56 width, height and slices (16 bits each), then
//! a byte each for the shape (1: 2D, 2: cube map, 3: volume) and the pixel
//! format (DXGI), at 66 the number of mip levels (7 bits).
//!
//! The data is tiled like that of the texture pools ([`crate::ttpf`]), which
//! tile size is told by its length. The slices of an array follow each other.

use rage_core::bytes::LeRead;

use crate::texture::{Dimension, Format, Texture};
use crate::ttpf::Tiling;
use crate::ytd::{Layout, TextureDictionary};

const SYSTEM: u64 = 0x5000_0000;
const GRAPHICS: u64 = 0x6000_0000;
const PART: u64 = 0x1000_0000;

#[derive(Debug, thiserror::Error)]
#[error("not a GTA VI texture dictionary: {0}")]
pub struct TdError(&'static str);

fn system_pointer(system: &[u8], at: usize) -> Option<usize> {
    let p = system.u64_at(at)?;
    (SYSTEM..SYSTEM + PART).contains(&p).then(|| (p - SYSTEM) as usize)
}

/// Reads the textures of a dictionary: the largest level of each, of every
/// slice of an array and face of a cube map. Those that cannot be read are
/// listed as errors.
pub fn parse(system: &[u8], graphics: &[u8]) -> Result<TextureDictionary, TdError> {
    if system.len() < 64 || system.u64_at(0) != Some(0) || system_pointer(system, 8).is_none() {
        return Err(TdError("no resource header"));
    }
    let count = usize::from(system.u16_at(56).unwrap_or(0));
    let list = match system_pointer(system, 48) {
        Some(list) => list,
        None if count == 0 => 0,
        None => return Err(TdError("no list of textures")),
    };
    if list + count * 8 > system.len() {
        return Err(TdError("the list of textures is cut off"));
    }
    let mut dict = TextureDictionary {
        textures: Vec::with_capacity(count),
        errors: Vec::new(),
        layout: Layout::Enhanced,
        version: 0,
        root: Vec::new(),
        stored: Vec::new(),
    };
    // Entries can name the same data; not without limit.
    let mut left = graphics.len().saturating_mul(4).max(1 << 28);
    for i in 0..count {
        let at = system_pointer(system, list + i * 8);
        let name = at.and_then(|at| name(system, at)).unwrap_or_else(|| format!("texture_{i}"));
        match at.map(|at| texture(system, graphics, at, name.clone())) {
            Some(Ok(texture)) => {
                left = left.checked_sub(texture.data.len()).ok_or(TdError("more textures than data"))?;
                dict.textures.push(texture);
            }
            Some(Err(reason)) => dict.errors.push(format!("{name}: {reason}")),
            None => dict.errors.push(format!("{name}: no such texture")),
        }
    }
    Ok(dict)
}

fn name(system: &[u8], at: usize) -> Option<String> {
    let bytes = system.get(system_pointer(system, at + 48)? + 8..)?;
    let end = bytes.iter().take(256).position(|b| *b == 0)?;
    let name = std::str::from_utf8(&bytes[..end]).ok()?;
    (!name.is_empty() && !name.chars().any(char::is_control)).then(|| name.to_owned())
}

fn texture(system: &[u8], graphics: &[u8], at: usize, name: String) -> Result<Texture, String> {
    let record = system.get(at..at + 80).ok_or("its record is cut off")?;
    let u16_at = |at: usize| u32::from(record.u16_at(at).unwrap_or(0));
    let (width, height, slices) = (u16_at(56), u16_at(58), u16_at(60));
    let (shape, format, mips) = (record[62], u32::from(record[63]), u32::from(record[66] & 0x7f));
    let element = crate::ttpf::element_bytes(format).ok_or_else(|| format!("unknown pixel format {format}"))?;
    let size = record.u32_at(8).unwrap_or(0) as usize * element;
    if width == 0 || height == 0 || !(1..=4096).contains(&slices) {
        return Err("impossible size".into());
    }
    let dimension = match shape {
        1 => Dimension::Texture2D,
        2 => Dimension::Cube,
        _ => return Err("a volume, which is not read yet".into()),
    };
    let offset = record.u64_at(24).and_then(|p| p.checked_sub(GRAPHICS)).filter(|o| *o < PART);
    let offset = offset.ok_or("its data is not in this file")? as usize;
    let data = graphics.get(offset..).and_then(|d| d.get(..size)).ok_or("its data is cut off")?;
    let tiling = Tiling::by_size(width, height, mips, format, slices, size).ok_or("its layout is not understood")?;
    let mut rows = Vec::new();
    for slice in 0..slices as usize {
        rows.extend(tiling.largest(data, slice).ok_or("its data is cut off")?);
    }
    Ok(Texture {
        name,
        width,
        height,
        depth: slices,
        levels: 1,
        format: Format(format),
        dimension,
        usage: 0,
        data: rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(shape: u8) -> (Vec<u8>, Vec<u8>) {
        let mut system = vec![0u8; 0x100];
        let put = |s: &mut Vec<u8>, at: usize, v: u64| s[at..at + 8].copy_from_slice(&v.to_le_bytes());
        put(&mut system, 8, SYSTEM + 0xf0);
        put(&mut system, 48, SYSTEM + 0xe0);
        system[56] = 1;
        put(&mut system, 0xe0, SYSTEM + 0x40);
        // 64×64 pixels of 4 bytes: 4 tiles of 4 KiB.
        put(&mut system, 0x48, 0x1000);
        put(&mut system, 0x58, GRAPHICS);
        put(&mut system, 0x70, SYSTEM + 0xa0);
        system[0x78..0x82].copy_from_slice(&[64, 0, 64, 0, 1, 0, shape, 28, 5, 0]);
        system[0x82] = 1;
        system[0xa8..0xac].copy_from_slice(b"tile");
        let mut graphics = vec![0u8; 0x4000];
        // The first pixel of the second tile is the 33rd of the first row.
        graphics[0x1000..0x1004].copy_from_slice(&[1, 2, 3, 4]);
        (system, graphics)
    }

    #[test]
    fn reads_a_tiled_texture() {
        let (system, graphics) = dictionary(1);
        let dict = parse(&system, &graphics).unwrap();
        let t = &dict.textures[0];
        assert_eq!((t.name.as_str(), t.width, t.height, t.data.len()), ("tile", 64, 64, 0x4000));
        assert_eq!(t.data[32 * 4..33 * 4], [1, 2, 3, 4]);
    }

    #[test]
    fn damaged_dictionaries_are_errors() {
        let (system, graphics) = dictionary(3);
        assert_eq!(parse(&system, &graphics).unwrap().errors.len(), 1);
        let (system, graphics) = dictionary(1);
        assert_eq!(parse(&system, &graphics[..100]).unwrap().errors.len(), 1);
        assert!(parse(&system[..40], &graphics).is_err());
        assert!(parse(&system[..0xe4], &graphics).is_err());
    }

    fn errors_of(system: &[u8], graphics: &[u8]) -> Vec<String> {
        parse(system, graphics).unwrap().errors
    }

    fn put(system: &mut [u8], at: usize, bytes: &[u8]) {
        system[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn reason(err: Result<TextureDictionary, TdError>) -> String {
        match err {
            Err(e) => e.to_string(),
            Ok(_) => panic!("expected an error"),
        }
    }

    #[test]
    fn a_dictionary_without_the_resource_header_is_refused() {
        let (system, graphics) = dictionary(1);
        assert_eq!(reason(parse(&system[..63], &graphics)), "not a GTA VI texture dictionary: no resource header");
        let mut nonzero = system.clone();
        nonzero[0] = 1;
        assert_eq!(reason(parse(&nonzero, &graphics)), "not a GTA VI texture dictionary: no resource header");
        let mut outside = system.clone();
        put(&mut outside, 8, &(GRAPHICS + 0xf0).to_le_bytes());
        assert_eq!(reason(parse(&outside, &graphics)), "not a GTA VI texture dictionary: no resource header");
    }

    #[test]
    fn a_missing_list_is_only_acceptable_without_textures() {
        let (mut system, graphics) = dictionary(1);
        put(&mut system, 48, &0u64.to_le_bytes());
        assert_eq!(reason(parse(&system, &graphics)), "not a GTA VI texture dictionary: no list of textures");
        system[56] = 0;
        assert!(parse(&system, &graphics).unwrap().textures.is_empty());
    }

    #[test]
    fn a_list_running_past_the_system_part_is_cut_off() {
        let (system, graphics) = dictionary(1);
        let msg = reason(parse(&system[..0xe4], &graphics));
        assert_eq!(msg, "not a GTA VI texture dictionary: the list of textures is cut off");
    }

    #[test]
    fn a_dictionary_holds_the_shape_of_a_cube_map_slice_by_slice() {
        let (mut system, _) = dictionary(2);
        put(&mut system, 0x48, &(6u64 * 4096).to_le_bytes());
        system[0x7c] = 6;
        let mut graphics = vec![0u8; 6 * 0x4000];
        for slice in 0..6 {
            graphics[slice * 0x4000..slice * 0x4000 + 4].copy_from_slice(&[slice as u8 + 1, 9, 9, 9]);
        }
        let dict = parse(&system, &graphics).unwrap();
        assert!(dict.errors.is_empty(), "{:?}", dict.errors);
        let t = &dict.textures[0];
        assert_eq!((t.dimension, t.depth, t.levels, t.format), (Dimension::Cube, 6, 1, Format::R8G8B8A8_UNORM));
        assert_eq!(t.data.len(), 6 * 0x4000);
        for slice in 0..6 {
            assert_eq!(t.data[slice * 0x4000], slice as u8 + 1);
        }
    }

    #[test]
    fn each_unreadable_texture_is_listed_with_its_reason() {
        let (system, graphics) = dictionary(1);
        let edit = |at: usize, bytes: &[u8]| {
            let mut s = system.clone();
            put(&mut s, at, bytes);
            s
        };
        assert_eq!(errors_of(&edit(0x7f, &[200]), &graphics), ["tile: unknown pixel format 200"]);
        assert_eq!(errors_of(&edit(0x78, &[0, 0]), &graphics), ["tile: impossible size"]);
        assert_eq!(errors_of(&edit(0x7a, &[0, 0]), &graphics), ["tile: impossible size"]);
        assert_eq!(errors_of(&edit(0x7c, &[0, 0]), &graphics), ["tile: impossible size"]);
        assert_eq!(errors_of(&edit(0x7c, &[0x01, 0x10]), &graphics), ["tile: impossible size"]);
        assert_eq!(errors_of(&edit(0x7e, &[3]), &graphics), ["tile: a volume, which is not read yet"]);
        assert_eq!(
            errors_of(&edit(0x58, &0x5000_0000u64.to_le_bytes()), &graphics),
            ["tile: its data is not in this file"]
        );
        let far = (GRAPHICS + PART).to_le_bytes();
        assert_eq!(errors_of(&edit(0x58, &far), &graphics), ["tile: its data is not in this file"]);
        assert_eq!(errors_of(&system, &graphics[..0x3fff]), ["tile: its data is cut off"]);
        assert_eq!(errors_of(&edit(0x48, &0x0800u64.to_le_bytes()), &graphics), ["tile: its layout is not understood"]);
    }

    #[test]
    fn a_record_cut_off_by_the_end_of_the_system_part_is_listed() {
        let (mut system, graphics) = dictionary(1);
        put(&mut system, 0xe0, &(SYSTEM + 0xd0).to_le_bytes());
        assert_eq!(errors_of(&system, &graphics), ["texture_0: its record is cut off"]);
    }

    #[test]
    fn a_list_entry_outside_the_system_part_names_no_texture() {
        let (mut system, graphics) = dictionary(1);
        put(&mut system, 0xe0, &0x1234u64.to_le_bytes());
        assert_eq!(errors_of(&system, &graphics), ["texture_0: no such texture"]);
    }

    #[test]
    fn unusable_names_are_replaced_by_the_texture_number() {
        let (mut system, graphics) = dictionary(1);
        system[0xa8] = 0;
        assert_eq!(parse(&system, &graphics).unwrap().textures[0].name, "texture_0");
        system[0xa8..0xac].copy_from_slice(b"a\x07b\0");
        assert_eq!(parse(&system, &graphics).unwrap().textures[0].name, "texture_0");
        system[0xa8..0xac].copy_from_slice(&[0xFF, 0xFE, b'x', 0]);
        assert_eq!(parse(&system, &graphics).unwrap().textures[0].name, "texture_0");
        put(&mut system, 0x70, &0x1234u64.to_le_bytes());
        assert_eq!(parse(&system, &graphics).unwrap().textures[0].name, "texture_0");
    }

    #[test]
    fn a_dictionary_reads_as_the_enhanced_layout_without_stored_structures() {
        let (system, graphics) = dictionary(1);
        let dict = parse(&system, &graphics).unwrap();
        assert_eq!((dict.layout, dict.version), (Layout::Enhanced, 0));
        assert!(dict.root.is_empty() && dict.stored.is_empty());
    }
}
