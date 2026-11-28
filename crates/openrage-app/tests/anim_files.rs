//! Loading clip dictionaries from a game folder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_app::anim::load_clips;

fn sandbox() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "anim-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_loose_file_is_no_clip_dictionary_inside_an_archive() {
    let dir = sandbox();
    std::fs::write(dir.join("walk.ycd"), b"loose").unwrap();
    let err = load_clips(&dir, None, "walk.ycd").err().unwrap();
    assert_eq!(err.to_string(), "walk.ycd is not a file inside an archive");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_folder_is_no_clip_dictionary_either() {
    let dir = sandbox();
    std::fs::create_dir_all(dir.join("clips")).unwrap();
    let err = load_clips(&dir, None, "clips").err().unwrap();
    assert_eq!(err.to_string(), "clips is not a file inside an archive");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_is_not_there_is_an_error() {
    let dir = sandbox();
    assert!(load_clips(&dir, None, "absent.rpf/walk.ycd").is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_in_an_archive_that_is_no_clip_dictionary_is_an_error() {
    let dir = sandbox();
    let mut archive = rage_rpf::ArchiveWriter::new();
    archive.add_file("clips/walk.ycd", b"not a resource".to_vec()).unwrap();
    std::fs::write(dir.join("anims.rpf"), archive.build().unwrap()).unwrap();
    let err = load_clips(&dir, None, "anims.rpf/clips/walk.ycd").err().unwrap();
    assert_eq!(err.to_string(), "path not found: clips/walk.ycd is not a resource");
    std::fs::remove_dir_all(&dir).unwrap();
}
