use super::support::{build, message, pcm_bytes, pcm_sound, word, xor};
use super::*;

/// One stream of `channels` PCM channels, `blocks` blocks of one 2048-byte unit each.
fn pcm_stream(flags: u16, channels: usize, blocks: &[Vec<Vec<i16>>], skip: u32) -> Vec<u8> {
    let block_size = 2048 + channels * 2048;
    let mut stream_format = Vec::new();
    stream_format.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
    stream_format.extend_from_slice(&(block_size as u32).to_le_bytes());
    stream_format.extend_from_slice(&(channels as u32).to_le_bytes());
    let per_channel = blocks.iter().map(|b| b[0].len() as u32 - skip).sum::<u32>();
    for c in 0..channels {
        let mut entry = [0u8; 16];
        entry[0..4].copy_from_slice(&(0x100 + c as u32).to_le_bytes());
        entry[4..8].copy_from_slice(&per_channel.to_le_bytes());
        entry[10..12].copy_from_slice(&16000u16.to_le_bytes());
        entry[12] = 0;
        stream_format.extend_from_slice(&entry);
    }
    let mut data = Vec::new();
    for block in blocks {
        let mut b = vec![0u8; block_size];
        for (c, samples) in block.iter().enumerate() {
            let o = c * 24;
            b[o + 4..o + 8].copy_from_slice(&1u32.to_le_bytes());
            b[o + 8..o + 12].copy_from_slice(&skip.to_le_bytes());
            b[o + 12..o + 16].copy_from_slice(&(samples.len() as u32).to_le_bytes());
        }
        for (c, samples) in block.iter().enumerate() {
            let at = 2048 + c * 2048;
            b[at..at + samples.len() * 2].copy_from_slice(&pcm_bytes(samples));
        }
        data.extend(b);
    }
    build(flags, &[(1, vec![(CHUNK_STREAM_FORMAT, stream_format), (CHUNK_DATA, data)])])
}

fn ramp(from: i16, n: usize) -> Vec<i16> {
    (0..n as i16).map(|i| from + i).collect()
}

#[test]
fn a_pcm_stream_gives_one_interleaved_signal() {
    let blocks = [vec![ramp(0, 1024), ramp(5000, 1024)], vec![ramp(1024, 1024), ramp(6024, 1024)]];
    let awc = Awc::parse(pcm_stream(4, 2, &blocks, 0), None).unwrap();
    let format = awc.stream_format.as_ref().unwrap();
    assert_eq!((format.block_count, format.block_size, format.channels), (2, 6144, 2));
    assert_eq!(awc.sounds.len(), 2);
    assert_eq!((awc.sounds[1].id, awc.sounds[1].channel, awc.sounds[1].sample_rate), (0x101, Some(1), 16000));
    let pcm = awc.decode_stream().unwrap();
    assert_eq!((pcm.channels, pcm.sample_rate, pcm.samples.len()), (2, 16000, 4096));
    assert_eq!(&pcm.samples[..4], [0, 5000, 1, 5001]);
    assert_eq!(&pcm.samples[2048..2050], [1024, 6024]);
    assert_eq!(awc.decode_sound(1).unwrap().samples, pcm.samples, "any sound of a stream decodes the whole stream");
}

#[test]
fn the_samples_a_block_repeats_are_skipped() {
    let blocks = [vec![ramp(0, 1024)], vec![ramp(1000, 1024)]];
    let awc = Awc::parse(pcm_stream(4, 1, &blocks, 24), None).unwrap();
    let pcm = awc.decode_stream().unwrap();
    assert_eq!(pcm.samples.len(), 2 * 1000);
    assert_eq!(pcm.samples[0], 24);
    assert_eq!(pcm.samples[1000], 1024);
}

#[test]
fn a_stream_without_a_format_chunk_is_damaged() {
    let data = build(4, &[(1, vec![(CHUNK_DATA, vec![0; 16])])]);
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: stream without format");
}

#[test]
fn a_bad_stream_format_is_damaged() {
    for (size, channels) in [(0u32, 1u32), (2048, 65)] {
        let mut f = vec![0u8; 12];
        f[4..8].copy_from_slice(&size.to_le_bytes());
        f[8..12].copy_from_slice(&channels.to_le_bytes());
        let data = build(4, &[(1, vec![(CHUNK_STREAM_FORMAT, f), (CHUNK_DATA, vec![0; 16])])]);
        assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: bad stream format");
    }
}

#[test]
fn a_cut_stream_format_is_damaged() {
    let mut f = vec![0u8; 12];
    f[4..8].copy_from_slice(&2048u32.to_le_bytes());
    f[8..12].copy_from_slice(&1u32.to_le_bytes());
    let data = build(4, &[(1, vec![(CHUNK_STREAM_FORMAT, f), (CHUNK_DATA, vec![0; 16])])]);
    assert_eq!(message(Awc::parse(data, None).unwrap_err()), "damaged audio container: truncated");
}

