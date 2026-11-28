use super::support::{build, message, pcm_bytes, pcm_sound, rdr2_format, xor};
use super::*;

/// One PCM sound: header, stream info, two chunk infos, format, data.
fn synthetic() -> Vec<u8> {
    let samples: [i16; 4] = [0, 1000, -1000, 32767];
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // version
    out.extend_from_slice(&0xFF00u16.to_le_bytes()); // flags
    out.extend_from_slice(&1u32.to_le_bytes()); // streams
    out.extend_from_slice(&0u32.to_le_bytes()); // data offset (unused here)
    out.extend_from_slice(&(0x1234u32 | (2 << 29)).to_le_bytes());
    let format_at = 16 + 4 + 16;
    let data_at = format_at + 24;
    let chunk = |kind: u8, size: usize, offset: usize| ((kind as u64) << 56) | ((size as u64) << 28) | offset as u64;
    out.extend_from_slice(&chunk(CHUNK_FORMAT, 24, format_at).to_le_bytes());
    out.extend_from_slice(&chunk(CHUNK_DATA, data.len(), data_at).to_le_bytes());
    let mut format = vec![0u8; 24];
    format[0..4].copy_from_slice(&4u32.to_le_bytes());
    format[8..10].copy_from_slice(&22050u16.to_le_bytes());
    format[19] = 0; // PCM
    out.extend_from_slice(&format);
    out.extend_from_slice(&data);
    out
}

#[test]
fn parses_and_decodes_pcm() {
    let awc = Awc::parse(synthetic(), None).unwrap();
    assert_eq!(awc.sounds.len(), 1);
    assert_eq!(awc.sounds[0].id, 0x1234);
    assert_eq!(awc.sounds[0].sample_rate, 22050);
    let pcm = awc.decode_sound(0).unwrap();
    assert_eq!(pcm.samples, vec![0, 1000, -1000, 32767]);
    let wav = pcm.to_wav();
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(wav.len(), 44 + 8);
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22050);
}

/// The same sound in RDR2's layout: a 32-byte `0x76` format chunk
/// (codec at 28) and the encryption flag bit that RDR2 uses otherwise.
#[test]
fn parses_rdr2_format_chunk() {
    let samples: [i16; 3] = [5, -5, 300];
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&0xFF02u16.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(0x77u32 | (2 << 29)).to_le_bytes());
    let format_at = 16 + 4 + 16;
    let data_at = format_at + 32;
    let chunk = |kind: u8, size: usize, offset: usize| ((kind as u64) << 56) | ((size as u64) << 28) | offset as u64;
    out.extend_from_slice(&chunk(CHUNK_FORMAT_RDR2, 32, format_at).to_le_bytes());
    out.extend_from_slice(&chunk(CHUNK_DATA, data.len(), data_at).to_le_bytes());
    let mut format = vec![0u8; 32];
    format[0..4].copy_from_slice(&3u32.to_le_bytes());
    format[8..10].copy_from_slice(&32000u16.to_le_bytes());
    format[28] = 0; // PCM; 8 would be Vorbis with headers after byte 32
    out.extend_from_slice(&format);
    out.extend_from_slice(&data);
    let awc = Awc::parse(out, None).unwrap();
    assert_eq!(awc.sounds[0].sample_rate, 32000);
    assert_eq!(awc.sounds[0].codec, Codec::Pcm16);
    assert_eq!(awc.decode_sound(0).unwrap().samples, vec![5, -5, 300]);
}

/// GTA VI: the three optional tables in front of the streams, and a
/// stereo Opus sound of two packets without content (silence).
#[test]
fn parses_gta6_opus() {
    let mut unit = vec![0u8; 2048];
    // Two packets of one byte: 20 ms of full-band stereo, no data.
    unit[..6].copy_from_slice(&[1, 0, 0xFC, 1, 0, 0xFC]);
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&0xFF61u16.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    let tables = 2 + 8 + 4;
    let format_at = 16 + tables + 4 + 16;
    out.extend_from_slice(&(format_at as u32).to_le_bytes());
    out.extend_from_slice(&[0xEE; 14]);
    out.extend_from_slice(&(0x1234u32 | (2 << 29)).to_le_bytes());
    let chunk = |kind: u8, size: usize, offset: usize| ((kind as u64) << 56) | ((size as u64) << 28) | offset as u64;
    out.extend_from_slice(&chunk(CHUNK_FORMAT_RDR2, 32, format_at).to_le_bytes());
    out.extend_from_slice(&chunk(CHUNK_DATA, unit.len(), format_at + 32).to_le_bytes());
    let frames = 2 * 960 - OPUS_PRE_SKIP as u32;
    let mut format = vec![0u8; 32];
    format[0..4].copy_from_slice(&(frames * 2).to_le_bytes());
    format[8..10].copy_from_slice(&32000u16.to_le_bytes());
    format[28] = 11;
    format[29] = 2;
    out.extend_from_slice(&format);
    out.extend_from_slice(&unit);

    let awc = Awc::parse(out, None).unwrap();
    let sound = &awc.sounds[0];
    assert_eq!((sound.codec, sound.channels, sound.samples, sound.sample_rate), (Codec::Opus, 2, frames, 48000));
    let pcm = awc.decode_sound(0).unwrap();
    assert_eq!((pcm.channels, pcm.sample_rate, pcm.samples.len()), (2, 48000, frames as usize * 2));
    assert!(pcm.samples.iter().all(|s| *s == 0));
}

