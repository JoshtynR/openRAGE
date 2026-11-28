use super::support::{
    bvh_bound, composite_root, composite_with_box, composite_with_bvh, drawable_with, err_text, finish, grid,
    link_children,
};
use super::*;

/// `n` composites, the last one holding a BVH bound.
fn nested(n: usize) -> Resource {
    let mut b = Builder::new();
    let composites: Vec<BlockId> = (0..n).map(|_| composite_root(&mut b)).collect();
    let bound = bvh_bound(&mut b, 0);
    for (i, c) in composites.iter().enumerate() {
        match composites.get(i + 1) {
            Some(next) => link_children(&mut b, *c, &[*next]),
            None => link_children(&mut b, *c, &[bound]),
        }
    }
    finish(b)
}

#[test]
fn builds_hierarchies_the_game_way() {
    let mesh = grid(40);
    let g = build_geometry(&mesh, 0).unwrap();
    assert_eq!(g.polygons.len(), 3200);
    assert_eq!(g.vertices.len(), 41 * 41, "shared corners once");
    assert_eq!(g.materials.len(), 4);
    let inner = g.polygons.iter().filter(|p| p.2.iter().all(|&e| e >= 0)).count();
    assert!(inner > 3000, "{inner}");
    for (i, p) in g.polygons.iter().enumerate() {
        for k in 0..3 {
            if p.2[k] >= 0 {
                let q = &g.polygons[p.2[k] as usize];
                assert!(q.0.contains(&p.0[k]) && q.0.contains(&p.0[(k + 1) % 3]), "edge {k} of {i}");
            }
        }
    }
    let mut next = 0;
    for n in &g.nodes {
        if n.count > 0 {
            assert_eq!(n.item, next);
            assert!(n.count <= LEAF_ITEMS);
            next += n.count;
        }
    }
    assert_eq!(next, 3200);
    assert_eq!(g.nodes[0].item, g.nodes.len());
    assert!(g.subtrees.iter().all(|&(a, b)| b - a <= SUBTREE_NODES));
    assert!(!g.subtrees.is_empty());
    let too_many =
        CollisionMesh { positions: vec![[0.0; 3]; 3], indices: [0, 1, 2].repeat(40000), ..Default::default() };
    assert!(build_geometry(&too_many, 0).is_err());
}

#[test]
fn a_drawable_keeps_its_collision_at_0xc8() {
    let res = drawable_with(Some(0));
    let at = collision_of(&res, true).unwrap();
    assert_eq!(at, res.u64(SYS + 0xC8).unwrap());
    assert_eq!(res.u8(at + 0x10).unwrap(), kind::BVH);
}

#[test]
fn a_ybn_keeps_its_collision_at_the_root() {
    assert_eq!(collision_of(&composite_with_box(), false).unwrap(), SYS);
}

#[test]
fn a_drawable_without_collision_is_an_error() {
    let res = drawable_with(None);
    assert_eq!(err_text(collision_of(&res, true)), "the drawable has no collision");
}

#[test]
fn a_collision_pointer_into_graphics_memory_is_no_collision() {
    let mut res = drawable_with(Some(0));
    res.bytes_mut(SYS + 0xC8, 8).unwrap().copy_from_slice(&GFX.to_le_bytes());
    assert_eq!(err_text(collision_of(&res, true)), "the drawable has no collision");
}

#[test]
fn only_resources_with_a_bvh_bound_can_donate() {
    assert!(can_donate(&composite_with_bvh(0), false));
    assert!(can_donate(&drawable_with(Some(0)), true));
    assert!(!can_donate(&composite_with_box(), false));
    assert!(!can_donate(&drawable_with(None), true));
    assert!(!can_donate(&composite_with_bvh(0), true), "a ybn read as a drawable has no collision pointer");
}

#[test]
fn bvh_bounds_are_found_below_nested_composites() {
    let res = nested(4);
    assert!(can_donate(&res, false));
    assert_eq!(bvh_bounds(&res, SYS).len(), 1);
    let res = nested(5);
    assert!(!can_donate(&res, false), "composites nest at most four levels deep");
    assert!(bvh_bounds(&res, SYS).is_empty());
}

#[test]
fn bvh_bounds_skip_children_that_are_no_system_pointers() {
    let mut b = Builder::new();
    let root = composite_root(&mut b);
    let first = bvh_bound(&mut b, 0);
    let second = bvh_bound(&mut b, 0);
    link_children(&mut b, root, &[first, second]);
    let mut res = finish(b);
    let list = res.u64(SYS + 0x70).unwrap();
    assert_eq!(bvh_bounds(&res, SYS).len(), 2);
    res.bytes_mut(list + 8, 8).unwrap().copy_from_slice(&0x1234u64.to_le_bytes());
    assert_eq!(bvh_bounds(&res, SYS), [res.u64(list).unwrap()]);
    assert!(can_donate(&res, false));
}

#[test]
fn a_bound_of_another_kind_has_no_bvh() {
    assert!(bvh_bounds(&composite_with_box(), SYS).is_empty());
    assert!(bvh_bounds(&composite_with_box(), 0x1000).is_empty(), "an unreadable address finds nothing");
}
