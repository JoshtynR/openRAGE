//! The key cache files: layout written by `save`, and what `load` says about damaged files.
//! Only made-up key bytes are used, so `load` never accepts them (the AES fingerprint does not match).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rage_crypto::{Gta4Key, GtaVKeys, KeyCacheError};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-crypto-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const KEYS_LEN: usize = 101 * 272;
const TABLES_LEN: usize = 17 * 16 * 256 * 4;
const BASE: usize = 8 + 32 + 256 + KEYS_LEN + TABLES_LEN;

fn made_up_keys() -> GtaVKeys {
    let keys: Vec<u8> = (0..KEYS_LEN).map(|i| (i % 253) as u8).collect();
    let tables: Vec<u8> = (0..TABLES_LEN).map(|i| (i % 251) as u8).collect();
    let lut: [u8; 256] = std::array::from_fn(|i| 255 - i as u8);
    GtaVKeys::from_parts([0x42; 32], lut, &keys, &tables).unwrap()
}

#[test]
fn save_writes_magic_key_lut_keys_and_tables_in_order() {
    let scratch = Scratch::new();
    let path = scratch.file("keys.bin");
    let keys = made_up_keys();
    keys.save(&path).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len(), BASE);
    assert_eq!(&bytes[..8], b"ORKEYS01");
    assert_eq!(bytes[8..40], [0x42; 32]);
    assert_eq!(bytes[40..44], [255, 254, 253, 252]);
    assert_eq!(bytes[296..300], [0, 1, 2, 3]);
    let tables_start = 296 + KEYS_LEN;
    assert_eq!(bytes[tables_start..tables_start + 4], [0, 1, 2, 3]);
}

#[test]
fn an_awc_key_adds_sixteen_bytes_at_the_end() {
    let scratch = Scratch::new();
    let path = scratch.file("keys.bin");
    let mut keys = made_up_keys();
    keys.awc_key = Some([7; 16]);
    keys.save(&path).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len(), BASE + 16);
    assert_eq!(bytes[BASE..], [7; 16]);
}

#[test]
fn save_creates_missing_parent_folders() {
    let scratch = Scratch::new();
    let path = scratch.file("a").join("b").join("keys.bin");
    made_up_keys().save(&path).unwrap();
    assert!(path.is_file());
}

#[test]
fn save_into_a_path_below_a_file_is_an_io_error() {
    let scratch = Scratch::new();
    let blocker = scratch.file("blocker");
    fs::write(&blocker, b"x").unwrap();
    let err = made_up_keys().save(&blocker.join("keys.bin")).err().unwrap();
    assert!(matches!(err, KeyCacheError::Io { .. }), "{err}");
}

#[cfg(unix)]
#[test]
fn the_cache_is_readable_by_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    let path = scratch.file("keys.bin");
    made_up_keys().save(&path).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_missing_cache_is_an_io_error_naming_the_path() {
    let scratch = Scratch::new();
    let path = scratch.file("missing.bin");
    match GtaVKeys::load(&path) {
        Err(KeyCacheError::Io { path: p, .. }) => assert_eq!(p, path),
        other => panic!("unexpected {:?}", other.err()),
    }
}

#[test]
fn a_saved_cache_with_unknown_key_bytes_is_rejected_as_corrupt() {
    let scratch = Scratch::new();
    let path = scratch.file("keys.bin");
    made_up_keys().save(&path).unwrap();
    match GtaVKeys::load(&path) {
        Err(KeyCacheError::Corrupt(p)) => assert_eq!(p, path),
        other => panic!("unexpected {:?}", other.err()),
    }
}

#[test]
fn caches_of_the_wrong_size_or_magic_are_corrupt() {
    let scratch = Scratch::new();
    let path = scratch.file("keys.bin");
    made_up_keys().save(&path).unwrap();
    let good = fs::read(&path).unwrap();

    let mut cases: Vec<Vec<u8>> = vec![Vec::new(), good[..100].to_vec(), good[..BASE - 1].to_vec()];
    let mut longer = good.clone();
    longer.extend([0u8; 5]);
    cases.push(longer);
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    cases.push(wrong_magic);
    for (i, bytes) in cases.iter().enumerate() {
        fs::write(&path, bytes).unwrap();
        assert!(matches!(GtaVKeys::load(&path), Err(KeyCacheError::Corrupt(_))), "case {i}");
    }
}

#[test]
fn gta4_caches_with_a_bad_size_magic_or_key_are_corrupt() {
    let scratch = Scratch::new();
    let path = scratch.file("gta4.key");
    let mut good = b"ORGTA4K1".to_vec();
    good.extend([1u8; 32]);
    let mut wrong_magic = good.clone();
    wrong_magic[7] = b'2';
    let cases = [Vec::new(), good[..39].to_vec(), [good.clone(), vec![0]].concat(), wrong_magic, good];
    for (i, bytes) in cases.iter().enumerate() {
        fs::write(&path, bytes).unwrap();
        assert!(matches!(Gta4Key::load(&path), Err(KeyCacheError::Corrupt(_))), "case {i}");
    }
}

#[test]
fn a_missing_gta4_cache_is_an_io_error() {
    let scratch = Scratch::new();
    assert!(matches!(Gta4Key::load(&scratch.file("none.key")), Err(KeyCacheError::Io { .. })));
}

#[test]
fn only_the_known_gta4_key_is_accepted() {
    assert!(Gta4Key::new([1; 32]).is_none());
    assert!(Gta4Key::find_in_executable(&[7u8; 10_000]).is_none());
    assert!(Gta4Key::find_in_executable(&[]).is_none());
}
