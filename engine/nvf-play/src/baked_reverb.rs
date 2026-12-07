//! Baked room reverb: the place the listener is in gives the reverb, its parameters baked
//! from the world's collision (docs/design/baked-room-reverb.md, stages 2 to 5;
//! docs/spec-notes/audio.md §14.10-14.13). NVForever's own design [design]: the original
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
//!   listener moves. A change to or from no reverb is a step.
//! - **Hand-written files** (`fnv_acoustics::overrides`, stage 5): `acoustics\<plugin>\
//!   <cell>.toml` (or `<worldspace>_<x>_<y>.toml`) in the game's files, a mod's folder
//!   included, read once per place. Their regions win over the bake's; each plays a stock
//!   environment, the parameters written, or the bake's at its middle with them
//!   ([`resolve`]). `replace = true` leaves the bake out: an interior is not baked, and
//!   outside the file's regions the authored environment plays. A file that cannot be read
//!   is said once and the bake plays.
//! - **Each sound** ([`SoundPlaces`]): a sound at a place (an effect, a placed loop, a line
//!   said there) starts in the environment of the room or spot it is in when that is not
//!   the listener's, so a shot in the next room rings with that room [design: the I3DL2
//!   reverb is an effect on each sound buffer, crate::reverb]. Indoors: the sound's region
//!   when it has one and it is another than the listener's. Outdoors: the blend at the
//!   sound when that rings, or the hand-written region it is in; a sound on open ground
//!   is heard through the listener's environment (the listener's walls answer it). Else,
//!   and for sounds at no place, the listener's environment, as before.
//! - **Switch**: the Sound tab's Baked room reverb row (`baked-reverb`, off by default;
//!   `nvforever --baked-reverb`); it needs Reverb. Off, nothing here changes what plays.
//!
//! Logs: `baked reverb: …` on each bake, cache read, hand-written file, change of room and
//! change of square, and a `baked reverb summary` line at the end.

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
use fnv_acoustics::overrides::{self, Base, Hand};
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
/// The name of a hand-written region's environment whose parameters the file sets.
pub const HAND: &str = "Hand-written room";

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

/// A region of an interior: a hand-written one or a baked one, by its place in the
/// file's regions or the bake's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Hand(usize),
    Baked(usize),
}

/// Where the listener is, as far as a change of environment goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    /// An interior and its region, or none of them.
    Room(u32, Option<Pick>),
    /// A square, the environment following the blend of its probes.
    Square(Square),
    /// A square's hand-written region, by its place in the file.
    SquareHand(Square, usize),
}

/// A place a hand-written file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    Cell(u32),
    Square(Square),
}

/// A hand-written file as it plays: its regions (those it names an unknown environment
/// for left out) and what each plays, `None` no reverb.
#[derive(Debug, Clone, PartialEq)]
pub struct HandPlace {
    pub path: String,
    pub hand: Hand,
    pub plays: Vec<Option<Preset>>,
}

/// A file's regions with what each plays (module notes): a stock environment, the bake's
/// at the region's middle (`bake_at`: `None` nothing baked there, `Some(None)` no reverb)
/// or, with `replace` or nothing baked there, the authored one; then the parameters the
/// file writes, over Generic's where it starts from no reverb. The warnings say what was
/// left out.
pub fn resolve(path: &str, hand: &Hand, authored: Option<Preset>, bake_at: impl Fn([f32; 3]) -> Option<Option<Preset>>) -> (HandPlace, Vec<String>) {
    let mut warnings = Vec::new();
    let mut kept = Hand { replace: hand.replace, regions: Vec::new() };
    let mut plays = Vec::new();
    for r in &hand.regions {
        let base = match &r.base {
            Base::Preset(n) if n.eq_ignore_ascii_case("None") => None,
            Base::Preset(n) => match crate::reverb::preset(Some(n)) {
                Some(p) => Some(*p),
                None => {
                    warnings.push(format!("{path}: {}: no environment is named \"{n}\"; the region is left out", r.name));
                    continue;
                }
            },
            Base::Bake if hand.replace => authored,
            Base::Bake => bake_at(r.middle()).unwrap_or(authored),
        };
        let generic = || *crate::reverb::preset(Some("Generic")).expect("a stock environment");
        let plays_here = if r.set.is_empty() { base } else { Some(preset_named(&r.set.apply(params_of(&base.unwrap_or_else(generic))), HAND)) };
        kept.regions.push(r.clone());
        plays.push(plays_here);
    }
    (HandPlace { path: path.to_string(), hand: kept, plays }, warnings)
}

