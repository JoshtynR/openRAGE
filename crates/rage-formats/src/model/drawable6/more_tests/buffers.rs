use super::super::{ModelError, parse};
use super::support::*;

fn bad(msg: &str) -> ModelError {
    ModelError::Bad(msg.into())
}

/// One cluster: how many references and triangles it has, and where they start.
struct Cluster {
    refs: u32,
    triangles: u32,
    first_ref: u32,
    first_triangle: u32,
}

/// The words of an index buffer: header, clusters, triangles; the references follow separately.
fn words(flags: u32, triangle_count: u32, ref_count: u32, clusters: &[Cluster], triangles: &[u32]) -> Vec<u32> {
    let mut out = vec![flags, triangle_count, ref_count];
    for c in clusters {
        out.extend([(c.refs - 1) | (c.triangles - 1) << 7, c.first_ref | c.first_triangle << 16, 0, 0]);
    }
    out.extend(triangles);
    out
}

fn triangle(a: u32, b: u32, c: u32) -> u32 {
    a | b << 7 | c << 14
}

/// The square's resource with `bytes` as the index buffer.
fn with_index(bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (mut s, mut g) = resource();
    g.resize(0x400, 0);
    g[INDEX_DATA..].fill(0);
    put(&mut g, INDEX_DATA, bytes);
    put(&mut s, IB + 8, &(bytes.len().div_ceil(4) as u32).to_le_bytes());
    (s, g)
}

fn bytes_of(words: &[u32], refs: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    out.extend_from_slice(refs);
    out
}

fn refs16(refs: &[u16]) -> Vec<u8> {
    refs.iter().flat_map(|r| r.to_le_bytes()).collect()
}

fn indices_of(bytes: &[u8]) -> Result<Vec<u32>, ModelError> {
    let (s, g) = with_index(bytes);
    parse(&s, &g).map(|mut d| d.remove(0).meshes.remove(0).indices)
}

fn one_cluster(refs: u32, triangles: &[u32]) -> Vec<u32> {
    let cluster = Cluster { refs, triangles: triangles.len() as u32, first_ref: 0, first_triangle: 0 };
    words(0x8000_0001, triangles.len() as u32, refs, &[cluster], triangles)
}

#[test]
fn thirty_two_bit_references_are_read_when_the_flag_is_clear() {
    let mut w = one_cluster(4, &[triangle(0, 1, 2), triangle(2, 3, 0)]);
    w[0] = 1;
    let refs: Vec<u8> = [3u32, 2, 1, 0].iter().flat_map(|r| r.to_le_bytes()).collect();
    assert_eq!(indices_of(&bytes_of(&w, &refs)).unwrap(), [3, 2, 1, 1, 0, 3]);
}

#[test]
fn the_cluster_count_may_use_sixteen_bits_with_its_flag() {
    let w = one_cluster(3, &[triangle(0, 1, 2)]);
    let mut w = w;
    w[0] = 0xC000_0001;
    assert_eq!(indices_of(&bytes_of(&w, &refs16(&[0, 1, 2]))).unwrap(), [0, 1, 2]);
}

#[test]
fn several_clusters_each_index_their_own_references() {
    let clusters = [
        Cluster { refs: 3, triangles: 1, first_ref: 0, first_triangle: 0 },
        Cluster { refs: 3, triangles: 1, first_ref: 3, first_triangle: 1 },
    ];
    let w = words(0x8000_0002, 2, 6, &clusters, &[triangle(0, 1, 2), triangle(2, 1, 0)]);
    let indices = indices_of(&bytes_of(&w, &refs16(&[0, 1, 2, 3, 2, 0]))).unwrap();
    assert_eq!(indices, [0, 1, 2, 0, 2, 3]);
}

