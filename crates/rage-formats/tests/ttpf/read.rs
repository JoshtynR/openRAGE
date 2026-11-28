use std::io::Write;

use rage_formats::texture::{Dimension, Format};
use rage_formats::ttpf::{Pool, TtpfError};

use super::builder::{Pool as Spec, Record, Scratch, tile_offset};

const RGBA8: u32 = 28;

fn open(spec: &Spec) -> (Scratch, Pool) {
    let dir = Scratch::new();
    let pool = Pool::open(&dir.write("p.ttpf", &spec.build())).unwrap();
    (dir, pool)
}

fn error_of<T>(r: Result<T, TtpfError>) -> String {
    match r {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

/// One page of stored data in which element (x, y) of the level at (`dx`, `dy`) of the shared tile holds `fill(x, y)`.
fn paint(page: &mut [u8], size: usize, at: (usize, usize), fill: impl Fn(usize, usize) -> [u8; 4]) {
    for y in 0..size {
        for x in 0..size {
            let o = tile_offset(x + at.0, y + at.1);
            page[o..o + 4].copy_from_slice(&fill(x, y));
        }
    }
}

fn pixel(data: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let at = (y * width + x) * 4;
    data[at..at + 4].try_into().unwrap()
}

#[test]
fn a_single_pixel_texture_is_read() {
    let mut page = vec![0u8; 4096];
    page[..4].copy_from_slice(&[9, 8, 7, 6]);
    let (_dir, pool) = open(&Spec::stored(1, page, vec![Record::plain(1, 1, 1, RGBA8, 1)]));
    let t = pool.texture(0, None).unwrap();
    assert_eq!((t.name.as_str(), t.width, t.height, t.depth, t.levels), ("000000", 1, 1, 1, 1));
    assert_eq!((t.format, t.dimension, t.usage), (Format::R8G8B8A8_UNORM, Dimension::Texture2D, 0));
    assert_eq!(t.data, [9, 8, 7, 6]);
}

#[test]
fn a_four_by_four_texture_is_untiled_into_rows() {
    let mut page = vec![0u8; 4096];
    paint(&mut page, 4, (0, 0), |x, y| [x as u8, y as u8, 7, 255]);
    let (_dir, pool) = open(&Spec::stored(1, page, vec![Record::plain(4, 4, 1, RGBA8, 1)]));
    let t = pool.texture(0, None).unwrap();
    assert_eq!(t.data.len(), 64);
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(pixel(&t.data, 4, x, y), [x as u8, y as u8, 7, 255]);
        }
    }
}

#[test]
fn textures_further_into_the_pool_are_found_by_their_page() {
    let mut bytes = vec![0u8; 8192];
    bytes[..4].copy_from_slice(&[1, 1, 1, 1]);
    bytes[4096..4100].copy_from_slice(&[2, 2, 2, 2]);
    let records = vec![Record::plain(1, 1, 1, RGBA8, 1), Record::plain(1, 1, 1, RGBA8, 2)];
    let (_dir, pool) = open(&Spec::stored(2, bytes, records));
    assert_eq!(pool.texture(0, None).unwrap().data, [1, 1, 1, 1]);
    let second = pool.texture(1, None).unwrap();
    assert_eq!((second.name.as_str(), second.data.as_slice()), ("000001", &[2, 2, 2, 2][..]));
}

/// A 16×16 texture with three levels in one shared tile: 16×16 at (16, 0), 8×8 at (8, 16), 4×4 at (0, 24).
fn mipped() -> (Scratch, Pool) {
    let mut page = vec![0u8; 4096];
    paint(&mut page, 16, (16, 0), |x, y| [x as u8, y as u8, 0xA0, 255]);
    paint(&mut page, 8, (8, 16), |x, y| [x as u8, y as u8, 0xB1, 255]);
    paint(&mut page, 4, (0, 24), |x, y| [x as u8, y as u8, 0xC2, 255]);
    open(&Spec::stored(1, page, vec![Record::plain(16, 16, 3, RGBA8, 1)]))
}

#[test]
fn the_largest_level_is_read_by_default() {
    let (_dir, pool) = mipped();
    let t = pool.texture(0, None).unwrap();
    assert_eq!((t.width, t.height, t.levels, t.data.len()), (16, 16, 1, 1024));
    assert_eq!(pixel(&t.data, 16, 5, 9), [5, 9, 0xA0, 255]);
    assert_eq!(pixel(&t.data, 16, 15, 15), [15, 15, 0xA0, 255]);
}