/// What an interior plays at `p`: its region (a hand-written one first) and that
/// region's environment; `None` outside every region.
pub fn room_at(baked: &BakedCell, hand: Option<&HandPlace>, p: [f32; 3]) -> Option<(Pick, Option<Preset>)> {
    if let Some(h) = hand {
        if let Some(i) = h.hand.at(p) {
            return Some((Pick::Hand(i), h.plays[i]));
        }
        if h.hand.replace {
            return None;
        }
    }
    region_at(&baked.regions, |r| (r.marker, r.boxes.as_slice()), p, GROW).map(|i| (Pick::Baked(i), Some(preset_of(&baked.regions[i].params))))
}

/// What a square plays at `p`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutAt {
    /// A hand-written region, by its place in the file, and its environment.
    Hand(usize, Option<Preset>),
    /// The probes' blend; `None` when the 4 around are empty.
    Probes(Option<Outdoor>),
    /// Nothing: no probes (a `replace` file's square), outside its regions.
    Nothing,
}

/// [`OutAt`] at `p`: a hand-written region first, then the probes unless the file
/// replaces them.
pub fn square_at(g: &ProbeGrid, hand: Option<&HandPlace>, p: [f32; 3]) -> OutAt {
    if let Some(h) = hand {
        if let Some(i) = h.hand.at(p) {
            return OutAt::Hand(i, h.plays[i]);
        }
        if h.hand.replace {
            return OutAt::Nothing;
        }
    }
    if g.probes.is_empty() {
        return OutAt::Nothing;
    }
    OutAt::Probes(square_plays(g, p))
}

/// What the sounds' own places play (module notes, "Each sound"): the listener's place
/// and the bakes and files about it, as the frame's [`follow`] left them.
#[derive(Debug, Clone)]
pub struct SoundPlaces {
    listener: Where,
    inside: Option<(Arc<BakedCell>, Option<Arc<HandPlace>>)>,
    squares: Vec<(Square, Arc<ProbeGrid>, Option<Arc<HandPlace>>)>,
}

impl SoundPlaces {
    /// The interior's bake while the listener is in it (its regions and openings, for
    /// `crate::occlusion::around`).
    pub fn interior(&self) -> Option<&BakedCell> {
        self.inside.as_ref().map(|(c, _)| &**c)
    }

    /// The environment a sound starting at `p` plays through when its place has one of
    /// its own (`Some(None)`: no reverb); `None` leaves it the listener's.
    pub fn at(&self, p: [f32; 3]) -> Option<Option<Preset>> {
        match self.listener {
            Where::Room(_, here) => {
                let (baked, hand) = self.inside.as_ref()?;
                let (pick, plays) = room_at(baked, hand.as_deref(), p)?;
                (Some(pick) != here).then_some(plays)
            }
            Where::Square(_) | Where::SquareHand(..) => {
                let (x, y) = fnv_world::cell_of(p[0], p[1]);
                let (s, g, hand) = self.squares.iter().find(|(s, ..)| (s.1, s.2) == (x, y))?;
                match square_at(g, hand.as_deref(), p) {
                    OutAt::Hand(i, plays) => (self.listener != Where::SquareHand(*s, i)).then_some(plays),
                    OutAt::Probes(Some(Outdoor::Reverb(params))) => Some(Some(preset_of(&params))),
                    OutAt::Probes(_) | OutAt::Nothing => None,
                }
            }
        }
    }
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
    /// Each place's hand-written file as read (`None`: none, or refused), and as it plays.
    hand_files: HashMap<Place, Option<Arc<(String, Hand)>>>,
    hands: HashMap<Place, Arc<HandPlace>>,
    pub hand_read: u32,
    pub hand_refused: u32,
    /// Hand-written regions the listener was in.
    pub hand_heard: BTreeSet<(Place, usize)>,
    /// The sounds' places are to be made again ([`SoundPlaces`]).
    places_stale: bool,
}

/// The processor's preset of a baked region.
pub fn preset_of(p: &Params) -> Preset {
    preset_named(p, BAKED)
}

