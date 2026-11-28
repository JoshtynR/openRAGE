//! Reading DDS files as textures for a dictionary.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_app::textures::texture_from_dds;
use rage_formats::texture::{Dimension, Format, Texture};

fn sandbox() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "textures-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn texture() -> Texture {
    let t = Texture {
        name: "original".into(),
        width: 4,
        height: 4,
        depth: 1,
        levels: 1,
        format: Format::B8G8R8A8_UNORM,
        dimension: Dimension::Texture2D,
        usage: 0,
        data: Vec::new(),
    };
    let size = t.expected_size().unwrap();
    Texture { data: (0..size).map(|i| i as u8).collect(), ..t }
}

#[test]
fn a_dds_file_becomes_a_texture_of_the_given_name() {
    let dir = sandbox();
    let original = texture();
    let path = dir.join("pic.dds");
    std::fs::write(&path, rage_formats::dds::to_dds(&original)).unwrap();
    let read = texture_from_dds("renamed", &path).unwrap();
    assert_eq!(read.name, "renamed");
    assert_eq!((read.width, read.height, read.levels, read.format), (4, 4, 1, Format::B8G8R8A8_UNORM));
    assert_eq!(read.data, original.data);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_file_is_an_error_naming_the_path() {
    let dir = sandbox();
    let err = texture_from_dds("x", &dir.join("absent.dds")).unwrap_err();
    assert!(err.to_string().starts_with("reading "), "{err}");
    assert!(err.to_string().contains("absent.dds"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_is_no_dds_is_an_error_naming_the_path() {
    let dir = sandbox();
    let path = dir.join("fake.dds");
    std::fs::write(&path, b"this is not a picture").unwrap();
    let err = texture_from_dds("x", &path).unwrap_err();
    assert!(err.to_string().contains("fake.dds"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}
