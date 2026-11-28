//! The flying camera of the model and map views: W A S D and Q E move it,
//! dragging looks around, the wheel sets how fast it is.

use std::collections::HashSet;
use std::time::Instant;

use openrage_app::render::{self, Camera};

const MOVE_KEYS: [&str; 6] = ["w", "a", "s", "d", "q", "e"];
/// With Shift.
const FAST: f32 = 4.0;
/// How much a notch of the wheel changes the speed.
const NOTCH: f32 = 1.25;
/// Metres a second.
const SLOWEST: f32 = 0.02;
const FASTEST: f32 = 20_000.0;

pub struct Fly {
    pub eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    /// Metres a second.
    speed: f32,
    /// Movement keys held down (lower-case), and whether Shift is held.
    keys: HashSet<String>,
    fast: bool,
    last_tick: Instant,
}

impl Fly {
    /// Starts where a camera is; `size` is how large what it looks at is.
    pub fn new(camera: &Camera, size: f32) -> Self {
        let f = camera.forward;
        Self {
            eye: camera.eye,
            yaw: f[1].atan2(f[0]),
            pitch: f[2].clamp(-1.0, 1.0).asin(),
            speed: (size * 0.35).clamp(SLOWEST, FASTEST),
            keys: HashSet::new(),
            fast: false,
            last_tick: Instant::now(),
        }
    }

    pub fn camera(&self, radius: f32) -> Camera {
        render::fly_camera(self.eye, self.yaw, self.pitch, radius)
    }

