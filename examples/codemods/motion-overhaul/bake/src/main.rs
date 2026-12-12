// SPDX-License-Identifier: MIT OR Apache-2.0
//! motion-bake: glTF clips → the motion overhaul's clip bank.
//!
//! ```text
//! motion-bake import  --profile P.toml --clips C.toml [--source DIR] --out BANK
//!                     [--max-slide CM_PER_S] [--max-root-off PERCENT]
//! motion-bake report  --bank BANK
//! motion-bake preview --bank BANK --skeleton S.json [--png OUT.png] [--only a,b]
//! ```
//!
//! See README.md and docs/codemods/anim-overhaul-mod.md §4 and §13.

mod gltf;
mod png;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use motion_core::bank::{Bank, Clip, Gait, Region, Stance, Track};
use motion_core::graph::{sample_into, LocoState, Locomotion};
use motion_core::math::{v3, QAccum, Q, V3};
use motion_core::retarget::{topological, Pose, Rig, Skeleton};
use serde::Deserialize;

/// Frames a second of the bank.
const RATE: f32 = 30.0;
/// A foot counts as planted within this height of its lowest, source metres.
const CONTACT_HEIGHT: f32 = 0.03;
/// Left-foot plants closer together than this are one plant.
const MIN_CYCLE: f32 = 0.25;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Profile {
    name: String,
    /// The source's up axis: +x, -x, +y, -y, +z or -z.
    up: String,
    /// A ground-level root bone carrying root motion, if the skeleton has one.
    root: Option<String>,
    pelvis: String,
    /// The first bone of each arm (its clavicle): it and the bones under it are
    /// the arm regions, which the mod leaves to the game while a weapon is drawn.
    arm_l: String,
    arm_r: String,
    /// Thigh, calf, foot and toe of each source leg.
    leg_l: [String; 4],
    leg_r: [String; 4],
    target_leg_l: [String; 4],
    target_leg_r: [String; 4],
    /// `[source, target]` or `[source, target, source aim, target aim]`.
    bones: Vec<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipList {
    clip: Vec<ClipEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipEntry {
    /// The clip's file name without extension; found as `<source>/<file>/<file>.gltf`,
    /// `<source>/<file>.gltf` or `.glb`.
    file: String,
    /// The name in the bank (default: `file`).
    name: Option<String>,
    gait: String,
    /// stand (default) or crouch.
    #[serde(default = "stand")]
    stance: String,
    #[serde(default)]
    angle: f32,
    #[serde(default = "yes", rename = "loop")]
    looping: bool,
}

fn yes() -> bool {
    true
}

fn stand() -> String {
    "stand".into()
}

fn axis(s: &str) -> Result<V3, String> {
    Ok(match s {
        "+x" | "x" => v3(1.0, 0.0, 0.0),
        "-x" => v3(-1.0, 0.0, 0.0),
        "+y" | "y" => v3(0.0, 1.0, 0.0),
        "-y" => v3(0.0, -1.0, 0.0),
        "+z" | "z" => v3(0.0, 0.0, 1.0),
        "-z" => v3(0.0, 0.0, -1.0),
        _ => return Err(format!("axis {s}: use +x, -x, +y, -y, +z or -z")),
    })
}

fn find_clip_file(source: &Path, file: &str) -> Result<PathBuf, String> {
    let candidates = [
        source.join(file).join(format!("{file}.gltf")),
        source.join(file).join(format!("{file}.glb")),
        source.join(format!("{file}.gltf")),
        source.join(format!("{file}.glb")),
    ];
    candidates
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .ok_or_else(|| format!("clip {file}: no .gltf or .glb under {}", source.display()))
}

/// A source clip posed through time: world (model) transforms of every node.
struct Source {
    gltf: gltf::Gltf,
    order: Vec<usize>,
    parents: Vec<i32>,
    by_name: HashMap<String, usize>,
    /// Channels of the first animation, by node.
    channels: Vec<Vec<usize>>,
    length: f32,
}

impl Source {
    fn load(path: &Path) -> Result<Source, String> {
        let gltf = gltf::load(path)?;
        let parents: Vec<i32> = gltf
            .nodes
            .iter()
            .map(|n| n.parent.map_or(-1, |p| p as i32))
            .collect();
        let order = topological(&parents);
        let by_name = gltf
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.name.clone(), i))
            .collect();
        let mut channels = vec![Vec::new(); gltf.nodes.len()];
        let mut length: f32 = 0.0;
        if let Some(anim) = gltf.animations.first() {
            for (c, ch) in anim.channels.iter().enumerate() {
                if let Some(slot) = channels.get_mut(ch.node) {
                    slot.push(c);
                    length = length.max(ch.end());
                }
            }
        }
        Ok(Source {
            gltf,
            order,
            parents,
            by_name,
            channels,
            length,
        })
    }

    fn node(&self, name: &str) -> Result<usize, String> {
        self.by_name
            .get(name)
            .copied()
            .ok_or_else(|| format!("no bone {name}"))
    }

    /// World rotations and positions at `t` (None: the rest pose).
    fn world(&self, t: Option<f32>) -> Vec<(Q, V3)> {
        let n = self.gltf.nodes.len();
        let mut out = vec![(Q::IDENTITY, V3::ZERO, v3(1.0, 1.0, 1.0)); n];
        let anim = self.gltf.animations.first();
        for &b in &self.order {
            let node = &self.gltf.nodes[b];
            let (mut r, mut p, mut s) = (node.rot, node.pos, node.scale);
            if let (Some(t), Some(anim)) = (t, anim) {
                for &c in &self.channels[b] {
                    let ch = &anim.channels[c];
                    let v = ch.sample(t);
                    match ch.path {
                        gltf::Path3::Rotation => r = Q::new(v[0], v[1], v[2], v[3]).normalized(),
                        gltf::Path3::Translation => p = v3(v[0], v[1], v[2]),
                        gltf::Path3::Scale => s = v3(v[0], v[1], v[2]),
                    }
                }
            }
            out[b] = match usize::try_from(self.parents[b]).ok() {
                Some(parent) => {
                    let (pr, pp, ps) = out[parent];
                    let scaled = v3(p.x * ps.x, p.y * ps.y, p.z * ps.z);
                    (
                        pr * r,
                        pp + pr.rotate(scaled),
                        v3(ps.x * s.x, ps.y * s.y, ps.z * s.z),
                    )
                }
                None => (r, p, s),
            };
        }
        out.into_iter().map(|(r, p, _)| (r, p)).collect()
    }
}

