// SPDX-License-Identifier: MIT OR Apache-2.0
//! Motion matching (overhaul doc §7.1-7.4): every frame of the bank's clips that
//! carry root motion is a database entry described by a feature vector (where
//! the feet are and how they move, how the hips move, where the root goes in
//! the next second and which way it will face, and the stance). The player's
//! wish, run forward through the character simulation, gives the query's
//! trajectory; the pose half of the query is the frame now playing. The best
//! entry is searched for on a timer and when a clip ends, and a switch is
//! smoothed by inertialization: the old pose's difference from the new decays
//! away.
//!
//! All features are in source metres and in the canonical frame of the root
//! at that frame (+X right, +Y forward, +Z up), so the database does not depend
//! on the target skeleton.

use crate::bank::{Bank, Clip, Gait, Stance};
use crate::graph::{sample_into, Blend};
use crate::math::{v3, QAccum, Q, V3};
use crate::sim::wrap;

/// Feature layout: ankles' places (6), ankles' velocities (6), hip velocity
/// (3), trajectory places at three times ahead (6), trajectory facings (6),
/// stance (1), sprint (1).
pub const FEATURES: usize = 29;
/// The trajectory's times ahead, in frames of the bank's rate (30 a second).
pub const AHEAD: [usize; 3] = [10, 20, 30];
/// The same in seconds, for the query.
pub const AHEAD_SECONDS: [f32; 3] = [1.0 / 3.0, 2.0 / 3.0, 1.0];
/// Feature groups: first, end, weight.
const GROUPS: [(usize, usize, f32); 7] = [
    (0, 6, 0.75),
    (6, 12, 1.0),
    (12, 15, 1.0),
    (15, 21, 1.0),
    (21, 27, 1.5),
    (27, 28, 4.0),
    (28, 29, 2.0),
];
const DB_MAGIC: &[u8; 4] = b"MMDB";
/// Play-rate warp: a clip plays between these shares of its own rate so its
/// ground speed meets the capsule's [design: GASP-style play-rate matching of
/// the stride to the movement].
pub const WARP_MIN: f32 = 0.75;
pub const WARP_MAX: f32 = 1.35;
/// Under this ground speed (m/s) a clip counts as standing: it plays at its
/// own rate, a start's still first moments hurried by `WARP_MAX` when the
/// capsule already moves.
const WARP_STILL: f32 = 0.25;

/// The clip's ground speed (m/s) about `t`, from its root.
pub fn clip_speed(clip: &Clip, t: f32) -> f32 {
    let h = 2.0 / clip.rate.max(1.0);
    let (a, b) = (place_at_time(clip, t - h), place_at_time(clip, t + h));
    (b.x - a.x).hypot(b.y - a.y) / (2.0 * h)
}

/// The rate to play `clip` at, about `t`, for a capsule at `pace` m/s.
pub fn warp_rate(clip: &Clip, t: f32, pace: f32) -> f32 {
    if clip.root.is_empty() {
        return 1.0;
    }
    let speed = clip_speed(clip, t);
    if speed < WARP_STILL {
        return if pace > WARP_STILL && !clip.looping {
            WARP_MAX
        } else {
            1.0
        };
    }
    (pace / speed).clamp(WARP_MIN, WARP_MAX)
}

/// Seconds between searches while a clip plays on.
pub const SEARCH_EVERY: f32 = 0.1;
/// Seconds for a switch's pose difference to halve.
pub const INERT_HALFLIFE: f32 = 0.1;
/// Seconds for the body yaw to halve its gap to the simulation's.
pub const ADJUST_HALFLIFE: f32 = 0.35;
/// The body yaw is kept within this of the simulation's (radians).
pub const MAX_YAW_GAP: f32 = 1.0;
/// A clip "ends moving" when its root goes faster than this over its last
/// frames (metres a second); its last second cannot be searched.
const MOVING_END: f32 = 0.3;
/// The best entry must be cheaper than this share of the current one to switch.
const SWITCH_SHARE: f32 = 0.95;
/// Frames either side of the playing frame that count as the same place.
const SAME_PLACE: i64 = 6;

/// A root place: x right, y forward (metres), yaw counter-clockwise (radians).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
}

impl Place {
    fn from(a: [f32; 3]) -> Place {
        Place {
            x: a[0],
            y: a[1],
            yaw: a[2],
        }
    }
    /// `b`, given in this place's frame, in the outer frame.
    pub fn then(self, b: Place) -> Place {
        let (s, c) = self.yaw.sin_cos();
        Place {
            x: self.x + c * b.x - s * b.y,
            y: self.y + s * b.x + c * b.y,
            yaw: self.yaw + b.yaw,
        }
    }
    /// `b` in this place's frame.
    pub fn to_local(self, b: Place) -> Place {
        let (dx, dy) = (b.x - self.x, b.y - self.y);
        let (s, c) = self.yaw.sin_cos();
        Place {
            x: c * dx + s * dy,
            y: -s * dx + c * dy,
            yaw: b.yaw - self.yaw,
        }
    }
    /// A point given in this place's frame, in the outer frame.
    fn point(self, p: V3) -> V3 {
        let (s, c) = self.yaw.sin_cos();
        v3(self.x + c * p.x - s * p.y, self.y + s * p.x + c * p.y, p.z)
    }
    /// A point of the outer frame in this place's frame.
    fn local_point(self, p: V3) -> V3 {
        let (dx, dy) = (p.x - self.x, p.y - self.y);
        let (s, c) = self.yaw.sin_cos();
        v3(c * dx + s * dy, -s * dx + c * dy, p.z)
    }
    fn inverse(self) -> Place {
        self.to_local(Place::default())
    }
}

/// The root's place at frame `i` of `clip`: a loop goes on round (its last
/// frame is its first again), any other clip holds its ends.
pub fn place_at(clip: &Clip, i: i64) -> Place {
    let n = clip.root.len();
    if n == 0 {
        return Place::default();
    }
    let last = (n - 1) as i64;
    if !clip.looping || last == 0 {
        return Place::from(clip.root[i.clamp(0, last) as usize]);
    }
    let (laps, j) = (i.div_euclid(last), i.rem_euclid(last));
    let lap = Place::from(clip.root[last as usize]);
    let step = if laps >= 0 { lap } else { lap.inverse() };
    let mut p = Place::default();
    for _ in 0..laps.unsigned_abs() {
        p = p.then(step);
    }
    p.then(Place::from(clip.root[j as usize]))
}

