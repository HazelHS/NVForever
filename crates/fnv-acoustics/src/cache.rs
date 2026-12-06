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
//! A file is NVForever's own format [design], little-endian: `NVFA`, the format version
//! ([`FORMAT`]), the cell's FormID, the region count, then each region: the marker's
//! FormID, its box (centre 3, rotation 9 row-major, half extents 3: `f32`), its parameters
//! ([`Params`], in their order: `i32` for millibels, `f32` otherwise) and its volume (m³).

use crate::grid::FloodConfig;
use crate::params::Params;
use crate::region::Region;
use crate::rooms::RoomBox;

/// Bumped whenever a bake's output changes for the same inputs (part of the key).
pub const BAKER_VERSION: u32 = 1;
/// The file format's version.
pub const FORMAT: u32 = 1;
const MAGIC: &[u8; 4] = b"NVFA";

/// One region as kept: its room, its parameters and its volume.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BakedRegion {
    pub room: RoomBox,
    pub params: Params,
    pub volume_m3: f32,
}

impl From<&Region> for BakedRegion {
    fn from(r: &Region) -> BakedRegion {
        BakedRegion { room: r.room, params: r.params, volume_m3: r.estimate.volume_m3 }
    }
}

/// An interior's bake.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BakedCell {
    pub cell: u32,
    pub regions: Vec<BakedRegion>,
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
    let mut out = Vec::with_capacity(16 + c.regions.len() * REGION_WORDS * 4);
    out.extend_from_slice(MAGIC);
    for v in [FORMAT, c.cell, c.regions.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let f = |out: &mut Vec<u8>, v: f32| out.extend_from_slice(&v.to_le_bytes());
    let i = |out: &mut Vec<u8>, v: i32| out.extend_from_slice(&v.to_le_bytes());
    for r in &c.regions {
        out.extend_from_slice(&r.room.id.to_le_bytes());
        for v in r.room.center.iter().chain(&r.room.rot).chain(&r.room.half) {
            f(&mut out, *v);
        }
        let p = &r.params;
        i(&mut out, p.room);
        i(&mut out, p.room_hf);
        f(&mut out, p.decay_time);
        f(&mut out, p.decay_hf_ratio);
        i(&mut out, p.reflections);
        f(&mut out, p.reflections_delay);
        i(&mut out, p.reverb);
        f(&mut out, p.reverb_delay);
        f(&mut out, p.diffusion);
        f(&mut out, p.density);
        f(&mut out, p.hf_reference);
        f(&mut out, r.volume_m3);
    }
    out
}

/// A cell's bake read back; `None` for anything not written by [`encode`] of this format.
pub fn decode(bytes: &[u8]) -> Option<BakedCell> {
    if bytes.len() < 16 || &bytes[..4] != MAGIC || !(bytes.len() - 4).is_multiple_of(4) {
        return None;
    }
    let words: Vec<u32> = bytes[4..].as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
    let (head, body) = words.split_at(3);
    let [format, cell, n] = [head[0], head[1], head[2]];
    if format != FORMAT || body.len() != n as usize * REGION_WORDS {
        return None;
    }
    let mut regions = Vec::with_capacity(n as usize);
    for w in body.as_chunks::<REGION_WORDS>().0 {
        let f = |k: usize| f32::from_bits(w[k]);
        let room = RoomBox { id: w[0], center: [f(1), f(2), f(3)], rot: std::array::from_fn(|k| f(4 + k)), half: [f(13), f(14), f(15)] };
        let params = Params {
            room: w[16] as i32,
            room_hf: w[17] as i32,
            decay_time: f(18),
            decay_hf_ratio: f(19),
            reflections: w[20] as i32,
            reflections_delay: f(21),
            reverb: w[22] as i32,
            reverb_delay: f(23),
            diffusion: f(24),
            density: f(25),
            hf_reference: f(26),
        };
        let floats = [1..16, 18..20, 21..22, 23..28];
        if !floats.into_iter().flatten().all(|k| f(k).is_finite()) {
            return None;
        }
        regions.push(BakedRegion { room, params, volume_m3: f(27) });
    }
    Some(BakedCell { cell, regions })
}

/// Words a region takes: id, 15 for the box, 11 parameters, the volume.
const REGION_WORDS: usize = 28;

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
        BakedCell { cell: 0x0007_E611, regions: vec![BakedRegion { room, params, volume_m3: 42.5 }, BakedRegion { room: RoomBox { id: 7, ..room }, params, volume_m3: 1.0 }] }
    }

    #[test]
    fn a_bake_reads_back_as_written() {
        let c = sample();
        let bytes = encode(&c);
        assert_eq!(decode(&bytes), Some(c.clone()));
        assert_eq!(decode(&encode(&BakedCell::default())), Some(BakedCell::default()));
        // Cut short, longer, another format or magic: not read.
        assert!(decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode(&[bytes.as_slice(), &[0]].concat()).is_none());
        let mut other = bytes.clone();
        other[4] = 9;
        assert!(decode(&other).is_none());
        assert!(decode(b"NOPE").is_none());
        assert_eq!(file_name(c.cell), "0007E611.bin");
    }

    #[test]
    fn the_key_follows_settings_and_load_order() {
        let cfg = FloodConfig::default();
        let lo = vec![("FalloutNV.esm".to_string(), 100, 5)];
        let (a, manifest) = key(&cfg, &lo);
        assert_eq!(a.len(), 16);
        assert!(manifest.contains("plugin FalloutNV.esm 100 5") && manifest.contains("do not share"));
        assert_eq!(a, key(&cfg, &lo).0);
        assert_ne!(a, key(&FloodConfig { rays: 32, ..cfg }, &lo).0);
        assert_ne!(a, key(&cfg, &[("FalloutNV.esm".to_string(), 100, 6)]).0);
        assert_ne!(a, key(&cfg, &[lo[0].clone(), ("DeadMoney.esm".to_string(), 1, 1)]).0);
    }
}
