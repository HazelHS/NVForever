//! A space's reverb as the parameters the reverb processor takes from an I3DL2 preset
//! (`nvf_play::reverb::Preset`; docs/spec-notes/audio.md §14.6) [design:
//! docs/design/baked-room-reverb.md, "Interiors" step 4]. Every value is held to the range
//! DirectSound's 30 presets span, so no baked room sounds stranger than a stock one.
//!
//! - **Room** −1000 mB and **HF reference** 5 kHz, as in every preset; **Diffusion** and
//!   **Density** 100 %, as in most.
//! - **Decay Time**: the low band's decay ([`Estimate::t60`]); **Decay HF Ratio** the high
//!   band's over it.
//! - **Room HF**: what the high band loses against the low over [`BOUNCES`] reflections
//!   off the surfaces met, `BOUNCES · 2000 log10((1 − ā_high) / (1 − ā_low))` mB, and
//!   Generic's −100 [design].
//! - **Reflections Delay**: the first reflections' delay out and back
//!   ([`Estimate::reflections_delay_s`]). **Reflections** fall 6 dB for each doubling of
//!   it, `−400 − 2000 log10(delay / 5 ms)` mB [design: the curve the room presets lie on,
//!   Small Room −400 mB at 5 ms, Medium Room −1000 at 10, Large Room −1600 at 20, Large
//!   Hall −2000 at 30].
//! - **Reverb Delay**: 1.5 × the reflections' delay [design: the room presets' ratio].
//!   **Reverb**: the reverberant level against the direct sound at 1 m,
//!   `1000 log10(16π T / (0.161 V))` mB [documented: textbook room acoustics, the
//!   diffuse field of absorption area `A = 0.161 V / T`], less [`REVERB_OFFSET`], which
//!   puts a small room of 50 m³ ringing 1.1 s at Small Room's +500 [design].

use crate::estimate::Estimate;
use serde::Serialize;

/// Reflections over which the high band's loss is counted for Room HF [design].
pub const BOUNCES: f32 = 4.0;
/// Taken off the reverberant level [design: Small Room's +500 mB at 50 m³ and 1.1 s].
pub const REVERB_OFFSET: f32 = 337.0;

/// The ranges of DirectSound's 30 I3DL2 presets [documented: dsound.h, the values
/// `nvf_play::reverb::PRESETS` holds].
pub const DECAY: (f32, f32) = (0.17, 10.05);
pub const HF_RATIO: (f32, f32) = (0.10, 1.50);
pub const ROOM_HF: (f32, f32) = (-6000.0, 0.0);
pub const REFLECTIONS: (f32, f32) = (-10000.0, 429.0);
pub const REFLECTIONS_DELAY: (f32, f32) = (0.001, 0.300);
pub const REVERB: (f32, f32) = (-2514.0, 1700.0);
pub const REVERB_DELAY: (f32, f32) = (0.002, 0.100);

/// The parameters of one space, in `DSFXI3DL2Reverb`'s units: millibels, seconds and
/// percent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Params {
    pub room: i32,
    pub room_hf: i32,
    pub decay_time: f32,
    pub decay_hf_ratio: f32,
    pub reflections: i32,
    pub reflections_delay: f32,
    pub reverb: i32,
    pub reverb_delay: f32,
    pub diffusion: f32,
    pub density: f32,
    pub hf_reference: f32,
}

fn within(x: f32, (lo, hi): (f32, f32)) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        lo
    }
}

impl Params {
    pub fn from_estimate(e: &Estimate) -> Params {
        let decay = within(e.t60[0], DECAY);
        let hf_ratio = within(e.hf_ratio, HF_RATIO);
        let [lo, hi] = e.absorption;
        let room_hf = within(-100.0 + BOUNCES * 2000.0 * ((1.0 - hi) / (1.0 - lo)).log10(), ROOM_HF);
        let delay = within(e.reflections_delay_s, REFLECTIONS_DELAY);
        let reflections = within(-400.0 - 2000.0 * (delay / 0.005).log10(), REFLECTIONS);
        let reverb_delay = within(1.5 * delay, REVERB_DELAY);
        let level = 1000.0 * (16.0 * std::f32::consts::PI * decay / (0.161 * e.volume_m3.max(1.0))).log10();
        let reverb = within(level - REVERB_OFFSET, REVERB);
        Params {
            room: -1000,
            room_hf: room_hf.round() as i32,
            decay_time: decay,
            decay_hf_ratio: hf_ratio,
            reflections: reflections.round() as i32,
            reflections_delay: delay,
            reverb: reverb.round() as i32,
            reverb_delay,
            diffusion: 100.0,
            density: 100.0,
            hf_reference: 5000.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn est(volume_m3: f32, t60: [f32; 2], absorption: [f32; 2], delay: f32) -> Estimate {
        Estimate {
            points: 1,
            volume_m3,
            surface_m2: 1.0,
            mean_free_path_m: 1.0,
            escape: 0.0,
            absorption,
            sabine_t60: t60,
            eyring_t60: t60,
            t60,
            hf_ratio: t60[1] / t60[0],
            early_m: delay * 343.0 / 2.0,
            reflections_delay_s: delay,
            materials: Vec::new(),
        }
    }

    #[test]
    fn a_small_room_lands_on_small_room() {
        let p = Params::from_estimate(&est(50.0, [1.1, 0.913], [0.05, 0.05], 0.005));
        assert_eq!((p.room, p.reflections, p.reverb), (-1000, -400, 500));
        assert!((p.decay_time - 1.1).abs() < 1e-6 && (p.decay_hf_ratio - 0.83).abs() < 0.001);
        assert!((p.reverb_delay - 0.0075).abs() < 1e-6 && p.room_hf == -100);
    }

    #[test]
    fn bigger_and_farther_is_quieter_and_soft_surfaces_dull_it() {
        let small = Params::from_estimate(&est(50.0, [1.1, 1.0], [0.05, 0.05], 0.005));
        let hall = Params::from_estimate(&est(2000.0, [1.8, 1.4], [0.05, 0.05], 0.03));
        assert!(hall.reverb < small.reverb && hall.reflections < small.reflections);
        assert_eq!(hall.reflections, -1956);
        let cloth = Params::from_estimate(&est(50.0, [0.4, 0.2], [0.15, 0.6], 0.005));
        assert!(cloth.room_hf < -2000, "{cloth:?}");
    }

    #[test]
    fn everything_stays_in_the_presets_range() {
        for e in [est(0.0, [0.0, 0.0], [0.0, 0.0], 0.0), est(1e9, [99.0, 1.0], [0.0, 0.99], 9.0), est(1.0, [f32::NAN, 1.0], [0.5, 0.5], f32::NAN)] {
            let p = Params::from_estimate(&e);
            assert!(p.decay_time >= DECAY.0 && p.decay_time <= DECAY.1, "{p:?}");
            assert!(p.decay_hf_ratio >= HF_RATIO.0 && p.decay_hf_ratio <= HF_RATIO.1, "{p:?}");
            assert!((ROOM_HF.0..=ROOM_HF.1).contains(&(p.room_hf as f32)), "{p:?}");
            assert!((REFLECTIONS.0..=REFLECTIONS.1).contains(&(p.reflections as f32)), "{p:?}");
            assert!((REVERB.0..=REVERB.1).contains(&(p.reverb as f32)), "{p:?}");
            assert!(p.reflections_delay >= REFLECTIONS_DELAY.0 && p.reverb_delay <= REVERB_DELAY.1, "{p:?}");
        }
    }
}
