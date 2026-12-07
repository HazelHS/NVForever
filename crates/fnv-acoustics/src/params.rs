//! A space's reverb as the parameters the reverb processor takes from an I3DL2 preset
//! (`nvf_play::reverb::Preset`; docs/spec-notes/audio.md §14.6) [design:
//! docs/design/baked-room-reverb.md, "Interiors" step 4]. Every value is held to the range
//! DirectSound's 30 presets span, so no baked room sounds stranger than a stock one.
//!
//! - **Room** −1000 mB and **HF reference** 5 kHz, as in every preset; **Diffusion** and
//!   **Density** 100 %, as in most.
//! - **Decay Time**: the low band's decay ([`Estimate::t60`]), spread away from Small
//!   Room's 1.1 s by [`DECAY_SPREAD`] (a shorter room shorter, a longer one longer), so
//!   the rooms of one house differ by ear [design: the measured decays of a house's rooms
//!   lie within a few tenths of a second, which is not heard under a shot]; **Decay HF
//!   Ratio** the high band's over the measured low band's.
//! - **Room HF**: what the high band loses against the low over [`BOUNCES`] reflections
//!   off the surfaces met, `BOUNCES · 2000 log10((1 − ā_high) / (1 − ā_low))` mB, and
//!   Generic's −100 [design].
//! - **Reflections Delay**: the first reflections' delay out and back
//!   ([`Estimate::reflections_delay_s`]). **Reflections** fall 6 dB for each doubling of
//!   it, `−400 − 2000 log10(delay / 5 ms)` mB [design: the curve the room presets lie on,
//!   Small Room −400 mB at 5 ms, Medium Room −1000 at 10, Large Room −1600 at 20, Large
//!   Hall −2000 at 30].
//! - **Reverb Delay**: 1.5 × the reflections' delay [design: the room presets' ratio].
//!   **Reverb**: as the ear expects a room, not as a meter at 1 m from the source would
//!   read it [design]: louder the longer the room rings and the bigger it is,
//!   `REVERB_AT_SMALL + REVERB_PER_DECAY · log10(T / 1.1 s) + REVERB_PER_VOLUME ·
//!   log10(V / 50 m³)` mB, so a small room of 50 m³ ringing 1.1 s lands on Small Room's
//!   +500. The reverberant level against the direct sound at 1 m,
//!   `1000 log10(16π T / (0.161 V))` [documented: textbook room acoustics], falls as a
//!   room grows (the same sound spread over more air), and was the first mapping: the
//!   rooms of a house came out within 5 dB of one another and quieter than the stock
//!   environment, and could not be told apart in game [observed 2026-12-07, the owner's
//!   playtest]. A far sound's reverb is raised in the player (`nvf_play::reverb`,
//!   "Far sounds"), which is where the bigger room's wetter sound is heard.

use crate::estimate::Estimate;
use crate::outdoor::Probe;
use serde::Serialize;

/// Reflections over which the high band's loss is counted for Room HF [design].
pub const BOUNCES: f32 = 4.0;
/// Reverb of a room of 50 m³ ringing 1.1 s, mB [design: Small Room's +500].
pub const REVERB_AT_SMALL: f32 = 500.0;
/// Reverb gained for each tenfold of the decay time, mB [design: 0.4 s about 11 dB
/// under 1.1 s, 2.9 s (Cave's) about 10 dB over].
pub const REVERB_PER_DECAY: f32 = 2500.0;
/// Reverb gained for each tenfold of the volume, mB [design: a 500 m³ hall 6 dB over a
/// 50 m³ room of the same decay].
pub const REVERB_PER_VOLUME: f32 = 600.0;
/// The decay time a room's decay is spread away from, s [design: Small Room's].
pub const DECAY_CENTRE: f32 = 1.1;
/// The power the decay's ratio to [`DECAY_CENTRE`] is raised to [design: 0.7 s comes out
/// 0.61 s, 2 s comes out 2.4 s].
pub const DECAY_SPREAD: f32 = 1.3;

/// The ranges of DirectSound's 30 I3DL2 presets [documented: dsound.h, the values
/// `nvf_play::reverb::PRESETS` holds].
pub const DECAY: (f32, f32) = (0.17, 10.05);
pub const HF_RATIO: (f32, f32) = (0.10, 1.50);
pub const ROOM_HF: (f32, f32) = (-6000.0, 0.0);
pub const REFLECTIONS: (f32, f32) = (-10000.0, 429.0);
pub const REFLECTIONS_DELAY: (f32, f32) = (0.001, 0.300);
pub const REVERB: (f32, f32) = (-2514.0, 1700.0);
pub const REVERB_DELAY: (f32, f32) = (0.002, 0.100);