#[test]
fn encrypted_stream_blocks_need_the_key_and_are_decrypted_block_by_block() {
    let blocks = [vec![ramp(0, 1024)], vec![ramp(2000, 1024)]];
    let plain = pcm_stream(4, 1, &blocks, 0);
    let mut encrypted = Awc::parse(plain.clone(), None).unwrap();
    let data_chunk = encrypted.chunk(0, CHUNK_DATA).unwrap().clone();
    let mut file = plain;
    xor(&mut file[data_chunk.offset..data_chunk.offset + data_chunk.size]);
    file[6..8].copy_from_slice(&(4u16 | 8).to_le_bytes());
    assert!(matches!(Awc::parse(file.clone(), None), Err(AwcError::NoKey)));
    let calls = std::cell::Cell::new(Vec::new());
    let count = |d: &mut [u8]| {
        let mut v = calls.take();
        v.push(d.len());
        calls.set(v);
        xor(d);
    };
    encrypted = Awc::parse(file.clone(), Some(&count)).unwrap();
    assert_eq!(calls.take(), [4096, 4096], "one call per block");
    assert_eq!(encrypted.decode_stream().unwrap().samples[..3], [0, 1, 2]);
    let rdr2 = Awc::parse_rdr2(file.clone()).unwrap();
    assert_eq!(rdr2.data, file, "RDR2 streams are never decrypted");
}

#[test]
fn an_encrypted_stream_without_data_is_damaged() {
    let mut f = vec![0u8; 12];
    f[4..8].copy_from_slice(&2048u32.to_le_bytes());
    let data = build(4 | 8, &[(1, vec![(CHUNK_STREAM_FORMAT, f)])]);
    assert_eq!(message(Awc::parse(data, Some(&xor)).unwrap_err()), "damaged audio container: stream without data");
}

#[test]
fn a_stream_block_with_data_outside_it_is_damaged() {
    let blocks = [vec![ramp(0, 1024)]];
    let mut file = pcm_stream(4, 1, &blocks, 0);
    let awc = Awc::parse(file.clone(), None).unwrap();
    let data = awc.chunk(0, CHUNK_DATA).unwrap().offset;
    file[data + 4..data + 8].copy_from_slice(&2000u32.to_le_bytes());
    let awc = Awc::parse(file, None).unwrap();
    let err = message(awc.decode_stream().unwrap_err());
    assert_eq!(err, "damaged audio container: block data outside the block");
}

#[test]
fn a_stream_with_a_codec_that_cannot_be_decoded_names_the_block() {
    let blocks = [vec![ramp(0, 1024)]];
    let mut file = pcm_stream(4, 1, &blocks, 0);
    let awc = Awc::parse(file.clone(), None).unwrap();
    let format = awc.chunk(0, CHUNK_STREAM_FORMAT).unwrap().offset;
    file[format + 12 + 12] = 9;
    let awc = Awc::parse(file, None).unwrap();
    let err = message(awc.decode_stream().unwrap_err());
    assert!(err.starts_with("damaged audio container: channel 0 block 0 ("), "{err}");
    assert!(err.ends_with("): damaged audio container: unsupported codec 9"), "{err}");
}

#[test]
fn a_container_that_is_no_stream_cannot_give_stream_blocks() {
    let awc = Awc::parse(pcm_sound(0, pcm_bytes(&[1, 2, 3, 4])), None).unwrap();
    assert_eq!(message(awc.stream_channels_with(24).unwrap_err()), "damaged audio container: not a stream");
}

#[test]
fn the_extra_tables_of_gta6_add_up_by_flag() {
    assert_eq!(gta6_tables_len(0, 3), 0);
    assert_eq!(gta6_tables_len(0x20, 3), 16);
    assert_eq!(gta6_tables_len(0x40, 3), 4);
    assert_eq!(gta6_tables_len(0x60, 3), 20);
    assert_eq!(gta6_tables_len(0x01, 3), 0);
}

#[test]
fn a_chunk_table_ends_after_the_chunks_it_counts() {
    // Two stream words: 1 chunk and 3 chunks (the count is in the top 3 bits).
    let mut data = Vec::new();
    data.extend_from_slice(&(1u32 << 29).to_le_bytes());
    data.extend_from_slice(&(3u32 << 29).to_le_bytes());
    assert_eq!(table_end(&data, 0, 2), Some(8 + 4 * 8));
    assert_eq!(table_end(&data, 4, 2), None, "the table is cut off");
    assert_eq!(table_end(&data, 0, 0), Some(0));
}

#[test]
fn a_chunk_table_fits_when_its_chunks_are_inside_the_file() {
    let mut data = Vec::new();
    data.extend_from_slice(&(1u32 << 29).to_le_bytes());
    data.extend_from_slice(&word(CHUNK_DATA, 4, 12).to_le_bytes());
    data.extend_from_slice(&[0; 4]);
    assert!(table_fits(&data, 0, 1));
    let mut outside = data.clone();
    outside.truncate(data.len() - 1);
    assert!(!table_fits(&outside, 0, 1));
    assert!(!table_fits(&data, 0, 9), "more streams than the file has");
}