/// Source model frame → canonical frame, and the root to measure from.
struct Frame {
    to_canonical: Q,
    root: Option<usize>,
}

impl Frame {
    /// A pose relative to the root (when there is one), in the canonical frame.
    fn relative(&self, world: &[(Q, V3)]) -> Vec<(Q, V3)> {
        let (rr, rp) = self.root.map_or((Q::IDENTITY, V3::ZERO), |r| world[r]);
        let inv = rr.conj();
        world
            .iter()
            .map(|&(r, p)| {
                (
                    self.to_canonical * (inv * r) * self.to_canonical.conj(),
                    self.to_canonical.rotate(inv.rotate(p - rp)),
                )
            })
            .collect()
    }
}

/// Seconds at which the ankle is furthest forward along the travel direction:
/// heel strikes, one a step cycle. A clip that does not travel is one cycle.
fn step_cycles(ankle: &[V3], velocity: V3, looping: bool) -> Vec<f32> {
    let Some(dir) = v3(velocity.x, velocity.y, 0.0)
        .normalized()
        .filter(|_| velocity.length() > 0.2)
    else {
        return vec![0.0];
    };
    let n = ankle.len();
    // A loop's last frame repeats its first.
    let period = if looping && n > 2 { n - 1 } else { n };
    let s: Vec<f32> = ankle[..period].iter().map(|p| p.dot(dir)).collect();
    let mean = s.iter().sum::<f32>() / period.max(1) as f32;
    let window = (MIN_CYCLE * RATE / 2.0) as isize;
    let at = |i: isize| -> Option<f32> {
        if looping {
            Some(s[i.rem_euclid(period as isize) as usize])
        } else {
            (0..period as isize).contains(&i).then(|| s[i as usize])
        }
    };
    let mut out: Vec<f32> = Vec::new();
    for (f, &v) in s.iter().enumerate() {
        if v <= mean {
            continue;
        }
        let peak = (-window..=window)
            .filter(|&d| d != 0)
            .all(|d| at(f as isize + d).is_none_or(|w| if d < 0 { v > w } else { v >= w }));
        let t = f as f32 / RATE;
        if peak && out.last().is_none_or(|&last| t - last >= MIN_CYCLE) {
            out.push(t);
        }
    }
    if out.is_empty() {
        out.push(0.0);
    }
    out
}

