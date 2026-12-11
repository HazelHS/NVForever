// SPDX-License-Identifier: MIT OR Apache-2.0
//! The clip bank: motion baked skeleton-neutral, so that it holds nothing of any
//! target skeleton (the mod finishes the retarget at run time, `retarget`).
//!
//! Everything is in the **canonical frame**: +X right, +Y forward, +Z up, the
//! character standing at the origin. Rotations are **world deltas from the
//! source's rest pose**, `D(t) = R(t) · R_rest⁻¹`, so a bone at rest has the
//! identity. Lengths are in source metres; the mod scales them by the ratio of
//! the target's leg length to `source_leg`.
//!
//! Layout (little-endian): `NVMB`, version u32, then the fields in the order
//! of `Bank` below; strings are u16 length + UTF-8, lists are u32 count + items.

use crate::math::{Q, V3};

pub const MAGIC: &[u8; 4] = b"NVMB";
/// 4: each clip's root height (`Clip::rise`).
pub const VERSION: u32 = 4;

/// What a clip is for in the locomotion graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Idle = 0,
    Walk = 1,
    Run = 2,
    Sprint = 3,
    /// Jumps, falls and landings: played by the airborne states, never searched.
    Air = 4,
    Other = 255,
}

impl Gait {
    pub fn from_u8(v: u8) -> Gait {
        match v {
            0 => Gait::Idle,
            1 => Gait::Walk,
            2 => Gait::Run,
            3 => Gait::Sprint,
            4 => Gait::Air,
            _ => Gait::Other,
        }
    }
    pub fn parse(s: &str) -> Option<Gait> {
        Some(match s {
            "idle" => Gait::Idle,
            "walk" => Gait::Walk,
            "run" => Gait::Run,
            "sprint" => Gait::Sprint,
            "air" => Gait::Air,
            "other" => Gait::Other,
            _ => return None,
        })
    }
}

/// Where a track sits on the body: a mod may leave the arms to the game (a
/// drawn weapon) while it poses the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Body = 0,
    ArmLeft = 1,
    ArmRight = 2,
}

impl Region {
    pub fn from_u8(v: u8) -> Region {
        match v {
            1 => Region::ArmLeft,
            2 => Region::ArmRight,
            _ => Region::Body,
        }
    }
    pub fn is_arm(self) -> bool {
        self != Region::Body
    }
}

/// The locomotion set a clip belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Stand = 0,
    Crouch = 1,
}

impl Stance {
    pub fn from_u8(v: u8) -> Stance {
        if v == 1 {
            Stance::Crouch
        } else {
            Stance::Stand
        }
    }
    pub fn parse(s: &str) -> Option<Stance> {
        match s {
            "stand" => Some(Stance::Stand),
            "crouch" => Some(Stance::Crouch),
            _ => None,
        }
    }
}

/// One retargeted bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// The target bone's name (as `skeleton-info` reports it).
    pub target: String,
    /// The source bone, for reports only.
    pub source: String,
    /// The target bone this bone points at in its rest pose (empty: none). With
    /// `source_dir` it gives the rest-shape correction.
    pub target_aim: String,
    /// The direction the source bone points at its aim bone in the source rest
    /// pose, canonical frame.
    pub source_dir: Option<V3>,
    pub region: Region,
}

/// A rotation stored as four 16-bit components (`Bank::to_bytes`' `q16`).
fn q_from16(c: &[u8]) -> Q {
    const S: f32 = 1.0 / 32767.0;
    let (x, y, z, w) = (
        i16::from_le_bytes([c[0], c[1]]) as f32 * S,
        i16::from_le_bytes([c[2], c[3]]) as f32 * S,
        i16::from_le_bytes([c[4], c[5]]) as f32 * S,
        i16::from_le_bytes([c[6], c[7]]) as f32 * S,
    );
    // Stored unit length: only the rounding is mended, by one Newton step
    // instead of a square root.
    let k = 1.5 - 0.5 * (x * x + y * y + z * z + w * w);
    Q::new(x * k, y * k, z * k, w * k)
}

impl Clip {
    /// Rotation `i` of `frames × tracks` (frame-major).
    pub fn rot_at(&self, i: usize) -> Q {
        match self.packed.get(i * 8..i * 8 + 8) {
            Some(c) => q_from16(c),
            None => self.rot.get(i).copied().unwrap_or(Q::IDENTITY),
        }
    }

