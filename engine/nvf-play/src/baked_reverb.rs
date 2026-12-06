//! Baked room reverb: the place the listener is in gives the reverb, its parameters baked
//! from the world's collision (docs/design/baked-room-reverb.md, stages 2 to 4;
//! docs/spec-notes/audio.md §14.10-14.12). NVForever's own design [design]: the original
//! plays no reverb on PC as shipped (audio.md §14.6).
//!
//! - **Indoors, which rooms** (`fnv_acoustics::region`): the cell's room markers
//!   (`fnv_acoustics::rooms`), each a region when enough of the cell's air is in it; then
//!   regions grown over the rest of the air, parted where it narrows (doorways). Air in no
//!   region, and a cell with no air, keep the cell's authored environment
//!   ([`crate::reverb::RoomReverb`]).
//! - **Outdoors** (`fnv_acoustics::outdoor`): each exterior square's grid of probes at head
//!   height, blended between the 4 around the listener; open ground plays dry, a street,
//!   a canyon or the space under a bridge its own reverb. A square is baked once its 3 × 3
//!   squares' collision is loaded (rays reach one square), so it bakes as the tool bakes
//!   it; until then the authored environment plays.
//! - **The bake**: read from the cache ([`BakedReverbCache`], `<home>\cache\acoustics\<key>\`:
//!   `<cell>.bin` indoors, `<worldspace>_<x>_<y>.bin` outdoors); without one, baked on a
//!   thread of its own from a copy of the physics world (`PhysWorld::snapshot`), on a pool
//!   of half the processor's threads, and written to the cache.
//! - **The listener's room** (`fnv_acoustics::region::region_at`): the smallest room
//!   marker's box holding the listener's ear (grown by [`GROW`]); else a grown region's
//!   box holding it, else one within [`GROW`]. Moving into another room or square fades
//!   the parameters over [`FADE`] seconds; within a square they follow the blend as the
//!   listener moves. Each sound takes the environment of the moment it starts, as before.
//!   A change to or from no reverb is a step.
//! - **Switch**: the Sound tab's Baked room reverb row (`baked-reverb`, off by default;
//!   `nvforever --baked-reverb`); it needs Reverb. Off, nothing here changes what plays.
//!
//! Logs: `baked reverb: …` on each bake, cache read, change of room and change of square,
//! and a `baked reverb summary` line at the end.

use crate::phys::cells::{PhysCell, Space};
use crate::phys::PhysState;
use crate::player::Player;
use crate::reverb::{Preset, RoomReverb};
use crate::sfx::{Sfx, SfxSettings};
use crate::{Location, PlayWorld};
use bevy::prelude::*;
use fnv_acoustics::bake::bake_interior;
use fnv_acoustics::cache::{self, BakedCell};
use fnv_acoustics::grid::FloodConfig;
use fnv_acoustics::outdoor::{bake_exterior, blend_at, ProbeGrid};
use fnv_acoustics::params::{Outdoor, Params};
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

