use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use rage_core::io::{read_exact_at, u24_le, u32_le};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-core-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_positional_read_returns_the_bytes_at_that_offset() {
    let scratch = Scratch::new("read");
    let path = scratch.0.join("data.bin");
    fs::write(&path, (0..100u8).collect::<Vec<_>>()).unwrap();
    let file = fs::File::open(&path).unwrap();
    let mut buf = [0u8; 4];
    read_exact_at(&file, &mut buf, 10).unwrap();
    assert_eq!(buf, [10, 11, 12, 13]);
    read_exact_at(&file, &mut buf, 96).unwrap();
    assert_eq!(buf, [96, 97, 98, 99]);
    read_exact_at(&file, &mut buf, 0).unwrap();
    assert_eq!(buf, [0, 1, 2, 3]);
}

#[test]
fn a_read_past_the_end_is_an_unexpected_eof() {
    let scratch = Scratch::new("eof");
    let path = scratch.0.join("data.bin");
    fs::write(&path, [1u8; 10]).unwrap();
    let file = fs::File::open(&path).unwrap();
    let mut buf = [0u8; 4];
    let err = read_exact_at(&file, &mut buf, 8).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
    let err = read_exact_at(&file, &mut buf, 1000).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

#[test]
fn an_empty_buffer_reads_nothing() {
    let scratch = Scratch::new("empty");
    let path = scratch.0.join("data.bin");
    fs::write(&path, [1u8; 2]).unwrap();
    let file = fs::File::open(&path).unwrap();
    read_exact_at(&file, &mut [], 0).unwrap();
}

#[test]
fn little_endian_helpers_read_at_a_position() {
    let d = [0u8, 0x78, 0x56, 0x34, 0x12, 0xFF];
    assert_eq!(u32_le(&d, 1), 0x1234_5678);
    assert_eq!(u24_le(&d, 1), 0x34_5678);
    assert_eq!(u24_le(&d, 3), 0xFF_1234);
}

#[test]
#[should_panic]
fn the_unchecked_helpers_panic_out_of_range() {
    u32_le(&[1, 2, 3], 0);
}
