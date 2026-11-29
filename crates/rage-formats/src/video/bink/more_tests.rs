use super::*;

/// A header: signature, frame count, size, frame rate, flags and tracks as (info, id).
struct Spec<'a> {
    signature: [u8; 4],
    frames: u32,
    size: (u32, u32),
    fps: (u32, u32),
    flags: u32,
    tracks: &'a [(u32, u32)],
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Self { signature: *b"KB2j", frames: 0, size: (32, 32), fps: (30, 1), flags: 0, tracks: &[] }
    }
}

fn head(spec: &Spec) -> Vec<u8> {
    let mut d = spec.signature.to_vec();
    let words = [0, spec.frames, 0, 0, spec.size.0, spec.size.1, spec.fps.0, spec.fps.1, spec.flags];
    for w in words {
        d.extend(w.to_le_bytes());
    }
    d.extend((spec.tracks.len() as u32).to_le_bytes());
    let extra = spec.signature[3] == b'k' || (spec.signature[0] == b'K' && spec.signature[3] >= b'i');
    if extra {
        d.extend([0; 4]);
    }
    for _ in spec.tracks {
        d.extend(0u32.to_le_bytes());
    }
    spec.tracks.iter().for_each(|t| d.extend(t.0.to_le_bytes()));
    spec.tracks.iter().for_each(|t| d.extend(t.1.to_le_bytes()));
    d
}

/// A file with frames of the given payloads (key flag on the first).
fn file(spec: &Spec, payloads: &[&[u8]]) -> Vec<u8> {
    let spec = Spec { frames: payloads.len() as u32, ..*spec };
    let mut d = head(&spec);
    let mut at = d.len() as u32 + 4 * (payloads.len() as u32 + 1);
    for (i, p) in payloads.iter().enumerate() {
        d.extend((at | u32::from(i == 0)).to_le_bytes());
        at += p.len() as u32;
    }
    d.extend(at.to_le_bytes());
    payloads.iter().for_each(|p| d.extend_from_slice(p));
    d
}

fn message(r: Result<Bink, BinkError>) -> String {
    r.unwrap_err().to_string()
}

#[test]
fn the_signature_is_kb2_or_bik_and_a_revision_letter() {
    assert!(is_bink(b"KB2j"));
    assert!(is_bink(b"KB2"));
    assert!(is_bink(b"BIKi"));
    assert!(is_bink(b"BIK9"));
    assert!(!is_bink(b"BIK"));
    assert!(!is_bink(b"BIK!"));
    assert!(!is_bink(b"RIFF"));
    assert!(!is_bink(b""));
}

#[test]
fn other_data_is_not_a_video() {
    assert_eq!(message(read(b"RIFFxxxxxxxxxxxx")), "damaged Bink video: no Bink signature");
}

#[test]
fn a_header_cut_short_names_where_it_ends() {
    assert_eq!(message(read(b"KB2j")), "damaged Bink video: the header ends before 0x8");
    let d = head(&Spec::default());
    assert_eq!(message(read(&d[..0x1C])), "damaged Bink video: the header ends before 0x1c");
}

#[test]
fn the_header_gives_size_rate_flags_and_revision() {
    let spec =
        Spec { signature: *b"BIKi", size: (100, 50), fps: (24000, 1001), flags: 0x10_0000, ..Default::default() };
    let v = read(&file(&spec, &[&[0; 4]])).unwrap();
    assert_eq!((v.version, v.revision), (1, b'i'));
    assert_eq!((v.width, v.height, v.fps, v.flags), (100, 50, (24000, 1001), 0x10_0000));
    assert!(v.has_alpha());
    assert_eq!(v.frames(), 1);
    assert!((v.frames_per_second() - 24000.0 / 1001.0).abs() < 1e-9);
    assert!((v.duration() - 1001.0 / 24000.0).abs() < 1e-9);
    assert!(!read(&file(&Spec::default(), &[])).unwrap().has_alpha());
}

#[test]
fn newer_revisions_have_four_more_header_bytes_before_the_tracks() {
    let track = [(0x2000_AC44, 3)];
    let expect = Track { id: 3, sample_rate: 0xAC44, channels: 2, dct: false };
    for signature in [*b"KB2g", *b"KB2h", *b"KB2i", *b"KB2n", *b"BIKi", *b"BIKj", *b"BIKk"] {
        let spec = Spec { signature, tracks: &track, ..Default::default() };
        let v = read(&file(&spec, &[&[]])).unwrap();
        assert_eq!(v.tracks, std::slice::from_ref(&expect), "{}", String::from_utf8_lossy(&signature));
    }
}

