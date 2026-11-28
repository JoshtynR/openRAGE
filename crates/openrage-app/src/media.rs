//! Facts about Scaleform movies (`.gfx`) and Bink videos (`.bik`, `.bk2`) for display.

use anyhow::Result;

pub use rage_formats::media::is_media;

/// The first few names and how many there are in all.
fn short_list(names: &[String]) -> String {
    const SHOWN: usize = 8;
    let mut s = names.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > SHOWN {
        s.push_str(&format!(", … ({} in all)", names.len()));
    }
    s
}

/// Facts about a media file, as (label, value) rows.
pub fn rows(data: &[u8]) -> Result<Vec<(String, String)>> {
    use rage_formats::media;
    Ok(if rage_formats::bink::is_bink(data) {
        let v = rage_formats::bink::read(data)?;
        let mut rows = vec![
            ("Format".into(), format!("Bink {} video, revision {}", v.version, v.revision as char)),
            (
                "Resolution".into(),
                format!("{} × {}{}", v.width, v.height, if v.has_alpha() { ", with alpha" } else { "" }),
            ),
            ("Frames".into(), format!("{} at {:.2} fps", v.frames(), v.frames_per_second())),
            ("Length".into(), format!("{:.1} s", v.duration())),
        ];
        let tracks: Vec<String> = v
            .tracks
            .iter()
            .map(|t| format!("{} Hz, {}", t.sample_rate, if t.channels == 2 { "stereo" } else { "mono" }))
            .collect();
        rows.push(("Sound".into(), if tracks.is_empty() { "none".into() } else { tracks.join("; ") }));
        rows
    } else {
        let g = media::gfx(data)?;
        vec![
            (
                "Format".into(),
                format!("Scaleform movie, version {}{}", g.version, if g.compressed { ", compressed" } else { "" }),
            ),
            ("Stage".into(), format!("{} × {}", g.width, g.height)),
            ("Frames".into(), format!("{} at {} fps", g.frames, g.fps)),
            ("Exports".into(), short_list(&g.exports)),
            ("Images".into(), short_list(&g.images)),
        ]
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn bink(frames: usize, flags: u32, tracks: &[u32]) -> Vec<u8> {
        let mut d = b"KB2j".to_vec();
        let n = frames as u32;
        for v in [0, n, 0, n, 64, 48, 30, 1, flags, tracks.len() as u32, 0] {
            d.extend(v.to_le_bytes());
        }
        let count = tracks.len();
        d.extend(vec![0u8; 4 * count]);
        tracks.iter().for_each(|info| d.extend(info.to_le_bytes()));
        (0..count).for_each(|i| d.extend((i as u32 + 1).to_le_bytes()));
        let mut at = d.len() as u32 + 4 * (n + 1);
        for _ in 0..frames {
            d.extend(at.to_le_bytes());
            at += 2;
        }
        d.extend(at.to_le_bytes());
        d.extend(vec![0u8; 2 * frames]);
        d
    }

    fn value<'a>(rows: &'a [(String, String)], label: &str) -> &'a str {
        rows.iter().find(|(l, _)| l == label).map(|(_, v)| v.as_str()).unwrap()
    }

    #[test]
    fn a_bink_video_is_described_by_its_header() {
        let d = bink(60, 0x10_0000, &[0x2000_0000 | 44100, 22050]);
        let rows = rows(&d).unwrap();
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["Format", "Resolution", "Frames", "Length", "Sound"]);
        assert_eq!(value(&rows, "Format"), "Bink 2 video, revision j");
        assert_eq!(value(&rows, "Resolution"), "64 × 48, with alpha");
        assert_eq!(value(&rows, "Frames"), "60 at 30.00 fps");
        assert_eq!(value(&rows, "Length"), "2.0 s");
        assert_eq!(value(&rows, "Sound"), "44100 Hz, stereo; 22050 Hz, mono");
    }

    #[test]
    fn a_silent_video_without_alpha_says_so() {
        let rows = rows(&bink(3, 0, &[])).unwrap();
        assert_eq!(value(&rows, "Resolution"), "64 × 48");
        assert_eq!(value(&rows, "Sound"), "none");
        assert_eq!(value(&rows, "Length"), "0.1 s");
    }

    #[test]
    fn a_damaged_bink_header_is_an_error() {
        let d = bink(3, 0, &[]);
        assert!(rows(&d[..0x20]).is_err());
        let mut no_rate = d.clone();
        no_rate[0x1C..0x20].fill(0);
        assert!(rows(&no_rate).is_err());
    }

    fn gfx(signature: &[u8; 3], exports: &[String], images: &[&str], compress: bool) -> Vec<u8> {
        let mut body = Vec::new();
        // RECT: 5-bit size 16, then 0..12800 × 0..9600 twips (640 × 480).
        let mut bits: Vec<u8> = Vec::new();
        let mut push = |v: u32, n: u32| (0..n).rev().for_each(|i| bits.push(((v >> i) & 1) as u8));
        push(16, 5);
        [0u32, 12800, 0, 9600].iter().for_each(|v| push(*v, 16));
        while !bits.len().is_multiple_of(8) {
            bits.push(0);
        }
        body.extend(bits.chunks(8).map(|c| c.iter().fold(0u8, |a, b| (a << 1) | b)));
        body.extend([0x00, 0x1E, 0x02, 0x00]);
        let mut export = (exports.len() as u16).to_le_bytes().to_vec();
        for (i, name) in exports.iter().enumerate() {
            export.extend((i as u16).to_le_bytes());
            export.extend(name.as_bytes());
            export.push(0);
        }
        body.extend(((56u16 << 6) | export.len() as u16).to_le_bytes());
        body.extend(&export);
        for image in images {
            let tag = [&[0u8; 8][..], &[0], &[image.len() as u8], image.as_bytes()].concat();
            body.extend(((1001u16 << 6) | tag.len() as u16).to_le_bytes());
            body.extend(tag);
        }
        body.extend([0, 0]);
        let mut d = signature.to_vec();
        d.push(8);
        d.extend(((body.len() + 8) as u32).to_le_bytes());
        if compress {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&body).unwrap();
            body = z.finish().unwrap();
        }
        d.extend(body);
        d
    }

    #[test]
    fn a_scaleform_movie_lists_its_stage_exports_and_images() {
        let exports = ["button".to_owned(), "label".to_owned()];
        let rows = rows(&gfx(b"GFX", &exports, &["logo.dds", "bg.dds"], false)).unwrap();
        assert_eq!(value(&rows, "Format"), "Scaleform movie, version 8");
        assert_eq!(value(&rows, "Stage"), "640 × 480");
        assert_eq!(value(&rows, "Frames"), "2 at 30 fps");
        assert_eq!(value(&rows, "Exports"), "button, label");
        assert_eq!(value(&rows, "Images"), "logo.dds, bg.dds");
    }

    #[test]
    fn a_compressed_movie_is_marked_so() {
        let rows = rows(&gfx(b"CFX", &["a".to_owned()], &[], true)).unwrap();
        assert_eq!(value(&rows, "Format"), "Scaleform movie, version 8, compressed");
        assert_eq!(value(&rows, "Exports"), "a");
        assert_eq!(value(&rows, "Images"), "");
    }

    #[test]
    fn long_lists_are_cut_after_eight_names() {
        let exports: Vec<String> = (0..11).map(|i| format!("e{i}")).collect();
        let rows = rows(&gfx(b"GFX", &exports, &[], false)).unwrap();
        assert_eq!(value(&rows, "Exports"), "e0, e1, e2, e3, e4, e5, e6, e7, … (11 in all)");
        let exactly: Vec<String> = (0..8).map(|i| format!("e{i}")).collect();
        assert_eq!(short_list(&exactly), "e0, e1, e2, e3, e4, e5, e6, e7");
    }

    #[test]
    fn something_that_is_neither_a_movie_nor_a_video_is_an_error() {
        assert!(rows(b"RIFF....").is_err());
        assert!(rows(b"GFX").is_err());
        assert!(rows(&[]).is_err());
    }
}
