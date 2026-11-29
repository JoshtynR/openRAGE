use super::super::*;
use super::support::*;

fn value(ops: Vec<Op>) -> ([f32; 4], usize) {
    let (v, left) = eval(ops);
    (v.expect("a value was written"), left)
}

fn jump(kind: u8, target: usize) -> Op {
    Op::Jump { kind, target }
}

fn p(x: f32) -> Op {
    Op::Push([x; 4])
}

#[test]
fn push_dup_and_pop_work_the_stack() {
    assert_eq!(value(vec![p(1.0), p(2.0)]), ([2.0; 4], 1));
    assert_eq!(value(vec![p(1.0), Op::Dup]), ([1.0; 4], 1));
    assert_eq!(value(vec![p(1.0), p(2.0), Op::Pop]), ([1.0; 4], 0));
}

#[test]
fn popping_and_duplicating_an_empty_stack_gives_zeros() {
    assert_eq!(value(vec![Op::Pop]), ([0.0; 4], 0));
    assert_eq!(value(vec![Op::Dup]), ([0.0; 4], 0));
}

#[test]
fn spring_and_end_do_nothing() {
    assert_eq!(value(vec![p(4.0), Op::Spring, Op::End]), ([4.0; 4], 0));
}

#[test]
fn variables_keep_values_for_the_rest_of_the_run() {
    let ops = vec![Op::Push([1.0, 2.0, 3.0, 4.0]), Op::SetVariable(2), Op::GetVariable(2), Op::GetVariable(2)];
    assert_eq!(value(ops), ([1.0, 2.0, 3.0, 4.0], 1));
}

#[test]
fn a_variable_that_was_never_set_or_does_not_exist_is_zero() {
    assert_eq!(value(vec![Op::GetVariable(1)]), ([0.0; 4], 0));
    assert_eq!(value(vec![Op::GetVariable(900)]), ([0.0; 4], 0));
    let ops = vec![p(5.0), Op::SetVariable(900), Op::GetVariable(900)];
    assert_eq!(value(ops), ([0.0; 4], 0), "a variable the program did not declare cannot be set");
    assert_eq!(value(vec![Op::SetVariable(0), Op::GetVariable(0)]), ([0.0; 4], 0));
}

#[test]
fn an_unconditional_jump_skips_the_given_number_of_operations() {
    assert_eq!(value(vec![p(1.0), jump(0x2B, 1), p(2.0), p(3.0)]), ([3.0; 4], 1));
    assert_eq!(value(vec![p(1.0), jump(0x2B, 0), p(2.0)]), ([2.0; 4], 1));
}

#[test]
fn a_jump_past_the_end_ends_the_program() {
    assert_eq!(eval(vec![p(1.0), jump(0x2B, 50), p(2.0)]), (None, 1), "the final write was jumped over");
}

#[test]
fn a_jump_if_false_looks_at_the_first_component_and_keeps_the_condition() {
    let skipped = vec![p(0.0), jump(0x2C, 1), p(7.0), p(8.0)];
    assert_eq!(value(skipped), ([8.0; 4], 1));
    let taken = vec![p(1.0), jump(0x2C, 1), p(7.0), p(8.0)];
    assert_eq!(value(taken), ([8.0; 4], 2));
    let only_x = vec![Op::Push([0.0, 1.0, 1.0, 1.0]), jump(0x2C, 1), p(7.0), p(8.0)];
    assert_eq!(value(only_x), ([8.0; 4], 1));
    assert_eq!(value(vec![jump(0x2C, 1), p(7.0), p(8.0)]), ([8.0; 4], 0), "an empty stack is false");
}

#[test]
fn a_jump_if_true_is_the_opposite() {
    assert_eq!(value(vec![p(1.0), jump(0x2D, 1), p(7.0), p(8.0)]), ([8.0; 4], 1));
    assert_eq!(value(vec![p(0.0), jump(0x2D, 1), p(7.0), p(8.0)]), ([8.0; 4], 2));
    assert_eq!(value(vec![jump(0x2D, 1), p(7.0), p(8.0)]), ([8.0; 4], 1), "an empty stack is false");
}

#[test]
fn the_rdr2_jump_takes_the_condition_off_the_stack() {
    assert_eq!(value(vec![p(0.0), jump(0x70, 1), p(7.0), p(8.0)]), ([8.0; 4], 0));
    assert_eq!(value(vec![p(1.0), jump(0x70, 1), p(7.0), p(8.0)]), ([8.0; 4], 1));
}

#[test]
fn jumps_are_relative_to_their_own_stream() {
    let rig = Rig::new(&[10]);
    let first = vec![p(1.0)];
    let second = vec![jump(0x2B, 1), p(2.0), p(3.0)];
    let program = rig.program(vec![track(99, 24, 0)], 0, vec![first, second]);
    assert_eq!(program.ops[1], jump(0x2B, 3));
    assert_eq!(program.ops.len(), 4);
}

#[test]
fn a_jump_counts_the_end_markers_it_skips_but_lands_on_the_same_operation() {
    let rig = Rig::new(&[10]);
    let stream = vec![Op::End, jump(0x2B, 2), p(2.0), Op::End, p(3.0), p(4.0)];
    let program = rig.program(Vec::new(), 0, vec![stream]);
    assert_eq!(program.ops, [jump(0x2B, 2), p(2.0), p(3.0), p(4.0)], "the jump skips p(2.0) and the End");
    assert_eq!(value(vec![Op::End, jump(0x2B, 2), p(2.0), Op::End, p(3.0)]), ([3.0; 4], 0));
    let past = rig.program(Vec::new(), 0, vec![vec![jump(0x2B, 5), Op::End, p(2.0)], vec![p(3.0)]]);
    assert_eq!(past.ops[0], jump(0x2B, 5), "the End before the end of its stream is not counted");
}