#[test]
fn opus_packet_lengths() {
    // CELT 20 ms, one frame; SILK 60 ms, two frames; hybrid 10 ms, three frames, stereo.
    assert_eq!(opus_packet_samples(&[0xF8]), 960);
    assert_eq!(opus_packet_samples(&[(3 << 3) | 1, 0]), 2 * 2880);
    assert_eq!(opus_packet_samples(&[(12 << 3) | 4 | 3, 3]), 3 * 480);
    assert_eq!(opus_packet_channels(&[(12 << 3) | 4 | 3, 3]), 2);
    assert_eq!(opus_packet_samples(&[]), 0);
    let mut units = vec![0u8; 4096];
    units[..5].copy_from_slice(&[3, 0, 1, 2, 3]);
    units[2048..2052].copy_from_slice(&[2, 0, 9, 9]);
    assert_eq!(opus_packets(&units).collect::<Vec<_>>(), [&[1u8, 2, 3][..], &[9, 9]]);
}

#[test]
fn vorbis_header_packets() {
    let mut d = Vec::new();
    for p in [&b"\x01vorbis"[..], b"\x03vorbis", b"\x05vorbis!"] {
        d.extend_from_slice(&(p.len() as u32).to_le_bytes());
        d.extend_from_slice(p);
    }
    let [a, b, c] = vorbis_headers(&d).unwrap();
    assert_eq!((a.len(), b.len(), c.len()), (7, 7, 8));
    assert!(vorbis_headers(&d[..10]).is_err());
}

#[test]
fn encrypted_without_key() {
    let mut data = synthetic();
    data[0] ^= 0xFF;
    assert!(matches!(Awc::parse(data, None), Err(AwcError::NoKey)));
}

#[test]
fn adpcm_block() {
    // Step index 0, predictor 0: nibble 7 adds 11 and raises the step
    // index by 8 (step 16), so nibble 15 then subtracts 30.
    let block = [0u8, 0, 0, 0, 0xF7];
    assert_eq!(decode_adpcm(&block, 2), vec![11, -19]);
}

#[test]
fn codecs_have_names() {
    assert_eq!(Codec::from_byte(0), Codec::Pcm16);
    assert_eq!(Codec::from_byte(4), Codec::Adpcm);
    assert_eq!(Codec::from_byte(8), Codec::Vorbis);
    assert_eq!(Codec::from_byte(11), Codec::Opus);
    assert_eq!(Codec::from_byte(7), Codec::Other(7));
    let names: Vec<String> = [0, 4, 8, 11, 7].iter().map(|&b| Codec::from_byte(b).name()).collect();
    assert_eq!(names, ["PCM", "IMA ADPCM", "Vorbis", "Opus", "codec 7"]);
}

#[test]
fn durations_follow_the_sample_rate() {
    let sound = |samples, sample_rate| Sound {
        id: 0,
        samples,
        sample_rate,
        codec: Codec::Pcm16,
        channel: None,
        headers: None,
        channels: 1,
    };
    assert_eq!(sound(22050, 44100).duration_secs(), 0.5);
    assert_eq!(sound(100, 0).duration_secs(), 0.0);
    let pcm = Pcm { sample_rate: 8000, channels: 2, samples: vec![0; 16000] };
    assert_eq!(pcm.duration_secs(), 1.0);
    assert_eq!(Pcm { sample_rate: 0, channels: 1, samples: vec![0; 4] }.duration_secs(), 0.0);
    assert_eq!(Pcm { sample_rate: 4, channels: 0, samples: vec![0; 4] }.duration_secs(), 1.0);
}

#[test]
fn a_stereo_wav_has_its_fields() {
    let wav = Pcm { sample_rate: 8000, channels: 2, samples: vec![1, -1, 2, -2] }.to_wav();
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 8);
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 2);
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 8000);
    assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32000);
    assert_eq!(u16::from_le_bytes(wav[32..34].try_into().unwrap()), 4);
    assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 8);
    assert_eq!(&wav[44..], pcm_bytes(&[1, -1, 2, -2]));
}

