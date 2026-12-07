//! What a bake keeps, and where (docs/design/baked-room-reverb.md, "The files"). Baked data
//! is game-derived: it is only ever written to NVForever's own cache, never the game's
//! folder, and the repository never ships it.
//!
//! `<home>\cache\acoustics\<key>\<cell FormID>.bin`, `<key>` a 64-bit FNV-1a hash (hex) of
//! the baker's version, its settings and each plugin's file name, size and modification
//! time in load order (as generated LOD keys its cache, generated-lod.md §3), with a
//! `manifest.txt` beside the files saying the same for people. A changed load order bakes
//! again; deleting the cache only costs a bake.
//!
//! A file is NVForever's own format [design], little-endian 32-bit words: `NVFA`, the
//! format version ([`FORMAT`]), the cell's FormID, the region count, the opening count;
//! then each region: its id, its kind (1 a room marker, 0 grown), its box count, each box
//! (centre 3, rotation 9 row-major, half extents 3: `f32`), its parameters ([`Params`], in
//! their order: `i32` for millibels, `f32` otherwise) and its volume (m³); then each
//! opening: its two regions, its centre (3 `f32`) and its area (m²).
//!
//! An exterior square's probes (stage 4): `<worldspace FormID>_<x>_<y>.bin`, `NVFO`, the
//! format version ([`FORMAT_OUTDOOR`]), the worldspace, the square's x and y (`i32`), the
//! probe count, then 4 bytes a probe ([`crate::outdoor::Bytes`]) row by row.

use crate::grid::FloodConfig;
use crate::outdoor::{self, Bytes, ProbeGrid};
use crate::params::Params;
use crate::region::{Opening, Region};
use crate::rooms::RoomBox;

/// Bumped whenever a bake's output changes for the same inputs (part of the key).
/// 2: grown regions and openings (stage 3). 3: rooms' reverb by what the ear expects
/// (louder the bigger and longer), decays spread (params.rs).
pub const BAKER_VERSION: u32 = 3;
/// The file format's version. 2: regions of several boxes, a kind, and openings.
pub const FORMAT: u32 = 2;
const MAGIC: &[u8; 4] = b"NVFA";
/// An exterior square's file format, and the outdoor baker's version (part of the key).
pub const FORMAT_OUTDOOR: u32 = 1;
pub const OUTDOOR_VERSION: u32 = 1;
const MAGIC_OUTDOOR: &[u8; 4] = b"NVFO";
/// Words a box takes: centre 3, rotation 9, half extents 3.
const BOX_WORDS: usize = 15;
/// Words of a region besides its boxes: id, kind, box count, 11 parameters, the volume.
const REGION_WORDS: usize = 3 + 11 + 1;
const OPENING_WORDS: usize = 6;

/// One region as kept: its id and kind (as [`Region`]'s), its boxes, its parameters and
/// its volume.
#[derive(Debug, Clone, PartialEq)]
pub struct BakedRegion {
    pub id: u32,
    pub marker: bool,
    pub boxes: Vec<RoomBox>,
    pub params: Params,
    pub volume_m3: f32,
}

impl From<&Region> for BakedRegion {
    fn from(r: &Region) -> BakedRegion {
        BakedRegion { id: r.id, marker: r.marker, boxes: r.boxes.clone(), params: r.params, volume_m3: r.estimate.volume_m3 }
    }
}

/// An interior's bake.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BakedCell {
    pub cell: u32,
    pub regions: Vec<BakedRegion>,
    pub openings: Vec<Opening>,
}

/// 64-bit FNV-1a.
pub fn fnv1a(bytes: &[u8], mut h: u64) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// The key over the baker's version, settings and load order (each plugin's file name,
/// size and modification time in seconds), and the manifest it hashes.
pub fn key(cfg: &FloodConfig, plugins: &[(String, u64, u64)]) -> (String, String) {
    let mut manifest = format!(
        "NVForever baked room reverb (docs/design/baked-room-reverb.md). Game-derived: do not share.\n\
         baker {BAKER_VERSION}\nformat {FORMAT}\nspacing {}\nrays {}\nreach {}\nmost_points {}\nmost_escape {}\n",
        cfg.spacing, cfg.rays, cfg.reach, cfg.most_points, cfg.most_escape
    );
    manifest.push_str(&format!(
        "outdoor {OUTDOOR_VERSION}
format_outdoor {FORMAT_OUTDOOR}
grid {}
probe_spacing {}
head {}
probe_rays {}
probe_reach {}
",
        outdoor::GRID,
        outdoor::PROBE_SPACING,
        outdoor::HEAD,
        outdoor::directions().len(),
        outdoor::OUT_REACH
    ));
    for (name, size, mtime) in plugins {
        manifest.push_str(&format!("plugin {name} {size} {mtime}\n"));
    }
    (format!("{:016x}", fnv1a(manifest.as_bytes(), FNV_OFFSET)), manifest)
}