    /// How many rotations the clip holds.
    pub fn rot_len(&self) -> usize {
        if self.packed.is_empty() {
            self.rot.len()
        } else {
            self.packed.len() / 8
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub stance: Stance,
    pub gait: Gait,
    /// Travel direction, degrees from forward, positive to the right.
    pub angle: f32,
    pub looping: bool,
    /// Frames a second.
    pub rate: f32,
    pub frames: u32,
    /// Mean ground velocity, canonical frame, source metres a second (from the
    /// planted feet when the clip has no root motion).
    pub velocity: V3,
    /// Seconds at which the left foot plants, ascending: the clip's step cycles.
    pub cycles: Vec<f32>,
    /// `frames × tracks` world deltas, frame-major ([`Clip::rot_at`]): as
    /// built (the bake, tests), or as read from a bank, kept as its stored
    /// 16-bit quaternions in `packed` (8 bytes each, `rot` empty) and
    /// decoded when sampled, so a bank of millions of rotations loads by
    /// one copy a clip inside the start-up fuel.
    pub rot: Vec<Q>,
    pub packed: Vec<u8>,
    /// Per frame: the pelvis' offset from its rest place, canonical, metres.
    pub pelvis: Vec<V3>,
    /// Per frame: the root's place against its place at the first frame, in that
    /// first frame's canonical frame: x right, y forward (metres), and the yaw
    /// (radians, counter-clockwise seen from above). Empty: the clip has no root
    /// motion (the source's root stood still).
    pub root: Vec<[f32; 3]>,
    /// Per frame: the root's height over its first frame's (metres). Empty: the
    /// root stays at its height (every clip but climbs, vaults and the like).
    pub rise: Vec<f32>,
    /// Per frame: the ankles (left, right) against the root, canonical, metres.
    pub feet: Vec<[V3; 2]>,
}

impl Clip {
    pub fn length(&self) -> f32 {
        (self.frames.saturating_sub(1)) as f32 / self.rate
    }
    /// The root's height over the first frame's at `frame` (clamped), metres.
    pub fn rise_at(&self, frame: usize) -> f32 {
        match self.rise.len() {
            0 => 0.0,
            n => self.rise[frame.min(n - 1)],
        }
    }

    /// The root's place at `frame` (clamped), or none without root motion.
    pub fn root_at(&self, frame: usize) -> [f32; 3] {
        match self.root.len() {
            0 => [0.0; 3],
            n => self.root[frame.min(n - 1)],
        }
    }
    pub fn speed(&self) -> f32 {
        V3 {
            z: 0.0,
            ..self.velocity
        }
        .length()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bank {
    pub tracks: Vec<Track>,
    /// The track whose bone carries the pelvis offset.
    pub pelvis_track: u32,
    /// Source leg length (hip to ankle), metres.
    pub source_leg: f32,
    /// Target bones for the leg length and the forward direction: thigh, calf,
    /// foot and toe, left then right.
    pub target_legs: [[String; 4]; 2],
    pub clips: Vec<Clip>,
    /// The motion-matching database, baked (`crate::mm::Database::to_bytes`);
    /// empty when the bank has none.
    pub matching: Vec<u8>,
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        let b = s.as_bytes();
        self.0
            .extend_from_slice(&(b.len().min(u16::MAX as usize) as u16).to_le_bytes());
        self.0
            .extend_from_slice(&b[..b.len().min(u16::MAX as usize)]);
    }
    fn v3(&mut self, v: V3) {
        self.f32(v.x);
        self.f32(v.y);
        self.f32(v.z);
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    /// A unit quaternion in 16-bit fixed point (about 3e-5 a component).
    fn q16(&mut self, q: Q) {
        let q = q.normalized();
        let q = if q.w < 0.0 { -q } else { q };
        for c in q.to_array() {
            let v = (c.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            self.0.extend_from_slice(&v.to_le_bytes());
        }
    }
}

fn f32_at(c: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]])
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or_else(|| format!("bank ends early at byte {}", self.at))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn count(&mut self, item_bytes: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n.saturating_mul(item_bytes) > self.bytes.len() - self.at {
            return Err(format!("bank list of {n} items is longer than the file"));
        }
        Ok(n)
    }
    fn str(&mut self) -> Result<String, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|e| e.to_string())
    }
    fn v3(&mut self) -> Result<V3, String> {
        Ok(V3 {
            x: self.f32()?,
            y: self.f32()?,
            z: self.f32()?,
        })
    }
}

