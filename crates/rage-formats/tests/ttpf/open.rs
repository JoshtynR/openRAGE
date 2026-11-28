use rage_formats::ttpf::{DEFAULT_DECODE_LIMIT, Pool, TtpfError};

use super::builder::{Pool as Spec, Record, Scratch};

fn open_error(file: &[u8]) -> String {
    let dir = Scratch::new();
    let path = dir.write("p.ttpf", file);
    match Pool::open(&path) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

fn valid() -> Vec<u8> {
    Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, 28, 1)]).build()
}

#[test]
fn a_pool_is_recognised_by_its_magic() {
    assert!(Pool::is_pool(b"RDS5 and more"));
    assert!(!Pool::is_pool(b"RDS4"));
    assert!(!Pool::is_pool(b""));
}

#[test]
fn a_valid_pool_lists_its_textures_and_keys() {
    let dir = Scratch::new();
    let spec = Spec::stored(
        2,
        vec![0; 8192],
        vec![Record::plain(1, 1, 1, 28, 1), Record::plain(1, 1, 1, 28, 2), Record::plain(1, 1, 1, 28, 0)],
    );
    let pool = Pool::open(&dir.write("p.ttpf", &spec.build())).unwrap();
    assert_eq!((pool.len(), pool.is_empty()), (3, false));
    assert_eq!(pool.keys(), [0x100, 0x101, 0x102]);
    let d = pool.descriptor(1).unwrap();
    assert_eq!((d.width, d.height, d.mips, d.format, d.depth, d.dimension, d.mode), (1, 1, 1, 28, 1, 1, 2));
    assert_eq!(d.base, Some(2 * 4096));
    assert_eq!(pool.descriptor(2).unwrap().base, None);
    assert!(pool.descriptor(3).is_none());
}

#[test]
fn descriptors_say_their_shape() {
    let dir = Scratch::new();
    let mut cube = Record::plain(4, 4, 1, 28, 1);
    cube.dimension = 2;
    cube.depth = 6;
    let mut array = Record::plain(4, 4, 1, 28, 1);
    array.depth = 3;
    let mut volume = Record::plain(4, 4, 1, 28, 1);
    volume.dimension = 3;
    let spec = Spec::stored(1, vec![0; 4096], vec![Record::plain(4, 4, 1, 28, 1), cube, array, volume]);
    let pool = Pool::open(&dir.write("p.ttpf", &spec.build())).unwrap();
    let shapes: Vec<_> = (0..4).map(|i| pool.descriptor(i).unwrap().shape()).collect();
    assert_eq!(shapes, ["2D", "cube map", "2D array", "volume"]);
    let plain: Vec<_> = (0..4).map(|i| pool.descriptor(i).unwrap().is_2d()).collect();
    assert_eq!(plain, [true, false, false, false]);
}

#[test]
fn a_page_of_all_ones_means_no_data() {
    let dir = Scratch::new();
    let spec = Spec::stored(1, vec![0; 4096], vec![Record::plain(1, 1, 1, 28, 0x1F_FFFF)]);
    let pool = Pool::open(&dir.write("p.ttpf", &spec.build())).unwrap();
    assert_eq!(pool.descriptor(0).unwrap().base, None);
}

#[test]
fn a_file_that_does_not_exist_is_an_io_error() {
    let dir = Scratch::new();
    assert!(matches!(Pool::open(&dir.path("missing.ttpf")), Err(TtpfError::Io(_))));
}

#[test]
fn a_file_too_short_for_its_header_is_refused() {
    assert_eq!(open_error(b"RDS5"), "not a texture pool: too short");
    assert_eq!(open_error(&[]), "not a texture pool: too short");
}

#[test]
fn a_file_with_another_magic_is_refused() {
    let mut file = valid();
    file[3] = b'4';
    assert_eq!(open_error(&file), "not a texture pool: no RDS5 magic");
}

#[test]
fn an_unknown_index_layout_is_refused() {
    let mut few = valid();
    few[4..8].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(open_error(&few), "not a texture pool: unknown index layout");
    let mut many = valid();
    many[4..8].copy_from_slice(&1_000_003u32.to_le_bytes());
    assert_eq!(open_error(&many), "not a texture pool: unknown index layout");
    let mut other = valid();
    other[15] = 21;
    assert_eq!(open_error(&other), "not a texture pool: unknown index layout");
}