struct Baked {
    clip: Clip,
    /// Planted frames of each foot, for the report.
    planted: [usize; 2],
    /// The validation (§4.2 step 7), with root motion only: how fast planted
    /// feet move over the ground (cm/s), and how far the root's speed is from
    /// the speed the planted feet give (percent).
    slide: Option<f32>,
    root_off: Option<f32>,
}

/// How fast planted feet move over the ground, cm/s: each foot's lowest point
/// (ankle or toe; `low` says which) placed in the world by the root's place
/// and turn (`root`: x, y, yaw, metres), over the middle half of each plant
/// (a heel strike and a toe-off move the lowest point while it is still within
/// the plant's height) where the same point stays lowest. `None` without root
/// motion or plants.
fn foot_slide(low: &[Vec<(V3, bool)>; 2], contact: &[Vec<bool>], root: &[[f32; 3]]) -> Option<f32> {
    if root.is_empty() {
        return None;
    }
    let world = |side: usize, f: usize| {
        let (p, _) = low[side][f];
        let r = root[f.min(root.len() - 1)];
        let q = Q::from_axis_angle(v3(0.0, 0.0, 1.0), r[2]);
        let w = q.rotate(p);
        v3(w.x + r[0], w.y + r[1], 0.0)
    };
    let (mut moved, mut frames) = (0.0, 0usize);
    for side in 0..2 {
        let n = low[side].len();
        let mut f = 0;
        while f < n {
            if !contact[side][f] {
                f += 1;
                continue;
            }
            let start = f;
            while f < n && contact[side][f] {
                f += 1;
            }
            // The plant start..f: its middle half.
            let len = f - start;
            let (a, b) = (start + len / 4, start + len - len / 4);
            for g in a..b.saturating_sub(1) {
                if low[side][g].1 == low[side][g + 1].1 {
                    moved += (world(side, g + 1) - world(side, g)).length();
                    frames += 1;
                }
            }
        }
    }
    (frames > 0).then(|| moved / (frames as f32 / RATE) * 100.0)
}