/// Outdoors ([`Params::from_probe`]) [design: the decays about the open-air presets', City,
/// Plain, Forest and Mountains, whose decay is 1.49 s, reflections −2273 to −2780 mB,
/// reverb −2514 to −613 mB; the levels 18 dB over theirs, which were not heard].
/// Enclosure is 1 − openness.
/// Below this enclosure a place plays dry: open ground.
pub const DRY_BELOW: f32 = 0.15;
/// Over this much more enclosure the levels come up from 40 dB down, so that a place does
/// not switch its reverb on at once.
pub const FADE_IN: f32 = 0.15;
/// Decay: this, plus [`OUT_DECAY_ENCLOSED`] × enclosure, plus [`OUT_DECAY_COVERED`] ×
/// cover × enclosure, seconds.
pub const OUT_DECAY: f32 = 0.8;
pub const OUT_DECAY_ENCLOSED: f32 = 0.9;
pub const OUT_DECAY_COVERED: f32 = 0.6;
/// Reflections at walls 5 m away on every side, mB; 6 dB less for each doubling of the
/// distance, 3 dB less for each halving of the walls' share. Raised 18 dB from the
/// open-air presets' levels (−1600) [design: a street's echo came out about 40 dB under
/// the shot and was not heard, observed 2026-12-07, the owner's playtest].
pub const OUT_REFLECTIONS: f32 = 200.0;
/// Reverb: this, plus [`OUT_REVERB_ENCLOSED`] × enclosure, plus [`OUT_REVERB_COVERED`] ×
/// cover, mB. Raised 18 dB as [`OUT_REFLECTIONS`] (−2600).
pub const OUT_REVERB: f32 = -800.0;
pub const OUT_REVERB_ENCLOSED: f32 = 2000.0;
pub const OUT_REVERB_COVERED: f32 = 600.0;
/// Outdoors the levels may go below the room presets' least, to fade in (I3DL2's floor).
pub const OUT_LEVEL: (f32, f32) = (-10000.0, 1700.0);

/// What a place outside plays.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Outdoor {
    /// Open ground: no reverb.
    Dry,
    Reverb(Params),
}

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
        let measured = within(e.t60[0], DECAY);
        let decay = within(DECAY_CENTRE * (measured / DECAY_CENTRE).powf(DECAY_SPREAD), DECAY);
        let hf_ratio = within(e.hf_ratio, HF_RATIO);
        let [lo, hi] = e.absorption;
        let room_hf = within(-100.0 + BOUNCES * 2000.0 * ((1.0 - hi) / (1.0 - lo)).log10(), ROOM_HF);
        let delay = within(e.reflections_delay_s, REFLECTIONS_DELAY);
        let reflections = within(-400.0 - 2000.0 * (delay / 0.005).log10(), REFLECTIONS);
        let reverb_delay = within(1.5 * delay, REVERB_DELAY);
        let level = REVERB_AT_SMALL + REVERB_PER_DECAY * (measured / DECAY_CENTRE).log10() + REVERB_PER_VOLUME * (e.volume_m3.max(1.0) / 50.0).log10();
        let reverb = within(level, REVERB);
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