#[test]
fn end_markers_are_left_out_of_the_program() {
    let rig = Rig::new(&[10]);
    let program = rig.program(Vec::new(), 0, vec![vec![p(1.0), Op::End], vec![p(2.0), Op::End]]);
    assert_eq!(program.ops, [p(1.0), p(2.0)]);
}

#[test]
fn registers_feed_a_linear_blend() {
    let ops = vec![
        p(0.5),
        Op::Store(1),
        Op::LinearBlend {
            offset: [0.1, 0.2, 0.3, 0.4],
            groups: vec![[[0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 4.0, 0.0], [0.0; 4]]],
            registers: vec![9, 1, 1, 0],
        },
    ];
    let ([x, y, z, w], left) = value(ops);
    assert_close4([x, y, z, w], [1.1, 2.2, 0.3, 0.4]);
    assert_eq!(left, 0);
}

#[test]
fn a_blend_sums_every_group_and_ignores_lanes_without_a_register() {
    let ops = vec![
        p(1.0),
        Op::Store(0),
        p(10.0),
        Op::Store(1),
        Op::LinearBlend {
            offset: [0.0; 4],
            groups: vec![
                [[1.0, 1.0, 1.0, 1.0], [0.0; 4], [0.0; 4]],
                [[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0], [0.0; 4]],
            ],
            registers: vec![0, 1, 7, 7, 1, 1],
        },
    ];
    // Group 0: r0 + r1 + two unset registers; group 1: x only lane 3 of nothing, y lane 0 = r1.
    assert_close4(value(ops).0, [11.0, 10.0, 0.0, 0.0]);
}

#[test]
fn a_register_that_was_never_stored_reads_zero_and_storing_without_a_value_stores_zero() {
    let blend =
        Op::LinearBlend { offset: [1.0; 4], groups: vec![[[3.0; 4], [0.0; 4], [0.0; 4]]], registers: vec![5, 0, 0, 0] };
    assert_close4(value(vec![blend.clone()]).0, [1.0; 4]);
    assert_close4(value(vec![Op::Store(5), blend]).0, [1.0; 4]);
}

#[test]
fn registers_beyond_the_limit_are_not_kept() {
    let read = |index: u32| {
        let blend = Op::LinearBlend {
            offset: [0.0; 4],
            groups: vec![[[1.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4]]],
            registers: vec![index as u16, 0, 0, 0],
        };
        value(vec![p(5.0), Op::Store(index), blend]).0[0]
    };
    assert_eq!(read(4095), 5.0);
    assert_eq!(read(4096), 0.0);
}

#[test]
fn an_unknown_operation_takes_and_gives_values_that_are_never_written() {
    let ops = vec![p(1.0), p(2.0), Op::Unknown { code: 0x71, pops: 2, pushes: 1 }];
    assert_eq!(eval(ops), (None, 0), "the NaN it pushes is not written to the probe");
    let ops = vec![p(1.0), Op::Unknown { code: 0x72, pops: 1, pushes: 0 }];
    assert_eq!(value(ops), ([0.0; 4], 0));
    let ops = vec![p(1.0), Op::Unknown { code: 0x73, pops: 5, pushes: 2 }];
    assert_eq!(eval(ops), (None, 1));
    let ops = vec![p(1.0), Op::Unknown { code: 0x74, pops: 0, pushes: 0 }];
    assert_eq!(value(ops), ([1.0; 4], 0));
}

#[test]
fn simple_operations_run_in_the_machine() {
    assert_eq!(value(vec![p(2.0), p(3.0), Op::Simple(0x2E)]), ([5.0; 4], 0));
    assert_eq!(value(vec![Op::Simple(0x3F)]), ([0.0; 4], 0));
}

fn looping(ops: Vec<Op>) -> usize {
    let program = Program { ops, slots: Vec::new(), variables: 0 };
    let mut rig = Rig::new(&[10]);
    rig.run(&program)
}

#[test]
fn a_program_that_never_ends_stops_after_the_step_limit() {
    assert_eq!(looping(vec![jump(0x2B, 0)]), 0);
    // 100 000 steps are 33 333 rounds of three and one more push.
    assert_eq!(looping(vec![p(1.0), Op::Pop, jump(0x2B, 0)]), 1);
}

#[test]
fn a_program_that_keeps_pushing_stops_at_the_stack_limit() {
    assert_eq!(looping(vec![p(1.0), jump(0x2B, 0)]), STACK_LIMIT);
}

#[test]
fn a_well_formed_program_leaves_nothing_and_a_sloppy_one_reports_what_it_left() {
    assert_eq!(looping(vec![p(1.0), Op::Pop]), 0);
    assert_eq!(looping(vec![p(1.0), p(2.0), p(3.0)]), 3);
    assert_eq!(looping(Vec::new()), 0);
}

#[test]
fn look_at_pops_target_frame_and_own_position() {
    let ops =
        vec![Op::Push([0.0, 3.0, 0.0, 0.0]), Op::Push(ID), Op::Push([0.0; 4]), Op::LookAt { look_axis: 0, up_axis: 2 }];
    let (q, left) = value(ops);
    assert_close4(q, quarter_z());
    assert_eq!(left, 0);
}

#[test]
fn look_at_with_a_short_stack_aims_from_the_origin_at_the_origin_and_keeps_the_frame() {
    let ops = vec![Op::Push(quarter_z()), Op::LookAt { look_axis: 0, up_axis: 2 }];
    assert_close4(value(ops).0, [0.0; 4]);
}

#[test]
fn the_limits_are_what_the_game_files_can_use() {
    assert_eq!((STACK_LIMIT, STEP_LIMIT, REGISTER_LIMIT), (4096, 100_000, 4096));
}
