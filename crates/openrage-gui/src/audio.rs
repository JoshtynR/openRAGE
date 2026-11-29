//! Playing decoded sounds and drawing their waveform.

use std::cell::Cell;
use std::num::NonZero;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rage_formats::awc::Pcm;

/// Plays decoded samples without copying them.
struct Samples {
    pcm: Arc<Pcm>,
    next: usize,
}

impl Samples {
    fn channel_count(&self) -> usize {
        self.pcm.channels.max(1) as usize
    }
}

impl Iterator for Samples {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        let sample = *self.pcm.samples.get(self.next)?;
        self.next += 1;
        Some(rodio::Sample::from(sample) / 32768.0)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.pcm.samples.len().saturating_sub(self.next);
        (left, Some(left))
    }
}

impl rodio::Source for Samples {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        NonZero::new(self.pcm.channels).unwrap_or(NonZero::<u16>::MIN)
    }

    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(self.pcm.sample_rate).unwrap_or(NonZero::<u32>::MIN)
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.pcm.duration_secs()))
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        // At the rate the sound is played at (1 Hz for a rate of 0).
        let frame = (pos.as_secs_f64() * f64::from(self.sample_rate().get())) as usize;
        self.next = frame.saturating_mul(self.channel_count()).min(self.pcm.samples.len());
        Ok(())
    }
}

/// Something playing, opened on first use and kept while it plays.
pub struct Output {
    pcm: Arc<Pcm>,
    player: Player,
}

enum Player {
    Device {
        player: rodio::Player,
        _sink: rodio::MixerDeviceSink,
    },
    /// No sound: a clock. Where it stood, and since when it runs.
    Clock(Cell<(Duration, Option<Instant>)>),
}

impl Output {
    /// Starts playing `pcm` from `start`.
    pub fn play(pcm: Arc<Pcm>, start: Duration) -> Result<Self, String> {
        let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?;
        sink.log_on_drop(false);
        let player = rodio::Player::connect_new(sink.mixer());
        player.append(Samples { pcm: Arc::clone(&pcm), next: 0 });
        if !start.is_zero() {
            let _ = player.try_seek(start);
        }
        player.play();
        Ok(Self { pcm, player: Player::Device { player, _sink: sink } })
    }

    /// The same without sound, for what is not only heard.
    pub fn silent(pcm: Arc<Pcm>, start: Duration) -> Self {
        Self { pcm, player: Player::Clock(Cell::new((start, Some(Instant::now())))) }
    }

    pub fn pcm(&self) -> &Arc<Pcm> {
        &self.pcm
    }

    pub fn is_playing(&self) -> bool {
        match &self.player {
            Player::Device { player: p, .. } => !p.is_paused() && !p.empty(),
            Player::Clock(c) => c.get().1.is_some() && !self.finished(),
        }
    }

    pub fn finished(&self) -> bool {
        match &self.player {
            Player::Device { player: p, .. } => p.empty(),
            Player::Clock(_) => self.position().as_secs_f32() >= self.pcm.duration_secs(),
        }
    }

    pub fn pause(&self) {
        match &self.player {
            Player::Device { player: p, .. } => p.pause(),
            Player::Clock(c) => c.set((self.position(), None)),
        }
    }