#[test]
fn track_info_gives_rate_channels_and_transform() {
    let tracks = [(0x0000_5622, 1), (0x3000_BB80, 2), (0x1000_1F40, 9)];
    let v = read(&file(&Spec { tracks: &tracks, ..Default::default() }, &[&[]])).unwrap();
    assert_eq!(v.tracks[0], Track { id: 1, sample_rate: 22050, channels: 1, dct: false });
    assert_eq!(v.tracks[1], Track { id: 2, sample_rate: 48000, channels: 2, dct: true });
    assert_eq!(v.tracks[2], Track { id: 9, sample_rate: 8000, channels: 1, dct: true });
}

#[test]
fn a_video_with_too_many_tracks_is_refused() {
    let mut d = head(&Spec::default());
    d[0x28..0x2C].copy_from_slice(&257u32.to_le_bytes());
    assert_eq!(message(read(&d)), "damaged Bink video: 257 sound tracks");
}

#[test]
fn a_missing_track_table_is_an_error() {
    let mut d = head(&Spec::default());
    d[0x28] = 2;
    assert!(message(read(&d)).starts_with("damaged Bink video: the header ends before"));
}

#[test]
fn a_frame_rate_of_zero_is_refused() {
    for fps in [(0, 1), (30, 0)] {
        let d = head(&Spec { fps, ..Default::default() });
        assert_eq!(message(read(&d)), "damaged Bink video: no frame rate");
    }
}

#[test]
fn sizes_outside_the_limits_are_refused() {
    for size in [(0, 32), (32, 0), (32768, 32), (32, 32768), (32767, 32767), (8193, 8192)] {
        let d = head(&Spec { size, ..Default::default() });
        assert_eq!(message(read(&d)), format!("damaged Bink video: {} × {} pixels", size.0, size.1), "{size:?}");
    }
    assert!(read(&head(&Spec { size: (8192, 8192), ..Default::default() })).is_ok());
}

#[test]
fn more_frames_than_the_file_can_index_are_refused() {
    let mut d = head(&Spec::default());
    d[0x08..0x0C].copy_from_slice(&1000u32.to_le_bytes());
    assert_eq!(message(read(&d)), "damaged Bink video: 1000 frames do not fit the file");
}

#[test]
fn a_frame_starting_after_the_next_is_refused() {
    let mut d = head(&Spec { frames: 2, ..Default::default() });
    d.extend(0x1000u32.to_le_bytes());
    d.extend(0x40u32.to_le_bytes());
    d.extend([0; 4]);
    assert_eq!(message(read(&d)), "damaged Bink video: frame 0 lies outside the file");
}

#[test]
fn the_index_marks_key_frames_and_ends_the_last_frame_at_the_file_end() {
    let spec = Spec::default();
    let mut d = head(&Spec { frames: 3, ..spec });
    let first = d.len() as u32 + 12;
    for off in [first | 1, first + 4, (first + 6) | 1] {
        d.extend(off.to_le_bytes());
    }
    d.extend([0; 9]);
    let v = read(&d).unwrap();
    let keys: Vec<bool> = v.packets.iter().map(|p| p.key).collect();
    assert_eq!(keys, [true, false, true]);
    assert_eq!((v.packets[0].start, v.packets[0].end), (first as usize, first as usize + 4));
    assert_eq!(v.packets[2].end, d.len());
    assert_eq!(v.packets[2].start, first as usize + 6);
}

#[test]
fn the_first_frame_is_a_key_frame_even_without_the_flag() {
    let mut d = head(&Spec { frames: 1, ..Default::default() });
    d.extend((d.len() as u32 + 4).to_le_bytes());
    assert!(read(&d).unwrap().packets[0].key);
}

#[test]
fn a_frame_is_split_into_the_sound_of_each_track_and_the_picture() {
    let tracks = [(0x2000_BB80, 1), (0x0000_BB80, 2)];
    let spec = Spec { tracks: &tracks, ..Default::default() };
    let d = file(&spec, &[&[1, 0, 0, 0, 0xAA, 0, 0, 0, 0, 5, 6, 7]]);
    let v = read(&d).unwrap();
    let (sounds, picture) = v.split(&d, 0).unwrap();
    assert_eq!(sounds, [&[0xAAu8][..], &[][..]]);
    assert_eq!(picture, [5, 6, 7]);
}