impl Params {
    /// What a place outside plays, from its probe's measures [design]:
    /// - enclosure `e` = 1 − openness under [`DRY_BELOW`]: dry;
    /// - **Reflections** at the walls' distance and back (`2 d / c`), from
    ///   [`OUT_REFLECTIONS`]: `− 2000 log10(d / 5 m) + 1000 log10(walls)`; none without walls;
    /// - **Decay** [`OUT_DECAY`] + 0.9 e + 0.6 e · cover; **Reverb** [`OUT_REVERB`] + 2000 e
    ///   + 600 cover; **Reverb Delay** half the reflections' delay plus 11 ms;
    /// - both levels 40 dB down at [`DRY_BELOW`], full at [`FADE_IN`] more;
    /// - Room −1000, Room HF −1500, Decay HF Ratio 0.5, Diffusion 50 %, Density 100 %
    ///   (between the open-air presets').
    pub fn from_probe(p: &Probe) -> Outdoor {
        let e = (1.0 - p.openness).clamp(0.0, 1.0);
        if e < DRY_BELOW {
            return Outdoor::Dry;
        }
        let fade = 2000.0 * ((e - DRY_BELOW) / FADE_IN).clamp(0.01, 1.0).log10();
        let d_m = (p.wall_distance / crate::UNITS_PER_METRE).max(1.0);
        let delay = within(2.0 * d_m / crate::SPEED_OF_SOUND, REFLECTIONS_DELAY);
        let reflections = if p.walls > 0.0 { OUT_REFLECTIONS - 2000.0 * (d_m / 5.0).log10() + 1000.0 * p.walls.log10() + fade } else { OUT_LEVEL.0 };
        let reverb = OUT_REVERB + OUT_REVERB_ENCLOSED * e + OUT_REVERB_COVERED * p.cover + fade;
        Outdoor::Reverb(Params {
            room: -1000,
            room_hf: -1500,
            decay_time: within(OUT_DECAY + OUT_DECAY_ENCLOSED * e + OUT_DECAY_COVERED * p.cover * e, DECAY),
            decay_hf_ratio: 0.5,
            reflections: within(reflections, OUT_LEVEL).round() as i32,
            reflections_delay: delay,
            reverb: within(reverb, OUT_LEVEL).round() as i32,
            reverb_delay: within(0.5 * delay + 0.011, REVERB_DELAY),
            diffusion: 50.0,
            density: 100.0,
            hf_reference: 5000.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(openness: f32, wall_distance: f32, walls: f32, cover: f32) -> Probe {
        Probe { openness, wall_distance, walls, cover }
    }

    fn wet(o: Outdoor) -> Params {
        match o {
            Outdoor::Reverb(p) => p,
            Outdoor::Dry => panic!("dry"),
        }
    }

    #[test]
    fn open_ground_is_dry_and_a_street_rings() {
        assert_eq!(Params::from_probe(&probe(0.95, 3000.0, 0.1, 0.0)), Outdoor::Dry);
        // A street: half the rays escape, walls 10 m off on half the ring.
        let street = wet(Params::from_probe(&probe(0.5, 700.0, 0.5, 0.0)));
        assert!((street.reflections_delay - 20.0 / 343.0).abs() < 1e-4, "{street:?}");
        assert_eq!(street.reflections, 200 - 602 - 301);
        assert_eq!(street.reverb, 200);
        assert!((street.decay_time - 1.25).abs() < 1e-5);
        // Under a bridge: more enclosed, covered: longer and louder.
        let bridge = wet(Params::from_probe(&probe(0.3, 350.0, 0.4, 1.0)));
        assert!(bridge.decay_time > street.decay_time && bridge.reverb > street.reverb, "{bridge:?}");
        // Just past dry, the levels are low; they come up with enclosure.
        let edge = wet(Params::from_probe(&probe(1.0 - DRY_BELOW - 0.01, 700.0, 0.5, 0.0)));
        assert!(edge.reverb < street.reverb - 1500 && edge.reflections < street.reflections - 1500, "{edge:?}");
        // No walls: no reflections.
        assert_eq!(wet(Params::from_probe(&probe(0.5, 0.0, 0.0, 1.0))).reflections, -10000);
    }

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
    fn bigger_and_longer_rings_louder_and_soft_surfaces_dull_it() {
        let small = Params::from_estimate(&est(50.0, [1.1, 1.0], [0.05, 0.05], 0.005));
        let hall = Params::from_estimate(&est(2000.0, [1.8, 1.4], [0.05, 0.05], 0.03));
        // The hall's late reverb is louder and longer; its first reflections come later
        // and quieter.
        assert!(hall.reverb > small.reverb && hall.decay_time > 1.8 && hall.reflections < small.reflections, "{hall:?}");
        // 500 + 535 + 961 mB, held to the presets' most.
        assert_eq!(hall.reverb, REVERB.1 as i32);
        assert_eq!(hall.reflections, -1956);
        // Two rooms of one house a few tenths apart are spread further apart.
        let (a, b) = (Params::from_estimate(&est(90.0, [0.75, 0.7], [0.1, 0.1], 0.005)), Params::from_estimate(&est(400.0, [1.05, 1.0], [0.1, 0.1], 0.008)));
        assert!(b.decay_time - a.decay_time > 1.05 - 0.75 && b.reverb - a.reverb > 600, "{a:?} {b:?}");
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
