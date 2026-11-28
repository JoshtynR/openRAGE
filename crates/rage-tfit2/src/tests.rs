// SPDX-License-Identifier: AGPL-3.0-only
//
// Tests with random tables (no game data). The expected bytes come from a
// separate Python implementation written from the reference cipher.

use super::*;

struct XorShift(u64);

impl XorShift {
    fn fill(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n + 8);
        while out.len() < n {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            out.extend(self.0.to_le_bytes());
        }
        out.truncate(n);
        out
    }
}

fn random_context() -> Context {
    let mut b = XorShift(0x1234_5678_90AB_CDEF).fill(CONTEXT_LEN);
    for r in 0..17 {
        for k in 0..16 {
            let at = 32768 + r * ROUND_LEN + 32768 + k * BLOCK_LEN + 128;
            let x = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) & 0xFFF;
            b[at..at + 4].copy_from_slice(&x.to_le_bytes());
        }
    }
    Context::from_bytes(&b).unwrap()
}

#[test]
fn layout_sizes() {
    assert_eq!(CONTEXT_LEN, 631_952);
    assert_eq!(KEY_LEN, 288);
    // Random bytes are rejected instead of indexing past the lookup tables.
    assert!(Context::from_bytes(&XorShift(7).fill(CONTEXT_LEN)).is_none());
}

#[test]
fn cbc_matches_the_reference() {
    let ctx = random_context();
    let key = Key::from_bytes(&XorShift(0xCAFE_BABE_DEAD_BEEF).fill(KEY_LEN)).unwrap();
    let iv: [u8; 16] = XorShift(0x0F1E_2D3C_4B5A_6978).fill(16).try_into().unwrap();
    let mut data = XorShift(0x1122_3344_5566_7788).fill(64);
    Cbc::new(&ctx, &key, iv).decrypt(&mut data);
    let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        "9b207739e99cbcc6fb960dd347a5a84a8e29c2f7ca2672f0f473c101b1f57c04\
         4e138e6c41417dd7fe7e9ef602e33c4f7dea162fe6233cf711ac17284649d70e"
    );

    // The chain carries over between calls, as for a file's strided ranges.
    let mut split = XorShift(0x1122_3344_5566_7788).fill(64);
    let mut cbc = Cbc::new(&ctx, &key, iv);
    let (a, b) = split.split_at_mut(32);
    cbc.decrypt(a);
    cbc.decrypt(b);
    assert_eq!(split, data);
}

#[test]
fn strided_layout() {
    // Config 0: only the last 0x400 bytes.
    assert_eq!(strided_ranges(0, 0x3000, 0x1000, 0), vec![(0x2C00, 0x3000)]);
    // Small files: the head covers everything.
    assert_eq!(strided_ranges(1, 0x300, 0x1000, 0), vec![(0, 0x300)]);
    // Head 0x1000, blocks of 0x800 every 0x10000, then the tail.
    assert_eq!(
        strided_ranges(1 | 1 << 2, 0x25000, 0x1000, 0),
        vec![(0, 0x1000), (0x10000, 0x10800), (0x20000, 0x20800), (0x24C00, 0x25000)]
    );
    // Without a head, the first block starts at 0.
    assert_eq!(strided_ranges(1 << 2, 0x12000, 0x1000, 0), vec![(0, 0x800), (0x10000, 0x10800), (0x11C00, 0x12000)]);
    // Stride equal to the chunk size with the tail in the second chunk: the
    // rest is encrypted from that chunk's start, which a resource's 16-byte
    // header moves 16 bytes earlier (RDR2 level resources, config 0xE9).
    assert_eq!(strided_ranges(0xE9, 0x801D0, 0x80000, 0), vec![(0, 0x1000), (0x80000, 0x801D0)]);
    assert_eq!(strided_ranges(0xE9, 0x801D0, 0x80000, 16), vec![(0, 0x1000), (0x7FFF0, 0x801D0)]);
    assert_eq!(chunk_size(true, true, 5), 0x80000);
    assert_eq!(chunk_size(false, false, 5), 0x1000);
}

fn random_key(seed: u64) -> Key {
    Key::from_bytes(&XorShift(seed).fill(KEY_LEN)).unwrap()
}

#[test]
fn a_context_of_the_wrong_length_is_rejected() {
    assert!(Context::from_bytes(&[]).is_none());
    assert!(Context::from_bytes(&vec![0u8; CONTEXT_LEN - 1]).is_none());
    assert!(Context::from_bytes(&vec![0u8; CONTEXT_LEN + 1]).is_none());
}

#[test]
fn a_context_of_zeros_is_accepted() {
    assert!(Context::from_bytes(&vec![0u8; CONTEXT_LEN]).is_some());
}

#[test]
fn a_key_of_the_wrong_length_is_rejected() {
    assert!(Key::from_bytes(&[0u8; KEY_LEN - 1]).is_none());
    assert!(Key::from_bytes(&[0u8; KEY_LEN + 1]).is_none());
    assert!(Key::from_bytes(&[]).is_none());
}

#[test]
fn a_key_skips_the_first_stored_pair() {
    let mut bytes = vec![0u8; KEY_LEN];
    bytes[..16].fill(0xFF);
    bytes[16..24].copy_from_slice(&1u64.to_le_bytes());
    bytes[24..32].copy_from_slice(&2u64.to_le_bytes());
    bytes[KEY_LEN - 16..KEY_LEN - 8].copy_from_slice(&3u64.to_le_bytes());
    bytes[KEY_LEN - 8..].copy_from_slice(&4u64.to_le_bytes());
    let key = Key::from_bytes(&bytes).unwrap();
    assert_eq!(key.rounds[0], [1, 2]);
    assert_eq!(key.rounds[16], [3, 4]);
    assert_eq!(key, Key::from_bytes(&bytes).unwrap());
}