#[test]
fn splitting_reports_missing_cut_off_and_overlong_frames() {
    let spec = Spec { tracks: &[(0x2000_BB80, 1)], ..Default::default() };
    let d = file(&spec, &[&[9, 0, 0, 0, 1]]);
    let v = read(&d).unwrap();
    let err = |r: Result<(Vec<&[u8]>, &[u8]), BinkError>| r.unwrap_err().to_string();
    assert_eq!(err(v.split(&d, 0)), "damaged Bink video: the sound of frame 0 is too long");
    assert_eq!(err(v.split(&d, 4)), "damaged Bink video: there is no frame 4");
    assert_eq!(err(v.split(&d[..d.len() - 3], 0)), "damaged Bink video: frame 0 is cut off");
    let none = file(&spec, &[&[]]);
    assert_eq!(err(read(&none).unwrap().split(&none, 0)), "damaged Bink video: the sound of frame 0 is too long");
}

#[test]
fn a_track_that_does_not_exist_has_no_sound() {
    let d = file(&Spec::default(), &[&[]]);
    assert!(read(&d).unwrap().sound(&d, 0).is_none());
}

#[test]
fn a_player_starts_before_the_first_frame() {
    let d = file(&Spec::default(), &[&[0; 4], &[0; 4]]);
    let p = Player::new(&d[..]).unwrap();
    assert_eq!(p.position(), None);
    assert_eq!(p.data(), &d[..]);
    assert_eq!((p.video.width, p.video.frames()), (32, 2));
    assert!(Player::new(file(&Spec { signature: *b"BIKi", ..Default::default() }, &[&[]])).is_ok());
}

#[test]
fn a_player_refuses_revisions_it_cannot_decode() {
    let old = file(&Spec { signature: *b"KB2a", ..Default::default() }, &[&[]]);
    assert!(matches!(Player::new(old), Err(BinkError::Unsupported('a'))));
    let old1 = file(&Spec { signature: *b"BIKb", ..Default::default() }, &[&[]]);
    assert_eq!(Player::new(old1).err().unwrap().to_string(), "Bink revision 'b' is not supported");
}

#[test]
fn stepping_towards_a_missing_frame_is_an_error() {
    let d = file(&Spec::default(), &[&[0; 4]]);
    let mut p = Player::new(&d[..]).unwrap();
    assert_eq!(p.step_towards(1).unwrap_err().to_string(), "damaged Bink video: there is no frame 1");
    assert_eq!(p.seek(5).unwrap_err().to_string(), "damaged Bink video: there is no frame 5");
}

#[test]
fn advancing_past_the_last_frame_is_an_error() {
    let d = file(&Spec::default(), &[]);
    let mut p = Player::new(&d[..]).unwrap();
    assert_eq!(p.advance().unwrap_err().to_string(), "damaged Bink video: there is no frame 0");
    assert_eq!(p.position(), None);
}

#[test]
fn studio_range_pictures_map_black_and_white_to_0_and_255() {
    let f =
        |y, cb, cr| Frame { width: 1, height: 1, full_range: false, y: vec![y], cb: vec![cb], cr: vec![cr], a: None };
    assert_eq!(f(16, 128, 128).rgba(), [0, 0, 0, 255]);
    assert_eq!(f(235, 128, 128).rgba(), [255, 255, 255, 255]);
    assert_eq!(f(81, 90, 240).rgba(), [254, 0, 0, 255]);
}

#[test]
fn chroma_is_shared_by_two_by_two_pixels_and_alpha_is_per_pixel() {
    let frame = Frame {
        width: 3,
        height: 2,
        full_range: true,
        y: vec![255, 255, 255, 0, 0, 0],
        cb: vec![128, 128],
        cr: vec![128, 128],
        a: Some(vec![1, 2, 3, 4, 5, 6]),
    };
    let rgba = frame.rgba();
    assert_eq!(rgba.len(), 24);
    assert_eq!(rgba[..12], [255, 255, 255, 1, 255, 255, 255, 2, 255, 255, 255, 3]);
    assert_eq!(rgba[12..], [0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6]);
}

#[test]
fn an_empty_picture_has_no_pixels() {
    let frame = Frame { width: 0, height: 0, full_range: true, y: vec![], cb: vec![], cr: vec![], a: None };
    assert!(frame.rgba().is_empty());
}