    /// Dragging, in pixels.
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.005;
        self.pitch = (self.pitch - dy * 0.005).clamp(-1.55, 1.55);
    }

    /// The wheel; `delta` is 120 for a notch.
    pub fn wheel(&mut self, delta: f32) {
        self.speed = (self.speed * NOTCH.powf(delta / 120.0)).clamp(SLOWEST, FASTEST);
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.clamp(SLOWEST, FASTEST);
    }

    /// How fast it is, to show.
    pub fn speed_text(&self) -> String {
        match self.speed {
            v if v >= 1000.0 => format!("{:.1} km/s", v / 1000.0),
            v if v >= 10.0 => format!("{v:.0} m/s"),
            v => format!("{v:.2} m/s"),
        }
    }

    /// Whether the key moves the camera.
    pub fn key_down(&mut self, key: &str, shift: bool) -> bool {
        self.fast = shift;
        let moves = MOVE_KEYS.contains(&key);
        if moves {
            if self.keys.is_empty() {
                self.last_tick = Instant::now();
            }
            self.keys.insert(key.to_owned());
        }
        moves
    }

    /// Whether a key is still held.
    pub fn key_up(&mut self, key: &str, shift: bool) -> bool {
        self.fast = shift;
        self.keys.remove(key);
        !self.keys.is_empty()
    }

    pub fn release(&mut self) {
        self.keys.clear();
    }

    /// Moves as long as the time since the last call.
    pub fn tick(&mut self) {
        let dt = self.last_tick.elapsed().as_secs_f32().min(0.1);
        self.last_tick = Instant::now();
        let held = |k: &str| f32::from(u8::from(self.keys.contains(k)));
        let (ahead, side, up) = (held("w") - held("s"), held("d") - held("a"), held("e") - held("q"));
        let camera = self.camera(1.0);
        let step = self.speed * if self.fast { FAST } else { 1.0 } * dt;
        for k in 0..3 {
            let up = if k == 2 { up } else { 0.0 };
            self.eye[k] += (camera.forward[k] * ahead + camera.right[k] * side + up) * step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly() -> Fly {
        Fly::new(&render::fly_camera([1.0, 2.0, 3.0], 0.5, -0.2, 10.0), 100.0)
    }

    #[test]
    fn it_starts_where_the_camera_was() {
        let from = render::fly_camera([1.0, 2.0, 3.0], 0.5, -0.2, 10.0);
        let now = fly().camera(10.0);
        assert_eq!(now.eye, from.eye);
        assert!((0..3).all(|k| (now.forward[k] - from.forward[k]).abs() < 1e-5));
    }

    #[test]
    fn the_wheel_changes_the_speed() {
        let mut f = fly();
        let before = f.speed;
        f.wheel(120.0);
        assert!((f.speed / before - NOTCH).abs() < 1e-5);
        (0..500).for_each(|_| f.wheel(120.0));
        assert_eq!(f.speed, FASTEST);
        (0..500).for_each(|_| f.wheel(-120.0));
        assert_eq!(f.speed, SLOWEST);
    }

    #[test]
    fn keys() {
        let mut f = fly();
        assert!(!f.key_down("x", false));
        assert!(f.key_down("w", false) && f.key_down("a", true));
        assert!(f.key_up("w", false));
        assert!(!f.key_up("a", false));
    }

    fn long_ago(f: &mut Fly) {
        f.last_tick = Instant::now().checked_sub(std::time::Duration::from_millis(500)).expect("an old instant");
    }

    fn level(eye: [f32; 3]) -> Fly {
        Fly::new(&render::fly_camera(eye, 0.0, 0.0, 10.0), 100.0)
    }

    #[test]
    fn a_new_camera_gets_a_speed_from_the_size_of_the_scene() {
        let camera = render::fly_camera([0.0; 3], 0.0, 0.0, 10.0);
        assert!((Fly::new(&camera, 100.0).speed - 35.0).abs() < 1e-4);
        assert_eq!(Fly::new(&camera, 0.0).speed, SLOWEST);
        assert_eq!(Fly::new(&camera, 1e9).speed, FASTEST);
    }

    #[test]
    fn a_new_camera_keeps_the_direction_it_looked_in() {
        let f = Fly::new(&render::fly_camera([0.0; 3], 1.0, 0.5, 10.0), 10.0);
        assert!((f.yaw - 1.0).abs() < 1e-5 && (f.pitch - 0.5).abs() < 1e-5);
    }

    #[test]
    fn dragging_turns_the_view_and_stops_short_of_straight_up() {
        let mut f = level([0.0; 3]);
        f.look(100.0, 0.0);
        assert!((f.yaw + 0.5).abs() < 1e-6);
        f.look(0.0, -1e6);
        assert_eq!(f.pitch, 1.55);
        f.look(0.0, 1e6);
        assert_eq!(f.pitch, -1.55);
    }

    #[test]
    fn the_speed_is_set_within_its_limits() {
        let mut f = level([0.0; 3]);
        f.set_speed(5.0);
        assert_eq!(f.speed, 5.0);
        f.set_speed(0.0);
        assert_eq!(f.speed, SLOWEST);
        f.set_speed(1e9);
        assert_eq!(f.speed, FASTEST);
    }

    #[test]
    fn the_speed_is_written_with_a_fitting_unit() {
        let mut f = level([0.0; 3]);
        let text = |f: &mut Fly, v: f32| {
            f.set_speed(v);
            f.speed_text()
        };
        assert_eq!(text(&mut f, 0.5), "0.50 m/s");
        assert_eq!(text(&mut f, 12.4), "12 m/s");
        assert_eq!(text(&mut f, 10.0), "10 m/s");
        assert_eq!(text(&mut f, 1500.0), "1.5 km/s");
    }

    #[test]
    fn only_the_movement_keys_are_remembered() {
        let mut f = level([0.0; 3]);
        for key in MOVE_KEYS {
            assert!(f.key_down(key, false), "{key}");
        }
        assert_eq!(f.keys.len(), 6);
        assert!(!f.key_down("x", true));
        assert_eq!(f.keys.len(), 6);
        assert!(f.fast);
    }

    #[test]
    fn releasing_every_key_ends_the_movement() {
        let mut f = level([0.0; 3]);
        f.key_down("w", false);
        f.key_down("d", false);
        assert!(f.key_up("w", false));
        f.release();
        assert!(f.keys.is_empty());
        assert!(!f.key_up("d", true) && f.fast);
    }

    #[test]
    fn a_tick_without_keys_stays_where_it_is() {
        let mut f = level([1.0, 2.0, 3.0]);
        long_ago(&mut f);
        f.tick();
        assert_eq!(f.eye, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn forward_moves_along_the_view_for_at_most_a_tenth_of_a_second() {
        let mut f = level([0.0; 3]);
        f.set_speed(10.0);
        f.key_down("w", false);
        long_ago(&mut f);
        f.tick();
        assert!((f.eye[0] - 1.0).abs() < 1e-4, "{:?}", f.eye);
        assert!(f.eye[1].abs() < 1e-4 && f.eye[2].abs() < 1e-4);
    }

    #[test]
    fn backward_and_sideways_keys_cancel_or_turn_the_direction() {
        let mut f = level([0.0; 3]);
        f.set_speed(10.0);
        f.key_down("w", false);
        f.key_down("s", false);
        long_ago(&mut f);
        f.tick();
        assert!(f.eye.iter().all(|v| v.abs() < 1e-6));
        f.release();
        f.key_down("d", false);
        long_ago(&mut f);
        f.tick();
        assert!((f.eye[1] + 1.0).abs() < 1e-4 && f.eye[0].abs() < 1e-4, "{:?}", f.eye);
    }

    #[test]
    fn up_and_down_keys_move_along_the_vertical_axis() {
        let mut f = level([0.0; 3]);
        f.set_speed(10.0);
        f.key_down("e", false);
        long_ago(&mut f);
        f.tick();
        assert!((f.eye[2] - 1.0).abs() < 1e-4 && f.eye[0].abs() < 1e-4);
        f.release();
        f.key_down("q", false);
        long_ago(&mut f);
        f.tick();
        assert!(f.eye[2].abs() < 1e-4);
    }

    #[test]
    fn shift_moves_four_times_as_fast() {
        let mut f = level([0.0; 3]);
        f.set_speed(10.0);
        f.key_down("w", true);
        long_ago(&mut f);
        f.tick();
        assert!((f.eye[0] - 4.0).abs() < 1e-4, "{:?}", f.eye);
    }
}