fn bake_clip(
    source: &Source,
    profile: &Profile,
    frame: &Frame,
    bones: &[usize],
    entry: &ClipEntry,
    gait: Gait,
    stance: Stance,
) -> Result<Baked, String> {
    let rest = frame.relative(&source.world(None));
    let frames = ((source.length * RATE).round() as u32 + 1).max(1);
    let pelvis = source.node(&profile.pelvis)?;
    let feet = [
        (
            source.node(&profile.leg_l[2])?,
            source.node(&profile.leg_l[3])?,
        ),
        (
            source.node(&profile.leg_r[2])?,
            source.node(&profile.leg_r[3])?,
        ),
    ];
    let mut rot = Vec::with_capacity(frames as usize * bones.len());
    let mut pelvis_off = Vec::with_capacity(frames as usize);
    let mut foot_pos: [Vec<V3>; 2] = [Vec::new(), Vec::new()];
    let mut lowest: [Vec<(V3, bool)>; 2] = [Vec::new(), Vec::new()];
    let mut ankles: [Vec<V3>; 2] = [Vec::new(), Vec::new()];
    let mut root_places: Vec<[f32; 3]> = Vec::with_capacity(frames as usize);
    let mut rise: Vec<f32> = Vec::with_capacity(frames as usize);
    let mut first_root: Option<(Q, V3)> = None;
    for f in 0..frames {
        let t = (f as f32 / RATE).min(source.length);
        let world = source.world(Some(t));
        let pose = frame.relative(&world);
        // The root's place against its first place, in the first place's
        // canonical frame: x right, y forward, and the yaw (counter-clockwise).
        if let Some(r) = frame.root {
            let (rr, rp) = world[r];
            let (r0, p0) = *first_root.get_or_insert((rr, rp));
            let c = frame.to_canonical;
            let d = c.rotate(r0.conj().rotate(rp - p0));
            let turn = c * (r0.conj() * rr) * c.conj();
            let fwd = turn.rotate(v3(0.0, 1.0, 0.0));
            root_places.push([d.x, d.y, (-fwd.x).atan2(fwd.y)]);
            rise.push(d.z);
        }
        for &src in bones {
            rot.push((pose[src].0 * rest[src].0.conj()).normalized());
        }
        pelvis_off.push(pose[pelvis].1 - rest[pelvis].1);
        for (side, (foot, toe)) in feet.iter().enumerate() {
            let (a, b) = (pose[*foot].1, pose[*toe].1);
            foot_pos[side].push(if a.z < b.z { a } else { b });
            lowest[side].push(if a.z < b.z { (a, false) } else { (b, true) });
            ankles[side].push(a);
        }
    }

    // Contacts: each foot near its lowest height.
    let contact: Vec<Vec<bool>> = foot_pos
        .iter()
        .map(|track| {
            let low = track.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
            track.iter().map(|p| p.z < low + CONTACT_HEIGHT).collect()
        })
        .collect();
    let mut sum = V3::ZERO;
    let mut count = 0;
    for side in 0..2 {
        for f in 0..frames as usize - 1 {
            if contact[side][f] && contact[side][f + 1] {
                let d = foot_pos[side][f + 1] - foot_pos[side][f];
                sum = sum + v3(d.x, d.y, 0.0) * RATE;
                count += 1;
            }
        }
    }
    let velocity = if count > 0 && gait != Gait::Idle {
        -(sum * (1.0 / count as f32))
    } else {
        V3::ZERO
    };
    let cycles = step_cycles(&ankles[0], velocity, entry.looping);
    // A root that never moves is no root motion (in-place exports).
    let moves = root_places
        .iter()
        .any(|r| r[0].abs() > 1e-3 || r[1].abs() > 1e-3 || r[2].abs() > 1e-3);
    if !moves {
        root_places.clear();
    }
    // Not the air's clips (jumps, slides, deaths, get-ups): their feet are not
    // meant to stay put.
    let slide = if gait == Gait::Air { None } else { foot_slide(&lowest, &contact, &root_places) };
    // The root's mean ground speed against the planted feet's: travelling
    // loops only (a start, a stop or a turn changes speed over the clip, and an
    // idle has no feet speed to match).
    let root_off = (entry.looping && !root_places.is_empty() && velocity.length() > 0.2).then(|| {
        let (a, b) = (root_places[0], root_places[root_places.len() - 1]);
        let secs = (root_places.len() - 1).max(1) as f32 / RATE;
        let root_speed = (b[0] - a[0]).hypot(b[1] - a[1]) / secs;
        (root_speed / velocity.length() - 1.0) * 100.0
    });
    let feet_out: Vec<[V3; 2]> = ankles[0]
        .iter()
        .zip(&ankles[1])
        .map(|(l, r)| [*l, *r])
        .collect();
    Ok(Baked {
        clip: Clip {
            packed: Vec::new(),
            name: entry.name.clone().unwrap_or_else(|| entry.file.clone()),
            stance,
            gait,
            angle: entry.angle,
            looping: entry.looping,
            rate: RATE,
            frames,
            velocity,
            cycles,
            rot,
            pelvis: pelvis_off,
            root: root_places,
            // Kept only where the root climbs or drops (a centimetre or more).
            rise: if rise.iter().any(|z| z.abs() >= 0.01) {
                rise
            } else {
                Vec::new()
            },
            feet: feet_out,
        },
        planted: [
            contact[0].iter().filter(|c| **c).count(),
            contact[1].iter().filter(|c| **c).count(),
        ],
        slide,
        root_off,
    })
}

