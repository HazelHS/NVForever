//! Hand-written acoustics: a mod's file that wins over the bake for one interior or one
//! exterior square (docs/design/baked-room-reverb.md "The files", stage 5;
//! docs/spec-notes/audio.md §14.13). The format is NVForever's own [design].
//!
//! - **Where**: `acoustics\<plugin>\<name>.toml` in the game's files (`Data`, or a mod's
//!   folder over it), `<plugin>` the file that adds the cell or worldspace (its name with
//!   the extension, `FalloutNV.esm`). An interior's `<name>` is its EditorID, else its
//!   FormID within that plugin as six hexadecimal digits ([`interior_paths`]); an exterior
//!   square's is its worldspace's, then `_<x>_<y>` ([`exterior_paths`]).
//! - **What**: regions, each one or more boxes (axis-aligned, game units, the cell's or
//!   the worldspace's coordinates) with what plays in them: a stock environment by name
//!   (`preset`, one of the 30 I3DL2 names, or `None` for no reverb), any of the
//!   parameters written out ([`Partial`]: they replace the preset's), or neither, which
//!   starts from what the bake plays at the region's first box's middle. `replace = true`
//!   leaves the bake out of the place: outside the file's regions the authored
//!   environment plays, and an interior is not baked at all.
//! - **Which region**: the smallest region (by its boxes' volume) with a box holding the
//!   point ([`Hand::at`]); a file's region wins over every baked one.
//!
//! ```toml
//! replace = false
//!
//! [[region]]
//! name = "the clinic"
//! boxes = [{ min = [-256, -512, 0], max = [512, 128, 320] }]
//! preset = "Livingroom"
//! decay_time = 0.6
//! ```

use crate::params::Params;
use crate::rooms::RoomBox;
use serde::Deserialize;

/// The folder under `Data` the files are in.
pub const FOLDER: &str = "acoustics";
/// The most a file may hold [design: a hand-written file is small; a bigger one is read
/// no further].
pub const MAX_BYTES: usize = 256 * 1024;
pub const MAX_REGIONS: usize = 256;
pub const MAX_BOXES: usize = 64;
/// The most a box may span on an axis, game units [design: past two exterior squares a
/// box is a mistake].
pub const MAX_SPAN: f32 = 2.0 * 4096.0 * 2.0;
/// The bound of a box corner's coordinate, game units [design: well past any worldspace].
pub const MAX_COORD: f32 = 1.0e7;

/// I3DL2's ranges for each parameter [documented: Windows SDK 10.0.26100.0 `um/dsound.h`,
/// `DSFX_I3DL2REVERB_*_MIN` / `_MAX`]. A file's value outside them is an error.
pub const ROOM: (f32, f32) = (-10000.0, 0.0);
pub const ROOM_HF: (f32, f32) = (-10000.0, 0.0);
pub const DECAY_TIME: (f32, f32) = (0.1, 20.0);
pub const DECAY_HF_RATIO: (f32, f32) = (0.1, 2.0);
pub const REFLECTIONS: (f32, f32) = (-10000.0, 1000.0);
pub const REFLECTIONS_DELAY: (f32, f32) = (0.0, 0.3);
pub const REVERB: (f32, f32) = (-10000.0, 2000.0);
pub const REVERB_DELAY: (f32, f32) = (0.0, 0.1);
pub const DIFFUSION: (f32, f32) = (0.0, 100.0);
pub const DENSITY: (f32, f32) = (0.0, 100.0);
pub const HF_REFERENCE: (f32, f32) = (20.0, 20000.0);

/// The parameters a file writes out; each replaces the one it starts from.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Partial {
    pub room: Option<i32>,
    pub room_hf: Option<i32>,
    pub decay_time: Option<f32>,
    pub decay_hf_ratio: Option<f32>,
    pub reflections: Option<i32>,
    pub reflections_delay: Option<f32>,
    pub reverb: Option<i32>,
    pub reverb_delay: Option<f32>,
    pub diffusion: Option<f32>,
    pub density: Option<f32>,
    pub hf_reference: Option<f32>,
}