    pub fn resume(&self) {
        match &self.player {
            Player::Device { player: p, .. } => p.play(),
            Player::Clock(c) => c.set((self.position(), Some(Instant::now()))),
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Player::Device { player: p, .. } = &self.player {
            p.set_volume(volume);
        }
    }

    pub fn seek(&self, pos: Duration) {
        match &self.player {
            Player::Device { player: p, .. } => {
                let _ = p.try_seek(pos);
            }
            Player::Clock(c) => c.set((pos, c.get().1.map(|_| Instant::now()))),
        }
    }

    pub fn position(&self) -> Duration {
        match &self.player {
            Player::Device { player: p, .. } => p.get_pos(),
            Player::Clock(c) => {
                let (at, since) = c.get();
                at + since.map_or(Duration::ZERO, |s| s.elapsed())
            }
        }
    }
}

/// Draws the waveform (peak per column, channels mixed) as RGBA with a
/// transparent background.
pub fn waveform(pcm: &Pcm, width: usize, height: usize, color: [u8; 3]) -> Vec<u8> {
    let (w, h) = (width.max(1), height.max(2));
    let mut out = vec![0u8; w * h * 4];
    let channels = pcm.channels.max(1) as usize;
    let frames = pcm.samples.len() / channels;
    if frames == 0 {
        return out;
    }
    let mid = h as f32 / 2.0;
    for x in 0..w {
        let start = x * frames / w;
        let end = ((x + 1) * frames / w).max(start + 1).min(frames);
        let (mut lo, mut hi) = (0i32, 0i32);
        for f in start..end {
            let v: i32 = pcm.samples[f * channels..f * channels + channels].iter().map(|&s| s as i32).sum::<i32>()
                / channels as i32;
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let top = (mid - hi as f32 / 32768.0 * mid * 0.95).floor().max(0.0) as usize;
        let bottom = (mid - lo as f32 / 32768.0 * mid * 0.95).ceil().min(h as f32 - 1.0) as usize;
        for y in top.min(bottom)..=bottom.max(top) {
            let i = (y * w + x) * 4;
            out[i..i + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;

    #[test]
    fn samples_are_sought_by_frame() {
        let pcm = Arc::new(Pcm { sample_rate: 10, channels: 2, samples: (0..40).map(|i| i * 100).collect() });
        let mut s = Samples { pcm, next: 0 };
        s.try_seek(Duration::from_millis(500)).unwrap();
        assert_eq!(s.next(), Some(1000.0 / 32768.0));
        s.try_seek(Duration::from_secs(9)).unwrap();
        assert_eq!(s.next(), None);
    }

    #[test]
    fn the_clock_of_silence() {
        let pcm = Arc::new(Pcm { sample_rate: 1, channels: 1, samples: vec![0; 10] });
        let o = Output::silent(pcm, Duration::from_secs(3));
        assert!(o.is_playing());
        o.pause();
        o.seek(Duration::from_secs(7));
        assert!(!o.is_playing() && o.position() == Duration::from_secs(7));
        o.seek(Duration::from_secs(10));
        assert!(o.finished());
    }

    fn pcm(sample_rate: u32, channels: u16, samples: Vec<i16>) -> Arc<Pcm> {
        Arc::new(Pcm { sample_rate, channels, samples })
    }

    #[test]
    fn samples_are_scaled_to_the_range_of_one() {
        let mut s = Samples { pcm: pcm(8, 1, vec![-32768, 0, 16384]), next: 0 };
        assert_eq!(s.size_hint(), (3, Some(3)));
        assert_eq!(s.next(), Some(-1.0));
        assert_eq!(s.next(), Some(0.0));
        assert_eq!(s.size_hint(), (1, Some(1)));
        assert_eq!(s.next(), Some(0.5));
        assert_eq!((s.next(), s.size_hint()), (None, (0, Some(0))));
    }

    #[test]
    fn a_source_reports_the_format_of_its_sound() {
        let s = Samples { pcm: pcm(22050, 2, vec![0; 44100]), next: 0 };
        assert_eq!((s.channels().get(), s.sample_rate().get()), (2, 22050));
        assert_eq!(s.current_span_len(), None);
        assert_eq!(s.total_duration(), Some(Duration::from_secs(1)));
    }

    #[test]
    fn a_damaged_format_without_channels_or_rate_is_read_as_mono_at_one_hertz() {
        let mut s = Samples { pcm: pcm(0, 0, vec![0; 4]), next: 0 };
        assert_eq!((s.channels().get(), s.sample_rate().get()), (1, 1));
        s.try_seek(Duration::from_secs(2)).unwrap();
        assert_eq!(s.next, 2, "seeking goes by the rate it is played at, one frame a second");
        assert_eq!(s.channel_count(), 1);
    }

    #[test]
    fn silence_remembers_its_sound_and_does_not_play_it() {
        let p = pcm(1, 1, vec![0; 10]);
        let o = Output::silent(Arc::clone(&p), Duration::ZERO);
        assert!(Arc::ptr_eq(o.pcm(), &p));
        o.set_volume(0.5);
        o.pause();
        assert!(!o.is_playing() && !o.finished());
    }

    #[test]
    fn a_paused_clock_stands_still_until_it_is_resumed() {
        let o = Output::silent(pcm(1, 1, vec![0; 10]), Duration::from_secs(2));
        o.pause();
        let stopped = o.position();
        assert!(stopped >= Duration::from_secs(2));
        assert_eq!(o.position(), stopped);
        o.resume();
        assert!(o.is_playing());
        assert!(o.position() >= stopped);
    }

    #[test]
    fn seeking_a_paused_clock_keeps_it_paused() {
        let o = Output::silent(pcm(1, 1, vec![0; 10]), Duration::ZERO);
        o.pause();
        o.seek(Duration::from_secs(4));
        assert!(!o.is_playing());
        assert_eq!(o.position(), Duration::from_secs(4));
    }

    #[test]
    fn a_clock_starting_at_the_end_is_finished_and_not_playing() {
        let o = Output::silent(pcm(1, 1, vec![0; 3]), Duration::from_secs(3));
        assert!(o.finished() && !o.is_playing());
    }

    fn pixel(rgba: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * width + x) * 4;
        rgba[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn the_waveform_of_nothing_is_transparent() {
        let out = waveform(&Pcm { sample_rate: 1, channels: 1, samples: Vec::new() }, 4, 6, [1, 2, 3]);
        assert_eq!(out, vec![0; 4 * 6 * 4]);
    }

    #[test]
    fn the_waveform_has_at_least_one_column_and_two_rows() {
        assert_eq!(waveform(&pcm(1, 1, vec![0; 4]), 0, 0, [9; 3]).len(), 8);
    }

    #[test]
    fn a_positive_level_fills_from_its_height_down_to_the_middle_line() {
        let out = waveform(&pcm(1, 1, vec![16384; 4]), 2, 10, [10, 20, 30]);
        for x in 0..2 {
            assert_eq!(pixel(&out, 2, x, 1), [0; 4]);
            for y in 2..=5 {
                assert_eq!(pixel(&out, 2, x, y), [10, 20, 30, 255], "({x}, {y})");
            }
            assert_eq!(pixel(&out, 2, x, 6), [0; 4]);
        }
    }

    #[test]
    fn a_full_negative_level_reaches_the_last_row() {
        let out = waveform(&pcm(1, 1, vec![-32768]), 1, 10, [1, 1, 1]);
        assert_eq!(pixel(&out, 1, 0, 4), [0; 4]);
        assert_eq!(pixel(&out, 1, 0, 5), [1, 1, 1, 255]);
        assert_eq!(pixel(&out, 1, 0, 9), [1, 1, 1, 255]);
    }

    #[test]
    fn opposite_channels_mix_to_a_line_in_the_middle() {
        let out = waveform(&pcm(1, 2, vec![16384, -16384, 16384, -16384]), 1, 10, [7, 7, 7]);
        let lit: Vec<usize> = (0..10).filter(|&y| pixel(&out, 1, 0, y)[3] == 255).collect();
        assert_eq!(lit, vec![5]);
    }

    #[test]
    fn each_column_shows_the_peak_of_its_share_of_the_sound() {
        let out = waveform(&pcm(1, 1, vec![0, 0, 16384, 16384]), 2, 10, [5, 5, 5]);
        let lit = |x: usize| (0..10).filter(|&y| pixel(&out, 2, x, y)[3] == 255).count();
        assert_eq!((lit(0), lit(1)), (1, 4));
    }
}
