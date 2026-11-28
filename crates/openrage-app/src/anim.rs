//! Posing a skeleton with an animation, for skinning.

use rage_formats::clip::{Animation, TRACK_BONE_ROTATION, TRACK_BONE_SCALE, TRACK_BONE_TRANSLATION};
use rage_formats::drawable::Skeleton;
use rage_formats::math::{self, Mat4};

use crate::expr::Local;

/// Reads a clip dictionary (`.ycd`, GTA V or RDR2; GTA IV `.wad`; GTA VI `.#cd`) or a cutscene's
/// animation (`.cut`, its sections joined), mods included.
pub fn load_clips(
    game_dir: &std::path::Path,
    keys: Option<std::sync::Arc<rage_crypto::GtaVKeys>>,
    vpath: &str,
) -> anyhow::Result<rage_formats::clip::ClipDictionary> {
    use rage_rpf::vfs::Node;
    match rage_mods::resolve(game_dir, vpath, keys)?.0 {
        Node::ArchiveFile(rpf, id) if vpath.to_ascii_lowercase().ends_with(".cut") => {
            crate::cutscene::animation(&rpf, id)
        }
        Node::ArchiveFile(rpf, id) => Ok(rage_formats::clip::parse_ycd(&rpf.read_resource(id)?)?),
        Node::Gta4File(archive, id) => Ok(rage_formats::wad::parse_wad(&archive.read_resource(id)?)?),
        Node::Rpf8File(rpf, i) => {
            let entry =
                rpf.entries().and_then(|e| e.get(i)).ok_or_else(|| anyhow::anyhow!("archive table not readable"))?;
            Ok(rage_formats::clip::parse_ycd(&rpf.read_resource(entry)?)?)
        }
        Node::Rpf9File(rpf, i) => {
            let (system, graphics) = crate::rpf9::resource(&rpf, i)?;
            Ok(rage_formats::clip6::parse(&rage_resource::Resource { version: 0, system, graphics })?)
        }
        _ => anyhow::bail!("{vpath} is not a file inside an archive"),
    }
}

/// GTA IV's twist and roll helpers (`Char_L_ForeTwist`, `L_ArmRoll`, …) are
/// moved by the game, not by animations: each rests where an animated sibling
/// bone rests (the forearm, the upper arm). Without a track of their own they
/// turn with that sibling, so skin weighted to them follows the limb. Only
/// for GTA IV skeletons (`Char_…` bones); GTA V's helpers have expressions.
///
/// A twist or roll helper turned against its sibling at rest (the forearm
/// twist, about 20° about the arm) keeps that turn: the returned offset per
/// bone (sibling's rest⁻¹ × own rest) follows the sibling's animated rotation.
fn follow_twist_bones(skeleton: &Skeleton, tracks: &mut [[Option<usize>; 3]]) -> Vec<Option<[f32; 4]>> {
    let mut offsets = vec![None; tracks.len()];
    if skeleton.find_name("Char_Pelvis").is_none() {
        return offsets;
    }
    let bones = &skeleton.bones;
    for (i, b) in bones.iter().enumerate() {
        if tracks[i][1].is_some() {
            continue;
        }
        let lower = b.name.to_ascii_lowercase();
        let helper = lower.contains("twist") || lower.contains("roll");
        let near = |o: &rage_formats::drawable::Bone| {
            let dt: f32 = (0..3).map(|k| (b.translation[k] - o.translation[k]).powi(2)).sum();
            let dot: f32 = (0..4).map(|k| b.rotation[k] * o.rotation[k]).sum();
            dt < 0.03 * 0.03 && (helper || dot.abs() > 0.999)
        };
        let sibling = (0..bones.len())
            .find(|&j| j != i && bones[j].parent == b.parent && tracks[j][1].is_some() && near(&bones[j]));
        if let Some(j) = sibling {
            tracks[i][1] = tracks[j][1];
            let r = bones[j].rotation;
            let offset = crate::expr::quat_mul([-r[0], -r[1], -r[2], r[3]], b.rotation);
            // Only worth applying when the rests differ.
            if offset[3].abs() < 0.9999 {
                offsets[i] = Some(offset);
            }
        }
    }
    offsets
}

