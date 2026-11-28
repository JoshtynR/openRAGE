use super::*;

pub(super) fn word(kind: u8, size: usize, offset: usize) -> u64 {
    ((kind as u64) << 56) | ((size as u64) << 28) | offset as u64
}

pub(super) type Chunks = Vec<(u8, Vec<u8>)>;

/// A container with the given streams (id, chunks with payloads); chunk payloads follow the tables.
pub(super) fn build(flags: u16, streams: &[(u32, Chunks)]) -> Vec<u8> {
    let count = streams.len();
    let chunk_total: usize = streams.iter().map(|(_, c)| c.len()).sum();
    let head = 16 + if flags & 1 != 0 { 2 * count } else { 0 } + count * 4 + chunk_total * 8;
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&(count as u32).to_le_bytes());
    out.extend_from_slice(&(head as u32).to_le_bytes());
    if flags & 1 != 0 {
        out.extend(vec![0u8; 2 * count]);
    }
    for (id, chunks) in streams {
        out.extend_from_slice(&(id | (chunks.len() as u32) << 29).to_le_bytes());
    }
    let mut at = head;
    for (_, chunks) in streams {
        for (kind, payload) in chunks {
            out.extend_from_slice(&word(*kind, payload.len(), at).to_le_bytes());
            at += payload.len();
        }
    }
    for (_, chunks) in streams {
        for (_, payload) in chunks {
            out.extend_from_slice(payload);
        }
    }
    out
}

pub(super) fn format_chunk(samples: u32, rate: u16, codec: u8) -> Vec<u8> {
    let mut f = vec![0u8; 24];
    f[0..4].copy_from_slice(&samples.to_le_bytes());
    f[8..10].copy_from_slice(&rate.to_le_bytes());
    f[19] = codec;
    f
}

pub(super) fn rdr2_format(samples: u32, rate: u16, codec: u8, channels: u8, headers: &[u8]) -> Vec<u8> {
    let mut f = vec![0u8; 32];
    f[0..4].copy_from_slice(&samples.to_le_bytes());
    f[8..10].copy_from_slice(&rate.to_le_bytes());
    f[28] = codec;
    f[29] = channels;
    f[30..32].copy_from_slice(&(headers.len() as u16).to_le_bytes());
    f.extend_from_slice(headers);
    f
}

pub(super) fn pcm_bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

pub(super) fn pcm_sound(flags: u16, data: Vec<u8>) -> Vec<u8> {
    build(flags, &[(7, vec![(CHUNK_FORMAT, format_chunk(4, 8000, 0)), (CHUNK_DATA, data)])])
}

pub(super) fn xor(d: &mut [u8]) {
    d.iter_mut().for_each(|b| *b ^= 0xFF);
}

pub(super) fn message(e: AwcError) -> String {
    e.to_string()
}