/// The root's place at `t` seconds, between frames.
pub fn place_at_time(clip: &Clip, t: f32) -> Place {
    let f = t * clip.rate;
    let i = f.floor();
    let (a, b) = (place_at(clip, i as i64), place_at(clip, i as i64 + 1));
    let u = f - i;
    Place {
        x: a.x + (b.x - a.x) * u,
        y: a.y + (b.y - a.y) * u,
        yaw: a.yaw + wrap(b.yaw - a.yaw) * u,
    }
}

fn frame_of(clip: &Clip, i: i64) -> usize {
    let last = clip.frames.saturating_sub(1) as i64;
    if clip.looping && last > 0 {
        i.rem_euclid(last) as usize
    } else {
        i.clamp(0, last) as usize
    }
}

/// One frame's raw features.
fn features(clip: &Clip, f: usize) -> [f32; FEATURES] {
    let mut out = [0.0; FEATURES];
    let here = place_at(clip, f as i64);
    let (f0, f1) = if f + 1 < clip.frames as usize || clip.looping {
        (f as i64, f as i64 + 1)
    } else {
        (f as i64 - 1, f as i64)
    };
    let (p0, p1) = (place_at(clip, f0), place_at(clip, f1));
    let (i0, i1) = (frame_of(clip, f0), frame_of(clip, f1));
    let vel = |a: V3, b: V3| {
        let w = p1.point(b) - p0.point(a);
        let local = here.local_point(here.point(V3::ZERO) + w);
        local * clip.rate
    };
    if let (Some(fa), Some(fb), Some(fh)) = (clip.feet.get(i0), clip.feet.get(i1), clip.feet.get(f))
    {
        for side in 0..2 {
            out[side * 3..side * 3 + 3].copy_from_slice(&fh[side].to_array());
            out[6 + side * 3..9 + side * 3].copy_from_slice(&vel(fa[side], fb[side]).to_array());
        }
    }
    if let (Some(&ha), Some(&hb)) = (clip.pelvis.get(i0), clip.pelvis.get(i1)) {
        out[12..15].copy_from_slice(&vel(ha, hb).to_array());
    }
    for (k, ahead) in AHEAD.iter().enumerate() {
        let p = here.to_local(place_at(clip, f as i64 + *ahead as i64));
        out[15 + k * 2] = p.x;
        out[16 + k * 2] = p.y;
        out[21 + k * 2] = -p.yaw.sin();
        out[22 + k * 2] = p.yaw.cos();
    }
    out[27] = if clip.stance == Stance::Crouch {
        1.0
    } else {
        0.0
    };
    out[28] = if is_sprint(clip) { 1.0 } else { 0.0 };
    out
}

/// A sprint clip, by its name (the GASP-style sets name their gait, as
/// `M_Neutral_Sprint_Start_F_Lfoot`): matched only while the engine says the
/// actor sprints, like a crouched clip only while crouched.
pub fn is_sprint(clip: &Clip) -> bool {
    clip.gait == Gait::Sprint || (clip.gait != Gait::Air && clip.name.contains("_Sprint_"))
}

/// The searchable frames of a clip: none without root motion (an idle needs
/// none), and no frame of a clip that ends moving whose second ahead runs off
/// its end.
fn searchable(clip: &Clip) -> usize {
    let frames = clip.frames as usize;
    if clip.gait == Gait::Air || (clip.root.is_empty() && clip.gait != Gait::Idle) {
        return 0;
    }
    if clip.looping {
        return frames.saturating_sub(1).max(1);
    }
    let n = clip.root.len();
    let ends_moving = n > 6 && {
        let (a, b) = (Place::from(clip.root[n - 6]), Place::from(clip.root[n - 1]));
        ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt() * clip.rate / 5.0 > MOVING_END
    };
    if ends_moving {
        frames.saturating_sub(AHEAD[2])
    } else {
        frames
    }
}

#[derive(Clone, Debug, Default)]
pub struct Database {
    /// (clip, frame) per entry.
    pub entries: Vec<(u32, u32)>,
    /// Normalised features, entry-major.
    data: Vec<f32>,
    mean: [f32; FEATURES],
    scale: [f32; FEATURES],
    /// Per clip: its first entry and how many it has.
    clip_entries: Vec<(usize, usize)>,
    /// Per block of `BLOCK` entries, each feature's least and greatest value:
    /// the search skips a block that cannot beat the best so far. Built a
    /// slice at a time after load ([`Database::bound_some`]), not stored: all
    /// at once took a mod's start-up past its fuel [observed: 2026-12-11].
    /// The blocks with no box yet are searched entry by entry.
    boxes: Vec<[[f32; FEATURES]; 2]>,
    /// Per clip its style, and per block the styles of its entries (bits).
    clip_style: Vec<Style>,
    block_styles: Vec<u8>,
}

/// A clip's style of moving: GASP's Neutral set (the default, the one with
/// crouch, weapons and every direction) or its Relaxed set (people at ease:
/// looser arms, a slower sway) [design: docs/codemods/anim-overhaul-mod.md §7.2].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Neutral,
    Relaxed,
}

impl Style {
    /// A clip's style, from its name (`M_Relaxed_…`; anything else Neutral).
    pub fn of(clip: &Clip) -> Style {
        if clip.name.contains("_Relaxed_") || clip.name.starts_with("Relaxed_") {
            Style::Relaxed
        } else {
            Style::Neutral
        }
    }

    fn bit(self) -> u8 {
        match self {
            Style::Neutral => 1,
            Style::Relaxed => 2,
        }
    }
}

/// Entries a search box holds [engineering choice: small enough that a box is
/// tight around neighbouring frames of a clip, large enough to skip much].
const BLOCK: usize = 16;

/// What the player state reports about a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Switch {
    pub from: Option<u32>,
    pub to: u32,
    pub frame: u32,
    pub cost: f32,
}