/// A cell's file name.
pub fn file_name(cell: u32) -> String {
    format!("{cell:08X}.bin")
}

pub fn encode(c: &BakedCell) -> Vec<u8> {
    let mut w: Vec<u32> = vec![FORMAT, c.cell, c.regions.len() as u32, c.openings.len() as u32];
    let f = |v: f32| v.to_bits();
    let i = |v: i32| v as u32;
    for r in &c.regions {
        w.extend([r.id, r.marker as u32, r.boxes.len() as u32]);
        for b in &r.boxes {
            w.extend(b.center.iter().chain(&b.rot).chain(&b.half).map(|v| f(*v)));
        }
        let p = &r.params;
        w.extend([
            i(p.room),
            i(p.room_hf),
            f(p.decay_time),
            f(p.decay_hf_ratio),
            i(p.reflections),
            f(p.reflections_delay),
            i(p.reverb),
            f(p.reverb_delay),
            f(p.diffusion),
            f(p.density),
            f(p.hf_reference),
            f(r.volume_m3),
        ]);
    }
    for o in &c.openings {
        w.extend([o.a, o.b, f(o.center[0]), f(o.center[1]), f(o.center[2]), f(o.area_m2)]);
    }
    let mut out = Vec::with_capacity(4 + w.len() * 4);
    out.extend_from_slice(MAGIC);
    for v in w {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// An exterior square's file name.
pub fn exterior_file_name(world: u32, grid: (i32, i32)) -> String {
    format!("{world:08X}_{}_{}.bin", grid.0, grid.1)
}

pub fn encode_exterior(g: &ProbeGrid) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + g.probes.len() * 4);
    out.extend_from_slice(MAGIC_OUTDOOR);
    for v in [FORMAT_OUTDOOR, g.world, g.grid.0 as u32, g.grid.1 as u32, g.probes.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for b in &g.probes {
        out.extend_from_slice(&b.0);
    }
    out
}

/// A square's probes read back; `None` for anything not written by [`encode_exterior`] of
/// this format, or not [`outdoor::GRID`]² probes.
pub fn decode_exterior(bytes: &[u8]) -> Option<ProbeGrid> {
    let n = outdoor::GRID * outdoor::GRID;
    if bytes.len() != 24 + n * 4 || &bytes[..4] != MAGIC_OUTDOOR {
        return None;
    }
    let word = |k: usize| u32::from_le_bytes([bytes[4 + 4 * k], bytes[5 + 4 * k], bytes[6 + 4 * k], bytes[7 + 4 * k]]);
    if word(0) != FORMAT_OUTDOOR || word(4) as usize != n {
        return None;
    }
    let probes = bytes[24..].as_chunks::<4>().0.iter().map(|b| Bytes(*b)).collect();
    Some(ProbeGrid { world: word(1), grid: (word(2) as i32, word(3) as i32), probes })
}

/// Reads words in turn; `None` past the end.
struct Words<'a>(&'a [u32]);

impl Words<'_> {
    fn take(&mut self, n: usize) -> Option<&[u32]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
}

fn finite(v: f32) -> Option<f32> {
    v.is_finite().then_some(v)
}

