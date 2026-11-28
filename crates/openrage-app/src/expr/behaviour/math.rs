use super::super::*;
use super::support::*;
use std::f32::consts::{FRAC_PI_2, PI};

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

#[test]
fn euler_angles_turn_about_one_axis_each() {
    assert_close4(from_euler([FRAC_PI_2, 0.0, 0.0]), [(PI / 4.0).sin(), 0.0, 0.0, (PI / 4.0).cos()]);
    assert_close4(from_euler([0.0, FRAC_PI_2, 0.0]), [0.0, (PI / 4.0).sin(), 0.0, (PI / 4.0).cos()]);
    assert_close4(from_euler([0.0, 0.0, FRAC_PI_2]), quarter_z());
    assert_close4(from_euler([0.0; 3]), ID);
}

#[test]
fn euler_angles_round_trip_in_every_quadrant_of_the_range() {
    for e in [[0.5, 0.2, -0.9], [-1.2, 0.7, 2.5], [2.0, -0.4, 0.1], [0.0, 1.5, 0.0]] {
        let back = to_euler(from_euler(e));
        assert!(dist3([back[0], back[1], back[2]], e) < 1e-4, "{e:?} came back as {back:?}");
        assert_eq!(back[3], 0.0);
    }
}

#[test]
fn to_euler_normalises_and_clamps_at_the_poles() {
    assert_close4(to_euler([0.0, 0.0, 2.0 * quarter_z()[2], 2.0 * quarter_z()[3]]), [0.0, 0.0, FRAC_PI_2, 0.0]);
    let up = to_euler(from_euler([0.0, FRAC_PI_2, 0.0]));
    assert!((up[1] - FRAC_PI_2).abs() < 1e-3, "{up:?}");
    assert_close4(to_euler([0.0; 4]), [0.0; 4]);
}