impl Bank {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(MAGIC);
        w.u32(VERSION);
        w.u32(self.tracks.len() as u32);
        for t in &self.tracks {
            w.str(&t.target);
            w.str(&t.source);
            w.str(&t.target_aim);
            match t.source_dir {
                Some(d) => {
                    w.u8(1);
                    w.v3(d);
                }
                None => w.u8(0),
            }
            w.u8(t.region as u8);
        }
        w.u32(self.pelvis_track);
        w.f32(self.source_leg);
        for leg in &self.target_legs {
            for name in leg {
                w.str(name);
            }
        }
        w.u32(self.clips.len() as u32);
        for c in &self.clips {
            w.str(&c.name);
            w.u8(c.stance as u8);
            w.u8(c.gait as u8);
            w.f32(c.angle);
            w.u8(c.looping as u8);
            w.f32(c.rate);
            w.u32(c.frames);
            w.v3(c.velocity);
            w.u32(c.cycles.len() as u32);
            for &t in &c.cycles {
                w.f32(t);
            }
            if c.packed.is_empty() {
                for &q in &c.rot {
                    w.q16(q);
                }
            } else {
                w.bytes(&c.packed);
            }
            for &p in &c.pelvis {
                w.v3(p);
            }
            w.u32(c.root.len() as u32);
            for r in &c.root {
                for &v in r {
                    w.f32(v);
                }
            }
            w.u32(c.rise.len() as u32);
            for &z in &c.rise {
                w.f32(z);
            }
            w.u32(c.feet.len() as u32);
            for f in &c.feet {
                w.v3(f[0]);
                w.v3(f[1]);
            }
        }
        w.u32(self.matching.len() as u32);
        w.0.extend_from_slice(&self.matching);
        w.0
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Bank, String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != MAGIC {
            return Err("not a motion bank (no NVMB)".into());
        }
        let version = r.u32()?;
        if version != VERSION {
            return Err(format!(
                "motion bank version {version}, this mod reads {VERSION}"
            ));
        }
        let n = r.count(4)?;
        let mut tracks = Vec::with_capacity(n);
        for _ in 0..n {
            let target = r.str()?;
            let source = r.str()?;
            let target_aim = r.str()?;
            let source_dir = if r.u8()? == 1 { Some(r.v3()?) } else { None };
            let region = Region::from_u8(r.u8()?);
            tracks.push(Track {
                target,
                source,
                target_aim,
                source_dir,
                region,
            });
        }
        let pelvis_track = r.u32()?;
        if pelvis_track as usize >= tracks.len() {
            return Err("pelvis track out of range".into());
        }
        let source_leg = r.f32()?;
        let mut target_legs: [[String; 4]; 2] = Default::default();
        for leg in &mut target_legs {
            for name in leg.iter_mut() {
                *name = r.str()?;
            }
        }
        let n = r.count(16)?;
        let mut clips = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.str()?;
            let stance = Stance::from_u8(r.u8()?);
            let gait = Gait::from_u8(r.u8()?);
            let angle = r.f32()?;
            let looping = r.u8()? != 0;
            let rate = r.f32()?;
            let frames = r.u32()?;
            let velocity = r.v3()?;
            let k = r.count(4)?;
            let cycles = (0..k).map(|_| r.f32()).collect::<Result<Vec<_>, _>>()?;
            let rots = (frames as usize)
                .checked_mul(tracks.len())
                .ok_or("clip too large")?;
            if rots.saturating_mul(8) > bytes.len() - r.at || frames == 0 || rate <= 0.0 {
                return Err(format!("clip {name}: bad frame count or rate"));
            }
            // Kept as stored: decoded when sampled (`Clip::rot_at`).
            let packed = r.take(rots * 8)?.to_vec();
            let pelvis = r
                .take(frames as usize * 12)?
                .as_chunks::<12>()
                .0
                .iter()
                .map(|c| {
                    let f = |i: usize| f32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap());
                    V3 {
                        x: f(0),
                        y: f(1),
                        z: f(2),
                    }
                })
                .collect();
            let k = r.count(12)?;
            if k != 0 && k != frames as usize {
                return Err(format!("clip {name}: {k} root places for {frames} frames"));
            }
            let root = r
                .take(k * 12)?
                .as_chunks::<12>()
                .0
                .iter()
                .map(|c| [f32_at(c, 0), f32_at(c, 4), f32_at(c, 8)])
                .collect();
            let k = r.count(4)?;
            if k != 0 && k != frames as usize {
                return Err(format!("clip {name}: {k} root heights for {frames} frames"));
            }
            let rise = r
                .take(k * 4)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32_at(c, 0))
                .collect();
            let k = r.count(24)?;
            if k != 0 && k != frames as usize {
                return Err(format!("clip {name}: {k} feet for {frames} frames"));
            }
            let feet = r
                .take(k * 24)?
                .as_chunks::<24>()
                .0
                .iter()
                .map(|c| {
                    let v = |o: usize| V3 {
                        x: f32_at(c, o),
                        y: f32_at(c, o + 4),
                        z: f32_at(c, o + 8),
                    };
                    [v(0), v(12)]
                })
                .collect();
            clips.push(Clip {
                name,
                stance,
                gait,
                angle,
                looping,
                rate,
                frames,
                velocity,
                cycles,
                rot: Vec::new(),
                packed,
                pelvis,
                root,
                rise,
                feet,
            });
        }
        let k = r.count(1)?;
        let matching = r.take(k)?.to_vec();
        if r.at != bytes.len() {
            return Err(format!("{} bytes after the last clip", bytes.len() - r.at));
        }
        Ok(Bank {
            tracks,
            pelvis_track,
            source_leg,
            target_legs,
            clips,
            matching,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::v3;

    pub(crate) fn sample() -> Bank {
        Bank {
            tracks: vec![
                Track {
                    target: "Pelvis".into(),
                    source: "pelvis".into(),
                    target_aim: String::new(),
                    source_dir: None,
                    region: Region::Body,
                },
                Track {
                    target: "Thigh".into(),
                    source: "thigh_l".into(),
                    target_aim: "Calf".into(),
                    source_dir: Some(v3(0.0, 0.0, -1.0)),
                    region: Region::ArmLeft,
                },
            ],
            pelvis_track: 0,
            source_leg: 0.85,
            target_legs: Default::default(),
            clips: vec![Clip {
                packed: Vec::new(),
                name: "walk".into(),
                stance: Stance::Crouch,
                gait: Gait::Walk,
                angle: 0.0,
                looping: true,
                rate: 30.0,
                frames: 2,
                velocity: v3(0.0, 1.4, 0.0),
                cycles: vec![0.0],
                rot: vec![
                    Q::IDENTITY,
                    Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.5),
                    Q::from_axis_angle(v3(1.0, 0.0, 0.0), -0.25),
                    Q::IDENTITY,
                ],
                pelvis: vec![V3::ZERO; 2],
                root: vec![[0.0, 0.0, 0.0], [0.0, 0.05, 0.1]],
                rise: vec![0.0, 0.25],
                feet: vec![[v3(-0.1, 0.0, 0.1), v3(0.1, 0.0, 0.1)]; 2],
            }],
            matching: vec![1, 2, 3],
        }
    }

    #[test]
    fn a_bank_reads_back_what_was_written() {
        let bank = sample();
        let back = Bank::from_bytes(&bank.to_bytes()).unwrap();
        // Rotations come back to within the 16-bit step.
        assert_eq!(back.clips[0].rot_len(), bank.clips[0].rot.len());
        for (i, b) in bank.clips[0].rot.iter().enumerate() {
            let a = back.clips[0].rot_at(i);
            assert!(a.dot(*b).abs() > 1.0 - 1e-6, "{a:?} {b:?}");
        }
        // Written again as read: the same bytes.
        assert_eq!(back.to_bytes(), bank.to_bytes());
        let mut same = back.clone();
        same.clips[0].rot = bank.clips[0].rot.clone();
        same.clips[0].packed = Vec::new();
        assert_eq!(same, bank);
    }

    #[test]
    fn a_cut_bank_is_refused() {
        let bytes = sample().to_bytes();
        for cut in [3, 10, bytes.len() - 1] {
            assert!(Bank::from_bytes(&bytes[..cut]).is_err());
        }
    }
}
