//! The key store of RDR2 archives, the secrets file and the executable scan, on made-up bytes.
#![cfg(feature = "rdr2")]

mod common;

use common::Scratch;
use rage_rpf::rpf8_exe::{ExeError, tables_from_exe};
use rage_rpf::rpf8_keys::{Candidates, KeyStore, archives_under, parse_secrets};
use rage_tfit2::{CONTEXT_LEN, IV_LEN, KEY_LEN};

fn store() -> KeyStore {
    let mut keys = std::collections::BTreeMap::new();
    keys.insert(3u8, vec![0x33; KEY_LEN]);
    keys.insert(1u8, vec![0x11; KEY_LEN]);
    KeyStore { context: vec![7; CONTEXT_LEN], iv: [9; IV_LEN], keys }
}

#[test]
fn a_key_store_is_written_with_magic_tables_iv_and_keys_in_id_order() {
    let bytes = store().to_bytes();
    assert_eq!(&bytes[..8], b"ORRDR2K1");
    assert_eq!(bytes.len(), 8 + CONTEXT_LEN + IV_LEN + 4 + 2 * (1 + KEY_LEN));
    let after_iv = 8 + CONTEXT_LEN + IV_LEN;
    assert_eq!(bytes[8 + CONTEXT_LEN..after_iv], [9u8; IV_LEN]);
    assert_eq!(u32::from_le_bytes(bytes[after_iv..after_iv + 4].try_into().unwrap()), 2);
    assert_eq!(bytes[after_iv + 4], 1);
    assert_eq!(bytes[after_iv + 4 + 1 + KEY_LEN], 3);
}

#[test]
fn a_key_store_is_read_back_exactly() {
    assert_eq!(KeyStore::from_bytes(&store().to_bytes()), Some(store()));
    let empty = KeyStore { context: vec![0; CONTEXT_LEN], iv: [0; IV_LEN], keys: Default::default() };
    assert_eq!(KeyStore::from_bytes(&empty.to_bytes()), Some(empty));
}

#[test]
fn damaged_key_stores_are_not_read() {
    let good = store().to_bytes();
    assert_eq!(KeyStore::from_bytes(&good[..good.len() - 1]), None, "a cut-off key");
    assert_eq!(KeyStore::from_bytes(&good[..40]), None);
    assert_eq!(KeyStore::from_bytes(b""), None);
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    assert_eq!(KeyStore::from_bytes(&wrong_magic), None);
    let mut more_keys_than_bytes = good.clone();
    let count_at = 8 + CONTEXT_LEN + IV_LEN;
    more_keys_than_bytes[count_at..count_at + 4].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(KeyStore::from_bytes(&more_keys_than_bytes), None);
}

#[test]
fn a_key_store_is_saved_and_loaded_from_a_file() {
    let s = Scratch::new();
    let path = s.path().join("keys").join("rdr2.bin");
    assert!(KeyStore::load(&path).unwrap().is_none(), "no file is not an error");
    store().save(&path).unwrap();
    assert_eq!(KeyStore::load(&path).unwrap(), Some(store()));
    std::fs::write(&path, b"garbage").unwrap();
    assert_eq!(KeyStore::load(&path).unwrap(), None);
}

#[test]
fn loading_a_folder_as_a_key_store_is_an_error() {
    let s = Scratch::new();
    assert!(KeyStore::load(s.path()).is_err());
}

#[test]
fn tables_that_cannot_be_cipher_tables_give_no_keys() {
    assert!(store().to_keys().is_none(), "the pointers inside are out of range");
    let wrong_size = KeyStore { context: vec![0; 10], ..store() };
    assert!(wrong_size.to_keys().is_none());
}

#[test]
fn zeroed_tables_are_accepted_and_keys_of_the_wrong_size_are_left_out() {
    let mut keys = store();
    keys.context = vec![0; CONTEXT_LEN];
    keys.keys.insert(9, vec![1; KEY_LEN - 1]);
    let ready = keys.to_keys().unwrap();
    assert_eq!(ready.iv, [9; IV_LEN]);
    let mut ids: Vec<u8> = ready.keys.keys().copied().collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 3]);
}

#[test]
fn a_secrets_file_is_split_into_blocks_of_a_length_and_data() {
    let mut file = Vec::new();
    for block in [&b"abc"[..], b"", b"defgh"] {
        file.extend((block.len() as u32).to_le_bytes());
        file.extend_from_slice(block);
    }
    assert_eq!(parse_secrets(&file), [b"abc".to_vec(), Vec::new(), b"defgh".to_vec()]);
    assert!(parse_secrets(&[]).is_empty());
    assert!(parse_secrets(&[1, 2]).is_empty());
}

#[test]
fn a_block_that_is_cut_off_ends_the_secrets() {
    let mut file = Vec::new();
    file.extend(2u32.to_le_bytes());
    file.extend_from_slice(b"ok");
    file.extend(100u32.to_le_bytes());
    file.extend_from_slice(b"short");
    assert_eq!(parse_secrets(&file), [b"ok".to_vec()]);
}

#[test]
fn blocks_are_sorted_into_tables_ivs_and_keys_by_their_size() {
    let c = Candidates::from_blocks(vec![
        vec![1; CONTEXT_LEN],
        vec![2; IV_LEN],
        vec![3; KEY_LEN],
        vec![4; 5],
        vec![5; IV_LEN],
        Vec::new(),
    ]);
    assert_eq!((c.contexts.len(), c.ivs.len(), c.keys.len()), (1, 2, 1));
    assert_eq!(c.ivs, [[2; IV_LEN], [5; IV_LEN]]);
    assert_eq!(c.keys[0][0], 3);
}

#[test]
fn archives_are_found_below_a_folder_in_sorted_order() {
    let s = Scratch::new();
    s.write("b/two.RPF", b"x");
    s.write("a/deep/one.rpf", b"x");
    s.write("a/readme.txt", b"x");
    s.write("top.rpf.bak", b"x");
    let found: Vec<String> = archives_under(s.path())
        .iter()
        .map(|p| p.strip_prefix(s.path()).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(found, ["a/deep/one.rpf", "b/two.RPF"]);
    assert!(archives_under(&s.path().join("missing")).is_empty());
}

#[test]
fn an_executable_without_the_cipher_tables_is_not_supported() {
    match tables_from_exe(&[0u8; 4096]) {
        Err(ExeError::Missing(n)) => assert!(n > 0),
        other => panic!("{:?}", other.err()),
    }
    let message = tables_from_exe(&[]).err().unwrap().to_string();
    assert!(message.contains("this game version is not supported yet"), "{message}");
}
