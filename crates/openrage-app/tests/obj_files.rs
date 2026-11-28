//! Reading the material libraries and pictures an OBJ file names.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_app::obj::{MtlMaterial, materials, read_png};

fn sandbox() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "obj-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_material_library_gives_colours_and_texture_paths_next_to_it() {
    let dir = sandbox();
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(
        dir.join("lib/m.mtl"),
        "newmtl Paint\nKd 1 0.5 0\n\nnewmtl Glass\nKd 0.2 0.2 0.2\nmap_Kd -s 1 1 1 tex\\glass.png\nnewmtl Bare\n",
    )
    .unwrap();
    let found = materials("mtllib lib/m.mtl\nv 0 0 0\n", &dir);
    assert_eq!(found.len(), 3);
    assert_eq!(found["Paint"], MtlMaterial { texture: None, colour: Some([1.0, 0.5, 0.0]) });
    assert_eq!(found["Glass"].texture.as_deref(), Some(dir.join("lib").join("tex/glass.png").as_path()));
    assert_eq!(found["Glass"].colour, Some([0.2, 0.2, 0.2]));
    assert_eq!(found["Bare"], MtlMaterial::default());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_colour_with_fewer_than_three_numbers_is_ignored() {
    let dir = sandbox();
    std::fs::write(dir.join("m.mtl"), "newmtl A\nKd 1 0.5\nnewmtl B\nKd 0.1 0.2 0.3 0.4\nnewmtl C\nKd a b c\n")
        .unwrap();
    let found = materials("mtllib m.mtl", &dir);
    assert_eq!(found["A"].colour, None);
    assert_eq!(found["B"].colour, Some([0.1, 0.2, 0.3]));
    assert_eq!(found["C"].colour, None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn several_libraries_are_merged_and_missing_ones_skipped() {
    let dir = sandbox();
    std::fs::write(dir.join("a.mtl"), "newmtl One\nKd 1 1 1\n").unwrap();
    std::fs::write(dir.join("b.mtl"), "newmtl Two\nmap_Kd two.png\n").unwrap();
    let found = materials("mtllib a.mtl\nmtllib missing.mtl\n  mtllib  b.mtl \n", &dir);
    let mut names: Vec<_> = found.keys().cloned().collect();
    names.sort();
    assert_eq!(names, ["One", "Two"]);
    assert_eq!(found["Two"].texture, Some(dir.join("two.png")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_obj_without_a_library_names_no_materials() {
    let dir = sandbox();
    assert!(materials("v 0 0 0\nf 1 2 3\n", &dir).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_png_file_is_read_as_rgba() {
    let dir = sandbox();
    let path = dir.join("p.png");
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 2);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
    std::fs::write(&path, out).unwrap();
    assert_eq!(read_png(&path).unwrap(), (1, 2, vec![1, 2, 3, 255, 4, 5, 6, 255]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_or_damaged_png_names_the_file() {
    let dir = sandbox();
    let missing = read_png(&dir.join("absent.png")).unwrap_err();
    assert!(missing.to_string().starts_with("opening "), "{missing}");
    assert!(missing.to_string().contains("absent.png"));
    let bad = dir.join("bad.png");
    std::fs::write(&bad, b"not a png").unwrap();
    let err = read_png(&bad).unwrap_err();
    assert!(err.to_string().starts_with("reading "), "{err}");
    assert!(err.to_string().contains("bad.png"));
    std::fs::remove_dir_all(&dir).unwrap();
}
