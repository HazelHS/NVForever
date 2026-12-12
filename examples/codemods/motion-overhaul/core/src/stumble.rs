//! Shaping a stumble (anim-overhaul-mod.md §9.7): which two of the four
//! stumble clips (front, back, left, right) a hit's way mixes, how far and
//! how fast the hit's force makes the step, and what the ground along the way
//! does to it. [design; values by eye]

/// The reach (root travel times this) for the weakest and the strongest
/// hit; a shot's ordinary push is 1.
pub const REACH_MIN: f32 = 0.7;
pub const REACH_MAX: f32 = 1.5;
/// Kept off a wall by this much at the step's end (units).
pub const WALL_MARGIN: f32 = 20.0;
/// A step cut by a wall to less than this share of its reach is no step:
/// the body is against the wall already.
pub const SHORT_MIN: f32 = 0.3;
/// Ground further below the step's path than this (units, from the feet)
/// is a ledge: the stumble goes over it as a fall.
pub const LEDGE_DROP: f32 = 50.0;

/// The two stumble sides a hit travelling `travel` (the body's frame: right,
/// forward) mixes, in the order front, back, left, right (the side the hit
/// comes from): the main one, the other, and the other's share (0 straight
/// along one side, 0.5 at 45 degrees between two).
pub fn side_mix(travel: [f32; 2]) -> (usize, usize, f32) {
    let [right, forward] = travel;
    // Travelling back is a hit from the front; travelling right, from the left.
    let along = if forward <= 0.0 { 0 } else { 1 };
    let across = if right >= 0.0 { 2 } else { 3 };
    let (f, r) = (forward.abs(), right.abs());
    if f + r < 1e-6 {
        return (0, 2, 0.0);
    }
    // 0 at the main side, 0.5 halfway: the angle off it over a right angle.
    let share = f.min(r).atan2(f.max(r)) / std::f32::consts::FRAC_PI_2;
    if f >= r {
        (along, across, share)
    } else {
        (across, along, share)
    }
}

/// A hit's push share (1 a shot's ordinary push) as the step's reach and its
/// play rate: a harder hit steps further and a little slower, a light one
/// shorter and quicker, so the root's speed changes by the square root of
/// the reach, not all of it, and the feet stay near the clip's.
pub fn reach_and_rate(share: f32) -> (f32, f32) {
    let share = if share.is_finite() { share } else { 1.0 };
    let reach = share.max(0.0).sqrt().clamp(REACH_MIN, REACH_MAX);
    (reach, 1.0 / reach.sqrt())
}

/// What the ground along a stumble's way does to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    /// Room to step all the way.
    Clear,
    /// A wall on the way: the reach times this share.
    Short(f32),
    /// The wall is already there: no step.
    Blocked,
    /// No ground under the way within [`LEDGE_DROP`]: the body falls over it.
    Ledge,
}

/// Judges a stumble's way: `length` the step's travel (units), `wall` the
/// distance to the first thing hit along it, `drops` how far below the feet
/// the ground lies at points along it (None where no ground was found).
pub fn path(length: f32, wall: Option<f32>, drops: &[Option<f32>]) -> Path {
    if length <= 1e-3 {
        return Path::Clear;
    }
    let reach = wall.map_or(length, |w| (w - WALL_MARGIN).clamp(0.0, length));
    // Only the ground up to the wall counts: past it the body never gets.
    let n = drops.len().max(1) as f32;
    let before_wall = |i: usize| (i as f32 + 1.0) / n * length <= reach + 1e-3;
    if drops
        .iter()
        .enumerate()
        .any(|(i, d)| before_wall(i) && d.is_none_or(|d| d > LEDGE_DROP))
    {
        return Path::Ledge;
    }
    let share = reach / length;
    if share >= 1.0 - 1e-3 {
        Path::Clear
    } else if share < SHORT_MIN {
        Path::Blocked
    } else {
        Path::Short(share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_between_two_sides_mixes_their_stumbles() {
        // Travelling straight back: from the front only.
        assert_eq!(side_mix([0.0, -1.0]), (0, 2, 0.0));
        // Travelling right: from the left.
        let (main, _, share) = side_mix([1.0, 0.0]);
        assert_eq!((main, share), (2, 0.0));
        // Back and to the right at 45 degrees: front and left half each.
        let (main, other, share) = side_mix([1.0, -1.0]);
        assert_eq!((main, other), (0, 2));
        assert!((share - 0.5).abs() < 1e-5);
        // Mostly forward, a little left: back, some right.
        let (main, other, share) = side_mix([-0.3, 1.0]);
        assert_eq!((main, other), (1, 3));
        assert!(share > 0.1 && share < 0.25, "{share}");
    }

    #[test]
    fn a_harder_hit_steps_further_and_slower() {
        let (r1, rate1) = reach_and_rate(1.0);
        assert!((r1 - 1.0).abs() < 1e-6 && (rate1 - 1.0).abs() < 1e-6);
        let (light, light_rate) = reach_and_rate(0.5);
        let (heavy, heavy_rate) = reach_and_rate(3.0);
        assert!(light < 1.0 && heavy > 1.0);
        assert!(light_rate > 1.0 && heavy_rate < 1.0);
        assert_eq!(reach_and_rate(100.0).0, REACH_MAX);
        assert_eq!(reach_and_rate(0.0).0, REACH_MIN);
        assert_eq!(reach_and_rate(f32::NAN), (1.0, 1.0));
    }

    #[test]
    fn walls_shorten_a_stumble_and_ledges_fell_it() {
        let ground = [Some(0.0), Some(2.0), Some(-3.0)];
        assert_eq!(path(100.0, None, &ground), Path::Clear);
        assert_eq!(path(100.0, Some(150.0), &ground), Path::Clear);
        assert_eq!(path(100.0, Some(80.0), &ground), Path::Short(0.6));
        assert_eq!(path(100.0, Some(30.0), &ground), Path::Blocked);
        assert_eq!(path(100.0, None, &[Some(0.0), None, Some(0.0)]), Path::Ledge);
        assert_eq!(path(100.0, None, &[Some(0.0), Some(0.0), Some(120.0)]), Path::Ledge);
        // A drop behind a wall the step stops at is never reached.
        assert_eq!(path(100.0, Some(60.0), &[Some(0.0), Some(0.0), None]), Path::Short(0.4));
    }
}