#[test]
fn a_cut_off_chunk_table_is_refused() {
    let mut file = valid();
    file[4..8].copy_from_slice(&1000u32.to_le_bytes());
    file.truncate(100);
    assert_eq!(open_error(&file), "not a texture pool: the chunk table is cut off");
}

#[test]
fn a_chunk_table_that_does_not_end_with_the_file_is_refused() {
    let mut file = valid();
    file.extend_from_slice(&[0; 256]);
    assert_eq!(open_error(&file), "not a texture pool: the chunk table does not end where the file does");
}

#[test]
fn impossible_chunk_ranges_are_refused() {
    let mut file = Spec::stored(1, vec![0; 256], vec![Record::plain(1, 1, 1, 28, 1)]).build();
    let word = u64::from_le_bytes(file[24..32].try_into().unwrap());
    file[24..32].copy_from_slice(&(word | 0xFFFu64 << 52).to_le_bytes());
    assert_eq!(open_error(&file), "not a texture pool: a chunk with an impossible range");
    let mut empty = valid();
    let word = u64::from_le_bytes(empty[24..32].try_into().unwrap());
    empty[24..32].copy_from_slice(&(word & !(0x3F_FFFFu64 << 30) | 2u64 << 30).to_le_bytes());
    assert_eq!(open_error(&empty), "not a texture pool: a chunk with an impossible range");
}

#[test]
fn a_missing_texture_list_is_refused() {
    let mut file = valid();
    let etpf = 256;
    file[etpf..etpf + 4].copy_from_slice(b"XXXX");
    assert_eq!(open_error(&file), "not a texture pool: unknown texture list version");
    let mut version = valid();
    version[etpf + 4] = 1;
    assert_eq!(open_error(&version), "not a texture pool: unknown texture list version");
}

#[test]
fn an_impossible_texture_count_is_refused() {
    for (count, size) in [(0u32, 0u32), (250_001, 4_000_016), (3, 16)] {
        let mut file = valid();
        file[264..268].copy_from_slice(&count.to_le_bytes());
        file[268..272].copy_from_slice(&size.to_le_bytes());
        assert_eq!(open_error(&file), "not a texture pool: impossible texture count", "{count}");
    }
}

/// A pool file of 512 bytes whose only "chunk" is the header, with a texture list claiming `claimed` textures.
fn short_list(claimed: u32) -> Vec<u8> {
    let mut file = vec![0u8; 512];
    file[..4].copy_from_slice(b"RDS5");
    file[4..8].copy_from_slice(&3u32.to_le_bytes());
    file[8..16].copy_from_slice(&(4096u64 | 22 << 56).to_le_bytes());
    file[24..32].copy_from_slice(&0u64.to_le_bytes());
    file[32..40].copy_from_slice(&((512u64 / 256) | 1 << 30).to_le_bytes());
    file[256..260].copy_from_slice(b"ETPF");
    file[260..264].copy_from_slice(&634u32.to_le_bytes());
    file[264..268].copy_from_slice(&claimed.to_le_bytes());
    file[268..272].copy_from_slice(&(claimed * 16).to_le_bytes());
    file
}

#[test]
fn a_pool_ending_inside_its_lists_is_refused() {
    assert_eq!(open_error(&short_list(20)), "not a texture pool: the texture list is cut off");
    assert_eq!(open_error(&short_list(12)), "not a texture pool: the texture keys are cut off");
    let dir = Scratch::new();
    assert!(Pool::open(&dir.write("ok.ttpf", &short_list(2))).is_ok());
}

#[test]
fn a_pool_ending_before_its_texture_list_is_refused() {
    let mut file = short_list(1);
    file.truncate(256);
    file[32..40].copy_from_slice(&((256u64 / 256) | 1 << 30).to_le_bytes());
    assert_eq!(open_error(&file), "not a texture pool: no texture list");
}

#[test]
fn the_decode_limit_defaults_to_half_a_gigabyte() {
    assert_eq!(DEFAULT_DECODE_LIMIT, 512 << 20);
}

#[test]
fn the_error_messages_read_well() {
    assert_eq!(
        TtpfError::TooLarge { needed: 10, limit: 5 }.to_string(),
        "reading it would take 10 bytes, more than the limit of 5"
    );
    assert_eq!(TtpfError::Unsupported("a volume".into()).to_string(), "a volume");
}
