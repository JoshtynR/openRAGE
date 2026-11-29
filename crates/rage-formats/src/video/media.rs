//! Facts about Scaleform movies (`.gfx`): their header, the names they export
//! and the images they load. For videos see [`crate::bink`].

use rage_core::bytes::LeRead;
use std::io::Read;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MediaError {
    #[error("invalid media file: {0}")]
    Invalid(String),
}

/// A Scaleform (Flash) movie's header and the names in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gfx {
    pub version: u8,
    pub compressed: bool,
    pub width: f32,
    pub height: f32,
    pub fps: f32,
    pub frames: u16,
    pub tags: usize,
    /// Symbols the movie exports (used by scripts and other movies).
    pub exports: Vec<String>,
    /// Image files the movie loads from texture dictionaries.
    pub images: Vec<String>,
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn read(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            let byte = self.data.get(self.pos / 8).copied().unwrap_or(0);
            v = (v << 1) | ((byte >> (7 - self.pos % 8)) & 1) as u32;
            self.pos += 1;
        }
        v
    }
    fn signed(&mut self, n: u32) -> i32 {
        let v = self.read(n);
        if n > 0 && v & (1 << (n - 1)) != 0 { v as i32 - (1 << n) } else { v as i32 }
    }
}

fn cstr(d: &[u8], at: &mut usize) -> String {
    let rest = d.get(*at..).unwrap_or_default();
    let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
    *at += end + 1;
    String::from_utf8_lossy(&rest[..end]).into_owned()
}

/// A length-prefixed (u8) string.
fn pstr(d: &[u8], at: &mut usize) -> String {
    let n = d.get(*at).copied().unwrap_or(0) as usize;
    let s = d.get(*at + 1..*at + 1 + n).unwrap_or_default();
    *at += 1 + n;
    String::from_utf8_lossy(s).trim_end_matches('\0').to_owned()
}

/// Reads a `.gfx` movie: `GFX` (or zlib-compressed `CFX`), version, length,
/// frame rectangle, frame rate, frame count, then tags.
pub fn gfx(data: &[u8]) -> Result<Gfx, MediaError> {
    let sig = data.get(..8).ok_or_else(|| MediaError::Invalid("too short".into()))?;
    let compressed = match &sig[..3] {
        b"GFX" | b"FWS" => false,
        b"CFX" | b"CWS" => true,
        _ => return Err(MediaError::Invalid("not a Scaleform movie".into())),
    };
    let length = data.u32_at(4).ok_or_else(|| MediaError::Invalid("too short".into()))? as usize;
    let body: Vec<u8> = if compressed {
        let mut out = Vec::with_capacity(length.saturating_sub(8).min(256 << 20));
        flate2::read::ZlibDecoder::new(&data[8..])
            .take(256 << 20)
            .read_to_end(&mut out)
            .map_err(|e| MediaError::Invalid(format!("cannot decompress: {e}")))?;
        out
    } else {
        data[8..].to_vec()
    };
    let mut bits = Bits { data: &body, pos: 0 };
    let n = bits.read(5);
    let (xmin, xmax, ymin, ymax) = (bits.signed(n), bits.signed(n), bits.signed(n), bits.signed(n));
    let mut at = bits.pos.div_ceil(8);
    let u16_at = |at: usize| body.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).unwrap_or(0);
    let fps = u16_at(at) as f32 / 256.0;
    let frames = u16_at(at + 2);
    at += 4;
    let mut out = Gfx {
        version: sig[3],
        compressed,
        width: (xmax - xmin) as f32 / 20.0,
        height: (ymax - ymin) as f32 / 20.0,
        fps,
        frames,
        ..Default::default()
    };
    while at + 2 <= body.len() {
        let head = u16_at(at);
        let (code, mut len) = (head >> 6, (head & 0x3F) as usize);
        at += 2;
        if len == 0x3F {
            len = body.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
            at += 4;
        }
        let tag = body.get(at..(at + len).min(body.len())).unwrap_or_default();
        out.tags += 1;
        match code {
            0 => break,
            // ExportAssets: count, then (id, name).
            56 => {
                let count = tag.get(..2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
                let mut p = 2;
                for _ in 0..count {
                    p += 2;
                    let name = cstr(tag, &mut p);
                    if !name.is_empty() {
                        out.exports.push(name);
                    }
                }
            }
            // GFx DefineExternalImage (1001) and DefineExternalImage2 (1009):
            // ids and sizes, then the export name and the file name.
            1001 | 1009 => {
                let mut p = if code == 1009 { 10 } else { 8 };
                let export = pstr(tag, &mut p);
                let file = pstr(tag, &mut p);
                let name = if file.is_empty() { export } else { file };
                if !name.is_empty() && !out.images.contains(&name) {
                    out.images.push(name);
                }
            }
            _ => {}
        }
        at += len;
    }
    Ok(out)
}