/// A cell's bake read back; `None` for anything not written by [`encode`] of this format.
pub fn decode(bytes: &[u8]) -> Option<BakedCell> {
    if bytes.len() < 20 || &bytes[..4] != MAGIC || !(bytes.len() - 4).is_multiple_of(4) {
        return None;
    }
    let words: Vec<u32> = bytes[4..].as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
    let mut r = Words(&words);
    let &[format, cell, n_regions, n_openings] = r.take(4)? else { return None };
    // Each region takes at least its fixed words: a count too big for the file is not read.
    if format != FORMAT || (n_regions as usize).saturating_mul(REGION_WORDS) > words.len() {
        return None;
    }
    let f = |w: u32| finite(f32::from_bits(w));
    let mut regions = Vec::with_capacity(n_regions as usize);
    for _ in 0..n_regions {
        let &[id, kind, n_boxes] = r.take(3)? else { return None };
        if kind > 1 || (n_boxes as usize).saturating_mul(BOX_WORDS) > r.0.len() {
            return None;
        }
        let mut boxes = Vec::with_capacity(n_boxes as usize);
        for _ in 0..n_boxes {
            let b = r.take(BOX_WORDS)?;
            let v: Vec<f32> = b.iter().map(|&w| f(w)).collect::<Option<_>>()?;
            boxes.push(RoomBox { id, center: [v[0], v[1], v[2]], rot: std::array::from_fn(|k| v[3 + k]), half: [v[12], v[13], v[14]] });
        }
        let w = r.take(12)?;
        let params = Params {
            room: w[0] as i32,
            room_hf: w[1] as i32,
            decay_time: f(w[2])?,
            decay_hf_ratio: f(w[3])?,
            reflections: w[4] as i32,
            reflections_delay: f(w[5])?,
            reverb: w[6] as i32,
            reverb_delay: f(w[7])?,
            diffusion: f(w[8])?,
            density: f(w[9])?,
            hf_reference: f(w[10])?,
        };
        regions.push(BakedRegion { id, marker: kind == 1, boxes, params, volume_m3: f(w[11])? });
    }
    let mut openings = Vec::new();
    for _ in 0..n_openings {
        let w = r.take(OPENING_WORDS)?;
        if w[0] >= n_regions || w[1] >= n_regions {
            return None;
        }
        openings.push(Opening { a: w[0], b: w[1], center: [f(w[2])?, f(w[3])?, f(w[4])?], area_m2: f(w[5])? });
    }
    r.0.is_empty().then_some(BakedCell { cell, regions, openings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BakedCell {
        let params = Params {
            room: -1000,
            room_hf: -654,
            decay_time: 1.3,
            decay_hf_ratio: 0.8,
            reflections: -1002,
            reflections_delay: 0.01,
            reverb: -200,
            reverb_delay: 0.015,
            diffusion: 100.0,
            density: 100.0,
            hf_reference: 5000.0,
        };
        let room = RoomBox { id: 0x0010_ABCD, center: [1.0, -2.5, 300.0], rot: fnv_world::transform::ref_rotation([0.1, 0.2, 0.3]), half: [100.0, 200.0, 150.0] };
        let grown = |c: f32| RoomBox { id: 1, center: [c, 0.0, 0.0], rot: fnv_world::transform::IDENTITY, half: [32.0, 64.0, 96.0] };
        BakedCell {
            cell: 0x0007_E611,
            regions: vec![
                BakedRegion { id: room.id, marker: true, boxes: vec![room], params, volume_m3: 42.5 },
                BakedRegion { id: 1, marker: false, boxes: vec![grown(0.0), grown(64.0)], params, volume_m3: 1.0 },
            ],
            openings: vec![Opening { a: 0, b: 1, center: [10.0, 20.0, 30.0], area_m2: 2.5 }],
        }
    }

    #[test]
    fn a_bake_reads_back_as_written() {
        let c = sample();
        let bytes = encode(&c);
        assert_eq!(decode(&bytes), Some(c.clone()));
        assert_eq!(decode(&encode(&BakedCell::default())), Some(BakedCell::default()));
        // Cut short, longer, another format or magic, an opening to no region: not read.
        assert!(decode(&bytes[..bytes.len() - 4]).is_none());
        assert!(decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode(&[bytes.as_slice(), &[0; 4]].concat()).is_none());
        let mut other = bytes.clone();
        other[4] = 9;
        assert!(decode(&other).is_none());
        assert!(decode(b"NOPE").is_none());
        let mut bad = c.clone();
        bad.openings[0].b = 2;
        assert!(decode(&encode(&bad)).is_none());
        // A huge region count in a short file is refused, not allocated.
        let mut huge = encode(&BakedCell::default());
        huge[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge).is_none());
        assert_eq!(file_name(c.cell), "0007E611.bin");
    }

    #[test]
    fn a_square_reads_back_as_written() {
        let mut g = ProbeGrid { world: 0xDA726, grid: (-12, 7), probes: vec![Bytes::EMPTY; outdoor::GRID * outdoor::GRID] };
        g.probes[3] = Bytes([1, 2, 3, 4]);
        let bytes = encode_exterior(&g);
        assert_eq!(decode_exterior(&bytes), Some(g.clone()));
        assert!(decode_exterior(&bytes[..bytes.len() - 4]).is_none());
        assert!(decode_exterior(&encode(&BakedCell::default())).is_none());
        assert_eq!(exterior_file_name(g.world, g.grid), "000DA726_-12_7.bin");
    }

    #[test]
    fn the_key_follows_settings_and_load_order() {
        let cfg = FloodConfig::default();
        let lo = vec![("FalloutNV.esm".to_string(), 100, 5)];
        let (a, manifest) = key(&cfg, &lo);
        assert_eq!(a.len(), 16);
        assert!(manifest.contains("plugin FalloutNV.esm 100 5") && manifest.contains("do not share") && manifest.contains("baker 3") && manifest.contains("grid 16"));
        assert_eq!(a, key(&cfg, &lo).0);
        assert_ne!(a, key(&FloodConfig { rays: 32, ..cfg }, &lo).0);
        assert_ne!(a, key(&cfg, &[("FalloutNV.esm".to_string(), 100, 6)]).0);
        assert_ne!(a, key(&cfg, &[lo[0].clone(), ("DeadMoney.esm".to_string(), 1, 1)]).0);
    }
}
