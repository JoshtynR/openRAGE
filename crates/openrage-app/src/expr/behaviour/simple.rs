use super::super::*;
use super::support::*;

fn run(code: u8, stack: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let mut s = stack.to_vec();
    simple(code, &mut s, 0.0);
    s
}

fn one(code: u8, stack: &[[f32; 4]]) -> [f32; 4] {
    let out = run(code, stack);
    assert_eq!(out.len(), 1, "{code:#x} leaves one value");
    out[0]
}

#[test]
fn unary_operations_act_on_every_component() {
    let a = [-4.0, 0.0, 2.0, -0.5];
    assert_eq!(one(0x0F, &[a]), [4.0, 0.0, 2.0, 0.5]);
    assert_eq!(one(0x10, &[a]), [4.0, 0.0, -2.0, 0.5]);
    assert_eq!(one(0x11, &[a]), [-0.25, 0.0, 0.5, -2.0]);
    assert_eq!(one(0x12, &[a]), [0.0, 0.0, 2f32.sqrt(), 0.0]);
    assert_eq!(one(0x1C, &[a]), [16.0, 0.0, 4.0, 0.25]);
    assert_eq!(one(0x1F, &[[-1.0, 0.25, 1.0, 7.0]]), [0.0, 0.25, 1.0, 1.0]);
}

#[test]
fn the_reciprocal_of_zero_is_zero() {
    assert_eq!(one(0x11, &[[0.0, 1.0, 2.0, 4.0]]), [0.0, 1.0, 0.5, 0.25]);
}

#[test]
fn conjugating_flips_the_vector_part_of_a_quaternion() {
    assert_eq!(one(0x1B, &[[1.0, -2.0, 3.0, 4.0]]), [-1.0, 2.0, -3.0, 4.0]);
}

#[test]
fn angles_convert_between_degrees_and_radians() {
    assert_close4(
        one(0x1D, &[[180.0, 90.0, 0.0, -180.0]]),
        [std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 0.0, -std::f32::consts::PI],
    );
    assert_close4(one(0x1E, &[[std::f32::consts::PI, 0.0, 0.0, 0.0]]), [180.0, 0.0, 0.0, 0.0]);
}

#[test]
fn euler_angles_become_a_quaternion_and_back() {
    assert_close4(one(0x21, &[[0.0, 0.0, std::f32::consts::FRAC_PI_2, 9.0]]), quarter_z());
    assert_close4(one(0x22, &[quarter_z()]), [0.0, 0.0, std::f32::consts::FRAC_PI_2, 0.0]);
}

#[test]
fn binary_operations_combine_component_by_component() {
    let (a, b) = ([1.0, 5.0, -2.0, 0.0], [3.0, 2.0, -4.0, 0.0]);
    assert_eq!(one(0x2E, &[a, b]), [4.0, 7.0, -6.0, 0.0]);
    assert_eq!(one(0x2F, &[a, b]), [-2.0, 3.0, 2.0, 0.0]);
    assert_eq!(one(0x30, &[a, b]), [3.0, 10.0, 8.0, 0.0]);
    assert_eq!(one(0x31, &[a, b]), [1.0, 2.0, -4.0, 0.0]);
    assert_eq!(one(0x32, &[a, b]), [3.0, 5.0, -2.0, 0.0]);
}

#[test]
fn the_first_pushed_operand_is_the_left_one() {
    assert_eq!(one(0x2F, &[[10.0; 4], [4.0; 4]]), [6.0; 4]);
}

#[test]
fn quaternions_multiply_and_rotate_vectors() {
    assert_close4(one(0x33, &[quarter_z(), quarter_z()]), [0.0, 0.0, 1.0, 0.0]);
    assert_close4(one(0x33, &[ID, quarter_z()]), quarter_z());
    assert_close4(one(0x40, &[[1.0, 0.0, 0.0, 0.0], quarter_z()]), [0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn comparisons_give_one_or_zero_per_component() {
    let (a, b) = ([1.0, 2.0, 3.0, 4.0], [2.0, 2.0, 2.0, 5.0]);
    assert_eq!(one(0x35, &[a, b]), [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(one(0x36, &[a, b]), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(one(0x37, &[a, b]), [0.0, 1.0, 1.0, 0.0]);
    assert_eq!(one(0x38, &[a, b]), [1.0, 1.0, 0.0, 1.0]);
    assert_eq!(one(0x48, &[a, b]), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(one(0x49, &[a, b]), [1.0, 0.0, 1.0, 1.0]);
}

#[test]
fn ternary_operations_take_three_operands() {
    let (a, b, c) = ([5.0, -5.0, 0.5, 2.0], [0.0; 4], [1.0; 4]);
    assert_eq!(one(0x39, &[a, b, c]), [1.0, 0.0, 0.5, 1.0]);
    // The factor was pushed first.
    assert_eq!(one(0x3A, &[[0.25; 4], [0.0; 4], [4.0; 4]]), [1.0; 4]);
    assert_eq!(one(0x3B, &[[2.0; 4], [3.0; 4], [1.0; 4]]), [7.0; 4]);
    assert_eq!(one(0x3D, &[[1.0, 9.0, 9.0, 9.0], [2.0, 9.0, 9.0, 9.0], [3.0, 9.0, 9.0, 9.0]]), [1.0, 2.0, 3.0, 0.0]);
}

#[test]
fn slerp_goes_the_short_way_between_rotations() {
    let half = one(0x3C, &[ID, quarter_z(), [0.5; 4]]);
    let eighth = std::f32::consts::FRAC_PI_8;
    assert_close4(half, [0.0, 0.0, eighth.sin(), eighth.cos()]);
    let negated = quarter_z().map(|x| -x);
    assert_close4(one(0x3C, &[ID, negated, [1.0; 4]]), quarter_z());
    assert_close4(one(0x3C, &[ID, quarter_z(), [0.0; 4]]), ID);
}

#[test]
fn the_time_operations_use_thirty_frames_a_second() {
    let mut s = Vec::new();
    simple(0x3F, &mut s, 45.0);
    assert_eq!(s, [[1.5; 4]]);
    simple(0x46, &mut s, 45.0);
    assert_eq!(s, [[1.5; 4], [1.0 / 30.0; 4]]);
}

#[test]
fn an_operation_without_operands_on_the_stack_reads_zeros() {
    assert_eq!(run(0x2E, &[]), [[0.0; 4]]);
    assert_eq!(run(0x0F, &[]), [[0.0; 4]]);
    assert_eq!(run(0x2E, &[[1.0; 4]]), [[1.0; 4]]);
    assert_eq!(run(0x3B, &[[2.0; 4]]), [[2.0; 4]], "0 * 0 + 2");
    assert_close4(run(0x21, &[])[0], ID);
}

#[test]
fn an_unknown_code_changes_nothing() {
    let stack = [[1.0; 4], [2.0; 4]];
    assert_eq!(run(0x7F, &stack), stack);
    assert_eq!(run(0x34, &stack), stack);
    assert_eq!(run(0x00, &[]), Vec::<[f32; 4]>::new());
}

#[test]
fn operations_take_exactly_their_operands() {
    let stack = [[7.0; 4], [1.0; 4], [2.0; 4]];
    assert_eq!(run(0x2E, &stack), [[7.0; 4], [3.0; 4]]);
    assert_eq!(run(0x0F, &stack), [[7.0; 4], [1.0; 4], [2.0; 4]]);
    assert_eq!(run(0x3B, &stack), [[9.0; 4]]);
}