impl Database {
    /// Builds the database from every clip with root motion (and the idles).
    pub fn new(bank: &Bank) -> Database {
        let mut db = Database {
            clip_entries: vec![(0, 0); bank.clips.len()],
            ..Default::default()
        };
        let mut raw = Vec::new();
        for (c, clip) in bank.clips.iter().enumerate() {
            let n = searchable(clip);
            db.clip_entries[c] = (db.entries.len(), n);
            for f in 0..n {
                db.entries.push((c as u32, f as u32));
                raw.extend_from_slice(&features(clip, f));
            }
        }
        let n = db.entries.len().max(1) as f32;
        for d in 0..FEATURES {
            db.mean[d] = (0..db.entries.len())
                .map(|e| raw[e * FEATURES + d])
                .sum::<f32>()
                / n;
        }
        for &(first, end, weight) in &GROUPS {
            // One spread for a group, so its parts keep their proportions.
            let var: f32 = (first..end)
                .map(|d| {
                    (0..db.entries.len())
                        .map(|e| (raw[e * FEATURES + d] - db.mean[d]).powi(2))
                        .sum::<f32>()
                        / n
                })
                .sum::<f32>()
                / (end - first) as f32;
            let spread = var.sqrt().max(1e-3);
            db.scale[first..end].fill(weight / spread);
        }
        db.data = raw
            .chunks(FEATURES)
            .flat_map(|e| (0..FEATURES).map(move |d| (e[d] - db.mean[d]) * db.scale[d]))
            .collect();
        db.set_styles(bank);
        db
    }

    /// Notes each clip's style and the styles in each search block.
    fn set_styles(&mut self, bank: &Bank) {
        self.clip_style = bank.clips.iter().map(Style::of).collect();
        self.block_styles = self
            .entries
            .chunks(BLOCK)
            .map(|b| b.iter().fold(0, |m, &(c, _)| m | self.clip_style[c as usize].bit()))
            .collect();
    }

    /// Whether any entry is of `style`.
    pub fn has_style(&self, style: Style) -> bool {
        self.block_styles.iter().any(|&m| m & style.bit() != 0)
    }

    /// A clip's style (Neutral for one the database does not know).
    pub fn style_of(&self, clip: u32) -> Style {
        self.clip_style.get(clip as usize).copied().unwrap_or_default()
    }

    /// Builds the next `blocks` search boxes; whether all are built.
    pub fn bound_some(&mut self, blocks: usize) -> bool {
        let done = self.boxes.len();
        let more: Vec<[[f32; FEATURES]; 2]> = self
            .data
            .chunks(BLOCK * FEATURES)
            .skip(done)
            .take(blocks)
            .map(|block| {
                let mut b = [[f32::INFINITY; FEATURES], [f32::NEG_INFINITY; FEATURES]];
                for row in block.chunks(FEATURES) {
                    for (d, &v) in row.iter().enumerate() {
                        b[0][d] = b[0][d].min(v);
                        b[1][d] = b[1][d].max(v);
                    }
                }
                b
            })
            .collect();
        self.boxes.extend(more);
        self.boxes.len() * BLOCK >= self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The database as the bank stores it (baked by motion-bake: building it
    /// costs more than a mod's start-up allows).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.data.len() * 4 + self.entries.len() * 8);
        out.extend_from_slice(DB_MAGIC);
        let u32s = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
        u32s(&mut out, FEATURES as u32);
        u32s(&mut out, self.clip_entries.len() as u32);
        for &(first, n) in &self.clip_entries {
            u32s(&mut out, first as u32);
            u32s(&mut out, n as u32);
        }
        for v in self.mean.iter().chain(&self.scale).chain(&self.data) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// Reads a baked database for `bank`, checking it fits the bank's clips.
    pub fn from_bytes(bytes: &[u8], bank: &Bank) -> Result<Database, String> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = at.checked_add(n).filter(|&e| e <= bytes.len());
            let end = end.ok_or("the matching database ends early")?;
            let out = &bytes[at..end];
            at = end;
            Ok(out)
        };
        if take(4)? != DB_MAGIC {
            return Err("not a matching database".into());
        }
        let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap()) as usize;
        if u32_of(take(4)?) != FEATURES {
            return Err("the matching database has other features; bake the bank again".into());
        }
        let clips = u32_of(take(4)?);
        if clips != bank.clips.len() {
            return Err(format!(
                "the matching database is for {clips} clips, the bank has {}",
                bank.clips.len()
            ));
        }
        let mut db = Database {
            clip_entries: Vec::with_capacity(clips),
            ..Default::default()
        };
        let mut total = 0usize;
        for (c, clip) in bank.clips.iter().enumerate() {
            let pair = take(8)?;
            let (first, n) = (u32_of(&pair[..4]), u32_of(&pair[4..]));
            if first != total || n > clip.frames as usize {
                return Err(format!("the matching database's clip {c} does not fit"));
            }
            db.clip_entries.push((first, n));
            db.entries.extend((0..n).map(|f| (c as u32, f as u32)));
            total += n;
        }
        let floats: Vec<f32> = take((2 * FEATURES + total * FEATURES) * 4)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        db.mean.copy_from_slice(&floats[..FEATURES]);
        db.scale.copy_from_slice(&floats[FEATURES..2 * FEATURES]);
        db.data = floats[2 * FEATURES..].to_vec();
        if at != bytes.len() {
            return Err("bytes after the matching database".into());
        }
        db.set_styles(bank);
        Ok(db)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The clips that have entries.
    pub fn clips(&self) -> usize {
        self.clip_entries.iter().filter(|c| c.1 > 0).count()
    }

    fn entry_of(&self, clip: u32, frame: usize) -> Option<usize> {
        let &(first, n) = self.clip_entries.get(clip as usize)?;
        (n > 0).then(|| first + frame.min(n - 1))
    }

    fn row(&self, e: usize) -> &[f32] {
        &self.data[e * FEATURES..(e + 1) * FEATURES]
    }

    /// The cheapest entry for a normalised query, and its cost, comparing the
    /// features from `first` on (15: the trajectory and stance alone).
    /// Blocks whose box cannot hold a cheaper entry than the best so far are
    /// skipped: the same entry as [`Database::search_all`], for less work.
    fn search(&self, query: &[f32; FEATURES], first: usize, style: Style) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        let blocks = self.entries.len().div_ceil(BLOCK);
        for block in 0..blocks {
            let styles = self.block_styles.get(block).copied().unwrap_or(0xff);
            if styles & style.bit() == 0 {
                continue;
            }
            let mixed = styles != style.bit();
            if let (Some((_, most)), Some(b)) = (best, self.boxes.get(block)) {
                let mut least = 0.0;
                for d in first..FEATURES {
                    let q = query[d];
                    let x = (b[0][d] - q).max(q - b[1][d]).max(0.0);
                    least += x * x;
                    if least >= most {
                        break;
                    }
                }
                if least >= most {
                    continue;
                }
            }
            let end = ((block + 1) * BLOCK).min(self.entries.len());
            for e in block * BLOCK..end {
                if mixed && self.style_of(self.entries[e].0) != style {
                    continue;
                }
                let row = self.row(e);
                let mut cost = 0.0;
                for d in first..FEATURES {
                    let x = row[d] - query[d];
                    cost += x * x;
                    if best.is_some_and(|b| cost >= b.1) {
                        break;
                    }
                }
                if best.is_none_or(|b| cost < b.1) {
                    best = Some((e, cost));
                }
            }
        }
        best
    }

    /// Every entry compared (what [`Database::search`] must agree with).
    #[cfg(test)]
    fn search_all(&self, query: &[f32; FEATURES], first: usize, style: Style) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for e in 0..self.entries.len() {
            if self.style_of(self.entries[e].0) != style {
                continue;
            }
            let row = self.row(e);
            let mut cost = 0.0;
            for d in first..FEATURES {
                let x = row[d] - query[d];
                cost += x * x;
                if best.is_some_and(|b| cost >= b.1) {
                    break;
                }
            }
            if best.is_none_or(|b| cost < b.1) {
                best = Some((e, cost));
            }
        }
        best
    }

    fn cost(&self, e: usize, query: &[f32; FEATURES]) -> f32 {
        self.row(e)
            .iter()
            .zip(query)
            .map(|(a, b)| (a - b).powi(2))
            .sum()
    }
}

