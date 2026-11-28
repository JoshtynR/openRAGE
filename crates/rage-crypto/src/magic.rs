//! Reads CodeWalker's obfuscated key blob (`magic.dat`).
//!
//! The blob is never shipped with OpenRAGE. Users of GTA V Enhanced, whose
//! executable no longer contains the NG keys in plain form, can point OpenRAGE
//! at a copy they obtained themselves. It can only be decoded with the AES key
//! from the user's own game executable.
//!
//! Layout after de-obfuscation: AES-256-ECB encrypted raw-deflate stream which
//! inflates to `ng_keys (101×272) | ng_tables (17×16×256 u32) | hash_lut (256) | awc_key (16)`.

use std::io::Read;

use flate2::read::DeflateDecoder;

use crate::aes_ecb::decrypt_aes;
use crate::dotnet_random::DotNetRandom;

pub const NG_KEYS_LEN: usize = 101 * 272;
pub const NG_TABLES_LEN: usize = 17 * 16 * 256 * 4;
pub const LUT_LEN: usize = 256;
pub const AWC_LEN: usize = 16;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MagicError {
    #[error("key blob could not be decoded with this AES key (wrong file or wrong game version)")]
    Inflate(#[source] std::io::Error),
    #[error("key blob decoded to {0} bytes, expected at least {1}")]
    TooShort(usize, usize),
}

/// Decoded contents of a CodeWalker key blob.
pub struct MagicContents {
    pub ng_keys: Vec<u8>,
    pub ng_tables: Vec<u8>,
    pub hash_lut: [u8; 256],
    pub awc_key: [u8; 16],
}

pub fn decode_codewalker_magic(blob: &[u8], aes_key: &[u8; 32]) -> Result<MagicContents, MagicError> {
    let mut rng = DotNetRandom::new(jenkins_bytes(aes_key) as i32);
    let mut streams = vec![vec![0u8; blob.len()]; 4];
    for s in &mut streams {
        rng.next_bytes(s);
    }
    let mut data: Vec<u8> = blob
        .iter()
        .enumerate()
        .map(|(i, &m)| {
            m.wrapping_sub(streams[0][i])
                .wrapping_sub(streams[1][i])
                .wrapping_sub(streams[2][i])
                .wrapping_sub(streams[3][i])
        })
        .collect();
    decrypt_aes(&mut data, aes_key);

    let mut out = Vec::new();
    DeflateDecoder::new(&data[..]).read_to_end(&mut out).map_err(MagicError::Inflate)?;

    let need = NG_KEYS_LEN + NG_TABLES_LEN + LUT_LEN + AWC_LEN;
    if out.len() < need {
        return Err(MagicError::TooShort(out.len(), need));
    }
    let (ng_keys, rest) = out.split_at(NG_KEYS_LEN);
    let (ng_tables, rest) = rest.split_at(NG_TABLES_LEN);
    let (lut, rest) = rest.split_at(LUT_LEN);
    Ok(MagicContents {
        ng_keys: ng_keys.to_vec(),
        ng_tables: ng_tables.to_vec(),
        hash_lut: lut.try_into().expect("lut length"),
        awc_key: rest[..AWC_LEN].try_into().expect("awc length"),
    })
}

/// Jenkins one-at-a-time hash (the same as `rage_core::hash::jenkins_bytes`,
/// kept here so this crate has no dependency on `rage-core`): seeds the
/// generator that unscrambles the key blob.
fn jenkins_bytes(data: &[u8]) -> u32 {
    let mut h: u32 = 0;
    for &b in data {
        h = h.wrapping_add(b as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    use super::*;
    use crate::aes_ecb::encrypt_aes;

    const KEY: [u8; 32] = [0x5A; 32];

    fn scramble(plain: &[u8], aes_key: &[u8; 32]) -> Vec<u8> {
        let mut data = plain.to_vec();
        encrypt_aes(&mut data, aes_key);
        let mut rng = DotNetRandom::new(jenkins_bytes(aes_key) as i32);
        let mut streams = vec![vec![0u8; data.len()]; 4];
        for s in &mut streams {
            rng.next_bytes(s);
        }
        data.iter()
            .enumerate()
            .map(|(i, &b)| {
                b.wrapping_add(streams[0][i])
                    .wrapping_add(streams[1][i])
                    .wrapping_add(streams[2][i])
                    .wrapping_add(streams[3][i])
            })
            .collect()
    }

    fn deflate(raw: &[u8]) -> Vec<u8> {
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(raw).unwrap();
        let mut out = enc.finish().unwrap();
        while out.len() % 16 != 0 {
            out.push(0);
        }
        out
    }

    fn contents(extra: usize) -> Vec<u8> {
        let mut raw = vec![1u8; NG_KEYS_LEN];
        raw.extend(vec![2u8; NG_TABLES_LEN]);
        raw.extend((0..=255u8).collect::<Vec<_>>());
        raw.extend((0..16u8).map(|i| 0xA0 + i));
        raw.extend(vec![9u8; extra]);
        raw
    }

    #[test]
    fn a_blob_is_decoded_into_its_four_parts() {
        let blob = scramble(&deflate(&contents(0)), &KEY);
        let magic = decode_codewalker_magic(&blob, &KEY).unwrap();
        assert_eq!(magic.ng_keys, vec![1u8; NG_KEYS_LEN]);
        assert_eq!(magic.ng_tables, vec![2u8; NG_TABLES_LEN]);
        assert_eq!(magic.hash_lut.to_vec(), (0..=255u8).collect::<Vec<_>>());
        assert_eq!(magic.awc_key.to_vec(), (0..16u8).map(|i| 0xA0 + i).collect::<Vec<_>>());
    }

    #[test]
    fn bytes_after_the_key_material_are_ignored() {
        let blob = scramble(&deflate(&contents(100)), &KEY);
        let magic = decode_codewalker_magic(&blob, &KEY).unwrap();
        assert_eq!(magic.awc_key[0], 0xA0);
    }

    #[test]
    fn a_stream_that_inflates_to_too_little_is_too_short() {
        let mut raw = contents(0);
        raw.truncate(NG_KEYS_LEN + 10);
        let blob = scramble(&deflate(&raw), &KEY);
        let need = NG_KEYS_LEN + NG_TABLES_LEN + LUT_LEN + AWC_LEN;
        match decode_codewalker_magic(&blob, &KEY) {
            Err(MagicError::TooShort(got, wanted)) => {
                assert_eq!(got, NG_KEYS_LEN + 10);
                assert_eq!(wanted, need);
            }
            other => panic!("unexpected {:?}", other.err()),
        }
    }

    #[test]
    fn a_stream_with_an_invalid_block_type_is_an_inflate_error() {
        let blob = scramble(&[0x07u8; 32], &KEY);
        assert!(matches!(decode_codewalker_magic(&blob, &KEY), Err(MagicError::Inflate(_))));
    }

    #[test]
    fn the_wrong_aes_key_does_not_decode() {
        let blob = scramble(&deflate(&contents(0)), &KEY);
        assert!(decode_codewalker_magic(&blob, &[0x11; 32]).is_err());
    }

    #[test]
    fn an_empty_blob_is_an_inflate_error() {
        assert!(matches!(decode_codewalker_magic(&[], &KEY), Err(MagicError::Inflate(_))));
    }

    #[test]
    fn the_error_messages_name_the_problem() {
        assert!(MagicError::TooShort(3, 9).to_string().contains("3 bytes, expected at least 9"));
        let inflate = MagicError::Inflate(std::io::Error::other("x"));
        assert!(inflate.to_string().contains("wrong file or wrong game version"));
    }

    #[test]
    fn jenkins_hashes_match_reference_values() {
        assert_eq!(jenkins_bytes(b""), 0);
        assert_eq!(jenkins_bytes(b"a"), 0xca2e_9442);
        assert_eq!(jenkins_bytes(b"The quick brown fox jumps over the lazy dog"), 0x519e_91f5);
    }
}
