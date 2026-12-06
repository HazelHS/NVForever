//! Baked room reverb: in an interior, the room the listener is in gives the reverb, its
//! parameters baked from the world's collision (docs/design/baked-room-reverb.md, stages 2
//! and 3; docs/spec-notes/audio.md §14.10-14.11). NVForever's own design [design]: the
//! original plays no reverb on PC as shipped (audio.md §14.6).
//!
//! - **Which rooms** (`fnv_acoustics::region`): the cell's room markers
//!   (`fnv_acoustics::rooms`), each a region when enough of the cell's air is in it; then
//!   regions grown over the rest of the air, parted where it narrows (doorways). Air in no
//!   region, and a cell with no air, keep the cell's authored environment
//!   ([`crate::reverb::RoomReverb`]).
//! - **The bake**: when the player is in an interior whose collision is loaded, its bake
//!   is read from the cache ([`BakedReverbCache`],
//!   `<home>\cache\acoustics\<key>\<cell>.bin`); without one, the cell is baked on a
//!   thread of its own from a copy of the physics world (`PhysWorld::snapshot`), on a pool
//!   of half the processor's threads, and written to the cache. The cell's own
//!   environment plays until it is done.
//! - **The listener's room** (`fnv_acoustics::region::region_at`): the smallest room
//!   marker's box holding the listener's ear (grown by [`GROW`]); else a grown region's
//!   box holding it, else one within [`GROW`]. Moving into another room fades the parameters over [`FADE`]
//!   seconds; each sound takes the environment of the moment it starts, as before. A fade
//!   to or from no reverb is a step.
//! - **Switch**: the Sound tab's Baked room reverb row (`baked-reverb`, off by default;
//!   `nvforever --baked-reverb`); it needs Reverb. Off, nothing here changes what plays.
//!
//! Logs: `baked reverb: …` on each bake, cache read and room change, and a `baked reverb
//! summary` line at the end.

use crate::phys::cells::PhysCell;
use crate::phys::PhysState;
use crate::player::Player;
use crate::reverb::{Preset, RoomReverb};
use crate::sfx::{Sfx, SfxSettings};
use crate::{Location, PlayWorld};
use bevy::prelude::*;
use fnv_acoustics::bake::bake_interior;
use fnv_acoustics::cache::{self, BakedCell};
use fnv_acoustics::grid::FloodConfig;
use fnv_acoustics::params::Params;
use fnv_acoustics::region::region_at;
use fnv_acoustics::rooms;
use fnv_nav::NavRecords;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Instant;

/// Seconds a change of room fades over [design].
pub const FADE: f32 = 0.5;
/// A room box is grown by this for the listener, game units [design: half the bake's
/// spacing, as the bake grows it for the air's points].
pub const GROW: f32 = 32.0;
/// The name a baked environment goes by in the logs.
pub const BAKED: &str = "Baked room";

/// Where bakes are kept: the binary inserts it (NVForever's home, never the game's
/// folder). Without it bakes are kept for the run only.
#[derive(Resource, Clone)]
pub struct BakedReverbCache {
    pub dir: PathBuf,
    pub manifest: String,
    pub game: Option<fnv_install::GameInstall>,
}

impl BakedReverbCache {
    /// A cell's bake, when the cache holds one of this format for it.
    pub fn read(&self, cell: u32) -> Option<BakedCell> {
        let bytes = std::fs::read(self.dir.join(cache::file_name(cell))).ok()?;
        cache::decode(&bytes).filter(|c| c.cell == cell)
    }