#[test]
fn a_cbc_block_is_the_block_cipher_output_xored_with_the_iv() {
    let ctx = random_context();
    let key = random_key(11);
    let iv = [0x5Au8; 16];
    let cipher: [u8; 16] = XorShift(12).fill(16).try_into().unwrap();
    let mut plain_block = cipher;
    decrypt_block(&ctx, &key, &mut plain_block);
    let mut data = cipher;
    Cbc::new(&ctx, &key, iv).decrypt(&mut data);
    let expected: Vec<u8> = plain_block.iter().zip(iv).map(|(a, b)| a ^ b).collect();
    assert_eq!(data.to_vec(), expected);
}

#[test]
fn the_cbc_chain_uses_the_previous_ciphertext_block() {
    let ctx = random_context();
    let key = random_key(21);
    let cipher = XorShift(22).fill(32);
    let mut data = cipher.clone();
    Cbc::new(&ctx, &key, [0; 16]).decrypt(&mut data);
    let mut second: [u8; 16] = cipher[16..].try_into().unwrap();
    decrypt_block(&ctx, &key, &mut second);
    let expected: Vec<u8> = second.iter().zip(&cipher[..16]).map(|(a, b)| a ^ b).collect();
    assert_eq!(data[16..], expected[..]);
}

#[test]
fn a_cbc_tail_shorter_than_a_block_stays_as_it_is() {
    let ctx = random_context();
    let key = random_key(31);
    let mut data = XorShift(32).fill(21);
    let tail = data[16..].to_vec();
    Cbc::new(&ctx, &key, [1; 16]).decrypt(&mut data);
    assert_eq!(data[16..], tail[..]);
    let mut short = [9u8; 15];
    Cbc::new(&ctx, &key, [1; 16]).decrypt(&mut short);
    assert_eq!(short, [9u8; 15]);
}

#[test]
fn decrypting_a_file_touches_only_the_strided_ranges() {
    let ctx = random_context();
    let key = random_key(41);
    let original = XorShift(42).fill(0x2000);
    let mut data = original.clone();
    decrypt_file(&ctx, &key, [3; 16], 0, 0x1000, 0, &mut data);
    assert_eq!(data[..0x1C00], original[..0x1C00]);
    assert_ne!(data[0x1C00..], original[0x1C00..]);

    let mut expected = original[0x1C00..].to_vec();
    Cbc::new(&ctx, &key, [3; 16]).decrypt(&mut expected);
    assert_eq!(data[0x1C00..], expected[..]);
}

#[test]
fn one_chain_runs_through_all_ranges_of_a_file() {
    let ctx = random_context();
    let key = random_key(51);
    let original = XorShift(52).fill(0x25000);
    let mut data = original.clone();
    let config = 1 | 1 << 2;
    decrypt_file(&ctx, &key, [4; 16], config, 0x1000, 0, &mut data);

    let ranges = strided_ranges(config, original.len() as u64, 0x1000, 0);
    let mut cbc = Cbc::new(&ctx, &key, [4; 16]);
    let mut expected = original.clone();
    for (s, e) in ranges {
        cbc.decrypt(&mut expected[s as usize..e as usize]);
    }
    assert_eq!(data, expected);
    assert_eq!(data[0x1000..0x10000], original[0x1000..0x10000]);
}

#[test]
fn a_file_smaller_than_the_tail_has_no_encrypted_range_without_a_head() {
    assert!(strided_ranges(0, 0x400, 0x1000, 0).is_empty());
    assert!(strided_ranges(0, 0, 0x1000, 0).is_empty());
    assert_eq!(strided_ranges(0, 0x401, 0x1000, 0), vec![(1, 0x401)]);
}

#[test]
fn head_sizes_follow_the_low_config_bits() {
    let big = 0x100_0000;
    assert_eq!(strided_ranges(1, big, 0x1000, 0)[0], (0, 0x1000));
    assert_eq!(strided_ranges(2, big, 0x1000, 0)[0], (0, 0x4000));
    assert_eq!(strided_ranges(3, big, 0x1000, 0)[0], (0, 0x10000));
}

#[test]
fn block_length_and_stride_follow_the_upper_config_bits() {
    // length_config 2 -> 0x1000-byte blocks, stride_config 1 -> every 0x20000 bytes.
    let ranges = strided_ranges(2 << 2 | 1 << 5, 0x45000, 0x1000, 0);
    assert_eq!(ranges, vec![(0, 0x1000), (0x20000, 0x21000), (0x40000, 0x41000), (0x44C00, 0x45000)]);
}

#[test]
fn chunk_sizes_depend_on_resource_and_compression() {
    assert_eq!(chunk_size(true, true, 99), 0x80000);
    assert_eq!(chunk_size(true, false, 99), 99);
    assert_eq!(chunk_size(false, true, 99), 0x2000);
    assert_eq!(chunk_size(false, false, 99), 0x1000);
}

#[test]
fn splat_spreads_the_bytes_in_reverse_order() {
    let s = splat(&[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(s[0], 0x0808_0808_0808_0808);
    assert_eq!(s[7], 0x0101_0101_0101_0101);
}

#[test]
fn parity_is_gathered_into_the_low_byte() {
    let low = |v: u64| parity_byte(v) & 0xFF;
    assert_eq!(low(0), 0);
    assert_eq!(low(0x0000_0000_0000_0001), 1);
    assert_eq!(low(0x0000_0000_0000_0003), 0);
    assert_eq!(low(0x0100_0000_0000_0000), 0x80);
    for k in 0..8 {
        assert_eq!(low(1u64 << (8 * k)), 1 << k, "byte {k}");
    }
    assert_eq!(low(u64::MAX), 0);
}