impl Partial {
    pub fn is_empty(&self) -> bool {
        *self == Partial::default()
    }

    /// `base` with what this writes out in place of its own.
    pub fn apply(&self, base: Params) -> Params {
        Params {
            room: self.room.unwrap_or(base.room),
            room_hf: self.room_hf.unwrap_or(base.room_hf),
            decay_time: self.decay_time.unwrap_or(base.decay_time),
            decay_hf_ratio: self.decay_hf_ratio.unwrap_or(base.decay_hf_ratio),
            reflections: self.reflections.unwrap_or(base.reflections),
            reflections_delay: self.reflections_delay.unwrap_or(base.reflections_delay),
            reverb: self.reverb.unwrap_or(base.reverb),
            reverb_delay: self.reverb_delay.unwrap_or(base.reverb_delay),
            diffusion: self.diffusion.unwrap_or(base.diffusion),
            density: self.density.unwrap_or(base.density),
            hf_reference: self.hf_reference.unwrap_or(base.hf_reference),
        }
    }

    /// The first value outside I3DL2's range, said as an error.
    fn check(&self) -> Result<(), String> {
        let i = |v: Option<i32>| v.map(|x| x as f32);
        let all = [
            ("room", i(self.room), ROOM),
            ("room_hf", i(self.room_hf), ROOM_HF),
            ("decay_time", self.decay_time, DECAY_TIME),
            ("decay_hf_ratio", self.decay_hf_ratio, DECAY_HF_RATIO),
            ("reflections", i(self.reflections), REFLECTIONS),
            ("reflections_delay", self.reflections_delay, REFLECTIONS_DELAY),
            ("reverb", i(self.reverb), REVERB),
            ("reverb_delay", self.reverb_delay, REVERB_DELAY),
            ("diffusion", self.diffusion, DIFFUSION),
            ("density", self.density, DENSITY),
            ("hf_reference", self.hf_reference, HF_REFERENCE),
        ];
        for (name, v, (lo, hi)) in all {
            if let Some(v) = v {
                if !(v.is_finite() && (lo..=hi).contains(&v)) {
                    return Err(format!("{name} = {v} is outside {lo} to {hi}"));
                }
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileToml {
    #[serde(default)]
    replace: bool,
    #[serde(default)]
    region: Vec<RegionToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionToml {
    name: Option<String>,
    boxes: Vec<BoxToml>,
    preset: Option<String>,
    // The parameters, as [`Partial`] (serde's `flatten` would not refuse unknown keys).
    room: Option<i32>,
    room_hf: Option<i32>,
    decay_time: Option<f32>,
    decay_hf_ratio: Option<f32>,
    reflections: Option<i32>,
    reflections_delay: Option<f32>,
    reverb: Option<i32>,
    reverb_delay: Option<f32>,
    diffusion: Option<f32>,
    density: Option<f32>,
    hf_reference: Option<f32>,
}

impl RegionToml {
    fn set(&self) -> Partial {
        Partial {
            room: self.room,
            room_hf: self.room_hf,
            decay_time: self.decay_time,
            decay_hf_ratio: self.decay_hf_ratio,
            reflections: self.reflections,
            reflections_delay: self.reflections_delay,
            reverb: self.reverb,
            reverb_delay: self.reverb_delay,
            diffusion: self.diffusion,
            density: self.density,
            hf_reference: self.hf_reference,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxToml {
    min: [f32; 3],
    max: [f32; 3],
}

/// What a region of the file starts from.
#[derive(Debug, Clone, PartialEq)]
pub enum Base {
    /// A stock environment by its name (the engine knows the 30; `None` is no reverb).
    Preset(String),
    /// What the bake plays at the middle of the region's first box.
    Bake,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandRegion {
    /// Its name in the file, else `region <n>` (counted from 1).
    pub name: String,
    pub boxes: Vec<RoomBox>,
    pub base: Base,
    pub set: Partial,
    /// The boxes' volume, cubic game units (overlaps counted twice).
    pub volume: f32,
}

impl HandRegion {
    /// The middle of the first box: where [`Base::Bake`] is read.
    pub fn middle(&self) -> [f32; 3] {
        self.boxes[0].center
    }
}

/// A hand-written file, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hand {
    pub replace: bool,
    pub regions: Vec<HandRegion>,
}

impl Hand {
    /// The region `p` is in, by its place in [`Hand::regions`]: the smallest with a box
    /// holding it.
    pub fn at(&self, p: [f32; 3]) -> Option<usize> {
        self.regions.iter().enumerate().filter(|(_, r)| r.boxes.iter().any(|b| b.contains(p, 0.0))).min_by(|a, b| a.1.volume.total_cmp(&b.1.volume)).map(|(i, _)| i)
    }
}

/// Read a file's text; an error says what is wrong and where, for the modder.
pub fn parse(text: &str) -> Result<Hand, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("{} bytes, more than the {MAX_BYTES} a file may hold", text.len()));
    }
    let f: FileToml = toml::from_str(text).map_err(|e| e.to_string())?;
    if f.region.len() > MAX_REGIONS {
        return Err(format!("{} regions, more than the {MAX_REGIONS} a file may hold", f.region.len()));
    }
    let mut regions = Vec::with_capacity(f.region.len());
    for (n, r) in f.region.into_iter().enumerate() {
        let name = r.name.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("region {}", n + 1));
        let at = |e: String| format!("{name}: {e}");
        if r.boxes.is_empty() || r.boxes.len() > MAX_BOXES {
            return Err(at(format!("{} boxes; a region has 1 to {MAX_BOXES}", r.boxes.len())));
        }
        let mut boxes = Vec::with_capacity(r.boxes.len());
        for (k, b) in r.boxes.iter().enumerate() {
            let ok = (0..3).all(|i| b.min[i].is_finite() && b.max[i].is_finite() && b.min[i].abs() <= MAX_COORD && b.max[i].abs() <= MAX_COORD && b.min[i] < b.max[i] && b.max[i] - b.min[i] <= MAX_SPAN);
            if !ok {
                return Err(at(format!("box {}: min must be below max on every axis, at most {MAX_SPAN} apart", k + 1)));
            }
            boxes.push(RoomBox {
                id: k as u32,
                center: std::array::from_fn(|i| (b.min[i] + b.max[i]) / 2.0),
                rot: fnv_world::transform::IDENTITY,
                half: std::array::from_fn(|i| (b.max[i] - b.min[i]) / 2.0),
            });
        }
        let set = r.set();
        set.check().map_err(at)?;
        let base = match r.preset.clone() {
            Some(p) if p.trim().is_empty() => return Err(at("an empty preset name".to_string())),
            Some(p) => Base::Preset(p.trim().to_string()),
            None => Base::Bake,
        };
        let volume = boxes.iter().map(RoomBox::volume).sum();
        regions.push(HandRegion { name, boxes, base, set, volume });
    }
    Ok(Hand { replace: f.replace, regions })
}

/// A plugin's folder name: the file name as the load order has it.
fn folder(plugin: &str) -> String {
    format!("{FOLDER}\\{plugin}")
}

/// The paths an interior's file may have, the first found wins: by its EditorID, then by
/// its FormID within `plugin` (the low six digits).
pub fn interior_paths(plugin: &str, edid: Option<&str>, form_id: u32) -> Vec<String> {
    let dir = folder(plugin);
    edid.filter(|e| !e.is_empty()).map(|e| format!("{dir}\\{e}.toml")).into_iter().chain(std::iter::once(format!("{dir}\\{:06X}.toml", form_id & 0x00FF_FFFF))).collect()
}

/// The paths an exterior square's file may have: by its worldspace's EditorID, then by
/// the worldspace's FormID within `plugin`, each with `_<x>_<y>`.
pub fn exterior_paths(plugin: &str, world_edid: Option<&str>, world: u32, (x, y): (i32, i32)) -> Vec<String> {
    let dir = folder(plugin);
    world_edid
        .filter(|e| !e.is_empty())
        .map(|e| format!("{dir}\\{e}_{x}_{y}.toml"))
        .into_iter()
        .chain(std::iter::once(format!("{dir}\\{:06X}_{x}_{y}.toml", world & 0x00FF_FFFF)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Params {
        Params {
            room: -1000,
            room_hf: -100,
            decay_time: 1.0,
            decay_hf_ratio: 0.8,
            reflections: -1000,
            reflections_delay: 0.01,
            reverb: -500,
            reverb_delay: 0.02,
            diffusion: 100.0,
            density: 100.0,
            hf_reference: 5000.0,
        }
    }

    #[test]
    fn a_file_reads_its_regions_and_the_smallest_wins() {
        let h = parse(
            r#"
            replace = true

            [[region]]
            name = "hall"
            boxes = [{ min = [0, 0, 0], max = [1000, 1000, 300] }]
            preset = "Hallway"

            [[region]]
            boxes = [{ min = [100, 100, 0], max = [300, 300, 300] }, { min = [300, 100, 0], max = [400, 200, 300] }]
            decay_time = 0.4
            reverb = -2000
            "#,
        )
        .unwrap();
        assert!(h.replace);
        assert_eq!(h.regions.len(), 2);
        assert_eq!(h.regions[0].base, Base::Preset("Hallway".to_string()));
        assert!(h.regions[0].set.is_empty());
        assert_eq!((h.regions[1].name.as_str(), &h.regions[1].base), ("region 2", &Base::Bake));
        assert_eq!(h.regions[1].middle(), [200.0, 200.0, 150.0]);
        // The closet inside the hall wins there; the hall elsewhere; nothing outside.
        assert_eq!(h.at([150.0, 150.0, 10.0]), Some(1));
        assert_eq!(h.at([350.0, 150.0, 10.0]), Some(1));
        assert_eq!(h.at([800.0, 800.0, 10.0]), Some(0));
        assert_eq!(h.at([-1.0, 800.0, 10.0]), None);
        let p = h.regions[1].set.apply(base());
        assert_eq!((p.decay_time, p.reverb, p.room), (0.4, -2000, -1000));
    }

    #[test]
    fn a_wrong_file_says_what_is_wrong() {
        let no_box = parse("[[region]]\nboxes = []\n").unwrap_err();
        assert!(no_box.contains("0 boxes"), "{no_box}");
        let flat = parse("[[region]]\nname = \"x\"\nboxes = [{ min = [0, 0, 5], max = [10, 10, 5] }]\n").unwrap_err();
        assert!(flat.starts_with("x: box 1"), "{flat}");
        let loud = parse("[[region]]\nboxes = [{ min = [0, 0, 0], max = [10, 10, 10] }]\nreverb = 5000\n").unwrap_err();
        assert!(loud.contains("reverb = 5000"), "{loud}");
        let typo = parse("[[region]]\nboxes = [{ min = [0, 0, 0], max = [10, 10, 10] }]\ndecay = 1.0\n").unwrap_err();
        assert!(typo.contains("decay"), "{typo}");
        assert!(parse("replace = 3\n").is_err());
        assert_eq!(parse("").unwrap(), Hand::default());
    }

    #[test]
    fn paths_name_the_place_by_its_editor_id_then_its_form_id() {
        assert_eq!(
            interior_paths("Base.esm", Some("TestHouse"), 0x00AB_CDEF),
            vec!["acoustics\\Base.esm\\TestHouse.toml".to_string(), "acoustics\\Base.esm\\ABCDEF.toml".to_string()]
        );
        assert_eq!(interior_paths("Mod.esp", None, 0x0501_2345), vec!["acoustics\\Mod.esp\\012345.toml".to_string()]);
        assert_eq!(exterior_paths("Base.esm", Some("TestWorld"), 0x0001_2345, (-18, 0)), vec!["acoustics\\Base.esm\\TestWorld_-18_0.toml".to_string(), "acoustics\\Base.esm\\012345_-18_0.toml".to_string()]);
    }
}