#[test]
fn a_size_limit_picks_the_largest_level_that_fits() {
    let (_dir, pool) = mipped();
    let t = pool.texture(0, Some(8)).unwrap();
    assert_eq!((t.width, t.height, t.levels), (8, 8, 1));
    assert_eq!(pixel(&t.data, 8, 3, 6), [3, 6, 0xB1, 255]);
    let t = pool.texture(0, Some(4)).unwrap();
    assert_eq!((t.width, t.height), (4, 4));
    assert_eq!(pixel(&t.data, 4, 1, 2), [1, 2, 0xC2, 255]);
}

#[test]
fn a_limit_below_every_level_gives_the_smallest() {
    let (_dir, pool) = mipped();
    let t = pool.texture(0, Some(2)).unwrap();
    assert_eq!((t.width, t.height), (4, 4));
}

#[test]
fn the_smaller_levels_follow_when_asked_for() {
    let (_dir, pool) = mipped();
    let t = pool.texture_with_mips(0, None).unwrap();
    assert_eq!((t.width, t.levels, t.data.len()), (16, 3, 1024 + 256 + 64));
    assert_eq!(t.expected_size(), Some(t.data.len()));
    assert_eq!(pixel(&t.data[1024..], 8, 7, 7), [7, 7, 0xB1, 255]);
    assert_eq!(pixel(&t.data[1280..], 4, 3, 0), [3, 0, 0xC2, 255]);
    let t = pool.texture_with_mips(0, Some(8)).unwrap();
    assert_eq!((t.width, t.levels, t.data.len()), (8, 2, 256 + 64));
}

#[test]
fn a_texture_with_one_level_has_no_smaller_ones() {
    let mut page = vec![0u8; 4096];
    paint(&mut page, 4, (0, 0), |x, y| [x as u8, y as u8, 1, 1]);
    let (_dir, pool) = open(&Spec::stored(1, page, vec![Record::plain(4, 4, 1, RGBA8, 1)]));
    assert_eq!(pool.texture_with_mips(0, None).unwrap().levels, 1);
}

#[test]
fn a_cube_map_is_read_face_by_face() {
    let mut bytes = vec![0u8; 6 * 4096];
    for face in 0..6 {
        paint(&mut bytes[face * 4096..(face + 1) * 4096], 4, (0, 0), |x, y| [face as u8, x as u8, y as u8, 255]);
    }
    let mut cube = Record::plain(4, 4, 1, RGBA8, 1);
    (cube.dimension, cube.depth, cube.mode) = (2, 6, 18);
    let (_dir, pool) = open(&Spec::stored(6, bytes, vec![cube]));
    let t = pool.texture(0, None).unwrap();
    assert_eq!((t.dimension, t.depth, t.levels, t.data.len()), (Dimension::Cube, 6, 1, 6 * 64));
    for face in 0..6 {
        assert_eq!(pixel(&t.data[face * 64..], 4, 2, 3), [face as u8, 2, 3, 255]);
    }
}

fn read_error(record: Record, pages: usize) -> String {
    let (_dir, pool) = open(&Spec::stored(pages, vec![0; pages * 4096], vec![record]));
    error_of(pool.texture(0, None))
}

#[test]
fn textures_that_are_not_there_or_not_read_are_refused() {
    let (_dir, pool) = open(&Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, RGBA8, 1)]));
    assert_eq!(error_of(pool.texture(5, None)), "not a texture pool: no such texture");
    let mut volume = Record::plain(4, 4, 1, RGBA8, 1);
    volume.dimension = 3;
    assert_eq!(read_error(volume, 1), "a volume, which is not read yet");
    assert_eq!(read_error(Record::plain(1, 1, 1, RGBA8, 0), 1), "it has no data in this pool");
    assert_eq!(read_error(Record::plain(1, 1, 1, 60, 1), 1), "unknown pixel format 60");
}

#[test]
fn a_layout_that_does_not_fit_the_allocation_is_not_understood() {
    assert_eq!(read_error(Record::plain(4, 4, 1, RGBA8, 1), 2), "a 2D whose layout is not understood");
    let mut array = Record::plain(4, 4, 1, RGBA8, 1);
    array.depth = 2;
    assert_eq!(read_error(array, 1), "a 2D array whose layout is not understood");
    let mut cube = Record::plain(4, 4, 1, RGBA8, 1);
    (cube.dimension, cube.depth, cube.mode) = (2, 6, 2);
    assert_eq!(read_error(cube, 6), "a cube map whose layout is not understood");
}