/// Which animation tracks drive which skeleton bones.
pub struct Binding {
    /// Per bone: translation, rotation and scale track indices.
    tracks: Vec<[Option<usize>; 3]>,
    /// Per bone: a turn after the animated rotation (helpers following a
    /// sibling, see [`follow_twist_bones`]).
    rotation_offsets: Vec<Option<[f32; 4]>>,
    /// Inverse bind pose per bone.
    inverse_bind: Vec<Mat4>,
    /// The ped's expressions bound to this skeleton and animation.
    programs: Vec<crate::expr::Program>,
    parents: Vec<Option<usize>>,
}

impl Binding {
    pub fn new(skeleton: &Skeleton, animation: &Animation) -> Self {
        let mut tracks = vec![[None; 3]; skeleton.bones.len()];
        for (i, t) in animation.tracks.iter().enumerate() {
            let found = if t.bone_hash != 0 { skeleton.find_hash(t.bone_hash) } else { skeleton.find_tag(t.bone) };
            let Some(b) = found else { continue };
            let slot = match t.track {
                TRACK_BONE_TRANSLATION => 0,
                TRACK_BONE_ROTATION => 1,
                TRACK_BONE_SCALE => 2,
                _ => continue,
            };
            tracks[b][slot] = Some(i);
        }
        let rotation_offsets = follow_twist_bones(skeleton, &mut tracks);
        let inverse_bind = skeleton.world_transforms().iter().map(math::inverse_affine).collect();
        let parents =
            skeleton.bones.iter().enumerate().map(|(i, b)| usize::try_from(b.parent).ok().filter(|&p| p < i)).collect();
        Self { tracks, rotation_offsets, inverse_bind, programs: Vec::new(), parents }
    }

    /// Also runs the ped's expressions each frame (face and helper bones).
    pub fn with_expressions(
        mut self,
        skeleton: &Skeleton,
        animation: &Animation,
        expressions: &[rage_formats::expression::Expression],
    ) -> Self {
        self.programs = expressions.iter().map(|e| crate::expr::Program::new(e, skeleton, animation)).collect();
        self
    }

    /// How many bones the animation moves.
    pub fn animated_bones(&self) -> usize {
        self.tracks.iter().filter(|t| t.iter().any(Option::is_some)).count()
    }

    /// Skinning matrices (posed world × inverse bind) at a fractional frame.
    pub fn skin(&self, skeleton: &Skeleton, animation: &Animation, frame: f32) -> Vec<Mat4> {
        self.skin_with(skeleton, animation, frame, crate::expr::Controls::new())
    }

    /// Like [`Binding::skin`], with control values the expressions start
    /// from (RDR2 face shapes).
    pub fn skin_with(
        &self,
        skeleton: &Skeleton,
        animation: &Animation,
        frame: f32,
        mut controls: crate::expr::Controls,
    ) -> Vec<Mat4> {
        let rest: Vec<Local> = skeleton
            .bones
            .iter()
            .map(|b| Local { translation: b.translation, rotation: b.rotation, scale: b.scale })
            .collect();
        let mut pose: Vec<Local> = rest
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let [t, rot, s] = self.tracks.get(i).copied().unwrap_or_default();
                let value = |track: Option<usize>| track.and_then(|k| animation.value(k, frame));
                Local {
                    translation: value(t).map_or(r.translation, |v| [v[0], v[1], v[2]]),
                    rotation: match (value(rot), self.rotation_offsets.get(i).copied().flatten()) {
                        (Some(q), Some(offset)) => crate::expr::quat_mul(q, offset),
                        (Some(q), None) => q,
                        (None, _) => r.rotation,
                    },
                    scale: value(s).map_or(r.scale, |v| [v[0], v[1], v[2]]),
                }
            })
            .collect();
        if !self.programs.is_empty() {
            for p in &self.programs {
                p.run(&mut pose, &rest, &self.parents, animation, frame, &mut controls);
            }
        }
        let mut world: Vec<Mat4> = Vec::with_capacity(skeleton.bones.len());
        for (i, (bone, l)) in skeleton.bones.iter().zip(&pose).enumerate() {
            let local = math::from_trs(l.translation, l.rotation, l.scale);
            let w = match usize::try_from(bone.parent).ok().filter(|&p| p < i) {
                Some(p) => math::mul(&world[p], &local),
                None => local,
            };
            world.push(w);
        }
        world.iter().zip(&self.inverse_bind).map(|(w, ib)| math::mul(w, ib)).collect()
    }
}

