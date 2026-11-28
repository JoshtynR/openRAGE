//! AES-256-ECB as used by RAGE: no padding, a trailing partial block stays plain.

use aes::Aes256;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};

/// Decrypts `data` in place. Bytes beyond the last full 16-byte block are untouched.
pub fn decrypt_aes(data: &mut [u8], key: &[u8; 32]) {
    let cipher = Aes256::new(GenericArray::from_slice(key));
    for block in data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
    }
}

/// Encrypts `data` in place. Bytes beyond the last full 16-byte block are untouched.
pub fn encrypt_aes(data: &mut [u8], key: &[u8; 32]) {
    let cipher = Aes256::new(GenericArray::from_slice(key));
    for block in data.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_keeps_partial_tail_plain() {
        let key = [7u8; 32];
        let original: Vec<u8> = (0..37u8).collect();
        let mut data = original.clone();
        encrypt_aes(&mut data, &key);
        assert_ne!(data[..32], original[..32]);
        assert_eq!(data[32..], original[32..]);
        decrypt_aes(&mut data, &key);
        assert_eq!(data, original);
    }

    #[test]
    fn fips_197_vector_for_aes_256() {
        let key: [u8; 32] = std::array::from_fn(|i| i as u8);
        let mut block: [u8; 16] = std::array::from_fn(|i| (i as u8) * 0x11);
        encrypt_aes(&mut block, &key);
        assert_eq!(
            block,
            [0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49, 0x60, 0x89]
        );
        decrypt_aes(&mut block, &key);
        assert_eq!(block[..4], [0x00, 0x11, 0x22, 0x33]);
    }

    #[test]
    fn identical_blocks_encrypt_identically_in_ecb() {
        let mut data = [1u8; 32];
        encrypt_aes(&mut data, &[9; 32]);
        assert_eq!(data[..16], data[16..]);
    }

    #[test]
    fn data_shorter_than_a_block_is_untouched() {
        let mut data = [3u8; 15];
        encrypt_aes(&mut data, &[1; 32]);
        decrypt_aes(&mut data, &[1; 32]);
        assert_eq!(data, [3u8; 15]);
    }

    #[test]
    fn the_wrong_key_does_not_decrypt() {
        let original = [8u8; 16];
        let mut data = original;
        encrypt_aes(&mut data, &[1; 32]);
        decrypt_aes(&mut data, &[2; 32]);
        assert_ne!(data, original);
    }
}
