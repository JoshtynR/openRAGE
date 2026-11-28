use super::super::*;
use super::support::*;

#[test]
fn a_node_has_its_position_scaled_and_its_link_range() {
    let node = Node { area: 7, first: 3, links: 5, raw: [-8, 17, -64] };
    let res = ynd(&[node], 1, &[]);
    let (pos, area, first, links) = ynd_node(&res, BASE + NODES_AT as u64).unwrap();
    assert_eq!((pos, area, first, links), ([-2.0, 4.25, -2.0], 7, 3, 5));
}

#[test]
fn nodes_and_links_are_drawn_by_kind() {
    let at = |x: i16| Node { raw: [x * 4, 0, 0], ..Default::default() };
    let nodes = [
        Node { first: 0, links: 2, ..at(0) },
        Node { first: 2, links: 2, ..at(10) },
        Node { first: 4, links: 1, ..at(20) },
        at(30),
    ];
    let links = [(0, 1), (5, 2), (0, 2), (0, 0), (0, 3)];
    let (d, stats) = parse_ynd(&ynd(&nodes, 2, &links)).unwrap();
    assert_eq!((stats.nodes, stats.vehicle_nodes, stats.links), (4, 2, 5));
    assert_eq!(labels(&d), ["Vehicle nodes", "Pedestrian nodes", "Vehicle links", "Pedestrian links"]);
    assert_eq!(indices_of(&d, part::VEHICLE_NODES), 2 * 24);
    assert_eq!(indices_of(&d, part::PED_NODES), 2 * 24);
    assert_eq!(indices_of(&d, part::VEHICLE_LINKS), 2 * 36);
    assert_eq!(indices_of(&d, part::PED_LINKS), 36);
    assert_eq!(d.name, "path nodes");
    assert!(d.bounds_min[0] < 0.0 && d.bounds_max[0] > 30.0);
}

#[test]
fn a_link_range_beyond_the_link_table_is_clamped() {
    let node = Node { first: 0, links: 31, ..Default::default() };
    let (d, stats) = parse_ynd(&ynd(&[node], 1, &[(0, 0), (0, 0)])).unwrap();
    assert_eq!(stats.links, 2);
    assert_eq!(labels(&d), ["Vehicle nodes"]);
}

#[test]
fn a_node_table_without_nodes_gives_an_empty_drawable() {
    let (d, stats) = parse_ynd(&ynd(&[], 0, &[])).unwrap();
    assert!(d.meshes.is_empty() && d.shaders.is_empty());
    assert_eq!((stats.nodes, stats.links), (0, 0));
}

#[test]
fn implausible_counts_are_refused_with_their_numbers() {
    let mut res = ynd(&[], 0, &[]);
    res.system[0x18..0x1C].copy_from_slice(&65537u32.to_le_bytes());
    match parse_ynd(&res) {
        Err(ResourceError::Format(m)) => assert_eq!(m, "implausible path data: 65537 nodes, 0 links"),
        other => panic!("{other:?}"),
    }
    let mut res = ynd(&[], 0, &[]);
    res.system[0x30..0x34].copy_from_slice(&((1u32 << 18) + 1).to_le_bytes());
    assert!(matches!(parse_ynd(&res), Err(ResourceError::Format(_))));
}

#[test]
fn nodes_outside_the_resource_are_an_error() {
    let mut res = ynd(&[Node::default()], 0, &[]);
    res.system[0x18..0x1C].copy_from_slice(&1000u32.to_le_bytes());
    assert!(matches!(parse_ynd(&res), Err(ResourceError::OutOfBounds { .. })));
}

#[test]
fn a_link_table_outside_the_resource_is_an_error() {
    let node = Node { first: 0, links: 1, ..Default::default() };
    let mut res = ynd(&[node], 1, &[(0, 0)]);
    res.system[0x28..0x30].copy_from_slice(&(BASE + 0x4000).to_le_bytes());
    assert!(parse_ynd(&res).is_err());
}