/// Applies skinning to a vertex (position or direction with `w = 0`).
pub fn skin_point(skin: &[Mat4], indices: [u16; 4], weights: [f32; 4], p: [f32; 3], direction: bool) -> [f32; 3] {
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return p;
    }
    let mut out = [0.0f32; 3];
    for k in 0..4 {
        if weights[k] <= 0.0 {
            continue;
        }
        let Some(m) = skin.get(indices[k] as usize) else { continue };
        let v = if direction { math::transform_dir(m, p) } else { math::transform_point(m, p) };
        for c in 0..3 {
            out[c] += v[c] * weights[k] / total;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rage_formats::clip::BoneTrack;
    use rage_formats::drawable::Bone;

    #[test]
    fn twist_helpers_keep_their_turn() {
        let bone = |name: &str, tag, parent, translation, rotation| Bone {
            name: name.into(),
            tag,
            parent,
            translation,
            rotation,
            scale: [1.0; 3],
        };
        // The twist rests on the forearm, turned 40° about the arm (X).
        let (s, c) = (20f32.to_radians().sin(), 20f32.to_radians().cos());
        let skeleton = Skeleton {
            bones: vec![
                bone("Char_Pelvis", 0, -1, [0.0; 3], [0.0, 0.0, 0.0, 1.0]),
                bone("Char_R_Forearm", 1, 0, [0.3, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]),
                bone("Char_R_ForeTwist", 2, 0, [0.3, 0.0, 0.0], [s, 0.0, 0.0, c]),
            ],
        };
        // The forearm turns 90° about Z.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let animation = Animation::from_frames(
            1,
            0.0,
            vec![BoneTrack { bone: 1, format: 1, track: TRACK_BONE_ROTATION, ..Default::default() }],
            vec![vec![[0.0, 0.0, h, h]]],
        );
        let binding = Binding::new(&skeleton, &animation);
        let skin = binding.skin(&skeleton, &animation, 0.0);
        // The twist's skin matrix moves its vertices as the forearm's do.
        let p = [0.6, 0.1, 0.0];
        let (a, b) = (math::transform_point(&skin[1], p), math::transform_point(&skin[2], p));
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-5, "{a:?} {b:?}");
        }
    }

    fn bone(name: &str, tag: u16, parent: i16, translation: [f32; 3]) -> Bone {
        Bone { name: name.into(), tag, parent, translation, rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] }
    }

    fn chain() -> Skeleton {
        Skeleton {
            bones: vec![
                bone("root", 10, -1, [0.0; 3]),
                bone("mid", 11, 0, [1.0, 0.0, 0.0]),
                bone("tip", 12, 1, [1.0, 0.0, 0.0]),
            ],
        }
    }

    fn track(bone: u16, track: u8, format: u8) -> BoneTrack {
        BoneTrack { bone, format, track, ..Default::default() }
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn at_rest_every_skin_matrix_is_the_identity() {
        let skeleton = chain();
        let animation = Animation::empty();
        let binding = Binding::new(&skeleton, &animation);
        assert_eq!(binding.animated_bones(), 0);
        for m in binding.skin(&skeleton, &animation, 0.0) {
            for (got, want) in m.iter().zip(math::IDENTITY) {
                assert!((got - want).abs() < 1e-5, "{m:?}");
            }
        }
    }

    #[test]
    fn a_moved_bone_carries_its_children() {
        let skeleton = chain();
        let animation = Animation::from_frames(
            1,
            0.0,
            vec![track(11, TRACK_BONE_TRANSLATION, 0)],
            vec![vec![[1.0, 2.0, 0.0, 0.0]]],
        );
        let binding = Binding::new(&skeleton, &animation);
        assert_eq!(binding.animated_bones(), 1);
        let skin = binding.skin(&skeleton, &animation, 0.0);
        assert!(close(math::transform_point(&skin[0], [5.0, 5.0, 5.0]), [5.0, 5.0, 5.0]));
        assert!(close(math::transform_point(&skin[1], [0.0; 3]), [0.0, 2.0, 0.0]));
        assert!(close(math::transform_point(&skin[2], [0.0; 3]), [0.0, 2.0, 0.0]));
    }

    #[test]
    fn rotation_and_scale_tracks_pose_the_bone() {
        let skeleton = chain();
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let animation = Animation::from_frames(
            1,
            0.0,
            vec![track(10, TRACK_BONE_ROTATION, 1), track(11, TRACK_BONE_SCALE, 0)],
            vec![vec![[0.0, 0.0, h, h]], vec![[2.0, 2.0, 2.0, 0.0]]],
        );
        let skin = Binding::new(&skeleton, &animation).skin(&skeleton, &animation, 0.0);
        assert!(close(math::transform_point(&skin[0], [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        assert!(close(math::transform_point(&skin[2], [0.0; 3]), [0.0, -1.0, 0.0]));
        assert!(close(math::transform_point(&skin[1], [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn frames_in_between_are_interpolated() {
        let skeleton = chain();
        let animation = Animation::from_frames(
            2,
            1.0,
            vec![track(11, TRACK_BONE_TRANSLATION, 0)],
            vec![vec![[1.0, 0.0, 0.0, 0.0], [1.0, 4.0, 0.0, 0.0]]],
        );
        let binding = Binding::new(&skeleton, &animation);
        let skin = binding.skin(&skeleton, &animation, 0.5);
        assert!(close(math::transform_point(&skin[1], [0.0; 3]), [0.0, 2.0, 0.0]));
    }

    #[test]
    fn tracks_find_their_bone_by_tag_or_by_name_hash_and_other_tracks_are_ignored() {
        let skeleton = chain();
        let by_hash = BoneTrack {
            bone: 0,
            bone_hash: rage_core::hash::joaat("tip"),
            format: 0,
            track: TRACK_BONE_TRANSLATION,
            kind_hash: 0,
        };
        let unknown_bone = track(99, TRACK_BONE_TRANSLATION, 0);
        let mover = track(10, 5, 0);
        let animation = Animation::from_frames(
            1,
            0.0,
            vec![by_hash, unknown_bone, mover, track(10, TRACK_BONE_SCALE, 0)],
            vec![vec![[0.0; 4]]; 4],
        );
        let binding = Binding::new(&skeleton, &animation);
        assert_eq!(binding.tracks, [[None, None, Some(3)], [None; 3], [Some(0), None, None]]);
        assert_eq!(binding.animated_bones(), 2);
    }

    #[test]
    fn expressions_move_bones_after_the_tracks() {
        use rage_formats::expression::{Expression, Op, Stream, Track};
        let skeleton = chain();
        let animation = Animation::empty();
        let ops =
            vec![Op::Push([0.0, 3.0, 0.0, 0.0]), Op::Track { kind: 0x26, track: 0, component: 0, defaults: false }];
        let expression = Expression {
            name: "e".into(),
            tracks: vec![Track { bone: 12, track: 0, format: 0 }],
            streams: vec![Stream { name: 0, ops }],
            variables: 0,
        };
        let binding = Binding::new(&skeleton, &animation).with_expressions(&skeleton, &animation, &[expression]);
        let skin = binding.skin(&skeleton, &animation, 0.0);
        assert!(close(math::transform_point(&skin[2], [0.0; 3]), [-1.0, 3.0, 0.0]));
        assert!(close(math::transform_point(&skin[1], [0.0; 3]), [0.0; 3]));
    }

    #[test]
    fn helpers_with_the_same_rest_as_their_sibling_follow_it_without_an_offset() {
        let mut skeleton = Skeleton {
            bones: vec![
                bone("Char_Pelvis", 0, -1, [0.0; 3]),
                bone("Char_L_Forearm", 1, 0, [0.3, 0.0, 0.0]),
                bone("Char_L_ForeTwist", 2, 0, [0.3, 0.0, 0.0]),
            ],
        };
        let mut tracks = vec![[None; 3], [None, Some(0), None], [None; 3]];
        let offsets = follow_twist_bones(&skeleton, &mut tracks);
        assert_eq!(tracks[2][1], Some(0));
        assert_eq!(offsets, [None, None, None]);
        // Far from every sibling, a helper keeps still.
        skeleton.bones[2].translation = [0.9, 0.0, 0.0];
        let mut tracks = vec![[None; 3], [None, Some(0), None], [None; 3]];
        follow_twist_bones(&skeleton, &mut tracks);
        assert_eq!(tracks[2][1], None);
    }

    #[test]
    fn only_gta4_skeletons_have_their_helpers_followed() {
        let skeleton = Skeleton {
            bones: vec![bone("root", 0, -1, [0.0; 3]), bone("arm", 1, 0, [0.0; 3]), bone("arm_twist", 2, 0, [0.0; 3])],
        };
        let mut tracks = vec![[None; 3], [None, Some(0), None], [None; 3]];
        assert_eq!(follow_twist_bones(&skeleton, &mut tracks), [None, None, None]);
        assert_eq!(tracks[2][1], None);
    }

    #[test]
    fn a_helper_with_a_track_of_its_own_keeps_it() {
        let skeleton = Skeleton {
            bones: vec![
                bone("Char_Pelvis", 0, -1, [0.0; 3]),
                bone("Char_L_Forearm", 1, 0, [0.3, 0.0, 0.0]),
                bone("Char_L_ForeTwist", 2, 0, [0.3, 0.0, 0.0]),
            ],
        };
        let mut tracks = vec![[None; 3], [None, Some(0), None], [None, Some(1), None]];
        follow_twist_bones(&skeleton, &mut tracks);
        assert_eq!(tracks[2][1], Some(1));
    }

    #[test]
    fn skinning_blends_the_matrices_by_weight() {
        let mut up = math::IDENTITY;
        up[13] = 4.0;
        let mut right = math::IDENTITY;
        right[12] = 2.0;
        let skin = [up, right];
        let p = [1.0, 1.0, 1.0];
        assert_eq!(skin_point(&skin, [0, 1, 0, 0], [1.0, 0.0, 0.0, 0.0], p, false), [1.0, 5.0, 1.0]);
        assert_eq!(skin_point(&skin, [0, 1, 0, 0], [0.5, 0.5, 0.0, 0.0], p, false), [2.0, 3.0, 1.0]);
        assert_eq!(skin_point(&skin, [0, 1, 0, 0], [1.0, 3.0, 0.0, 0.0], p, false), [2.5, 2.0, 1.0]);
    }

    #[test]
    fn skinning_a_direction_ignores_the_translation() {
        let mut moved = math::IDENTITY;
        moved[12] = 9.0;
        assert_eq!(skin_point(&[moved], [0; 4], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0], true), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_vertex_without_weight_stays_and_bones_that_do_not_exist_are_skipped() {
        let mut moved = math::IDENTITY;
        moved[12] = 1.0;
        let p = [0.0; 3];
        assert_eq!(skin_point(&[moved], [0; 4], [0.0; 4], p, false), p);
        assert_eq!(skin_point(&[moved], [0; 4], [-1.0, 0.0, 0.0, 0.0], p, false), p);
        assert_eq!(
            skin_point(&[moved], [5, 0, 0, 0], [1.0, 0.0, 0.0, 0.0], p, false),
            [0.0; 3],
            "no bone 5: nothing is added"
        );
        assert_eq!(skin_point(&[moved], [5, 0, 0, 0], [0.5, 0.5, 0.0, 0.0], p, false), [0.5, 0.0, 0.0]);
    }
}