/// The wish, as the simulation sees it ahead: for each of `AHEAD_SECONDS`, the
/// capsule's displacement from now (world x, y, game units) and its yaw (game
/// heading, radians, clockwise).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ahead {
    pub moved: [[f32; 2]; 3],
    pub yaw: [f32; 3],
    pub crouch: bool,
    /// The engine's speed class is a sprint.
    pub sprint: bool,
}

/// How a played clip is shaped ([`Player::play_shaped`]): a stumble mixed
/// between two sides, its step lengthened or shortened, played faster or
/// slower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// A second clip played at the same time under the first, and its share
    /// (0 to 1).
    pub mix: Option<(u32, f32)>,
    /// The play rate (1 the clip's own).
    pub rate: f32,
    /// The root's travel times this.
    pub reach: f32,
}

/// One actor's motion-matching playback (kept in the mod's memory).
#[derive(Clone, Debug, Default)]
pub struct Player {
    pub clip: u32,
    pub time: f32,
    since_search: f32,
    /// The visible body's yaw (game heading, radians, clockwise).
    pub body_yaw: f32,
    started: bool,
    /// The switch's pose difference and its age.
    offset: Vec<Q>,
    offset_pelvis: V3,
    offset_age: f32,
    last: Option<(Vec<Q>, V3)>,
    /// Seconds left with no search: a clip chosen by [`Player::play`] plays on
    /// (a non-looping one holds its last frame).
    locked: f32,
    /// The capsule's ground speed (m/s, source metres) the playing clip is
    /// warped to (`warp_rate`); `None` plays clips at their own rate.
    pub pace: Option<f32>,
    /// The last update's root move in the body's frame before it (right,
    /// forward, source metres) and the play rate it used.
    pub root_step: [f32; 2],
    pub rate: f32,
    /// Set by the caller for one update: a search that is only due by the
    /// timer waits (a frame's searches are shared out among actors); a
    /// forced one (the first, a clip's end) does not.
    pub hold_search: bool,
    /// The style the caller wants matched; a bank without it matches Neutral.
    pub style: Style,
    /// The shape of a clip played by [`Player::play_shaped`], until the next
    /// clip.
    pub shape: Option<Shape>,
}

fn decay(age: f32, halflife: f32) -> f32 {
    (-age * std::f32::consts::LN_2 / halflife.max(1e-4)).exp()
}

/// A clip's pose at `time` (clamped, or round a loop).
pub fn pose_at(bank: &Bank, clip: u32, time: f32) -> (Vec<Q>, V3) {
    let tracks = bank.tracks.len();
    let mut rot = vec![QAccum::default(); tracks];
    let mut pelvis = V3::ZERO;
    let c = &bank.clips[clip as usize];
    let t = if c.looping {
        time.rem_euclid(c.length().max(1e-3))
    } else {
        time.clamp(0.0, c.length())
    };
    sample_into(c, tracks, t, 1.0, &mut rot, &mut pelvis);
    (rot.iter().map(QAccum::get).collect(), pelvis)
}

impl Player {
    /// Moves to `clip` at `time`, the old pose's difference decaying from it
    /// (inertialization).
    fn switch_to(&mut self, bank: &Bank, clip: u32, time: f32) {
        if let Some((last_rot, last_pelvis)) = &self.last {
            let (rot, pelvis) = self.shaped_pose(bank, clip, time);
            self.offset = last_rot
                .iter()
                .zip(&rot)
                .map(|(a, b)| (*a * b.conj()).normalized())
                .collect();
            self.offset_pelvis = *last_pelvis - pelvis;
            self.offset_age = 0.0;
        }
        self.clip = clip;
        self.time = time;
        self.started = true;
    }

    /// Plays `clip` from `time` with no search for `lock` seconds (the airborne
    /// states' jumps, falls and landings), blended in from the pose shown.
    pub fn play(&mut self, bank: &Bank, clip: u32, time: f32, lock: f32) {
        self.shape = None;
        self.play_on(bank, clip, time, lock);
    }

    /// Plays `clip` like [`Player::play`], shaped by `shape` until the next
    /// clip: mixed with a second clip, at its rate, its root's travel scaled.
    /// `lock` is in the clip's own seconds (at its own rate).
    pub fn play_shaped(&mut self, bank: &Bank, clip: u32, time: f32, lock: f32, shape: Shape) {
        let rate = if shape.rate.is_finite() && shape.rate > 0.0 { shape.rate } else { 1.0 };
        let mix = shape
            .mix
            .filter(|&(c, w)| (c as usize) < bank.clips.len() && w.is_finite() && w > 0.0)
            .map(|(c, w)| (c, w.min(1.0)));
        let reach = if shape.reach.is_finite() { shape.reach.max(0.0) } else { 1.0 };
        self.shape = Some(Shape { mix, rate, reach });
        self.play_on(bank, clip, time, lock / rate);
    }

    /// A clip's pose at `time`, mixed by the shape's second clip if any.
    fn shaped_pose(&self, bank: &Bank, clip: u32, time: f32) -> (Vec<Q>, V3) {
        let (mut rot, mut pelvis) = pose_at(bank, clip, time);
        if let Some((other, w)) = self.shape.and_then(|s| s.mix) {
            let (rot2, pelvis2) = pose_at(bank, other, time.min(bank.clips[other as usize].length()));
            for (a, b) in rot.iter_mut().zip(&rot2) {
                *a = a.nlerp(*b, w);
            }
            pelvis = pelvis.lerp(pelvis2, w);
        }
        (rot, pelvis)
    }