#[test]
fn impossible_counts_are_refused() {
    let base = one_cluster(3, &[triangle(0, 1, 2)]);
    let refs = refs16(&[0, 1, 2]);
    for (at, value) in [(0, 0x8000_0000), (0, 0x8000_0000 | 2049), (1, 0), (1, 65536), (2, 0), (2, 65536)] {
        let mut w = base.clone();
        w[at] = value;
        let err = indices_of(&bytes_of(&w, &refs)).unwrap_err();
        assert_eq!(err, bad("impossible counts in an index buffer"), "word {at} = {value:#x}");
    }
}

#[test]
fn a_cluster_beyond_the_references_or_triangles_is_refused() {
    let refs = refs16(&[0, 1, 2]);
    let mut w = one_cluster(3, &[triangle(0, 1, 2)]);
    w[4] = 1;
    assert_eq!(indices_of(&bytes_of(&w, &refs)).unwrap_err(), bad("a cluster outside its buffer"));
    let mut w = one_cluster(3, &[triangle(0, 1, 2)]);
    w[4] = 1 << 16;
    assert_eq!(indices_of(&bytes_of(&w, &refs)).unwrap_err(), bad("a cluster outside its buffer"));
}

#[test]
fn a_triangle_using_a_reference_its_cluster_does_not_have_is_refused() {
    let w = one_cluster(3, &[triangle(0, 1, 3)]);
    let err = indices_of(&bytes_of(&w, &refs16(&[0, 1, 2]))).unwrap_err();
    assert_eq!(err, bad("a triangle outside its cluster"));
}

#[test]
fn a_reference_to_a_missing_vertex_is_refused() {
    let w = one_cluster(3, &[triangle(0, 1, 2)]);
    let err = indices_of(&bytes_of(&w, &refs16(&[0, 1, 4]))).unwrap_err();
    assert_eq!(err, bad("a triangle with a vertex that does not exist"));
}

#[test]
fn clusters_that_give_another_triangle_count_are_refused() {
    let mut w = one_cluster(3, &[triangle(0, 1, 2)]);
    w[1] = 2;
    w.push(triangle(0, 1, 2));
    let err = indices_of(&bytes_of(&w, &refs16(&[0, 1, 2]))).unwrap_err();
    assert_eq!(err, bad("clusters that do not add up to the triangle count"));
}

#[test]
fn an_index_buffer_that_ends_early_is_refused() {
    let w = one_cluster(3, &[triangle(0, 1, 2)]);
    let full = bytes_of(&w, &refs16(&[0, 1, 2]));
    assert_eq!(indices_of(&full).unwrap(), [0, 1, 2]);
    assert_eq!(indices_of(&full[..8]).unwrap_err(), bad("an index buffer that is cut off"));
    assert_eq!(indices_of(&full[..2]).unwrap_err(), bad("an index buffer that is cut off"));
    assert_eq!(indices_of(&full[..24]).unwrap_err(), bad("an index buffer that is cut off"));
    assert_eq!(indices_of(&full[..full.len() - 4]).unwrap_err(), bad("truncated"));
    assert_eq!(indices_of(&full[..full.len() - 2]).unwrap_err(), bad("truncated"));
}

#[test]
fn an_index_buffer_that_is_not_made_of_words_is_refused() {
    let (mut s, g) = resource();
    put(&mut s, IB + 12, &[2, 0]);
    assert_eq!(parse(&s, &g).unwrap_err(), bad("an index buffer of an unknown kind"));
}

#[test]
fn an_index_buffer_beyond_the_graphics_part_asks_for_more_data() {
    let (s, g) = resource();
    assert_eq!(parse(&s, &g[..INDEX_DATA + 8]).unwrap_err(), ModelError::Graphics(INDEX_DATA + 64));
}

#[test]
fn a_descriptor_without_a_buffer_is_an_error() {
    let (mut s, g) = resource();
    put(&mut s, DESCRIPTOR, &[0; 8]);
    assert_eq!(parse(&s, &g).unwrap_err(), bad("a pointer that leads nowhere"));
}
