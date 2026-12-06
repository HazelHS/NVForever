//! A space's reverb from its air [design: docs/design/baked-room-reverb.md, "Interiors"
//! step 4]. Stage 1 estimates a whole cell's air as one space, to hold the measures
//! against the cell's authored acoustic space (a cave should come out cave-like); stage 2
//! uses the same for each region.
//!
//! - Volume `V`: the points × the spacing cubed. Surface `S`: the points' cube sides that
//!   face no open step ([`Air::boundary_faces`]) × the spacing squared [design: exact for
//!   walls along the grid, more for slanted ones].
//! - Mean absorption `ā` per band: over all the points' rays, a ray that escaped counting
//!   as wholly taken in (an opening, as an open window in room acoustics [documented:
//!   textbook room acoustics]).
//! - Decay: Sabine, `T60 = 0.161 V / (S ā)`, or Eyring, `T60 = 0.161 V / (−S ln(1 − ā))`,
//!   where `ā` is over [`EYRING_FROM`] [documented: textbook room acoustics; the choice
//!   of the threshold is ours]. Metres and seconds. The high band also loses to the air:
//!   `4mV` is added to the absorption area [documented: the textbook form], `m` being
//!   [`AIR_HIGH`].
//! - Mean free path `4V / S` [documented: the standard room acoustics relation], and the
//!   first reflections' delay: the mean of the points' [`Measure::early`] over the speed
//!   of sound.

use crate::grid::Air;
use crate::measure::Measure;
use crate::{SPEED_OF_SOUND, UNITS_PER_METRE};
use serde::Serialize;

/// Mean absorption from which Eyring's formula is used [design].
pub const EYRING_FROM: f32 = 0.2;
/// Sabine's constant, seconds per metre [documented: 24 ln 10 / 343 m/s].
pub const SABINE: f32 = 0.161;
/// The air's intensity attenuation in the high band, per metre [hypothesis: about
/// 24 dB/km at 4 kHz, 20 °C and 50 % humidity, the order of ISO 9613-1's table, not checked
/// against it]; the low band's is left out (a tenth of it or less).
pub const AIR_HIGH: f32 = 0.0055;

/// A space's reverb, metres and seconds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    pub points: usize,
    pub volume_m3: f32,
    pub surface_m2: f32,
    pub mean_free_path_m: f32,
    /// The share of the rays that escaped.
    pub escape: f32,
    /// Low and high band.
    pub absorption: [f32; 2],
    pub sabine_t60: [f32; 2],
    pub eyring_t60: [f32; 2],
    /// Sabine's or Eyring's (by [`EYRING_FROM`]), low and high band.
    pub t60: [f32; 2],
    /// The high band's decay over the low band's.
    pub hf_ratio: f32,
    /// The mean of the points' early distance, and its delay out and back.
    pub early_m: f32,
    pub reflections_delay_s: f32,
    /// Hits by material name, most first.
    pub materials: Vec<(&'static str, u32)>,
}

/// The estimate of all of `air` as one space; `None` without points.
pub fn estimate(air: &Air) -> Option<Estimate> {
    estimate_of(air.points.values(), air.points.len(), air.boundary_faces(), air.spacing)
}