    fn play_on(&mut self, bank: &Bank, clip: u32, time: f32, lock: f32) {
        if !self.started {
            self.last = None;
        }
        self.switch_to(bank, clip, time);
        self.locked = lock.max(0.0);
        self.since_search = 0.0;
    }

    /// Plays `clip` like [`Player::play`] but cut in, with no blend from the
    /// pose shown: for a clip that starts where the body already is (a
    /// get-up from the fallen body's pose), where a blend from the last
    /// animated pose would pass through the air.
    pub fn cut_to(&mut self, bank: &Bank, clip: u32, time: f32, lock: f32) {
        self.last = None;
        self.offset.clear();
        self.offset_pelvis = V3::ZERO;
        self.play(bank, clip, time, lock);
    }

    /// Holds the playing clip `lock` seconds more from now, with no search.
    pub fn hold(&mut self, lock: f32) {
        self.locked = lock.max(0.0);
    }

    /// Whether a clip played by [`Player::play`] still holds the body.
    /// Whether the last update searched the database.
    pub fn searched(&self) -> bool {
        self.since_search == 0.0
    }

    pub fn is_locked(&self) -> bool {
        self.locked > 0.0
    }

    /// Seconds left before a played clip lets matching search again.
    pub fn lock_left(&self) -> f32 {
        self.locked
    }

    /// Whether the playing clip has reached its end (a non-looping one).
    pub fn at_end(&self, bank: &Bank) -> bool {
        let clip = &bank.clips[self.clip as usize];
        !clip.looping && self.time >= clip.length() - 1e-4
    }

    /// The normalised query: the playing frame's pose half and the wish's
    /// trajectory in the body's frame (`scale`: game units a source metre).
    fn query(
        &self,
        db: &Database,
        ahead: &Ahead,
        scale: f32,
        playing: Option<usize>,
    ) -> [f32; FEATURES] {
        // The pose half straight from the playing entry (already normalised);
        // before anything plays, the mean pose (0 once normalised).
        let mut q = [0.0; FEATURES];
        if let Some(e) = playing {
            q[..15].copy_from_slice(&db.row(e)[..15]);
        }
        let (s, c) = self.body_yaw.sin_cos();
        for k in 0..3 {
            let [wx, wy] = ahead.moved[k];
            // World to the body's frame (right, forward), then to source metres.
            let right = (wx * c - wy * s) / scale.max(1e-3);
            let forward = (wx * s + wy * c) / scale.max(1e-3);
            let turn = wrap(ahead.yaw[k] - self.body_yaw);
            let feats = [
                (15 + k * 2, right),
                (16 + k * 2, forward),
                (21 + k * 2, turn.sin()),
                (22 + k * 2, turn.cos()),
            ];
            for (d, v) in feats {
                q[d] = (v - db.mean[d]) * db.scale[d];
            }
        }
        let crouch = if ahead.crouch { 1.0 } else { 0.0 };
        q[27] = (crouch - db.mean[27]) * db.scale[27];
        let sprint = if ahead.sprint { 1.0 } else { 0.0 };
        q[28] = (sprint - db.mean[28]) * db.scale[28];
        q
    }

    /// Advances by `dt`, searching when due, and returns the pose and any switch.
    /// `sim_yaw` is the simulation's yaw the body is held near.
    pub fn update(
        &mut self,
        bank: &Bank,
        db: &Database,
        dt: f32,
        ahead: &Ahead,
        sim_yaw: f32,
        scale: f32,
    ) -> (Blend, Option<Switch>) {
        let dt = dt.clamp(0.0, 0.25);
        let mut switch = None;
        // A switch's difference shows whole on its own frame, then decays.
        self.offset_age += dt;
        let was_locked = self.locked > 0.0;
        self.locked = (self.locked - dt).max(0.0);
        let mut force = !self.started;
        if !self.started {
            self.body_yaw = sim_yaw;
            self.root_step = [0.0; 2];
            self.rate = 1.0;
        }
        if self.started {
            // Play on; the body turns as the clip's root turns.
            let clip = &bank.clips[self.clip as usize];
            let before = place_at_time(clip, self.time);
            let was = self.time;
            let own = self.shape.map_or(1.0, |s| s.rate);
            self.rate = self.pace.map_or(own, |p| warp_rate(clip, self.time, p));
            self.time += dt * self.rate;
            if !clip.looping && self.time >= clip.length() {
                self.time = clip.length();
                force = !was_locked || self.locked <= 0.0;
            }
            let after = place_at_time(clip, self.time);
            let step = before.to_local(after);
            let mut root = [step.x, step.y];
            let mut turn = wrap(after.yaw - before.yaw);
            if let Some(shape) = self.shape {
                if let Some((other, w)) = shape.mix {
                    // The second clip's root, over the same span of time.
                    let oc = &bank.clips[other as usize];
                    let (b, a) = (place_at_time(oc, was.min(oc.length())), place_at_time(oc, self.time.min(oc.length())));
                    let s = b.to_local(a);
                    root = [root[0] + (s.x - root[0]) * w, root[1] + (s.y - root[1]) * w];
                    turn += (wrap(a.yaw - b.yaw) - turn) * w;
                }
                root = root.map(|v| v * shape.reach);
            }
            self.root_step = root;
            self.body_yaw = wrap(self.body_yaw - turn);
        }
        // Held near the simulation's yaw.
        let gap = wrap(sim_yaw - self.body_yaw);
        let pull = 1.0 - decay(dt, ADJUST_HALFLIFE);
        let mut yaw = self.body_yaw + gap * pull;
        let gap = wrap(sim_yaw - yaw);
        if gap.abs() > MAX_YAW_GAP {
            yaw = sim_yaw - MAX_YAW_GAP * gap.signum();
        }
        self.body_yaw = wrap(yaw);

        self.since_search += dt;
        let frame = (self.time * bank.clips[self.clip as usize].rate).round() as usize;
        let playing = if self.started {
            db.entry_of(self.clip, frame)
        } else {
            None
        };
        let crouch_now = bank.clips[self.clip as usize].stance == Stance::Crouch;
        let style = if db.has_style(self.style) {
            self.style
        } else {
            Style::Neutral
        };
        // The playing clip is of another style (a held clip, idle break or
        // hit, counts as no style): matching moves off it at the next search.
        let off_style = self.started
            && db.entry_of(self.clip, 0).is_some()
            && db.style_of(self.clip) != style;
        let due = self.since_search >= SEARCH_EVERY
            || force
            || (self.started && crouch_now != ahead.crouch)
            || off_style
            // A held clip's lock just ran out: matching takes over at once.
            || (was_locked && self.locked <= 0.0);
        if due && self.locked <= 0.0 && (force || !self.hold_search) {
            self.since_search = 0.0;
            let q = self.query(db, ahead, scale, playing);
            // With nothing playing there is no pose to match: the trajectory alone.
            let first = if playing.is_some() { 0 } else { 15 };
            let found = db.search(&q, first, style).or_else(|| db.search(&q, first, Style::Neutral));
            if let Some((best, cost)) = found {
                let (clip, f) = db.entries[best];
                let current = playing.filter(|_| !off_style).map(|e| db.cost(e, &q));
                let same_place = self.started
                    && clip == self.clip
                    && (f as i64 - frame as i64).abs() <= SAME_PLACE;
                let better = current.is_none_or(|c| cost < c * SWITCH_SHARE) || force;
                if !same_place && better {
                    let new_time = f as f32 / bank.clips[clip as usize].rate;
                    switch = Some(Switch {
                        from: self.started.then_some(self.clip),
                        to: clip,
                        frame: f,
                        cost,
                    });
                    self.shape = None;
                    self.switch_to(bank, clip, new_time);
                }
            }
        }

        let (mut rot, mut pelvis) = self.shaped_pose(bank, self.clip, self.time);
        if !self.offset.is_empty() {
            let w = decay(self.offset_age, INERT_HALFLIFE);
            if w < 1e-3 {
                self.offset.clear();
            } else {
                for (r, o) in rot.iter_mut().zip(&self.offset) {
                    *r = (Q::IDENTITY.nlerp(*o, w) * *r).normalized();
                }
                pelvis = pelvis + self.offset_pelvis * w;
            }
        }
        self.last = Some((rot.clone(), pelvis));
        let used = match self.shape.and_then(|s| s.mix) {
            Some((other, w)) => vec![(self.clip as usize, 1.0 - w), (other as usize, w)],
            None => vec![(self.clip as usize, 1.0)],
        };
        (
            Blend {
                rot,
                pelvis,
                used,
            },
            switch,
        )
    }
}