#[test]
fn a_mip_count_the_size_cannot_have_is_not_understood() {
    assert_eq!(read_error(Record::plain(4, 4, 5, RGBA8, 1), 1), "a 2D whose layout is not understood");
}

#[test]
fn a_texture_that_starts_after_the_next_one_has_no_known_span() {
    let records = vec![Record::plain(1, 1, 1, RGBA8, 2), Record::plain(1, 1, 1, RGBA8, 1)];
    let (_dir, pool) = open(&Spec::stored(2, vec![0; 8192], records));
    assert_eq!(error_of(pool.texture(0, None)), "its layout is not understood");
    assert_eq!(error_of(pool.texture(1, None)), "a 2D whose layout is not understood");
}

#[test]
fn chunks_packed_for_bc6h_and_bc7_are_not_read() {
    let mut spec = Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, RGBA8, 1)]);
    spec.chunks[0].codec = 6;
    let (_dir, pool) = open(&spec);
    assert_eq!(error_of(pool.texture(0, None)), "packed with BCPack for BC6H or BC7, which is not read yet");
}

#[test]
fn a_texture_beyond_the_end_of_the_virtual_space_has_no_known_span() {
    assert_eq!(read_error(Record::plain(1, 1, 1, RGBA8, 5), 1), "its layout is not understood");
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(data).unwrap();
    z.finish().unwrap()
}

#[test]
fn a_zlib_chunk_is_unpacked() {
    let mut page = vec![0u8; 4096];
    page[..4].copy_from_slice(&[4, 3, 2, 1]);
    let mut spec = Spec::stored(1, zlib(&page), vec![Record::plain(1, 1, 1, RGBA8, 1)]);
    spec.chunks[0].codec = 8;
    let (_dir, pool) = open(&spec);
    assert_eq!(pool.texture(0, None).unwrap().data, [4, 3, 2, 1]);
}

#[test]
fn a_zlib_chunk_of_the_wrong_size_is_refused() {
    let mut spec = Spec::stored(1, zlib(&[1u8; 100]), vec![Record::plain(1, 1, 1, RGBA8, 1)]);
    spec.chunks[0].codec = 8;
    let (_dir, pool) = open(&spec);
    assert_eq!(error_of(pool.texture(0, None)), "not a texture pool: a chunk unpacks to another size than its range");
    let mut spec = Spec::stored(1, zlib(&[1u8; 5000]), vec![Record::plain(1, 1, 1, RGBA8, 1)]);
    spec.chunks[0].codec = 8;
    let (_dir, pool) = open(&spec);
    assert_eq!(error_of(pool.texture(0, None)), "not a texture pool: a chunk unpacks to another size than its range");
}

#[test]
fn a_broken_zlib_stream_is_an_io_error() {
    let mut spec = Spec::stored(1, vec![0xFF; 64], vec![Record::plain(1, 1, 1, RGBA8, 1)]);
    spec.chunks[0].codec = 8;
    let (_dir, pool) = open(&spec);
    assert!(matches!(pool.texture(0, None), Err(TtpfError::Io(_))));
}

#[test]
fn a_damaged_bcpack_chunk_is_unsupported() {
    let mut spec = Spec::stored(1, vec![0xFF; 64], vec![Record::plain(4, 4, 1, 71, 1)]);
    spec.chunks[0].codec = 1;
    let (_dir, pool) = open(&spec);
    let msg = error_of(pool.texture(0, None));
    assert!(msg.starts_with("damaged BCPack data"), "{msg}");
}

#[test]
fn a_texture_that_would_take_more_than_the_limit_is_refused_before_reading() {
    let (dir, pool) = open(&Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, RGBA8, 1)]));
    drop(pool);
    let pool = Pool::open(&dir.path("p.ttpf")).unwrap().with_decode_limit(10);
    assert!(matches!(pool.texture(0, None), Err(TtpfError::TooLarge { needed: 4096, limit: 10 })));
    assert!(matches!(pool.texture_with_mips(0, None), Err(TtpfError::TooLarge { needed: 4096, limit: 10 })));
}

#[test]
fn the_chunks_that_are_unpacked_count_against_the_limit_too() {
    let (dir, pool) = open(&Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, RGBA8, 1)]));
    drop(pool);
    let limited = |limit: usize| Pool::open(&dir.path("p.ttpf")).unwrap().with_decode_limit(limit).texture(0, None);
    assert!(matches!(limited(5000), Err(TtpfError::TooLarge { needed: 12288, limit: 5000 })));
    assert!(limited(12288).is_ok());
}