#[test]
fn only_rdr2_chunks_mark_an_rdr2_container() {
    let chunk = |kind| Chunk { kind, offset: 0, size: 0 };
    assert!(!has_rdr2_chunks(&[(1, vec![chunk(CHUNK_DATA), chunk(CHUNK_FORMAT)])]));
    assert!(has_rdr2_chunks(&[(1, vec![chunk(CHUNK_DATA)]), (2, vec![chunk(CHUNK_FORMAT_RDR2)])]));
    assert!(has_rdr2_chunks(&[(1, vec![chunk(CHUNK_VORBIS_HEADERS)])]));
}

#[test]
fn the_start_of_the_chunk_table_follows_the_flags() {
    let data = pcm_sound(1, pcm_bytes(&[1, 2, 3, 4]));
    assert_eq!(chunk_table_start(&data, 1, 1).unwrap(), (18, false));
    let data = pcm_sound(0, pcm_bytes(&[1, 2, 3, 4]));
    assert_eq!(chunk_table_start(&data, 0, 1).unwrap(), (16, false));
    assert!(chunk_table_start(&[0; 8], 0, 1).is_err());
}

#[test]
fn gta6_tables_are_only_taken_when_they_make_the_header_add_up() {
    let mut data = pcm_sound(0, pcm_bytes(&[1, 2, 3, 4]));
    let (start, gta6) = chunk_table_start(&data, 0x40, 1).unwrap();
    assert_eq!((start, gta6), (16, false), "the header ends where the plain table ends");
    let end = u32::from_le_bytes(data[12..16].try_into().unwrap());
    data[12..16].copy_from_slice(&(end + 4).to_le_bytes());
    assert!(!chunk_table_start(&data, 0x40, 1).unwrap().1, "the tables of GTA VI are not in the file");
}

/// A one-channel Opus stream of one block: its unit of packets, the samples to skip and the stream's sample count.
fn opus_stream(unit: &[u8], skip: u32, samples: u32) -> Vec<u8> {
    let mut format = Vec::new();
    format.extend_from_slice(&1u32.to_le_bytes());
    format.extend_from_slice(&4096u32.to_le_bytes());
    format.extend_from_slice(&1u32.to_le_bytes());
    let mut entry = [0u8; 16];
    entry[4..8].copy_from_slice(&samples.to_le_bytes());
    entry[12] = 11;
    format.extend_from_slice(&entry);
    let mut block = vec![0u8; 4096];
    block[4..8].copy_from_slice(&1u32.to_le_bytes());
    block[8..12].copy_from_slice(&skip.to_le_bytes());
    block[2048..2048 + unit.len()].copy_from_slice(unit);
    build(4, &[(1, vec![(CHUNK_STREAM_FORMAT, format), (CHUNK_DATA, block)])])
}

#[test]
fn a_stereo_opus_stream_is_found_by_its_packets() {
    let frames = 2 * 960 - OPUS_PRE_SKIP as u32;
    let file = opus_stream(&[1, 0, 0xFC, 1, 0, 0xFC], 0, frames * 2);
    let awc = Awc::parse(file, None).unwrap();
    let sound = &awc.sounds[0];
    assert_eq!((sound.codec, sound.channels, sound.samples, sound.sample_rate), (Codec::Opus, 2, frames, OPUS_RATE));
    let pcm = awc.decode_stream().unwrap();
    assert_eq!((pcm.channels, pcm.sample_rate, pcm.samples.len()), (2, OPUS_RATE, frames as usize * 2));
    assert!(pcm.samples.iter().all(|s| *s == 0));
}

#[test]
fn a_mono_opus_stream_keeps_its_sample_count() {
    let frames = 2 * 960 - OPUS_PRE_SKIP as u32;
    let file = opus_stream(&[1, 0, 0xF8, 1, 0, 0xF8], 0, frames);
    let awc = Awc::parse(file, None).unwrap();
    assert_eq!((awc.sounds[0].channels, awc.sounds[0].samples), (1, frames));
    let pcm = awc.decode_stream().unwrap();
    assert_eq!((pcm.channels, pcm.samples.len()), (1, frames as usize));
}

#[test]
fn opus_packets_the_block_repeats_are_left_out() {
    let file = opus_stream(&[1, 0, 0xFC, 1, 0, 0xFC], 960, 2 * (960 - OPUS_PRE_SKIP as u32));
    let awc = Awc::parse(file, None).unwrap();
    let pcm = awc.decode_stream().unwrap();
    assert_eq!(pcm.samples.len(), 2 * (960 - OPUS_PRE_SKIP), "only the second packet is decoded");
}