fn import(args: &Args) -> Result<(), String> {
    let profile_path = args.path("--profile")?;
    let profile: Profile = toml::from_str(&read_text(&profile_path)?)
        .map_err(|e| format!("{}: {e}", profile_path.display()))?;
    let clips_path = args.path("--clips")?;
    let list: ClipList = toml::from_str(&read_text(&clips_path)?)
        .map_err(|e| format!("{}: {e}", clips_path.display()))?;
    let source_dir = args.path("--source")?;
    let out = args.path("--out")?;
    if list.clip.is_empty() {
        return Err("the clip list is empty".into());
    }
    let up = axis(&profile.up)?;

    // The first clip fixes the source rest pose, frame and tracks.
    let first = Source::load(&find_clip_file(&source_dir, &list.clip[0].file)?)?;
    let root = profile.root.as_deref().map(|r| first.node(r)).transpose()?;
    let rest_world = first.world(None);
    let (rr, rp) = root.map_or((Q::IDENTITY, V3::ZERO), |r| rest_world[r]);
    let local = |name: &str| -> Result<V3, String> {
        Ok(rr.conj().rotate(rest_world[first.node(name)?].1 - rp))
    };
    let mut forward = V3::ZERO;
    for leg in [&profile.leg_l, &profile.leg_r] {
        let d = local(&leg[3])? - local(&leg[2])?;
        forward = forward + (d - up * d.dot(up));
    }
    let forward = forward
        .normalized()
        .ok_or("the source's toes do not point anywhere")?;
    let right = forward.cross(up);
    let frame = Frame {
        to_canonical: Q::from_basis(right, forward, up).conj(),
        root,
    };
    let rest = frame.relative(&rest_world);
    let at = |name: &str| first.node(name).map(|i| rest[i].1);
    let source_leg = (at(&profile.leg_l[1])? - at(&profile.leg_l[0])?).length()
        + (at(&profile.leg_l[2])? - at(&profile.leg_l[1])?).length();

    let mut tracks = Vec::new();
    let mut names = Vec::new();
    for entry in &profile.bones {
        let (src, tgt, aim) = match entry.as_slice() {
            [s, t] => (s, t, None),
            [s, t, sa, ta] => (s, t, Some((sa, ta))),
            _ => return Err(format!("bone entry {entry:?}: give 2 or 4 names")),
        };
        let source_dir = match aim {
            Some((sa, _)) => Some(
                (at(sa)? - at(src)?)
                    .normalized()
                    .ok_or(format!("{src} has no length to {sa}"))?,
            ),
            None => None,
        };
        names.push(src.clone());
        let under = |arm: &str| -> Result<bool, String> {
            let arm = first.node(arm)?;
            let mut at = Some(first.node(src)?);
            while let Some(i) = at {
                if i == arm {
                    return Ok(true);
                }
                at = usize::try_from(first.parents[i]).ok();
            }
            Ok(false)
        };
        let region = if under(&profile.arm_l)? {
            Region::ArmLeft
        } else if under(&profile.arm_r)? {
            Region::ArmRight
        } else {
            Region::Body
        };
        tracks.push(Track {
            target: tgt.clone(),
            source: src.clone(),
            target_aim: aim.map(|a| a.1.clone()).unwrap_or_default(),
            source_dir,
            region,
        });
    }
    let pelvis_track = tracks
        .iter()
        .position(|t| t.source == profile.pelvis)
        .ok_or("the pelvis is not among the bones")? as u32;

    let mut clips = Vec::new();
    // Validation limits, when given: a clip past either fails the bake.
    let limit = |flag: &str| -> Result<Option<f32>, String> {
        args.get(flag).map(|v| v.parse::<f32>().map_err(|e| format!("{flag} {v}: {e}"))).transpose()
    };
    let (max_slide, max_root_off) = (limit("--max-slide")?, limit("--max-root-off")?);
    let mut failed: Vec<String> = Vec::new();
    let mut slides: Vec<(f32, String)> = Vec::new();
    let mut offs: Vec<(f32, String)> = Vec::new();
    println!(
        "profile {}: {} tracks, source leg {:.3} m, source forward {:?}",
        profile.name,
        tracks.len(),
        source_leg,
        forward.to_array().map(|v| (v * 100.0).round() / 100.0)
    );
    println!(
        "{:<34} {:>6} {:>6} {:>6} {:>6} {:>7} {:>6} {:>7} {:>7} {:>6}",
        "clip", "stance", "gait", "len s", "m/s", "travel", "steps", "planted", "slide", "root"
    );
    for entry in &list.clip {
        let gait = Gait::parse(&entry.gait)
            .ok_or_else(|| format!("{}: gait {}", entry.file, entry.gait))?;
        let stance = Stance::parse(&entry.stance)
            .ok_or_else(|| format!("{}: stance {}", entry.file, entry.stance))?;
        let source = Source::load(&find_clip_file(&source_dir, &entry.file)?)?;
        let clip_root = profile
            .root
            .as_deref()
            .map(|r| source.node(r))
            .transpose()?;
        let bones = names
            .iter()
            .map(|n| source.node(n))
            .collect::<Result<Vec<_>, String>>()
            .map_err(|e| format!("{}: {e}", entry.file))?;
        let clip_frame = Frame {
            to_canonical: frame.to_canonical,
            root: clip_root,
        };
        let baked = bake_clip(&source, &profile, &clip_frame, &bones, entry, gait, stance)?;
        let c = &baked.clip;
        let travel = c.velocity.x.atan2(c.velocity.y).to_degrees();
        let slide = baked.slide.map_or("-".to_string(), |s| format!("{s:.1}"));
        let root_off = baked.root_off.map_or("-".to_string(), |o| format!("{o:+.0}%"));
        println!(
            "{:<34} {:>6} {:>6} {:>6.2} {:>6.2} {:>6.0}° {:>6} {:>3}/{:<3} {:>7} {:>6}",
            c.name,
            entry.stance,
            entry.gait,
            c.length(),
            c.speed(),
            travel,
            c.cycles.len(),
            baked.planted[0],
            baked.planted[1],
            slide,
            root_off
        );
        if let Some(s) = baked.slide {
            slides.push((s, c.name.clone()));
            if max_slide.is_some_and(|m| s > m) {
                failed.push(format!("{}: planted feet slide {s:.1} cm/s", c.name));
            }
        }
        if let Some(o) = baked.root_off {
            offs.push((o.abs(), c.name.clone()));
            if max_root_off.is_some_and(|m| o.abs() > m) {
                failed.push(format!("{}: the root's speed {o:+.0}% off the feet's", c.name));
            }
        }
        if !matches!(gait, Gait::Idle | Gait::Air | Gait::Other) && c.speed() > 0.2 {
            let off = (travel - entry.angle + 540.0).rem_euclid(360.0) - 180.0;
            if off.abs() > 30.0 {
                println!(
                    "  warning: travels {travel:.0}°, listed as {:.0}°",
                    entry.angle
                );
            }
        }
        clips.push(baked.clip);
    }
    // The validation's summary: the median and the worst of each measure.
    for (what, unit, list) in [("planted feet slide", "cm/s", &mut slides), ("root speed off the feet's", "%", &mut offs)] {
        if list.is_empty() {
            continue;
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (worst, name) = &list[list.len() - 1];
        println!(
            "validation: {what}: median {:.1} {unit}, worst {worst:.1} {unit} ({name}), over {} clips",
            list[list.len() / 2].0,
            list.len()
        );
    }
    if !failed.is_empty() {
        return Err(format!("{} clips past the validation limits, no bank written:\n  {}", failed.len(), failed.join("\n  ")));
    }
    let bank = Bank {
        tracks,
        pelvis_track,
        source_leg,
        target_legs: [profile.target_leg_l.clone(), profile.target_leg_r.clone()],
        clips,
        matching: Vec::new(),
    };
    let mut bank = bank;
    if motion_core::mm::usable(&bank) {
        let db = motion_core::mm::Database::new(&bank);
        println!(
            "motion matching: {} frames from {} clips",
            db.len(),
            db.clips()
        );
        bank.matching = db.to_bytes();
    } else {
        println!("motion matching: none (the clips have no root motion)");
    }
    let bytes = bank.to_bytes();
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    println!(
        "wrote {} ({} clips, {} KiB)",
        out.display(),
        bank.clips.len(),
        bytes.len() / 1024
    );
    Ok(())
}

fn load_bank(args: &Args) -> Result<Bank, String> {
    let path = args.path("--bank")?;
    Bank::from_bytes(&std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn report(args: &Args) -> Result<(), String> {
    let bank = load_bank(args)?;
    println!(
        "{} tracks, pelvis {}, source leg {:.3} m",
        bank.tracks.len(),
        bank.tracks[bank.pelvis_track as usize].target,
        bank.source_leg
    );
    for t in &bank.tracks {
        println!(
            "  {:<16} -> {:<22} {:?} aim {:<20} {:?}",
            t.source,
            t.target,
            t.region,
            t.target_aim,
            t.source_dir.map(|d| d.to_array())
        );
    }
    for c in &bank.clips {
        let root = match (c.root.first(), c.root.last()) {
            (Some(a), Some(b)) => format!(
                "root {:+.2},{:+.2} m, turns {:+.0}°",
                b[0] - a[0],
                b[1] - a[1],
                (b[2] - a[2]).to_degrees()
            ),
            _ => "no root motion".into(),
        };
        println!(
            "{:<34} {:?} {:?} {:>5.0}° {:.2} s {:.2} m/s cycles {:?} {root}",
            c.name,
            c.stance,
            c.gait,
            c.angle,
            c.length(),
            c.speed(),
            c.cycles
        );
    }
    // `--frames <part of a name>`: those clips frame by frame, every tenth of a
    // second: the hips' offset, the ankles' height and the root's place.
    if let Some(part) = args.get("--frames") {
        for c in bank.clips.iter().filter(|c| c.name.contains(part)) {
            println!("{}: {} frames at {} Hz", c.name, c.frames, c.rate);
            let every = ((c.rate * 0.1).round() as usize).max(1);
            for f in (0..c.frames as usize).step_by(every) {
                let p = c.pelvis[f];
                let feet = c.feet.get(f).map_or(String::new(), |[l, r]| {
                    format!(" ankles z {:+.2} {:+.2}", l.z, r.z)
                });
                let root = c.root.get(f).map_or(String::new(), |r| {
                    format!(
                        " root {:+.2},{:+.2},{:+.2} {:+.0}°",
                        r[0],
                        r[1],
                        c.rise_at(f),
                        r[2].to_degrees()
                    )
                });
                println!(
                    "  {:5.2} s hips {:+.2},{:+.2},{:+.2}{feet}{root}",
                    f as f32 / c.rate,
                    p.x,
                    p.y,
                    p.z
                );
            }
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct SkeletonFile {
    names: Vec<String>,
    parents: Vec<i32>,
    rest: Vec<RestBone>,
}

#[derive(Deserialize)]
struct RestBone {
    rot: [f32; 4],
    pos: [f32; 3],
}

fn preview(args: &Args) -> Result<(), String> {
    let bank = load_bank(args)?;
    let path = args.path("--skeleton")?;
    let file: SkeletonFile =
        serde_json::from_str(&read_text(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    let skeleton = Skeleton {
        names: file.names,
        parents: file.parents,
        rest: file
            .rest
            .iter()
            .map(|b| (Q::from_array(b.rot).normalized(), V3::from_array(b.pos)))
            .collect(),
    };
    let rig = Rig::new(&skeleton, &bank)?;
    let fwd = rig.frame.rotate(v3(0.0, 1.0, 0.0));
    println!(
        "skeleton of {} bones: {} of {} tracks found, scale {:.2} units/m, forward {:?}",
        skeleton.names.len(),
        rig.tracks_found,
        bank.tracks.len(),
        rig.scale,
        fwd.to_array().map(|v| (v * 100.0).round() / 100.0)
    );
    for t in &bank.tracks {
        if !skeleton.names.contains(&t.target) {
            println!("  missing: {}", t.target);
        }
    }
    let only: Option<Vec<String>> = args
        .get("--only")
        .map(|s| s.split(',').map(str::to_owned).collect());
    let chosen: Vec<usize> = (0..bank.clips.len())
        .filter(|&i| {
            only.as_ref()
                .is_none_or(|o| o.iter().any(|n| *n == bank.clips[i].name))
        })
        .collect();
    let find = |name: &str| skeleton.names.iter().position(|n| n == name);
    let feet: Vec<usize> = bank
        .target_legs
        .iter()
        .filter_map(|l| find(&l[2]))
        .collect();
    let tracks = bank.tracks.len();
    let rest_feet: Vec<f32> = feet.iter().map(|&f| rig.rest_world()[f].1.z).collect();
    println!("rest ankle heights {rest_feet:?}");
    println!(
        "{:<34} {:>9} {:>9} {:>9} {:>9}",
        "clip", "ankle lo", "ankle hi", "speed", "planted"
    );
    let mut poses: Vec<ClipPoses> = Vec::new();
    for &i in &chosen {
        let clip = &bank.clips[i];
        let mut worlds = Vec::new();
        for f in 0..clip.frames {
            let mut rot = vec![QAccum::default(); tracks];
            let mut pelvis = V3::ZERO;
            sample_into(
                clip,
                tracks,
                f as f32 / clip.rate,
                1.0,
                &mut rot,
                &mut pelvis,
            );
            let deltas: Vec<Q> = rot.iter().map(QAccum::get).collect();
            worlds.push(rig.pose(&deltas, pelvis).1);
        }
        let heights: Vec<f32> = worlds
            .iter()
            .flat_map(|w| feet.iter().map(move |&f| w[f].1.z))
            .collect();
        let lo = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        // Planted ankles should slide backwards at the clip's speed (in place).
        let mut slide = 0.0;
        let mut n = 0;
        for w in worlds.windows(2) {
            for &f in &feet {
                if w[0][f].1.z < lo + 3.0 && w[1][f].1.z < lo + 3.0 {
                    let d = w[1][f].1 - w[0][f].1;
                    slide += v3(d.x, d.y, 0.0).length() * clip.rate;
                    n += 1;
                }
            }
        }
        let planted = if n > 0 { slide / n as f32 } else { 0.0 };
        println!(
            "{:<34} {:>9.1} {:>9.1} {:>9.1} {:>9.1}",
            clip.name,
            lo,
            hi,
            clip.speed() * rig.scale,
            planted
        );
        poses.push((clip.name.clone(), worlds));
    }

    // The blend graph's choice at a few wanted velocities.
    for stance in [Stance::Stand, Stance::Crouch] {
        let graph = Locomotion::new(&bank, stance);
        println!("{stance:?}:");
        if graph.ready() {
            for (right, forward) in [
                (0.0, 0.0),
                (0.0, 80.0),
                (0.0, 150.0),
                (0.0, 300.0),
                (150.0, 150.0),
                (-150.0, 0.0),
                (0.0, -150.0),
                (0.0, 600.0),
            ] {
                let mut state = LocoState::default();
                let mut blend = Default::default();
                for _ in 0..90 {
                    blend = graph.update(&bank, &mut state, 1.0 / 30.0, right, forward, rig.scale);
                }
                let used: Vec<String> = blend
                    .used
                    .iter()
                    .map(|(c, w)| format!("{} {:.2}", bank.clips[*c].name, w))
                    .collect();
                println!("want ({right:>5}, {forward:>5}) u/s: {}", used.join(", "));
            }
        } else {
            println!("graph: not ready (needs an idle and walk loops)");
        }
    }

    if let Some(out) = args.get("--png") {
        let sheet = contact_sheet(&skeleton, &poses);
        std::fs::write(out, sheet.to_png()).map_err(|e| e.to_string())?;
        println!("wrote {out}");
    }
    Ok(())
}

/// World poses of every frame of a clip, by name.
type ClipPoses = (String, Vec<Vec<Pose>>);

/// Rows of clips, columns of moments; each cell a side view (left) and a
/// front view (right) of the target skeleton.
fn contact_sheet(skeleton: &Skeleton, poses: &[ClipPoses]) -> png::Canvas {
    const COLS: usize = 6;
    const CELL_W: usize = 260;
    const CELL_H: usize = 190;
    const SCALE: f32 = 1.25;
    let mut canvas = png::Canvas::new(COLS * CELL_W, poses.len().max(1) * CELL_H, [250, 250, 245]);
    for (row, (_, worlds)) in poses.iter().enumerate() {
        for col in 0..COLS {
            let f = (col * worlds.len().saturating_sub(1)) / (COLS - 1).max(1);
            let w = &worlds[f.min(worlds.len() - 1)];
            let ox = (col * CELL_W) as f32;
            let oy = ((row + 1) * CELL_H) as f32 - 12.0;
            canvas.line(
                (ox, oy + 1.0),
                (ox + CELL_W as f32 - 4.0, oy + 1.0),
                [190, 190, 180],
                1,
            );
            for (b, &p) in skeleton.parents.iter().enumerate() {
                let Some(p) = usize::try_from(p).ok().filter(|&p| p < w.len()) else {
                    continue;
                };
                if skeleton.parents.get(p).is_none_or(|pp| *pp < 0) {
                    continue;
                }
                let name = &skeleton.names[b];
                let color =
                    if name.contains(" L ") || name.ends_with(" L") || name.contains("Bip01 L") {
                        [40, 90, 200]
                    } else if name.contains(" R ") || name.contains("Bip01 R") {
                        [200, 50, 40]
                    } else {
                        [30, 30, 30]
                    };
                let (a, c) = (w[p].1, w[b].1);
                // Side view: forward (+Y) to the right; front view: +X to the right.
                let side = |v: V3| (ox + 70.0 + v.y * SCALE, oy - v.z * SCALE);
                let front = |v: V3| (ox + 190.0 + v.x * SCALE, oy - v.z * SCALE);
                canvas.line(side(a), side(c), color, 2);
                canvas.line(front(a), front(c), color, 2);
            }
        }
    }
    canvas
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

struct Args(Vec<String>);

impl Args {
    fn get(&self, flag: &str) -> Option<&str> {
        self.0
            .iter()
            .position(|a| a == flag)
            .and_then(|i| self.0.get(i + 1))
            .map(String::as_str)
    }
    fn path(&self, flag: &str) -> Result<PathBuf, String> {
        self.get(flag)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{flag} is needed"))
    }
}

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = all.first().cloned() else {
        eprintln!("usage: motion-bake import|report|preview … (see README.md)");
        std::process::exit(2);
    };
    let args = Args(all[1..].to_vec());
    let result = match command.as_str() {
        "import" => import(&args),
        "report" => report(&args),
        "preview" => preview(&args),
        other => Err(format!("unknown command {other}")),
    };
    if let Err(e) = result {
        eprintln!("motion-bake: {e}");
        std::process::exit(1);
    }
}