/// [`preset_of`] by another name.
pub fn preset_named(p: &Params, name: &'static str) -> Preset {
    Preset {
        name,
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

/// A preset's parameters (Room Rolloff Factor is 0 in every one, and not kept).
pub fn params_of(p: &Preset) -> Params {
    Params {
        room: p.room,
        room_hf: p.room_hf,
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

/// How an environment is said in the logs.
fn describe(p: Option<Preset>) -> String {
    match p {
        Some(p) => format!("{}: decay {:.2} s, reflections {} mB at {:.1} ms, reverb {} mB", p.name, p.decay_time, p.reflections, p.reflections_delay * 1000.0, p.reverb),
        None => "no reverb".to_string(),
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
        let squares_done: Vec<(Square, Option<SquareDone>)> = self.squares.iter().filter_map(|(&s, slot)| slot.take().map(|d| (s, d))).collect();
        self.places_stale |= !done.is_empty() || !squares_done.is_empty();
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
        for ((w, x, y), d) in squares_done {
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

    /// `place`'s hand-written file, read the first time it is asked for: the first of
    /// `paths` the game's files hold (module notes).
    fn read_hand(&mut self, place: Place, paths: Vec<String>, vfs: &fnv_vfs::Vfs) -> Option<Arc<(String, Hand)>> {
        if let Some(h) = self.hand_files.get(&place) {
            return h.clone();
        }
        let got = paths.into_iter().find(|p| vfs.exists(p)).and_then(|path| {
            let read = vfs.read_prefix(&path, overrides::MAX_BYTES + 1).map_err(|e| e.to_string());
            match read.and_then(|b| String::from_utf8(b).map_err(|e| e.to_string())).and_then(|t| overrides::parse(&t)) {
                Ok(h) => {
                    self.hand_read += 1;
                    info!("baked reverb: {path}: {} hand-written regions{}", h.regions.len(), if h.replace { ", in place of the bake" } else { "" });
                    Some(Arc::new((path, h)))
                }
                Err(e) => {
                    self.hand_refused += 1;
                    warn!("baked reverb: {path}: not read ({e}); the bake plays");
                    None
                }
            }
        });
        self.hand_files.insert(place, got.clone());
        got
    }

    /// `place`'s file as it plays, made the first time it is asked for ([`resolve`]).
    fn hand_place(&mut self, place: Place, file: &(String, Hand), authored: Option<Preset>, bake_at: impl Fn([f32; 3]) -> Option<Option<Preset>>) -> Arc<HandPlace> {
        if let Some(h) = self.hands.get(&place) {
            return h.clone();
        }
        let (h, warnings) = resolve(&file.0, &file.1, authored, bake_at);
        for w in warnings {
            warn!("baked reverb: {w}");
        }
        let h = Arc::new(h);
        self.hands.insert(place, h.clone());
        self.places_stale = true;
        h
    }

    /// Start what `cell` needs: with a file that replaces the bake, nothing; else nothing
    /// while its collision is not loaded; else the cache, else a bake on a thread.
    fn want(&mut self, cell: u32, d: &PlayWorld, phys: Option<&PhysState>, cache: Option<&BakedReverbCache>, replace: bool) {
        if self.slots.contains_key(&cell) {
            return;
        }
        if replace {
            info!("baked reverb: interior {cell:08X}: not baked (its hand-written file replaces the bake)");
            self.slots.insert(cell, Slot::Ready(Arc::new(BakedCell { cell, ..BakedCell::default() })));
            return;
        }
        let Some(phys) = phys.filter(|p| p.cells.contains_key(&PhysCell::Interior(cell))) else { return };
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
fn in_room(b: &mut BakedReverb, baked: &BakedCell, hand: Option<&HandPlace>, eye: [f32; 3], authored: Option<Preset>) -> (Where, Option<Preset>, Option<String>) {
    let found = room_at(baked, hand, eye);
    let at = Where::Room(baked.cell, found.map(|f| f.0));
    if b.at == Some(at) && b.active {
        return (at, b.to, None);
    }
    let target = found.map_or(authored, |f| f.1);
    let line = match found {
        Some((Pick::Hand(i), plays)) => {
            let h = hand.expect("a hand-written region has its file");
            b.hand_heard.insert((Place::Cell(baked.cell), i));
            format!("baked reverb: interior {:08X}: hand-written region {} ({}): {}", baked.cell, h.hand.regions[i].name, h.path, describe(plays))
        }
        Some((Pick::Baked(i), _)) => {
            let r = &baked.regions[i];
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

/// The interior's or the square's hand-written file, when the game's files hold one.
fn hand_file(b: &mut BakedReverb, d: &PlayWorld, vfs: Option<&fnv_vfs::Vfs>, place: Place) -> Option<Arc<(String, Hand)>> {
    if let Some(h) = b.hand_files.get(&place) {
        return h.clone();
    }
    let vfs = vfs?;
    let plugin = |form_id: u32| d.lo.plugins.get((form_id >> 24) as usize).map(|p| p.name.clone());
    let paths = match place {
        Place::Cell(c) => overrides::interior_paths(&plugin(c)?, d.index.cells.get(&c).and_then(|x| x.edid.as_deref()), c),
        Place::Square((w, x, y)) => overrides::exterior_paths(&plugin(w)?, d.index.worldspaces.get(&w).and_then(|x| x.edid.as_deref()), w, (x, y)),
    };
    b.read_hand(place, paths, vfs)
}

/// The listener in a square: where, the environment, whether it moves with the listener,
/// and a line to log when it is new; `None` when nothing is known there.
fn out_here(b: &mut BakedReverb, s: Square, g: &ProbeGrid, hand: Option<&HandPlace>, eye: [f32; 3], authored: Option<Preset>) -> Option<(Where, Option<Preset>, bool, Option<String>)> {
    let fresh = |b: &BakedReverb, at: Where| !b.active || b.at != Some(at);
    let (w, x, y) = s;
    match square_at(g, hand, eye) {
        OutAt::Hand(i, plays) => {
            let at = Where::SquareHand(s, i);
            let line = fresh(b, at).then(|| {
                let h = hand.expect("a hand-written region has its file");
                b.squares_heard.insert(s);
                b.hand_heard.insert((Place::Square(s), i));
                format!("baked reverb: square ({x},{y}) of {w:08X}: hand-written region {} ({}): {}", h.hand.regions[i].name, h.path, describe(plays))
            });
            Some((at, plays, false, line))
        }
        OutAt::Probes(_) => {
            let at = Where::Square(s);
            let (target, line) = in_square(b, s, g, eye, authored, fresh(b, at));
            Some((at, target, true, line))
        }
        OutAt::Nothing => {
            hand?;
            let at = Where::Square(s);
            let line = fresh(b, at).then(|| format!("baked reverb: square ({x},{y}) of {w:08X}: outside its hand-written regions: {}", authored.map_or("no reverb", |p| p.name)));
            Some((at, authored, false, line))
        }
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
    data: Option<Res<nvf_assets::GameData>>,
    sfx: Option<ResMut<Sfx>>,
) {
    let (Some(mut sfx), Some(player)) = (sfx, player) else { return };
    b.poll();
    let on = settings.baked_reverb && settings.reverb;
    let eye = player.eye();
    let authored = room.preset.copied();
    let vfs = data.as_deref().map(|g| &*g.vfs);
    // Where the listener is, the environment there, whether it moves with the listener,
    // and a line to log when it is new; and what the sounds' places are made from.
    type Here = (Where, Option<Preset>, bool, Option<String>);
    let mut inside: Option<(Arc<BakedCell>, Option<Arc<HandPlace>>)> = None;
    let mut square: Option<Square> = None;
    let here: Option<Here> = if !on {
        None
    } else if let Some(c) = loc.interior {
        let file = hand_file(&mut b, &d, vfs, Place::Cell(c));
        let replace = file.as_ref().is_some_and(|f| f.1.replace);
        b.want(c, &d, phys.as_deref(), cache.as_deref(), replace);
        let baked = b.slots.get(&c).and_then(Slot::ready);
        baked.and_then(|baked| {
            let hand = file.map(|f| b.hand_place(Place::Cell(c), &f, authored, |p| room_at(&baked, None, p).map(|r| r.1)));
            if baked.regions.is_empty() && hand.is_none() {
                return None;
            }
            let (at, target, line) = in_room(&mut b, &baked, hand.as_deref(), eye, authored);
            inside = Some((baked, hand));
            Some((at, target, false, line))
        })
    } else {
        let (x, y) = fnv_world::cell_of(eye[0], eye[1]);
        let s = (loc.world, x, y);
        square = Some(s);
        let file = hand_file(&mut b, &d, vfs, Place::Square(s));
        let replace = file.as_ref().is_some_and(|f| f.1.replace);
        if let Some(phys) = phys.as_deref().filter(|_| !replace) {
            b.want_square(s, phys, cache.as_deref());
        }
        if replace {
            // No probes: the file's regions play, the authored environment elsewhere.
            b.squares.entry(s).or_insert_with(|| Slot::Ready(Arc::new(ProbeGrid { world: s.0, grid: (x, y), probes: Vec::new() })));
        }
        let grid = b.squares.get(&s).and_then(Slot::ready);
        grid.and_then(|g| {
            let hand = file.map(|f| {
                b.hand_place(Place::Square(s), &f, authored, |p| match square_at(&g, None, p) {
                    OutAt::Probes(Some(Outdoor::Dry)) => Some(None),
                    OutAt::Probes(Some(Outdoor::Reverb(params))) => Some(Some(preset_of(&params))),
                    _ => None,
                })
            });
            out_here(&mut b, s, &g, hand.as_deref(), eye, authored)
        })
    };
    let Some((at, target, moving, line)) = here else {
        if b.active {
            b.active = false;
            b.at = None;
            b.now = None;
            sfx.room_reverb = authored;
            sfx.sound_places = None;
        }
        return;
    };
    let moved = !b.active || b.at != Some(at);
    if moved {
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
    if moved || b.places_stale {
        b.places_stale = false;
        // Outdoors, the 3 × 3 squares about the listener that are known.
        let squares = square.map_or_else(Vec::new, |(w, x, y)| {
            (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (w, x + dx, y + dy)))
                .filter_map(|s| {
                    let hand = b.hands.get(&Place::Square(s)).cloned();
                    let grid = b.squares.get(&s).and_then(Slot::ready)?;
                    Some((s, grid, hand))
                })
                .collect()
        });
        sfx.sound_places = Some(Arc::new(SoundPlaces { listener: at, inside, squares }));
    }
}

fn report(mut exit: MessageReader<AppExit>, b: Res<BakedReverb>, settings: Res<SfxSettings>, sfx: Option<Res<Sfx>>) {
    let nothing = b.baked == 0 && b.from_cache == 0 && b.squares_baked == 0 && b.squares_from_cache == 0 && b.hand_read == 0 && b.hand_refused == 0;
    if exit.read().last().is_none() || nothing {
        return;
    }
    let mean = |ms: u128, n: u32| if n > 0 { ms / n as u128 } else { 0 };
    info!(
        "baked reverb summary: {}, {} interiors baked (mean {} ms), {} read from the cache, {} without regions, {} changes of room, {} rooms heard ({} grown), {} squares baked (mean {} ms, world copies {} ms in all), {} squares read from the cache, {} squares heard ({} with reverb), {} changes between dry and reverb, {} cache writes failed, {} hand-written files read ({} refused), {} hand-written regions heard, {} sounds through their own place's environment, {} far sounds rung wetter",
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
        b.write_errors,
        b.hand_read,
        b.hand_refused,
        b.hand_heard.len(),
        sfx.as_ref().map_or(0, |s| s.own_place),
        sfx.as_ref().map_or(0, |s| s.reverb_lifted)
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

    /// A baked cell of two rooms side by side: x 0..400 and 400..800, a marker each.
    fn two_rooms() -> BakedCell {
        use fnv_acoustics::cache::BakedRegion;
        let room = |id: u32, x0: f32, decay: f32| BakedRegion {
            id,
            marker: true,
            boxes: vec![fnv_acoustics::rooms::RoomBox { id, center: [x0 + 200.0, 200.0, 150.0], rot: fnv_world::transform::IDENTITY, half: [200.0, 200.0, 150.0] }],
            params: Params { decay_time: decay, ..params_of(preset(Some("Medium Room")).unwrap()) },
            volume_m3: 100.0,
        };
        BakedCell { cell: 0x10, regions: vec![room(1, 0.0, 0.8), room(2, 400.0, 2.5)], openings: Vec::new() }
    }

    fn file(text: &str) -> fnv_acoustics::overrides::Hand {
        fnv_acoustics::overrides::parse(text).unwrap()
    }

    #[test]
    fn a_hand_written_region_starts_from_a_preset_the_bake_or_generic() {
        let baked = two_rooms();
        let h = file(
            r#"
            [[region]]
            name = "closet"
            boxes = [{ min = [700, 0, 0], max = [800, 100, 300] }]
            decay_time = 0.3

            [[region]]
            name = "hall"
            boxes = [{ min = [0, 0, 0], max = [100, 100, 300] }]
            preset = "hallway"

            [[region]]
            name = "quiet"
            boxes = [{ min = [0, 300, 0], max = [100, 400, 300] }]
            preset = "None"

            [[region]]
            name = "typo"
            boxes = [{ min = [0, 0, 0], max = [10, 10, 10] }]
            preset = "Halway"

            [[region]]
            name = "dry but set"
            boxes = [{ min = [200, 300, 0], max = [300, 400, 300] }]
            preset = "None"
            reverb = -3000
            "#,
        );
        let authored = Some(*preset(Some("Cave")).unwrap());
        let (place, warnings) = resolve("acoustics\\Base.esm\\Test.toml", &h, authored, |p| room_at(&baked, None, p).map(|r| r.1));
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("\"Halway\""));
        assert_eq!(place.hand.regions.len(), 4);
        // The bake's room 2 at the closet's middle, its decay written over.
        let closet = place.plays[0].unwrap();
        assert_eq!((closet.name, closet.decay_time, closet.reflections), (HAND, 0.3, preset(Some("Medium Room")).unwrap().reflections));
        // A stock environment as it is, by any case of its name.
        assert_eq!(place.plays[1], Some(*preset(Some("Hallway")).unwrap()));
        assert_eq!(place.plays[2], None);
        let set = place.plays[3].unwrap();
        assert_eq!((set.reverb, set.decay_time), (-3000, preset(Some("Generic")).unwrap().decay_time));
        // With `replace`, a region with no preset starts from the authored environment.
        let (place, _) = resolve("x", &Hand { replace: true, ..h.clone() }, authored, |_| panic!("the bake is not asked"));
        assert_eq!(place.plays[0].map(|p| p.decay_time), Some(0.3));
        assert_eq!(place.plays[0].map(|p| p.reflections), authored.map(|p| p.reflections));
    }

    #[test]
    fn a_file_wins_over_the_bake_and_replace_leaves_it_out() {
        let baked = two_rooms();
        let h = file("[[region]]\nboxes = [{ min = [700, 0, 0], max = [800, 100, 300] }]\npreset = \"Bathroom\"\n");
        let (place, _) = resolve("x", &h, None, |p| room_at(&baked, None, p).map(|r| r.1));
        assert_eq!(room_at(&baked, Some(&place), [750.0, 50.0, 10.0]).map(|r| r.0), Some(Pick::Hand(0)));
        assert_eq!(room_at(&baked, Some(&place), [500.0, 300.0, 10.0]).map(|r| r.0), Some(Pick::Baked(1)));
        assert_eq!(room_at(&baked, Some(&place), [100.0, 100.0, 10.0]).map(|r| r.0), Some(Pick::Baked(0)));
        let (only, _) = resolve("x", &Hand { replace: true, ..h }, None, |_| None);
        assert_eq!(room_at(&baked, Some(&only), [750.0, 50.0, 10.0]).map(|r| r.0), Some(Pick::Hand(0)));
        assert_eq!(room_at(&baked, Some(&only), [100.0, 100.0, 10.0]), None);
    }

    #[test]
    fn a_sound_rings_with_its_own_room_and_the_listener_s_otherwise() {
        let baked = Arc::new(two_rooms());
        let places = SoundPlaces { listener: Where::Room(0x10, Some(Pick::Baked(0))), inside: Some((baked.clone(), None)), squares: Vec::new() };
        // In the listener's room, and outside every room: the listener's.
        assert_eq!(places.at([100.0, 100.0, 50.0]), None);
        assert_eq!(places.at([5000.0, 100.0, 50.0]), None);
        // In the next room: that room's.
        assert_eq!(places.at([600.0, 100.0, 50.0]).flatten().map(|p| p.decay_time), Some(2.5));
        // Outdoors: a sound where the probes ring takes their blend; on open ground the
        // listener's.
        let mut g = ProbeGrid { world: 0x3C, grid: (0, 0), probes: vec![Bytes([254, 0, 0, 0]); GRID * GRID] };
        for j in 0..GRID {
            g.probes[j * GRID + 3] = Bytes([76, 44, 12, 254]);
            g.probes[j * GRID + 4] = Bytes([76, 44, 12, 254]);
        }
        let s = (0x3C, 0, 0);
        let out = SoundPlaces { listener: Where::Square(s), inside: None, squares: vec![(s, Arc::new(g), None)] };
        assert!(out.at([4.0 * 256.0, 2000.0, 0.0]).flatten().is_some());
        assert_eq!(out.at([100.0, 100.0, 0.0]), None);
        // In a square nothing is known of: the listener's.
        assert_eq!(out.at([-100.0, 100.0, 0.0]), None);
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