#[test]
fn quaternion_multiplication_composes_rotations_in_order() {
    let x = from_euler([FRAC_PI_2, 0.0, 0.0]);
    let z = quarter_z();
    let xz = quat_mul(x, z);
    // The right factor acts first: z turns y onto -x, which a turn about x leaves alone.
    assert!(dist3(rotate(xz, [0.0, 1.0, 0.0]), [-1.0, 0.0, 0.0]) < 1e-5);
    let zx = quat_mul(z, x);
    assert!(dist3(rotate(zx, [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]) < 1e-5);
    assert_close4(quat_mul(ID, z), z);
    assert_close4(quat_mul(z, conjugate(z)), ID);
}

#[test]
fn rotating_a_vector_by_a_quarter_turn_moves_x_to_y() {
    assert!(dist3(rotate(quarter_z(), [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]) < 1e-5);
    assert!(dist3(rotate(ID, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]) < 1e-6);
}

#[test]
fn normalising_a_zero_quaternion_gives_the_identity() {
    assert_eq!(normalize([0.0; 4]), ID);
    assert_close4(normalize([0.0, 0.0, 3.0, 4.0]), [0.0, 0.0, 0.6, 0.8]);
}

#[test]
fn the_six_axes_are_the_unit_vectors_and_their_opposites() {
    let all: Vec<_> = (0..6).map(axis).collect();
    assert_eq!(
        all,
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]
    );
    assert_eq!(axis(77), [0.0, 0.0, -1.0]);
}

#[test]
fn unit_vectors_need_some_length() {
    assert_eq!(unit([0.0, 3.0, 4.0]), Some([0.0, 0.6, 0.8]));
    assert_eq!(unit([0.0; 3]), None);
    assert_eq!(unit([1e-8, 0.0, 0.0]), None);
}

#[test]
fn cross_products_follow_the_right_hand_rule() {
    assert_eq!(cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
    assert_eq!(cross([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]);
}

/// A look-at rotation points the look axis at the target and keeps the up axis near the frame's.
fn aim(target: [f32; 3], look: u32, up: u32) -> [f32; 4] {
    look_at([target[0], target[1], target[2], 0.0], ID, [0.0; 4], look, up)
}

#[test]
fn aiming_along_the_look_axis_needs_no_turn() {
    assert_close4(aim([5.0, 0.0, 0.0], 0, 2), ID);
    assert_close4(aim([0.0, 5.0, 0.0], 1, 2), ID);
    assert_close4(aim([0.0, 0.0, 5.0], 2, 1), ID);
}

#[test]
fn aiming_sideways_turns_the_look_axis_onto_the_target() {
    assert_close4(aim([0.0, 3.0, 0.0], 0, 2), quarter_z());
    let q = aim([0.0, 0.0, 2.0], 0, 1);
    assert!(dist3(rotate(q, [1.0, 0.0, 0.0]), [0.0, 0.0, 1.0]) < 1e-5);
}

#[test]
fn every_pair_of_axes_ends_with_the_look_axis_on_the_target() {
    let targets =
        [[1.0, 2.0, 3.0], [-3.0, 0.5, 1.0], [0.0, -4.0, 0.2], [2.0, 2.0, -5.0], [-1.0, -1.0, -1.0], [0.1, 6.0, -0.2]];
    for look in 0..6 {
        for up in 0..6 {
            if look % 3 == up % 3 {
                continue;
            }
            for t in targets {
                let q = aim(t, look, up);
                let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                let want = [t[0] / len, t[1] / len, t[2] / len];
                let got = rotate(q, axis(look));
                assert!(dist3(got, want) < 1e-4, "look {look} up {up} at {t:?}: {got:?} is not {want:?}");
                let norm: f32 = q.iter().map(|x| x * x).sum();
                assert!((norm - 1.0).abs() < 1e-4);
            }
        }
    }
}

#[test]
fn aiming_at_the_own_position_keeps_the_frame() {
    let q = look_at([1.0, 2.0, 3.0, 0.0], quarter_z(), [1.0, 2.0, 3.0, 0.0], 0, 2);
    assert_eq!(q, quarter_z());
}

#[test]
fn aiming_along_the_frames_up_axis_keeps_the_frame() {
    let q = look_at([0.0, 0.0, 5.0, 0.0], ID, [0.0; 4], 0, 2);
    assert_eq!(q, ID);
}

#[test]
fn the_matrix_of_a_half_turn_gives_a_unit_quaternion_on_each_axis() {
    let half_x = matrix_to_quat([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]);
    assert_close4(half_x, [1.0, 0.0, 0.0, 0.0]);
    let half_y = matrix_to_quat([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
    assert_close4(half_y, [0.0, 1.0, 0.0, 0.0]);
    let half_z = matrix_to_quat([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]);
    assert_close4(half_z, [0.0, 0.0, 1.0, 0.0]);
    assert_close4(matrix_to_quat([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), ID);
}

#[test]
fn a_bone_chain_composes_translations_through_the_parents_rotations() {
    let mut pose = vec![local(), local(), local()];
    pose[0].translation = [1.0, 0.0, 0.0];
    pose[0].rotation = quarter_z();
    pose[1].translation = [1.0, 0.0, 0.0];
    pose[2].translation = [0.0, 0.0, 2.0];
    let parents = [None, Some(0), Some(1)];
    let (pos, rot) = object_transform(&pose, &parents, 2);
    assert!(dist3(pos, [1.0, 1.0, 2.0]) < 1e-5, "{pos:?}");
    assert_close4(rot, quarter_z());
    let (root_pos, root_rot) = object_transform(&pose, &parents, 0);
    assert_eq!(root_pos, [1.0, 0.0, 0.0]);
    assert_close4(root_rot, quarter_z());
}

#[test]
fn a_cycle_of_parents_ends_and_an_unknown_bone_is_the_origin() {
    let pose = vec![local(), local()];
    let (pos, rot) = object_transform(&pose, &[Some(1), Some(0)], 0);
    assert_eq!((pos, rot), ([0.0; 3], ID));
    let (pos, rot) = object_transform(&pose, &[None, None], 9);
    assert_eq!((pos, rot), ([0.0; 3], ID));
}