/// A Scaleform movie as a Flash file (`.swf`) for Flash tools: Scaleform's
/// own tags are skipped by them, the rest is SWF. Only the signature differs
/// (`GFX` → `FWS`, `CFX` → `CWS`).
pub fn gfx_to_swf(data: &[u8]) -> Result<Vec<u8>, MediaError> {
    let mut out = data.to_vec();
    match out.get(..3) {
        Some(b"GFX") => out[..3].copy_from_slice(b"FWS"),
        Some(b"CFX") => out[..3].copy_from_slice(b"CWS"),
        Some(b"FWS" | b"CWS") => {}
        _ => return Err(MediaError::Invalid("not a Scaleform movie".into())),
    }
    Ok(out)
}

pub fn is_media(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".gfx", ".bik", ".bk2"].iter().any(|e| lower.ends_with(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swf_signature() {
        assert_eq!(&gfx_to_swf(b"GFX\x08rest").unwrap()[..3], b"FWS");
        assert_eq!(&gfx_to_swf(b"CFX\x08rest").unwrap()[..3], b"CWS");
        assert!(gfx_to_swf(b"BIKi").is_err());
    }

    #[test]
    fn gfx_header_and_exports() {
        // RECT with 16-bit fields: 0..12800 twips × 0..9600 twips (640 × 480).
        let mut body = Vec::new();
        let mut bits: Vec<u8> = Vec::new();
        let mut push = |v: u32, n: u32| (0..n).rev().for_each(|i| bits.push(((v >> i) & 1) as u8));
        push(16, 5);
        for v in [0u32, 12800, 0, 9600] {
            push(v, 16);
        }
        while !bits.len().is_multiple_of(8) {
            bits.push(0);
        }
        for chunk in bits.chunks(8) {
            body.push(chunk.iter().fold(0, |a, b| (a << 1) | b));
        }
        body.extend([0x00, 0x1E, 0x01, 0x00]); // 30 fps, 1 frame
        let export = [&[1u8, 0, 7, 0][..], b"button\0"].concat();
        body.extend((((56u16) << 6) | export.len() as u16).to_le_bytes());
        body.extend(&export);
        body.extend([0, 0]);
        let mut d = b"GFX\x08".to_vec();
        d.extend(((body.len() + 8) as u32).to_le_bytes());
        d.extend(body);
        let g = gfx(&d).unwrap();
        assert_eq!((g.width, g.height, g.fps, g.frames), (640.0, 480.0, 30.0, 1));
        assert_eq!(g.exports, vec!["button"]);
    }

    fn rect(values: [i32; 4], n: u32) -> Vec<u8> {
        let mut bits: Vec<u8> = Vec::new();
        let mut push = |v: u32, n: u32| (0..n).rev().for_each(|i| bits.push(((v >> i) & 1) as u8));
        push(n, 5);
        for v in values {
            push(v as u32 & ((1u32 << n) - 1), n);
        }
        while !bits.len().is_multiple_of(8) {
            bits.push(0);
        }
        bits.chunks(8).map(|c| c.iter().fold(0, |a, b| (a << 1) | b)).collect()
    }

    fn tag(code: u16, payload: &[u8]) -> Vec<u8> {
        let mut t = if payload.len() < 0x3F {
            (code << 6 | payload.len() as u16).to_le_bytes().to_vec()
        } else {
            let mut h = (code << 6 | 0x3F).to_le_bytes().to_vec();
            h.extend((payload.len() as u32).to_le_bytes());
            h
        };
        t.extend_from_slice(payload);
        t
    }

    fn pascal(s: &str) -> Vec<u8> {
        let mut v = vec![s.len() as u8 + 1];
        v.extend(s.as_bytes());
        v.push(0);
        v
    }

    fn movie(signature: &[u8; 4], tags: &[Vec<u8>]) -> Vec<u8> {
        let mut body = rect([-200, 12600, 0, 9600], 16);
        body.extend([0x80, 0x0C, 0x05, 0x00]);
        tags.iter().for_each(|t| body.extend(t));
        let mut d = signature.to_vec();
        d.extend(((body.len() + 8) as u32).to_le_bytes());
        d.extend(body);
        d
    }

    fn message(r: Result<Gfx, MediaError>) -> String {
        r.unwrap_err().to_string()
    }

    #[test]
    fn a_movie_has_its_version_size_rate_and_frame_count() {
        let g = gfx(&movie(b"GFX\x09", &[tag(0, &[])])).unwrap();
        assert_eq!((g.version, g.compressed), (9, false));
        assert_eq!((g.width, g.height, g.fps, g.frames), (640.0, 480.0, 12.5, 5));
        assert_eq!(g.tags, 1);
    }

    #[test]
    fn plain_flash_signatures_are_accepted_too() {
        assert!(!gfx(&movie(b"FWS\x08", &[])).unwrap().compressed);
    }

    #[test]
    fn a_compressed_movie_is_inflated() {
        use std::io::Write;
        let plain = movie(b"GFX\x08", &[tag(56, &[1, 0, 7, 0, b'o', b'k', 0]), tag(0, &[])]);
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&plain[8..]).unwrap();
        let mut d = b"CFX\x08".to_vec();
        d.extend(&plain[4..8]);
        d.extend(z.finish().unwrap());
        let g = gfx(&d).unwrap();
        assert!(g.compressed);
        assert_eq!(g.exports, ["ok"]);
        assert_eq!((g.width, g.tags), (640.0, 2));
    }

    #[test]
    fn broken_headers_and_bodies_are_errors() {
        assert_eq!(message(gfx(b"GFX\x08")), "invalid media file: too short");
        assert_eq!(message(gfx(b"PNG\x08\0\0\0\0")), "invalid media file: not a Scaleform movie");
        let err = message(gfx(b"CFX\x08\x10\0\0\0not zlib at all"));
        assert!(err.starts_with("invalid media file: cannot decompress"), "{err}");
    }

    #[test]
    fn exports_skip_empty_names_and_keep_the_order() {
        let payload = [&[3u8, 0][..], &[1, 0], b"b\0", &[2, 0], b"\0", &[3, 0], b"a\0"].concat();
        let g = gfx(&movie(b"GFX\x08", &[tag(56, &payload), tag(0, &[])])).unwrap();
        assert_eq!(g.exports, ["b", "a"]);
    }

    #[test]
    fn external_images_prefer_the_file_name_and_are_listed_once() {
        let image = |code: u16, head: usize, export: &str, file: &str| {
            let mut p = vec![0; head];
            p.extend(pascal(export));
            p.extend(pascal(file));
            tag(code, &p)
        };
        let tags = [
            image(1001, 8, "logo", "logo.dds"),
            image(1009, 10, "bg", ""),
            image(1001, 8, "again", "logo.dds"),
            image(1009, 10, "", ""),
            tag(0, &[]),
        ];
        let g = gfx(&movie(b"GFX\x08", &tags)).unwrap();
        assert_eq!(g.images, ["logo.dds", "bg"]);
        assert_eq!(g.tags, 5);
    }

    #[test]
    fn tags_with_a_long_length_are_read_and_the_end_tag_stops_the_scan() {
        let long_payload = [&[1u8, 0][..], &[0, 0], b"big\0", &[0; 100]].concat();
        let tags = [tag(56, &long_payload), tag(0, &[]), tag(56, &[1, 0, 0, 0, b'x', 0])];
        let g = gfx(&movie(b"GFX\x08", &tags)).unwrap();
        assert_eq!(g.exports, ["big"]);
        assert_eq!(g.tags, 2);
    }

    #[test]
    fn a_tag_running_past_the_end_does_not_panic_and_is_counted() {
        let mut d = movie(b"GFX\x08", &[]);
        d.extend((56u16 << 6 | 30).to_le_bytes());
        d.extend([1, 0]);
        let g = gfx(&d).unwrap();
        assert_eq!(g.tags, 1);
        assert!(g.exports.is_empty());
    }

    #[test]
    fn negative_rectangle_values_are_two_complement() {
        let mut bits = Bits { data: &[0b1111_1110], pos: 0 };
        assert_eq!(bits.signed(7), -1);
        assert_eq!(bits.signed(0), 0);
        let mut b = Bits { data: &[0b0010_0000], pos: 0 };
        assert_eq!(b.signed(5), 4);
        assert_eq!(b.read(20), 0);
    }

    #[test]
    fn strings_stop_at_nul_and_survive_missing_terminators() {
        let mut at = 0;
        assert_eq!(cstr(b"ab\0cd", &mut at), "ab");
        assert_eq!(cstr(b"ab\0cd", &mut at), "cd");
        assert_eq!(at, 6);
        assert_eq!(cstr(b"ab", &mut 9), "");
        let mut p = 0;
        assert_eq!(pstr(&[4, b'a', b'b', 0, 0], &mut p), "ab");
        assert_eq!(p, 5);
        assert_eq!(pstr(&[9, b'a'], &mut 0), "");
    }

    #[test]
    fn swf_conversion_keeps_the_rest_and_refuses_short_or_foreign_data() {
        assert_eq!(gfx_to_swf(b"FWS\x08rest").unwrap(), b"FWS\x08rest");
        assert_eq!(gfx_to_swf(b"CWS\x08rest").unwrap(), b"CWS\x08rest");
        assert_eq!(gfx_to_swf(b"GFX\x08rest").unwrap(), b"FWS\x08rest");
        assert_eq!(gfx_to_swf(b"GF").unwrap_err().to_string(), "invalid media file: not a Scaleform movie");
    }

    #[test]
    fn media_files_are_recognised_by_extension_ignoring_case() {
        for n in ["a.gfx", "B.BIK", "intro.Bk2"] {
            assert!(is_media(n), "{n}");
        }
        assert!(!is_media("a.gfx.txt"));
        assert!(!is_media("bik"));
    }
}
