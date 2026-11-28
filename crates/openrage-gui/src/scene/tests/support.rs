use std::sync::Arc;

use openrage_app::cutscene::{Actor, Kind};
use openrage_app::models::LoadedModel;
use rage_formats::clip::{Animation, BoneTrack, Clip, ClipDictionary, ClipPart};
use rage_formats::drawable::{Bone, Drawable, Mesh, Skeleton};

use super::super::*;

pub(super) fn actor(kind: Kind, name: &str) -> Actor {
    Actor { kind, name: name.into(), object_type: String::new(), type_file: None }
}

/// A one-part model; `extent` is how far its single triangle reaches along X (none without it); with a skeleton of a
/// root (tag 10) and a head (tag 20) 1.7 m above it.
pub(super) fn model(name: &str, skeleton: bool, extent: f32) -> ModelPreview {
    let mesh = if extent > 0.0 {
        Mesh {
            positions: vec![[0.0; 3], [extent, 0.0, 0.0], [0.0, 1.0, 0.0]],
            indices: vec![0, 1, 2],
            ..Mesh::default()
        }
    } else {
        Mesh::default()
    };
    let drawable = Drawable { name: name.into(), meshes: vec![mesh], ..Drawable::default() };
    let mut loaded = LoadedModel::from_drawables(vec![(name.to_owned(), drawable)]);
    if skeleton {
        let bone = |name: &str, tag, parent, z| Bone {
            name: name.into(),
            tag,
            parent,
            translation: [0.0, 0.0, z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        loaded.skeleton = Some(Skeleton { bones: vec![bone("root", 10, -1, 0.0), bone("head", 20, 0, 1.7)] });
    }
    let look = std::sync::RwLock::new(loaded.default_look());
    let materials = render::Materials::new(&loaded);
    ModelPreview { loaded, look, materials, name: name.to_owned() }
}

/// A track of a root-carried animation: bone 0, `track` as the game numbers it, constant over the clip.
pub(super) fn constant(track: u8, format: u8, value: [f32; 4]) -> (BoneTrack, Vec<[f32; 4]>) {
    (BoneTrack { bone: 0, format, track, ..BoneTrack::default() }, vec![value, value])
}

/// An animation of the given tracks, `duration` seconds long.
pub(super) fn animation(duration: f32, tracks: Vec<(BoneTrack, Vec<[f32; 4]>)>) -> Animation {
    let (tracks, values): (Vec<_>, Vec<_>) = tracks.into_iter().unzip();
    Animation::from_frames(2, duration, tracks, values)
}

/// A mover that stands at `at` (translation track 5, rotation track 6).
pub(super) fn standing(at: [f32; 3], duration: f32) -> Animation {
    animation(duration, vec![constant(5, 0, [at[0], at[1], at[2], 0.0]), constant(6, 1, [0.0, 0.0, 0.0, 1.0])])
}

pub(super) fn clip(name: &str, animation: usize, duration: f32) -> Clip {
    Clip {
        name: name.into(),
        parts: vec![ClipPart { animation, start: 0.0, end: duration, rate: 1.0 }],
        sequential: false,
    }
}

/// One clip per animation, named `clip0`, `clip1`, …
pub(super) fn dictionary(animations: Vec<Animation>) -> ClipDictionary {
    let clips = animations.iter().enumerate().map(|(i, a)| clip(&format!("clip{i}"), i, a.duration)).collect();
    ClipDictionary { clips, animations }
}

pub(super) fn scene_actor_of(dict: &ClipDictionary, kind: Kind, preview: ModelPreview, clip: usize) -> SceneActor {
    let extras = ActorExtras { costumes: Vec::new(), worn: Vec::new(), paint: None };
    scene_actor(&actor(kind, "actor"), dict, preview, clip, extras)
}

pub(super) fn state(dict: ClipDictionary, actors: Vec<SceneActor>) -> State {
    State {
        dict: Arc::new(dict),
        actors,
        camera_clip: None,
        duration: 10.0,
        time: 0.0,
        playing: false,
        last: Instant::now(),
        cut_camera: false,
        view: View::default(),
        bounds: ([-1.0; 3], [1.0; 3]),
        surroundings: Vec::new(),
        show_surroundings: true,
        surroundings_pending: false,
        object_shown: Vec::new(),
        lights: Vec::new(),
        light_clips: Vec::new(),
        brightest_light: 0.0,
        show_lights: false,
        subtitles: Vec::new(),
        audio: None,
        output: None,
        sound_on: false,
        effects: Vec::new(),
        effect_library: Arc::default(),
        timer: slint::Timer::default(),
        fly: None,
        fly_timer: slint::Timer::default(),
        outdoors: None,
        number: 0,
        water_timer: slint::Timer::default(),
        stream: None,
    }
}

thread_local! {
    static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Slint's testing backend (no display, no GPU, no event loop) for this thread.
pub(super) fn headless() {
    if !READY.with(|r| r.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
}