#[test]
fn a_file_too_short_for_a_magic_is_damaged() {
    assert_eq!(message(Awc::parse(vec![1, 2], None).unwrap_err()), "damaged audio container: truncated");
    assert_eq!(message(Awc::parse(Vec::new(), None).unwrap_err()), "damaged audio container: truncated");
    let mut data = pcm_sound(0, pcm_bytes(&[1, 2, 3, 4]));
    data.truncate(10);
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: truncated");
}

#[test]
fn a_file_that_stays_unreadable_after_decrypting_is_not_audio() {
    let mut data = pcm_sound(0, pcm_bytes(&[1, 2, 3, 4]));
    data[0] ^= 0xFF;
    assert!(matches!(Awc::parse(data.clone(), Some(&|_: &mut [u8]| {})), Err(AwcError::NotAwc)));
    assert_eq!(message(AwcError::NotAwc), "not an audio container");
    assert_eq!(message(AwcError::NoKey), "the audio is encrypted and the AWC key is not available");
    assert!(matches!(Awc::parse_rdr2(data), Err(AwcError::NoKey)));
}

#[test]
fn a_file_encrypted_as_a_whole_is_decrypted() {
    let mut data = pcm_sound(0, pcm_bytes(&[5, 6, 7, 8]));
    xor(&mut data);
    let awc = Awc::parse(data, Some(&xor)).unwrap();
    assert!(awc.encrypted);
    assert_eq!(awc.decode_sound(0).unwrap().samples, [5, 6, 7, 8]);
    assert!(!Awc::parse(pcm_sound(0, pcm_bytes(&[1])), None).unwrap().encrypted);
}

#[test]
fn too_many_streams_are_refused() {
    let mut data = pcm_sound(0, pcm_bytes(&[1]));
    data[8..12].copy_from_slice(&((1u32 << 16) + 1).to_le_bytes());
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: too many streams");
}

#[test]
fn a_cut_stream_table_is_damaged() {
    let mut data = pcm_sound(0, pcm_bytes(&[1]));
    data[8..12].copy_from_slice(&10_000u32.to_le_bytes());
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: truncated");
}

#[test]
fn a_chunk_outside_the_file_is_damaged() {
    let mut data = pcm_sound(0, pcm_bytes(&[1, 2, 3, 4]));
    data.truncate(data.len() - 1);
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: chunk outside the file");
}

#[test]
fn chunk_indices_in_front_of_the_streams_are_skipped() {
    let data = pcm_sound(1, pcm_bytes(&[1, 2, 3, 4]));
    let awc = Awc::parse(data, None).unwrap();
    assert_eq!(awc.sounds[0].id, 7);
    assert_eq!(awc.streams[0].1.len(), 2);
    assert_eq!((awc.streams[0].1[0].kind, awc.streams[0].1[0].size), (CHUNK_FORMAT, 24));
}

#[test]
fn chunks_are_found_by_stream_and_kind() {
    let awc = Awc::parse(pcm_sound(0, pcm_bytes(&[1, 2, 3, 4])), None).unwrap();
    assert_eq!(awc.chunk(0, CHUNK_DATA).unwrap().size, 8);
    assert!(awc.chunk(0, CHUNK_PEAK).is_none());
    assert!(awc.chunk(3, CHUNK_DATA).is_none());
}

#[test]
fn encrypted_sound_data_needs_the_key() {
    let mut plain = pcm_bytes(&[10, 20, 30, 40]);
    xor(&mut plain);
    let data = pcm_sound(2, plain);
    assert!(matches!(Awc::parse(data.clone(), None), Err(AwcError::NoKey)));
    let awc = Awc::parse(data.clone(), Some(&xor)).unwrap();
    assert!(!awc.encrypted);
    assert_eq!(awc.decode_sound(0).unwrap().samples, [10, 20, 30, 40]);
    let rdr2 = Awc::parse_rdr2(data).unwrap();
    assert_ne!(rdr2.decode_sound(0).unwrap().samples, [10, 20, 30, 40], "RDR2's flag bit means something else");
}

#[test]
fn rdr2_chunks_make_the_flag_bit_mean_something_else() {
    let streams = [(9, vec![(CHUNK_FORMAT_RDR2, rdr2_format(2, 8000, 0, 1, &[])), (CHUNK_DATA, pcm_bytes(&[3, 4]))])];
    let awc = Awc::parse(build(2, &streams), None).unwrap();
    assert_eq!(awc.decode_sound(0).unwrap().samples, [3, 4]);
}
