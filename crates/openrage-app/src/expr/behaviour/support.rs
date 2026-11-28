use super::super::*;
use rage_formats::drawable::Bone;

pub(super) const PROBE: (u16, u8) = (99, 24);
pub(super) const ID: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

pub(super) fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5 || (a.is_nan() && b.is_nan())
}

pub(super) fn close4(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| close(*x, y))
}

pub(super) fn assert_close4(got: [f32; 4], want: [f32; 4]) {
    assert!(close4(got, want), "{got:?} is not {want:?}");
}

/// A quarter turn about z as a quaternion.
pub(super) fn quarter_z() -> [f32; 4] {
    let s = std::f32::consts::FRAC_1_SQRT_2;
    [0.0, 0.0, s, s]
}

pub(super) fn local() -> Local {
    Local { translation: [0.0; 3], rotation: ID, scale: [1.0; 3] }
}

pub(super) fn bone(tag: u16) -> Bone {
    Bone { tag, parent: -1, rotation: ID, scale: [1.0; 3], ..Default::default() }
}

pub(super) fn track(bone: u16, track: u8, format: u8) -> Track {
    Track { bone, track, format }
}

pub(super) fn op(kind: u8, track: u16, component: u8) -> Op {
    Op::Track { kind, track, component, defaults: false }
}

/// A skeleton and its poses, with what a program run needs.
pub(super) struct Rig {
    pub tags: Vec<u16>,
    pub rest: Vec<Local>,
    pub pose: Vec<Local>,
    pub parents: Vec<Option<usize>>,
    pub controls: Controls,
    pub animation: Animation,
}

impl Rig {
    pub fn new(tags: &[u16]) -> Self {
        Rig {
            tags: tags.to_vec(),
            rest: vec![local(); tags.len()],
            pose: vec![local(); tags.len()],
            parents: vec![None; tags.len()],
            controls: Controls::new(),
            animation: Animation::empty(),
        }
    }

    pub fn program(&self, tracks: Vec<Track>, variables: usize, streams: Vec<Vec<Op>>) -> Program {
        let skeleton = Skeleton { bones: self.tags.iter().map(|t| bone(*t)).collect() };
        let streams = streams.into_iter().map(|ops| rage_formats::expression::Stream { name: 0, ops }).collect();
        let e = Expression { name: "test".into(), tracks, streams, variables };
        Program::new(&e, &skeleton, &self.animation)
    }

    pub fn run(&mut self, program: &Program) -> usize {
        program.run(&mut self.pose, &self.rest, &self.parents, &self.animation, 0.0, &mut self.controls)
    }

    /// Runs `ops` and returns what they left on top of the stack (written to a probe track), and how many
    /// values were left below. `tracks` are the tracks the operations name from index 1 on (0 is the probe).
    pub fn eval(&mut self, tracks: Vec<Track>, ops: Vec<Op>) -> (Option<[f32; 4]>, usize) {
        let mut all = vec![track(PROBE.0, PROBE.1, 0)];
        all.extend(tracks);
        let mut ops = ops;
        ops.push(op(0x26, 0, 0));
        let program = self.program(all, 4, vec![ops]);
        let left = self.run(&program);
        (self.controls.get(&PROBE).copied(), left)
    }
}

pub(super) fn eval(ops: Vec<Op>) -> (Option<[f32; 4]>, usize) {
    Rig::new(&[10]).eval(Vec::new(), ops)
}