/// The estimate of these points as one space, with `faces` boundary faces.
pub fn estimate_of<'a>(points: impl Iterator<Item = &'a Measure>, n: usize, faces: usize, spacing: f32) -> Option<Estimate> {
    if n == 0 || faces == 0 {
        return None;
    }
    let s_m = spacing / UNITS_PER_METRE;
    let volume = n as f32 * s_m.powi(3);
    let surface = faces as f32 * s_m * s_m;
    let (mut rays, mut escaped, mut taken, mut early) = (0f64, 0f64, [0f64; 2], 0f64);
    let mut materials = [0u32; 33];
    for m in points {
        let hits = m.hits as f64;
        rays += m.rays as f64;
        escaped += m.rays as f64 - hits;
        for (t, a) in taken.iter_mut().zip(m.absorption) {
            *t += a as f64 * hits;
        }
        early += m.early as f64;
        for (t, c) in materials.iter_mut().zip(m.materials) {
            *t += c as u32;
        }
    }
    let absorption = taken.map(|t| (((t + escaped) / rays.max(1.0)) as f32).clamp(1e-4, 0.9999));
    let air = [0.0, 4.0 * AIR_HIGH * volume];
    let sabine: [f32; 2] = std::array::from_fn(|k| SABINE * volume / (surface * absorption[k] + air[k]));
    let eyring: [f32; 2] = std::array::from_fn(|k| SABINE * volume / (-surface * (1.0 - absorption[k]).ln() + air[k]));
    let t60: [f32; 2] = std::array::from_fn(|k| if absorption[k] > EYRING_FROM { eyring[k] } else { sabine[k] });
    let early_m = (early / n as f64) as f32 / UNITS_PER_METRE;
    let mut by_name: Vec<(&'static str, u32)> = materials
        .iter()
        .enumerate()
        .filter(|(_, &c)| c > 0)
        .map(|(k, &c)| (if k == 32 { "none" } else { crate::material::NAMES[k] }, c))
        .collect();
    by_name.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    Some(Estimate {
        points: n,
        volume_m3: volume,
        surface_m2: surface,
        mean_free_path_m: 4.0 * volume / surface,
        escape: (escaped / rays.max(1.0)) as f32,
        absorption,
        sabine_t60: sabine,
        eyring_t60: eyring,
        t60,
        hf_ratio: t60[1] / t60[0],
        early_m,
        reflections_delay_s: 2.0 * early_m / SPEED_OF_SOUND,
        materials: by_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{flood, FloodConfig};
    use crate::sound_filter;
    use crate::test_world::{room, world};

    fn room_estimate(hi: [f32; 3], material: u32) -> Estimate {
        let mut w = world(vec![room([0.0; 3], hi, material)]);
        let q = w.queries();
        let seed = hi.map(|h| h / 2.0 + 10.0);
        let air = flood(&q, &sound_filter(), &[seed], ([-1000.0; 3], [5000.0; 3]), &FloodConfig { rays: 32, ..FloodConfig::default() });
        estimate(&air).unwrap()
    }

    #[test]
    fn a_stone_room_rings_and_a_cloth_room_does_not() {
        let stone = room_estimate([1280.0, 896.0, 384.0], 0);
        let cloth = room_estimate([1280.0, 896.0, 384.0], 1);
        // The grid's air is the room less half a spacing at each wall: 19 × 13 × 5 points.
        assert_eq!(stone.points, 19 * 13 * 5);
        let v = 19.0 * 13.0 * 5.0 * (64.0f32 / 70.0).powi(3);
        assert!((stone.volume_m3 - v).abs() < 0.01);
        assert_eq!(stone.escape, 0.0);
        assert!((0..2).all(|k| (stone.absorption[k] - crate::material::ABSORPTION[0][k]).abs() < 1e-6), "{stone:?}");
        // Stone, about 18 × 13 × 5 m: seconds of decay by Sabine; cloth well under one.
        assert!(stone.t60[0] > 3.0 && stone.t60 == stone.sabine_t60, "{stone:?}");
        assert!(cloth.t60[1] < 0.5 && cloth.t60[1] == cloth.eyring_t60[1], "{cloth:?}");
        // Cloth takes in the high band more: a dull room.
        assert!(cloth.hf_ratio < 0.5 && stone.hf_ratio < 1.0, "{cloth:?}");
        assert_eq!(stone.materials, vec![("STONE", 19 * 13 * 5 * 32)]);
        // The first reflections come within a few metres.
        assert!(stone.early_m > 1.0 && stone.early_m < 6.0 && stone.reflections_delay_s < 0.04, "{stone:?}");
    }

    #[test]
    fn a_bigger_room_rings_longer() {
        let small = room_estimate([512.0, 512.0, 256.0], 0);
        let big = room_estimate([2048.0, 2048.0, 768.0], 0);
        assert!(big.t60[0] > 2.0 * small.t60[0], "{small:?} {big:?}");
        assert!(big.mean_free_path_m > small.mean_free_path_m);
        // The air takes more of the high band in the bigger room: stone's own absorption
        // is higher there too, so compare how much the ratio falls.
        let stone = crate::material::ABSORPTION[0];
        let bare = stone[0] / stone[1];
        assert!(small.hf_ratio < bare && big.hf_ratio < small.hf_ratio, "{small:?} {big:?}");
    }

    #[test]
    fn no_air_no_estimate() {
        assert!(estimate(&Air::default()).is_none());
    }
}