/// Whether a bank can be motion matched: most of its moving clips carry root motion.
pub fn usable(bank: &Bank) -> bool {
    let moving: Vec<&Clip> = bank.clips.iter().filter(|c| c.gait != Gait::Idle).collect();
    !moving.is_empty() && moving.iter().filter(|c| !c.root.is_empty()).count() * 2 > moving.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Region, Track};

    /// One track turning about Z; the root walks forward `speed` m/s and turns
    /// `turn` rad/s.
    fn clip(
        name: &str,
        gait: Gait,
        stance: Stance,
        speed: f32,
        turn: f32,
        looping: bool,
        frames: u32,
    ) -> Clip {
        let rate = 30.0;
        let mut root = Vec::new();
        let mut p = Place::default();
        for _ in 0..frames {
            root.push([p.x, p.y, p.yaw]);
            p = p.then(Place {
                x: 0.0,
                y: speed / rate,
                yaw: turn / rate,
            });
        }
        Clip {
            packed: Vec::new(),
            name: name.into(),
            stance,
            gait,
            angle: 0.0,
            looping,
            rate,
            frames,
            velocity: v3(0.0, speed, 0.0),
            cycles: vec![0.0],
            rot: (0..frames)
                .map(|f| Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.01 * f as f32 + speed))
                .collect(),
            pelvis: vec![V3::ZERO; frames as usize],
            root: if speed == 0.0 && turn == 0.0 {
                Vec::new()
            } else {
                root
            },
            rise: Vec::new(),
            feet: vec![[v3(-0.1, 0.0, 0.1), v3(0.1, 0.0, 0.1)]; frames as usize],
        }
    }

    fn bank() -> Bank {
        Bank {
            tracks: vec![Track {
                target: "Pelvis".into(),
                source: "pelvis".into(),
                target_aim: String::new(),
                source_dir: None,
                region: Region::Body,
            }],
            pelvis_track: 0,
            source_leg: 1.0,
            target_legs: Default::default(),
            matching: Vec::new(),
            clips: vec![
                clip("idle", Gait::Idle, Stance::Stand, 0.0, 0.0, true, 61),
                clip("walk", Gait::Walk, Stance::Stand, 1.5, 0.0, true, 31),
                clip("run", Gait::Run, Stance::Stand, 4.0, 0.0, true, 25),
                clip("turn_l", Gait::Other, Stance::Stand, 0.0, 1.6, false, 31),
                clip(
                    "crouch_walk",
                    Gait::Walk,
                    Stance::Crouch,
                    1.0,
                    0.0,
                    true,
                    31,
                ),
            ],
        }
    }

    fn ahead_of(speed: f32, turn: f32, crouch: bool) -> Ahead {
        // Heading 0 (north, +Y); `turn` radians clockwise by the end.
        let mut a = Ahead {
            crouch,
            ..Default::default()
        };
        for k in 0..3 {
            a.moved[k] = [0.0, speed * AHEAD_SECONDS[k]];
            a.yaw[k] = turn * AHEAD_SECONDS[k];
        }
        a
    }

    fn settle(ahead: Ahead) -> (Player, u32) {
        let bank = bank();
        let db = Database::new(&bank);
        let mut p = Player::default();
        for _ in 0..30 {
            p.update(&bank, &db, 1.0 / 30.0, &ahead, 0.0, 1.0);
        }
        (p.clone(), p.clip)
    }

    #[test]
    fn the_wanted_style_is_matched_and_a_bank_without_it_matches_neutral() {
        let mut bank = bank();
        bank.clips.push(clip("M_Relaxed_Walk_Loop", Gait::Other, Stance::Stand, 1.4, 0.0, true, 31));
        let relaxed = bank.clips.len() as u32 - 1;
        let db = Database::new(&bank);
        assert!(db.has_style(Style::Relaxed) && db.style_of(relaxed) == Style::Relaxed);
        let walk = ahead_of(1.5, 0.0, false);
        let mut p = Player {
            style: Style::Relaxed,
            ..Default::default()
        };
        for _ in 0..30 {
            p.update(&bank, &db, 1.0 / 30.0, &walk, 0.0, 1.0);
        }
        assert_eq!(p.clip, relaxed);
        // Wanted Neutral again: the next search leaves the Relaxed walk.
        p.style = Style::Neutral;
        p.update(&bank, &db, 1.0 / 30.0, &walk, 0.0, 1.0);
        assert_eq!(bank.clips[p.clip as usize].name, "walk");
        // A bank with no Relaxed clips matches Neutral for a Relaxed wish.
        let plain = self::bank();
        let db = Database::new(&plain);
        let mut p = Player {
            style: Style::Relaxed,
            ..Default::default()
        };
        p.update(&plain, &db, 1.0 / 30.0, &walk, 0.0, 1.0);
        assert_eq!(plain.clips[p.clip as usize].name, "walk");
    }

    #[test]
    fn places_compose_and_loops_go_on_round() {
        let a = Place {
            x: 1.0,
            y: 2.0,
            yaw: 0.5,
        };
        let b = Place {
            x: -0.3,
            y: 0.7,
            yaw: -0.2,
        };
        let c = a.then(b);
        let back = a.to_local(c);
        assert!(
            (back.x - b.x).abs() < 1e-5
                && (back.y - b.y).abs() < 1e-5
                && (back.yaw - b.yaw).abs() < 1e-5
        );
        let inv = a.inverse();
        let id = a.then(inv);
        assert!(id.x.abs() < 1e-5 && id.y.abs() < 1e-5 && id.yaw.abs() < 1e-5);
        let walk = clip("walk", Gait::Walk, Stance::Stand, 1.5, 0.0, true, 31);
        // One lap is 30 frames (one second): 60 frames ahead is 3 m on.
        assert!((place_at(&walk, 90).y - 4.5).abs() < 1e-3);
        assert!((place_at(&walk, -30).y + 1.5).abs() < 1e-3);
    }

    #[test]
    fn features_see_the_trajectory_and_the_feet_move_backwards_under_a_walk() {
        let walk = clip("walk", Gait::Walk, Stance::Stand, 1.5, 0.0, true, 31);
        let f = features(&walk, 3);
        assert!(
            (f[16] - 0.5).abs() < 1e-3 && (f[20] - 1.5).abs() < 1e-3,
            "{f:?}"
        );
        // Fixed under the root, the feet travel with it: forward at 1.5 m/s.
        assert!((f[7] - 1.5).abs() < 1e-2, "{f:?}");
        assert!((f[22] - 1.0).abs() < 1e-5 && f[27] == 0.0);
    }

    #[test]
    fn a_clip_that_ends_moving_keeps_its_last_second_out() {
        let start = clip("start", Gait::Other, Stance::Stand, 2.0, 0.0, false, 45);
        assert_eq!(searchable(&start), 15);
        let stop = clip("turn", Gait::Other, Stance::Stand, 0.0, 1.0, false, 45);
        assert_eq!(searchable(&stop), 45);
        let inplace = clip("inplace", Gait::Walk, Stance::Stand, 0.0, 0.0, true, 31);
        assert_eq!(searchable(&inplace), 0);
    }

    #[test]
    fn the_boxed_search_finds_what_comparing_every_entry_finds() {
        let bank = bank();
        let mut db = Database::new(&bank);
        let mut back = Database::from_bytes(&db.to_bytes(), &bank).unwrap();
        // Part built, then whole: the same answers either way.
        db.bound_some(1);
        while !back.bound_some(2) {}
        // A spread of queries, near the data and far from it.
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 6.0 - 3.0
        };
        for _ in 0..300 {
            let mut q = [0.0; FEATURES];
            for v in &mut q {
                *v = next();
            }
            for first in [0, 15] {
                assert_eq!(db.search(&q, first, Style::Neutral), db.search_all(&q, first, Style::Neutral));
                assert_eq!(back.search(&q, first, Style::Neutral), db.search_all(&q, first, Style::Neutral));
            }
        }
    }

    #[test]
    fn a_held_search_waits_until_let_go() {
        let bank = bank();
        let db = Database::new(&bank);
        let mut p = Player::default();
        let stand = ahead_of(0.0, 0.0, false);
        // The first search is forced, held or not.
        p.hold_search = true;
        p.update(&bank, &db, 1.0 / 30.0, &stand, 0.0, 1.0);
        assert!(p.searched());
        // Due by the timer, a held search waits: the wish to run is not seen.
        let run = ahead_of(4.0, 0.0, false);
        for _ in 0..10 {
            p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
        }
        assert!(!p.searched());
        assert_eq!(p.clip, 0, "still the idle");
        p.hold_search = false;
        p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
        assert!(p.searched());
        assert_ne!(p.clip, 0, "on the move once let go (from the idle's pose a walk first)");
    }

    #[test]
    fn the_search_follows_the_wish() {
        assert_eq!(settle(ahead_of(0.0, 0.0, false)).1, 0, "standing: the idle");
        assert_eq!(settle(ahead_of(1.5, 0.0, false)).1, 1, "1.5 m/s: the walk");
        assert_eq!(settle(ahead_of(4.0, 0.0, false)).1, 2, "4 m/s: the run");
        assert_eq!(
            settle(ahead_of(1.0, 0.0, true)).1,
            4,
            "crouched: the crouched walk"
        );
    }

    #[test]
    fn turning_on_the_spot_picks_the_turn_and_the_body_turns_with_its_root() {
        let bank = bank();
        let db = Database::new(&bank);
        let mut p = Player::default();
        // Facing turns 1.6 rad anti-clockwise over the second: heading −1.6.
        let a = ahead_of(0.0, -1.6, false);
        let (_, s) = p.update(&bank, &db, 1.0 / 30.0, &a, 0.0, 1.0);
        assert_eq!(s.map(|s| s.to), Some(3));
        let before = p.body_yaw;
        for _ in 0..5 {
            // The simulation's yaw stays put: only the clip turns the body.
            p.update(&bank, &db, 1.0 / 30.0, &a, before, 1.0);
        }
        assert_eq!(p.clip, 3);
        assert!(p.body_yaw < before - 0.05, "{} {}", p.body_yaw, before);
    }

    #[test]
    fn a_clip_plays_faster_or_slower_to_meet_the_capsule() {
        let walk = clip("walk", Gait::Walk, Stance::Stand, 1.5, 0.0, true, 31);
        assert!((clip_speed(&walk, 0.5) - 1.5).abs() < 1e-3);
        assert!((warp_rate(&walk, 0.5, 1.2) - 0.8).abs() < 1e-3, "slower");
        assert_eq!(warp_rate(&walk, 0.5, 0.3), WARP_MIN, "no slower than the least");
        assert_eq!(warp_rate(&walk, 0.5, 4.0), WARP_MAX);
        let idle = clip("idle", Gait::Idle, Stance::Stand, 0.0, 0.0, true, 61);
        assert_eq!(warp_rate(&idle, 0.5, 1.0), 1.0, "a standing loop keeps its rate");
        let start = clip("start", Gait::Other, Stance::Stand, 0.0, 0.0, false, 31);
        assert_eq!(warp_rate(&start, 0.1, 1.0), 1.0, "no root: its own rate");

        // The root's step follows the warp: a capsule at 1.2 m/s, a walk of 1.5.
        let bank = bank();
        let db = Database::new(&bank);
        let mut p = Player {
            pace: Some(1.2),
            ..Player::default()
        };
        let ahead = ahead_of(1.5, 0.0, false);
        for _ in 0..5 {
            p.update(&bank, &db, 1.0 / 30.0, &ahead, 0.0, 1.0);
        }
        assert_eq!(p.clip, 1);
        assert!((p.rate - 0.8).abs() < 1e-3, "{}", p.rate);
        assert!((p.root_step[1] - 1.2 / 30.0).abs() < 1e-3, "{:?}", p.root_step);
    }

    #[test]
    fn sprint_clips_play_only_while_the_engine_says_sprint() {
        let mut bank = bank();
        bank.clips.push(clip(
            "M_Neutral_Sprint_Start_F_Lfoot",
            Gait::Other,
            Stance::Stand,
            4.5,
            0.0,
            false,
            61,
        ));
        let db = Database::new(&bank);
        let pick = |sprint: bool| {
            let mut p = Player::default();
            let ahead = Ahead {
                sprint,
                ..ahead_of(4.5, 0.0, false)
            };
            for _ in 0..10 {
                p.update(&bank, &db, 1.0 / 30.0, &ahead, 0.0, 1.0);
            }
            p.clip
        };
        assert_eq!(pick(false), 2, "a fast run is not a sprint");
        assert_eq!(pick(true), 5, "sprinting: the sprint clip");
    }

    #[test]
    fn a_played_clip_holds_until_its_lock_ends_then_matching_takes_over() {
        let mut bank = bank();
        bank.clips
            .push(clip("land", Gait::Air, Stance::Stand, 0.0, 0.0, false, 10));
        let db = Database::new(&bank);
        assert_eq!(db.clip_entries[5].1, 0, "an air clip is never searched");
        let mut p = Player::default();
        let run = ahead_of(4.0, 0.0, false);
        for _ in 0..5 {
            p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
        }
        p.play(&bank, 5, 0.0, 0.5);
        // The run is wished for, but the landing plays (and holds its end).
        for _ in 0..14 {
            let (_, s) = p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
            assert!(s.is_none());
            assert_eq!(p.clip, 5);
        }
        assert!(p.at_end(&bank));
        let mut back = None;
        for _ in 0..3 {
            back = back.or(p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0).1);
        }
        assert_eq!(back.map(|s| s.to), Some(2), "back to the run");
        assert!(!p.is_locked());
    }

    #[test]
    fn a_shaped_clip_mixes_its_two_roots_and_scales_rate_and_reach() {
        let mut bank = bank();
        bank.clips.push(clip("step_a", Gait::Air, Stance::Stand, 1.0, 0.0, false, 61));
        bank.clips.push(clip("step_b", Gait::Air, Stance::Stand, 3.0, 0.0, false, 61));
        let db = Database::new(&bank);
        let mut p = Player::default();
        let idle = ahead_of(0.0, 0.0, false);
        p.update(&bank, &db, 1.0 / 30.0, &idle, 0.0, 1.0);
        let shape = Shape { mix: Some((6, 0.5)), rate: 0.5, reach: 1.5 };
        p.play_shaped(&bank, 5, 0.0, 1.0, shape);
        assert!((p.lock_left() - 2.0).abs() < 1e-5, "the lock is in the clip's seconds");
        let (blend, _) = p.update(&bank, &db, 1.0 / 30.0, &idle, 0.0, 1.0);
        // Half of each (2 m/s), at half the rate (1/60 s of clip), half again as far.
        let want = 2.0 / 60.0 * 1.5;
        assert!((p.root_step[1] - want).abs() < 1e-4, "{:?}", p.root_step);
        assert!((p.time - 1.0 / 60.0).abs() < 1e-5);
        assert_eq!(blend.used, vec![(5, 0.5), (6, 0.5)]);
        // A plain play drops the shape.
        p.play(&bank, 5, 0.0, 1.0);
        assert_eq!(p.shape, None);
    }

    #[test]
    fn a_switch_is_smoothed_and_the_difference_dies_away() {
        let bank = bank();
        let db = Database::new(&bank);
        let mut p = Player::default();
        let idle = ahead_of(0.0, 0.0, false);
        let mut last = Blend::default();
        for _ in 0..10 {
            last = p.update(&bank, &db, 1.0 / 30.0, &idle, 0.0, 1.0).0;
        }
        let run = ahead_of(4.0, 0.0, false);
        let mut switched = false;
        let mut first = None;
        for _ in 0..6 {
            let (b, s) = p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
            if s.is_some() && first.is_none() {
                switched = true;
                first = Some(b.rot[0]);
            }
        }
        assert!(switched);
        // Right after the switch the pose is still near the idle's.
        let jump = (last.rot[0].conj() * first.unwrap()).angle();
        assert!(jump < 0.2, "{jump}");
        for _ in 0..60 {
            p.update(&bank, &db, 1.0 / 30.0, &run, 0.0, 1.0);
        }
        assert!(p.offset.is_empty());
    }

    #[test]
    fn a_baked_database_reads_back_and_refuses_another_bank() {
        let bank = bank();
        let db = Database::new(&bank);
        let back = Database::from_bytes(&db.to_bytes(), &bank).unwrap();
        assert_eq!(back.entries, db.entries);
        assert_eq!(back.data, db.data);
        assert_eq!(back.clip_entries, db.clip_entries);
        let mut other = bank.clone();
        other.clips.pop();
        assert!(Database::from_bytes(&db.to_bytes(), &other).is_err());
        assert!(Database::from_bytes(&db.to_bytes()[..20], &bank).is_err());
    }

    #[test]
    fn a_bank_without_root_motion_is_not_matched() {
        let mut b = bank();
        assert!(usable(&b));
        for c in &mut b.clips {
            c.root.clear();
        }
        assert!(!usable(&b));
    }
}