    /// Write a cell's bake via a temporary name and rename, after the install guard.
    pub fn write(&self, c: &BakedCell) -> Result<(), String> {
        let path = self.dir.join(cache::file_name(c.cell));
        fnv_install::guard_write(&path, self.game.as_ref()).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let manifest = self.dir.join("manifest.txt");
        if !manifest.exists() {
            fnv_install::guard_write(&manifest, self.game.as_ref()).map_err(|e| e.to_string())?;
            std::fs::write(&manifest, &self.manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, cache::encode(c)).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// A finished bake, from its thread.
struct Done {
    cell: BakedCell,
    ms: u128,
    points: usize,
    seeds: usize,
    wrote: Option<Result<(), String>>,
}

enum Slot {
    /// In a mutex: a resource is shared between threads, a receiver may not be.
    Baking(Mutex<mpsc::Receiver<Done>>),
    Ready(Arc<BakedCell>),
}

#[derive(Resource, Default)]
pub struct BakedReverb {
    slots: HashMap<u32, Slot>,
    nav: Arc<OnceLock<NavRecords>>,
    pool: Option<Arc<rayon::ThreadPool>>,
    /// The environment playing now, and the fade: from, to, how far (0–1).
    now: Option<Preset>,
    from: Option<Preset>,
    to: Option<Preset>,
    fade: f32,
    /// The region the listener is in (its place in the cell's bake), and whether this
    /// module sets the environment now.
    room: Option<usize>,
    active: bool,
    pub baked: u32,
    pub bake_ms: u128,
    pub from_cache: u32,
    /// Interiors whose bake has no region (no air: no navmesh and no door).
    pub no_regions: u32,
    pub changes: u32,
    /// Regions the listener was in: (cell, region id, from a marker).
    pub rooms_heard: BTreeSet<(u32, u32, bool)>,
    pub write_errors: u32,
}

/// The processor's preset of a baked region.
pub fn preset_of(p: &Params) -> Preset {
    Preset {
        name: BAKED,
        room: p.room,
        room_hf: p.room_hf,
        room_rolloff: 0.0,
        decay_time: p.decay_time,
        decay_hf_ratio: p.decay_hf_ratio,
        reflections: p.reflections,
        reflections_delay: p.reflections_delay,
        reverb: p.reverb,
        reverb_delay: p.reverb_delay,
        diffusion: p.diffusion,
        density: p.density,
        hf_reference: p.hf_reference,
    }
}

/// `a` faded `t` (0–1) of the way to `b`: each parameter in a straight line (millibels
/// and seconds alike), the name `b`'s from half way.
pub fn blend(a: &Preset, b: &Preset, t: f32) -> Preset {
    let t = t.clamp(0.0, 1.0);
    // Exact at both ends: t = 1 gives `y` itself, not `x + (y - x)` rounded.
    let f = |x: f32, y: f32| x * (1.0 - t) + y * t;
    let i = |x: i32, y: i32| f(x as f32, y as f32).round() as i32;
    Preset {
        name: if t < 0.5 { a.name } else { b.name },
        room: i(a.room, b.room),
        room_hf: i(a.room_hf, b.room_hf),
        room_rolloff: f(a.room_rolloff, b.room_rolloff),
        decay_time: f(a.decay_time, b.decay_time),
        decay_hf_ratio: f(a.decay_hf_ratio, b.decay_hf_ratio),
        reflections: i(a.reflections, b.reflections),
        reflections_delay: f(a.reflections_delay, b.reflections_delay),
        reverb: i(a.reverb, b.reverb),
        reverb_delay: f(a.reverb_delay, b.reverb_delay),
        diffusion: f(a.diffusion, b.diffusion),
        density: f(a.density, b.density),
        hf_reference: f(a.hf_reference, b.hf_reference),
    }
}

impl BakedReverb {
    /// Take in the bakes that finished.
    fn poll(&mut self) {
        let mut done = Vec::new();
        for (&c, slot) in &self.slots {
            if let Slot::Baking(rx) = slot {
                match rx.lock().map_err(|_| mpsc::TryRecvError::Disconnected).and_then(|r| r.try_recv()) {
                    Ok(d) => done.push((c, Some(d))),
                    Err(mpsc::TryRecvError::Disconnected) => done.push((c, None)),
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        }
        for (c, d) in done {
            let Some(d) = d else {
                warn!("baked reverb: the bake of interior {c:08X} stopped without a result; the cell's environment plays");
                self.slots.insert(c, Slot::Ready(Arc::new(BakedCell { cell: c, ..BakedCell::default() })));
                continue;
            };
            self.baked += 1;
            self.bake_ms += d.ms;
            let wrote = match &d.wrote {
                None => "not cached (no NVForever home)".to_string(),
                Some(Ok(())) => "cached".to_string(),
                Some(Err(e)) => {
                    self.write_errors += 1;
                    format!("not cached: {e}")
                }
            };
            let markers = d.cell.regions.iter().filter(|r| r.marker).count();
            self.no_regions += d.cell.regions.is_empty() as u32;
            info!(
                "baked reverb: interior {c:08X} baked in {} ms: {} regions ({markers} from room markers, {} grown, {} openings) from {} air points ({} seeds); {wrote}",
                d.ms,
                d.cell.regions.len(),
                d.cell.regions.len() - markers,
                d.cell.openings.len(),
                d.points,
                d.seeds
            );
            self.slots.insert(c, Slot::Ready(Arc::new(d.cell)));
        }
    }

    fn ready(&self, cell: u32) -> Option<Arc<BakedCell>> {
        match self.slots.get(&cell) {
            Some(Slot::Ready(c)) => Some(c.clone()),
            _ => None,
        }
    }

    /// Start what `cell` needs: nothing while its collision is not loaded; else the cache,
    /// else a bake on a thread.
    fn want(&mut self, cell: u32, d: &PlayWorld, phys: &PhysState, cache: Option<&BakedReverbCache>) {
        if self.slots.contains_key(&cell) || !phys.cells.contains_key(&PhysCell::Interior(cell)) {
            return;
        }
        let (lo, schema) = (d.lo, d.schema);
        let Some(c) = d.index.cells.get(&cell) else { return };
        let markers = rooms::room_markers(lo, schema, c);
        if let Some(baked) = cache.and_then(|k| k.read(cell)) {
            self.from_cache += 1;
            self.no_regions += baked.regions.is_empty() as u32;
            info!("baked reverb: interior {cell:08X}: {} regions read from the cache", baked.regions.len());
            self.slots.insert(cell, Slot::Ready(Arc::new(baked)));
            return;
        }
        let pool = self
            .pool
            .get_or_insert_with(|| {
                let n = std::thread::available_parallelism().map_or(2, |n| n.get()).div_ceil(2).max(1);
                Arc::new(rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("baked-reverb-{i}")).build().expect("a thread pool"))
            })
            .clone();
        let n_markers = markers.len();
        let mut world = phys.world.snapshot();
        let nav = self.nav.clone();
        let cache = cache.cloned();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("baked-reverb".into()).spawn(move || {
            let t0 = Instant::now();
            let out = pool.install(|| {
                let nav = nav.get_or_init(|| NavRecords::read(lo));
                let seeds = rooms::seeds(lo, schema, c, nav);
                let bake = bake_interior(&mut world, &seeds.points, &markers, &FloodConfig::default());
                (bake.baked(cell), bake.air.points.len(), seeds.points.len())
            });
            let (baked, points, seeds) = out;
            let wrote = cache.map(|k| k.write(&baked));
            let _ = tx.send(Done { cell: baked, ms: t0.elapsed().as_millis(), points, seeds, wrote });
        });
        match spawned {
            Ok(_) => {
                info!("baked reverb: baking interior {cell:08X} ({} room markers); its own environment plays until it is done", n_markers);
                self.slots.insert(cell, Slot::Baking(Mutex::new(rx)));
            }
            Err(e) => {
                warn!("baked reverb: no thread for the bake of interior {cell:08X}: {e}");
                self.slots.insert(cell, Slot::Ready(Arc::new(BakedCell { cell, ..BakedCell::default() })));
            }
        }
    }

    /// Fade toward `to`, `dt` seconds on.
    fn advance(&mut self, dt: f32) {
        self.fade = (self.fade + dt / FADE).min(1.0);
        self.now = match (&self.from, &self.to) {
            (Some(a), Some(b)) if self.fade < 1.0 => Some(blend(a, b, self.fade)),
            _ => self.to,
        };
    }

    fn start_fade(&mut self, to: Option<Preset>) {
        self.from = self.now;
        self.to = to;
        self.fade = if self.from.is_some() && to.is_some() { 0.0 } else { 1.0 };
    }
}

#[allow(clippy::too_many_arguments)]
fn follow(
    mut b: ResMut<BakedReverb>,
    settings: Res<SfxSettings>,
    room: Res<RoomReverb>,
    d: Res<PlayWorld>,
    loc: Res<Location>,
    time: Res<Time>,
    player: Option<Res<Player>>,
    phys: Option<Res<PhysState>>,
    cache: Option<Res<BakedReverbCache>>,
    sfx: Option<ResMut<Sfx>>,
) {
    let (Some(mut sfx), Some(player)) = (sfx, player) else { return };
    b.poll();
    let on = settings.baked_reverb && settings.reverb;
    let cell = loc.interior.filter(|_| on);
    if let (Some(c), Some(phys)) = (cell, phys.as_deref()) {
        b.want(c, &d, phys, cache.as_deref());
    }
    let baked = cell.and_then(|c| b.ready(c)).filter(|c| !c.regions.is_empty());
    let Some(baked) = baked else {
        if b.active {
            b.active = false;
            b.room = None;
            b.now = None;
            sfx.room_reverb = room.preset.copied();
        }
        return;
    };
    let eye = player.eye();
    let id = region_at(&baked.regions, |r| (r.marker, r.boxes.as_slice()), eye, GROW);
    if !b.active || id != b.room {
        let found = id.map(|i| &baked.regions[i]);
        let target = found.map(|r| preset_of(&r.params)).or(room.preset.copied());
        match found {
            Some(r) => {
                let name = if r.marker { format!("room {:08X}", r.id) } else { format!("grown region {} ({} boxes)", r.id, r.boxes.len()) };
                info!(
                    "baked reverb: interior {:08X}: {name} ({:.0} m³, decay {:.2} s, reflections {} mB at {:.1} ms, reverb {} mB)",
                    baked.cell,
                    r.volume_m3,
                    r.params.decay_time,
                    r.params.reflections,
                    r.params.reflections_delay * 1000.0,
                    r.params.reverb
                );
                b.rooms_heard.insert((baked.cell, r.id, r.marker));
            }
            None => info!("baked reverb: interior {:08X}: outside its rooms: {}", baked.cell, room.preset.map_or("no reverb", |p| p.name)),
        }
        if b.active {
            b.start_fade(target);
        } else {
            // Taking over from the cell's environment: start from what was playing.
            b.now = sfx.room_reverb;
            b.start_fade(target);
        }
        b.active = true;
        b.room = id;
        b.changes += 1;
    }
    b.advance(time.delta_secs());
    sfx.room_reverb = b.now;
}

fn report(mut exit: MessageReader<AppExit>, b: Res<BakedReverb>, settings: Res<SfxSettings>) {
    if exit.read().last().is_none() || (b.baked == 0 && b.from_cache == 0) {
        return;
    }
    let mean = if b.baked > 0 { b.bake_ms / b.baked as u128 } else { 0 };
    info!(
        "baked reverb summary: {}, {} interiors baked (mean {mean} ms), {} read from the cache, {} without regions, {} changes of room, {} rooms heard ({} grown), {} cache writes failed",
        if settings.baked_reverb { "on" } else { "off" },
        b.baked,
        b.from_cache,
        b.no_regions,
        b.changes,
        b.rooms_heard.len(),
        b.rooms_heard.iter().filter(|r| !r.2).count(),
        b.write_errors
    );
}

pub(crate) fn build(app: &mut App) {
    app.init_resource::<BakedReverb>().add_systems(Update, follow.after(crate::reverb::follow).before(crate::PlaySet::Activation)).add_systems(Last, report);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reverb::preset;

    #[test]
    fn a_fade_goes_in_a_straight_line_and_ends_on_the_room() {
        let a = *preset(Some("Small Room")).unwrap();
        let b = *preset(Some("Large Hall")).unwrap();
        let half = blend(&a, &b, 0.5);
        assert_eq!(half.reflections, (a.reflections + b.reflections) / 2);
        assert!((half.decay_time - (a.decay_time + b.decay_time) / 2.0).abs() < 1e-6);
        assert_eq!(blend(&a, &b, 0.0), a);
        assert_eq!(blend(&a, &b, 1.0), b);
        assert_eq!(blend(&a, &b, 7.0), b);

        let mut r = BakedReverb { now: Some(a), ..Default::default() };
        r.start_fade(Some(b));
        r.advance(FADE / 2.0);
        assert_eq!(r.now, Some(half));
        r.advance(FADE);
        assert_eq!(r.now, Some(b));
        // To or from no reverb: a step.
        r.start_fade(None);
        r.advance(0.01);
        assert_eq!(r.now, None);
        r.start_fade(Some(a));
        r.advance(0.01);
        assert_eq!(r.now, Some(a));
    }

    #[test]
    fn a_baked_region_plays_as_its_parameters() {
        let p = Params {
            room: -1000,
            room_hf: -300,
            decay_time: 1.2,
            decay_hf_ratio: 0.8,
            reflections: -900,
            reflections_delay: 0.01,
            reverb: -100,
            reverb_delay: 0.015,
            diffusion: 100.0,
            density: 100.0,
            hf_reference: 5000.0,
        };
        let s = preset_of(&p);
        assert_eq!((s.name, s.room_hf, s.reflections, s.reverb), (BAKED, -300, -900, -100));
        // The processor takes it like a stock preset.
        let r = crate::reverb::RoomSend::full(s).reverb(22050);
        assert!(r.seconds_left() > 1.2);
    }
}