/// An exterior square: worldspace, x, y.
pub type Square = (u32, i32, i32);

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

    /// A square's probes, when the cache holds them in this format.
    pub fn read_square(&self, (w, x, y): Square) -> Option<ProbeGrid> {
        let bytes = std::fs::read(self.dir.join(cache::exterior_file_name(w, (x, y)))).ok()?;
        cache::decode_exterior(&bytes).filter(|g| g.world == w && g.grid == (x, y))
    }

    /// Write a cell's bake.
    pub fn write(&self, c: &BakedCell) -> Result<(), String> {
        self.put(&cache::file_name(c.cell), &cache::encode(c))
    }

    /// Write a square's probes.
    pub fn write_square(&self, g: &ProbeGrid) -> Result<(), String> {
        self.put(&cache::exterior_file_name(g.world, g.grid), &cache::encode_exterior(g))
    }

    /// Write a file via a temporary name and rename, after the install guard, with the
    /// manifest beside it.
    fn put(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.dir.join(name);
        fnv_install::guard_write(&path, self.game.as_ref()).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let manifest = self.dir.join("manifest.txt");
        if !manifest.exists() {
            fnv_install::guard_write(&manifest, self.game.as_ref()).map_err(|e| e.to_string())?;
            std::fs::write(&manifest, &self.manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// A finished interior bake, from its thread.
struct Done {
    cell: BakedCell,
    ms: u128,
    points: usize,
    seeds: usize,
    wrote: Option<Result<(), String>>,
}

/// A finished square, from its thread.
struct SquareDone {
    grid: ProbeGrid,
    ms: u128,
    wrote: Option<Result<(), String>>,
}

enum Slot<D, R> {
    /// In a mutex: a resource is shared between threads, a receiver may not be.
    Baking(Mutex<mpsc::Receiver<D>>),
    Ready(Arc<R>),
}

impl<D, R> Slot<D, R> {
    /// The message from its thread: `Some(Some)` done, `Some(None)` the thread ended
    /// without one, `None` not yet (or already ready).
    fn take(&self) -> Option<Option<D>> {
        let Slot::Baking(rx) = self else { return None };
        match rx.lock().map_err(|_| mpsc::TryRecvError::Disconnected).and_then(|r| r.try_recv()) {
            Ok(d) => Some(Some(d)),
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }

    fn ready(&self) -> Option<Arc<R>> {
        match self {
            Slot::Ready(r) => Some(r.clone()),
            Slot::Baking(_) => None,
        }
    }
}

/// Where the listener is, as far as a change of environment goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    /// An interior and its region (by its place in the bake), or none of them.
    Room(u32, Option<usize>),
    Square(Square),
}

#[derive(Resource, Default)]
pub struct BakedReverb {
    slots: HashMap<u32, Slot<Done, BakedCell>>,
    squares: HashMap<Square, Slot<SquareDone, ProbeGrid>>,
    nav: Arc<OnceLock<NavRecords>>,
    pool: Option<Arc<rayon::ThreadPool>>,
    /// The environment playing now, and the fade: from, to, how far (0–1).
    now: Option<Preset>,
    from: Option<Preset>,
    to: Option<Preset>,
    fade: f32,
    /// Where the listener is, and whether this module sets the environment now.
    at: Option<Where>,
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
    /// Squares baked, the time their bakes and world copies took, read from the cache.
    pub squares_baked: u32,
    pub squares_ms: u128,
    pub snapshot_ms: u128,
    pub squares_from_cache: u32,
    /// Squares the listener was in, and those where it heard a reverb; changes between
    /// dry and wet within a square.
    pub squares_heard: BTreeSet<Square>,
    pub squares_wet: BTreeSet<Square>,
    pub dry_wet_changes: u32,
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

/// `a` to `b` by `t` (0–1): each parameter in a straight line, the name `a`'s until
/// halfway.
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

/// What a square plays at a point: nothing known (all 4 probes empty), dry, or a reverb.
pub fn square_plays(g: &ProbeGrid, p: [f32; 3]) -> Option<Outdoor> {
    blend_at(g, p).map(|m| Params::from_probe(&m))
}

impl BakedReverb {
    fn pool(&mut self) -> Arc<rayon::ThreadPool> {
        self.pool
            .get_or_insert_with(|| {
                let n = std::thread::available_parallelism().map_or(2, |n| n.get()).div_ceil(2).max(1);
                Arc::new(rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("baked-reverb-{i}")).build().expect("a thread pool"))
            })
            .clone()
    }

    fn wrote(&mut self, w: &Option<Result<(), String>>) -> String {
        match w {
            None => "not cached (no NVForever home)".to_string(),
            Some(Ok(())) => "cached".to_string(),
            Some(Err(e)) => {
                self.write_errors += 1;
                format!("not cached: {e}")
            }
        }
    }

    /// Take in the bakes that finished.
    fn poll(&mut self) {
        let done: Vec<(u32, Option<Done>)> = self.slots.iter().filter_map(|(&c, s)| s.take().map(|d| (c, d))).collect();
        for (c, d) in done {
            let Some(d) = d else {
                warn!("baked reverb: the bake of interior {c:08X} stopped without a result; the cell's environment plays");
                self.slots.insert(c, Slot::Ready(Arc::new(BakedCell { cell: c, ..BakedCell::default() })));
                continue;
            };
            self.baked += 1;
            self.bake_ms += d.ms;
            let wrote = self.wrote(&d.wrote);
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
        let done: Vec<(Square, Option<SquareDone>)> = self.squares.iter().filter_map(|(&s, slot)| slot.take().map(|d| (s, d))).collect();
        for ((w, x, y), d) in done {
            let Some(d) = d else {
                warn!("baked reverb: the bake of square ({x},{y}) of {w:08X} stopped without a result; the authored environment plays");
                self.squares.insert((w, x, y), Slot::Ready(Arc::new(ProbeGrid { world: w, grid: (x, y), probes: Vec::new() })));
                continue;
            };
            self.squares_baked += 1;
            self.squares_ms += d.ms;
            let wrote = self.wrote(&d.wrote);
            let empty = d.grid.probes.iter().filter(|b| b.is_empty()).count();
            info!("baked reverb: square ({x},{y}) of {w:08X} baked in {} ms: {} probes, {empty} empty; {wrote}", d.ms, d.grid.probes.len());
            self.squares.insert((w, x, y), Slot::Ready(Arc::new(d.grid)));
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
        let pool = self.pool();
        let n_markers = markers.len();
        let mut world = phys.world.snapshot();
        let nav = self.nav.clone();
        let cache = cache.cloned();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("baked-reverb".into()).spawn(move || {
            let t0 = Instant::now();
            let (baked, points, seeds) = pool.install(|| {
                let nav = nav.get_or_init(|| NavRecords::read(lo));
                let seeds = rooms::seeds(lo, schema, c, nav);
                let bake = bake_interior(&mut world, &seeds.points, &markers, &FloodConfig::default());
                (bake.baked(cell), bake.air.points.len(), seeds.points.len())
            });
            let wrote = cache.map(|k| k.write(&baked));
            let _ = tx.send(Done { cell: baked, ms: t0.elapsed().as_millis(), points, seeds, wrote });
        });
        match spawned {
            Ok(_) => {
                info!("baked reverb: baking interior {cell:08X} ({n_markers} room markers); its own environment plays until it is done");
                self.slots.insert(cell, Slot::Baking(Mutex::new(rx)));
            }
            Err(e) => {
                warn!("baked reverb: no thread for the bake of interior {cell:08X}: {e}");
                self.slots.insert(cell, Slot::Ready(Arc::new(BakedCell { cell, ..BakedCell::default() })));
            }
        }
    }

    /// Start what square `s` needs: nothing until the physics world is that worldspace's
    /// outdoors with all 3 × 3 squares about it loaded; else the cache, else a bake on a
    /// thread.
    fn want_square(&mut self, s: Square, phys: &PhysState, cache: Option<&BakedReverbCache>) {
        let (w, x, y) = s;
        if self.squares.contains_key(&s) || phys.space != Space::Exterior || phys.worldspace != w {
            return;
        }
        let loaded = (-1..=1).all(|dy| (-1..=1).all(|dx| phys.cells.contains_key(&PhysCell::Exterior(x + dx, y + dy))));
        if !loaded {
            return;
        }
        if let Some(g) = cache.and_then(|k| k.read_square(s)) {
            self.squares_from_cache += 1;
            info!("baked reverb: square ({x},{y}) of {w:08X}: probes read from the cache");
            self.squares.insert(s, Slot::Ready(Arc::new(g)));
            return;
        }
        let pool = self.pool();
        let t0 = Instant::now();
        let mut world = phys.world.snapshot();
        self.snapshot_ms += t0.elapsed().as_millis();
        let cache = cache.cloned();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("baked-reverb".into()).spawn(move || {
            let t0 = Instant::now();
            let grid = pool.install(|| bake_exterior(&mut world, w, (x, y)));
            let wrote = cache.map(|k| k.write_square(&grid));
            let _ = tx.send(SquareDone { grid, ms: t0.elapsed().as_millis(), wrote });
        });
        match spawned {
            Ok(_) => {
                self.squares.insert(s, Slot::Baking(Mutex::new(rx)));
            }
            Err(e) => {
                warn!("baked reverb: no thread for the bake of square ({x},{y}) of {w:08X}: {e}");
                self.squares.insert(s, Slot::Ready(Arc::new(ProbeGrid { world: w, grid: (x, y), probes: Vec::new() })));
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

    /// Follow a target that moves with the listener: once a fade is done, step onto it
    /// while it stays a reverb; mid-fade, aim the fade at it; to or from no reverb, a step.
    fn follow_moving(&mut self, target: Option<Preset>) {
        if self.to.is_some() != target.is_some() {
            self.dry_wet_changes += 1;
            self.start_fade(target);
        } else if self.fade >= 1.0 {
            self.to = target;
            self.now = target;
        } else {
            self.to = target;
        }
    }
}

/// The interior's region at `eye`, its environment and what to log of it.
fn in_room(b: &mut BakedReverb, baked: &BakedCell, eye: [f32; 3], authored: Option<Preset>) -> (Where, Option<Preset>, Option<String>) {
    let id = region_at(&baked.regions, |r| (r.marker, r.boxes.as_slice()), eye, GROW);
    let at = Where::Room(baked.cell, id);
    if b.at == Some(at) && b.active {
        return (at, b.to, None);
    }
    let found = id.map(|i| &baked.regions[i]);
    let target = found.map(|r| preset_of(&r.params)).or(authored);
    let line = match found {
        Some(r) => {
            b.rooms_heard.insert((baked.cell, r.id, r.marker));
            let name = if r.marker { format!("room {:08X}", r.id) } else { format!("grown region {} ({} boxes)", r.id, r.boxes.len()) };
            format!(
                "baked reverb: interior {:08X}: {name} ({:.0} m³, decay {:.2} s, reflections {} mB at {:.1} ms, reverb {} mB)",
                baked.cell,
                r.volume_m3,
                r.params.decay_time,
                r.params.reflections,
                r.params.reflections_delay * 1000.0,
                r.params.reverb
            )
        }
        None => format!("baked reverb: interior {:08X}: outside its rooms: {}", baked.cell, authored.map_or("no reverb", |p| p.name)),
    };
    (at, target, Some(line))
}

/// The square's environment at `eye`, and, when the listener is `fresh` in it, what to
/// log of it.
fn in_square(b: &mut BakedReverb, s: Square, g: &ProbeGrid, eye: [f32; 3], authored: Option<Preset>, fresh: bool) -> (Option<Preset>, Option<String>) {
    let plays = square_plays(g, eye);
    let target = match plays {
        None => authored,
        Some(Outdoor::Dry) => None,
        Some(Outdoor::Reverb(p)) => Some(preset_of(&p)),
    };
    if matches!(plays, Some(Outdoor::Reverb(_))) && !b.squares_wet.contains(&s) {
        b.squares_wet.insert(s);
    }
    if !fresh {
        return (target, None);
    }
    b.squares_heard.insert(s);
    let what = match plays {
        None => format!("no probe near: {}", authored.map_or("no reverb", |p| p.name)),
        Some(Outdoor::Dry) => "open: dry".to_string(),
        Some(Outdoor::Reverb(p)) => format!("decay {:.2} s, reflections {} mB at {:.1} ms, reverb {} mB", p.decay_time, p.reflections, p.reflections_delay * 1000.0, p.reverb),
    };
    (target, Some(format!("baked reverb: square ({},{}) of {:08X}: {what}", s.1, s.2, s.0)))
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
    let eye = player.eye();
    let authored = room.preset.copied();
    // Where the listener is, the environment there, whether it moves with the listener,
    // and a line to log when it is new.
    let here: Option<(Where, Option<Preset>, bool, Option<String>)> = if !on {
        None
    } else if let Some(c) = loc.interior {
        if let Some(phys) = phys.as_deref() {
            b.want(c, &d, phys, cache.as_deref());
        }
        let baked = b.slots.get(&c).and_then(Slot::ready).filter(|c| !c.regions.is_empty());
        baked.map(|baked| {
            let (at, target, line) = in_room(&mut b, &baked, eye, authored);
            (at, target, false, line)
        })
    } else {
        let (x, y) = fnv_world::cell_of(eye[0], eye[1]);
        let s = (loc.world, x, y);
        if let Some(phys) = phys.as_deref() {
            b.want_square(s, phys, cache.as_deref());
        }
        let grid = b.squares.get(&s).and_then(Slot::ready).filter(|g| !g.probes.is_empty());
        grid.map(|g| {
            let fresh = !b.active || b.at != Some(Where::Square(s));
            let (target, line) = in_square(&mut b, s, &g, eye, authored, fresh);
            (Where::Square(s), target, true, line)
        })
    };
    let Some((at, target, moving, line)) = here else {
        if b.active {
            b.active = false;
            b.at = None;
            b.now = None;
            sfx.room_reverb = authored;
        }
        return;
    };
    if !b.active || b.at != Some(at) {
        if let Some(line) = line {
            info!("{line}");
        }
        if !b.active {
            // Taking over from the authored environment: start from what was playing.
            b.now = sfx.room_reverb;
        }
        b.start_fade(target);
        b.active = true;
        b.at = Some(at);
        b.changes += 1;
    } else if moving {
        b.follow_moving(target);
    }
    b.advance(time.delta_secs());
    sfx.room_reverb = b.now;
}

fn report(mut exit: MessageReader<AppExit>, b: Res<BakedReverb>, settings: Res<SfxSettings>) {
    if exit.read().last().is_none() || (b.baked == 0 && b.from_cache == 0 && b.squares_baked == 0 && b.squares_from_cache == 0) {
        return;
    }
    let mean = |ms: u128, n: u32| if n > 0 { ms / n as u128 } else { 0 };
    info!(
        "baked reverb summary: {}, {} interiors baked (mean {} ms), {} read from the cache, {} without regions, {} changes of room, {} rooms heard ({} grown), {} squares baked (mean {} ms, world copies {} ms in all), {} squares read from the cache, {} squares heard ({} with reverb), {} changes between dry and reverb, {} cache writes failed",
        if settings.baked_reverb { "on" } else { "off" },
        b.baked,
        mean(b.bake_ms, b.baked),
        b.from_cache,
        b.no_regions,
        b.changes,
        b.rooms_heard.len(),
        b.rooms_heard.iter().filter(|r| !r.2).count(),
        b.squares_baked,
        mean(b.squares_ms, b.squares_baked),
        b.snapshot_ms,
        b.squares_from_cache,
        b.squares_heard.len(),
        b.squares_wet.len(),
        b.dry_wet_changes,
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
    use fnv_acoustics::outdoor::{Bytes, GRID};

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
    fn outdoors_the_reverb_follows_the_listener_and_steps_to_dry() {
        let a = *preset(Some("City")).unwrap();
        let b = *preset(Some("Mountains")).unwrap();
        let mut r = BakedReverb { now: Some(a), to: Some(a), fade: 1.0, ..Default::default() };
        // A fade done: straight onto the new target.
        r.follow_moving(Some(b));
        r.advance(0.01);
        assert_eq!(r.now, Some(b));
        // Open ground: a step to dry, counted.
        r.follow_moving(None);
        r.advance(0.01);
        assert_eq!((r.now, r.dry_wet_changes), (None, 1));
        // Mid-fade, a moving target is aimed at without starting over.
        let mut r = BakedReverb { now: Some(a), ..Default::default() };
        r.start_fade(Some(b));
        r.advance(FADE / 2.0);
        r.follow_moving(Some(a));
        assert!(r.fade > 0.4 && r.to == Some(a));
    }

    #[test]
    fn a_square_plays_what_its_probes_say() {
        let mut g = ProbeGrid { world: 0x3C, grid: (0, 0), probes: vec![Bytes([254, 0, 0, 0]); GRID * GRID] };
        assert_eq!(square_plays(&g, [100.0, 100.0, 0.0]), Some(Outdoor::Dry));
        // A walled, covered stretch: a reverb.
        for j in 0..GRID {
            g.probes[j * GRID + 3] = Bytes([76, 44, 12, 254]);
            g.probes[j * GRID + 4] = Bytes([76, 44, 12, 254]);
        }
        assert!(matches!(square_plays(&g, [4.0 * 256.0, 2000.0, 0.0]), Some(Outdoor::Reverb(_))));
        // Nothing known where every probe is empty.
        g.probes = vec![Bytes::EMPTY; GRID * GRID];
        assert_eq!(square_plays(&g, [100.0, 100.0, 0.0]), None);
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
