//! Regions of an interior's air, each with its reverb, and the openings between them
//! [design: docs/design/baked-room-reverb.md, "Interiors" steps 3 to 5].
//!
//! - **Room markers first** (stage 2). Each point goes to the smallest room box that holds
//!   it (grown by half a spacing, as a point next to a wall stands up to half a spacing
//!   inside the box's face); a room holding at least [`MIN_POINTS`] is a region.
//! - **Grown regions** (stage 3) over the rest of the air: every cell without markers, and
//!   what markers leave out. A point's *clearance* ([`clearance`]) is how many horizontal
//!   steps it is from a wall (1 beside one). The air is split as water fills basins:
//!   points from the most open down, each joining the basins next to it; two basins
//!   meeting where the air narrows ([`narrows`]) stay apart. Clearance is horizontal so
//!   that a low ceiling does not make every room look narrow. A basin much longer than it
//!   is wide is cut in lengths ([`REACH_STEPS`]: a tunnel is not one space); basins
//!   opening wide onto each other join again ([`wide_open`]: a room and its arch). A
//!   piece under [`MIN_GROWN`] points is merged into the neighbour it shares the most open
//!   steps with; one with no neighbour is a region of its own from [`MIN_POINTS`], else
//!   no region. A grown region is kept as boxes made from its points' cubes ([`cuboids`]).
//! - **Surface**: a region's points' cube sides with no open step to another point of the
//!   same region: its walls, and its openings into other regions (sound leaving through
//!   them is lost to it, as through an open window).
//! - **Openings**: the open steps between two regions, as the opening's centre and area.
//!   Points in no region keep the cell's authored environment at run time.

use crate::estimate::{estimate_of, Estimate};
use crate::grid::{Air, Place};
use crate::params::Params;
use crate::rooms::RoomBox;
use fnv_world::transform::IDENTITY;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// The fewest points a region needs [design: 8 points are a 128-unit cube, about 6 m³].
pub const MIN_POINTS: usize = 8;
/// A grown piece smaller than this joins a neighbour [design: 64 points, a 256-unit cube,
/// about 50 m³: a closet or an alcove sounds like the room it opens on].
pub const MIN_GROWN: usize = 64;
/// Basins meeting where the clearance is this or less stay apart [design: 1 step, a gap
/// of one or two points, about 128 units: a doorway].
pub const DOOR_CLEARANCE: u32 = 1;
/// A grown chunk reaches at most this many steps of air from its centre, or [`ELONGATED`]
/// times the square root of its basin's footprint (its columns of points) where that is
/// more [design: 16 steps, 1024 units, about 15 m]: a long tunnel is cut in lengths, each
/// a space of its own; a room or hall about as wide as it is long is not, whatever stands
/// in it.
pub const REACH_STEPS: u32 = 16;
/// See [`REACH_STEPS`] [design: a square's middle is 0.5 to 1 side from its edge by
/// steps of air; 1.5 leaves room for a room's odd corners].
pub const ELONGATED: f32 = 1.5;
/// Steps of air past its nearest centre within which a point may go to a centre nearer in
/// a straight line ([`chunk`]) [design].
pub const CHUNK_SLACK: u32 = 3;
/// How wide an opening makes two neighbours one space ([`wide_open`]) [design].
pub const WIDE: f32 = 0.5;
/// The same for two lengths of one basin [design: a tunnel's lengths meet at 0.2 to 0.3,
/// a hall's chunks at several times 1].
pub const WIDE_SAME_BASIN: f32 = 1.0;

/// One region of the cell with its reverb.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Region {
    /// The room marker's FormID, or a grown region's number in the cell (from 1).
    pub id: u32,
    /// From a room marker (its one box), or grown (boxes from its points).
    pub marker: bool,
    pub boxes: Vec<RoomBox>,
    pub estimate: Estimate,
    pub params: Params,
}

/// Where two regions touch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Opening {
    /// The two regions, by their place in the list (`a < b`).
    pub a: u32,
    pub b: u32,
    /// The mean of the open steps' middles, game units, and their cross-section, m².
    pub center: [f32; 3],
    pub area_m2: f32,
}

/// How the air went into regions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Split {
    /// Points in a room marker's region, and in rooms too small to be one (those are grown).
    pub in_rooms: usize,
    pub in_small_rooms: usize,
    /// Rooms with no point of the air.
    pub empty_rooms: usize,
    /// Points in grown regions, and how many grown regions.
    pub grown: usize,
    pub grown_regions: usize,
    /// Cuts of long basins into chunks, joins of neighbours open wide onto each other,
    /// and pieces merged into a neighbour for being small.
    pub cut: usize,
    pub joined: usize,
    pub merged: usize,
    /// Points in no region: pieces too small with no neighbour to join.
    pub unplaced: usize,
}

/// What [`regions`] made.
#[derive(Debug, Clone, Default)]
pub struct Regions {
    pub regions: Vec<Region>,
    pub openings: Vec<Opening>,
    pub split: Split,
}

/// The regions of `air`: the rooms holding enough of it, in the order of `rooms`, then
/// the grown ones, biggest first; and the openings between them.
pub fn regions(air: &Air, rooms: &[RoomBox]) -> Regions {
    let grow = air.spacing / 2.0;
    let mut split = Split::default();
    let mut in_room: HashMap<Place, usize> = HashMap::new();
    for &p in air.points.keys() {
        let at = air.at(p);
        let best = rooms.iter().enumerate().filter(|(_, r)| r.contains(at, grow)).min_by(|a, b| a.1.volume().total_cmp(&b.1.volume()).then(a.0.cmp(&b.0)));
        if let Some((i, _)) = best {
            in_room.insert(p, i);
        }
    }
    let mut counts = vec![0usize; rooms.len()];
    for &i in in_room.values() {
        counts[i] += 1;
    }
    // Groups: the rooms' points, then the grown pieces'. `owner` gives a point's group;
    // `kinds` a group's room, `None` for a grown one.
    let mut kinds: Vec<Option<usize>> = Vec::new();
    let mut room_group = vec![None; rooms.len()];
    for (i, &n) in counts.iter().enumerate() {
        if n == 0 {
            split.empty_rooms += 1;
        } else if n < MIN_POINTS {
            split.in_small_rooms += n;
        } else {
            split.in_rooms += n;
            room_group[i] = Some(kinds.len());
            kinds.push(Some(i));
        }
    }
    let mut owner: HashMap<Place, usize> = HashMap::new();
    for (&p, &i) in &in_room {
        if let Some(g) = room_group[i] {
            owner.insert(p, g);
        }
    }
    let pool: Vec<Place> = air.points.keys().filter(|p| !owner.contains_key(*p)).copied().collect();
    let grown = grow_pieces(air, &pool);
    split.cut = grown.cut;
    split.joined = grown.joined;
    split.merged = grown.merged;
    split.unplaced = grown.unplaced;
    split.grown_regions = grown.pieces.len();
    for piece in &grown.pieces {
        for &p in piece {
            owner.insert(p, kinds.len());
        }
        split.grown += piece.len();
        kinds.push(None);
    }

    let mut points: Vec<Vec<Place>> = vec![Vec::new(); kinds.len()];
    for &p in air.points.keys() {
        if let Some(&g) = owner.get(&p) {
            points[g].push(p);
        }
    }
    let mut inner = vec![0usize; kinds.len()];
    let mut between: BTreeMap<(usize, usize), (usize, [f64; 3])> = BTreeMap::new();
    for [a, b] in &air.links {
        let (Some(&i), Some(&j)) = (owner.get(a), owner.get(b)) else { continue };
        if i == j {
            inner[i] += 1;
            continue;
        }
        let (pa, pb) = (air.at(*a), air.at(*b));
        let e = between.entry((i.min(j), i.max(j))).or_insert((0, [0.0; 3]));
        e.0 += 1;
        for k in 0..3 {
            e.1[k] += (pa[k] + pb[k]) as f64 / 2.0;
        }
    }
    let mut out = Vec::new();
    let mut index = vec![None; kinds.len()];
    let mut grown_id = 0u32;
    for (g, kind) in kinds.iter().enumerate() {
        let n = points[g].len();
        let faces = 6 * n - 2 * inner[g];
        let Some(estimate) = estimate_of(points[g].iter().map(|p| &air.points[p]), n, faces, air.spacing) else { continue };
        let params = Params::from_estimate(&estimate);
        index[g] = Some(out.len() as u32);
        let region = match kind {
            Some(i) => Region { id: rooms[*i].id, marker: true, boxes: vec![rooms[*i]], estimate, params },
            None => {
                grown_id += 1;
                let boxes = cuboids(&points[g]).into_iter().map(|(lo, hi)| cuboid_box(grown_id, lo, hi, air.spacing)).collect();
                Region { id: grown_id, marker: false, boxes, estimate, params }
            }
        };
        out.push(region);
    }
    let side = air.spacing / crate::UNITS_PER_METRE;
    let openings = between
        .into_iter()
        .filter_map(|((i, j), (n, sum))| {
            let (a, b) = (index[i]?, index[j]?);
            Some(Opening { a, b, center: sum.map(|s| (s / n as f64) as f32), area_m2: n as f32 * side * side })
        })
        .collect();
    Regions { regions: out, openings, split }
}

/// Whether two basins meeting at clearance `saddle` stay apart, the smaller one's middle
/// at `peak` [design]: at a doorway's width ([`DOOR_CLEARANCE`]) always; else when the way
/// between is at most half as wide as the smaller basin's middle and two steps narrower.
pub fn narrows(peak: u32, saddle: u32) -> bool {
    saddle <= DOOR_CLEARANCE || (peak >= saddle + 2 && saddle * 2 <= peak)
}

/// Each point's horizontal clearance over all of the air: 1 for a point with a wall on
/// some horizontal side, else one more than its least horizontal neighbour's.
pub fn clearance(air: &Air) -> HashMap<Place, u32> {
    let adj = adjacency(air);
    let level = |p: &Place, q: &Place| p[2] == q[2];
    let mut h: HashMap<Place, u32> = HashMap::new();
    let mut queue = VecDeque::new();
    for p in air.points.keys() {
        let open = adj.get(p).map_or(0, |n| n.iter().filter(|q| level(p, q)).count());
        if open < 4 {
            h.insert(*p, 1);
            queue.push_back(*p);
        }
    }
    while let Some(p) = queue.pop_front() {
        let next = h[&p] + 1;
        for q in adj.get(&p).into_iter().flatten().filter(|q| level(&p, q)) {
            if !h.contains_key(q) {
                h.insert(*q, next);
                queue.push_back(*q);
            }
        }
    }
    h
}

fn adjacency(air: &Air) -> HashMap<Place, Vec<Place>> {
    let mut adj: HashMap<Place, Vec<Place>> = HashMap::new();
    for [a, b] in &air.links {
        adj.entry(*a).or_default().push(*b);
        adj.entry(*b).or_default().push(*a);
    }
    adj
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

struct Pieces {
    pieces: Vec<Vec<Place>>,
    cut: usize,
    joined: usize,
    merged: usize,
    unplaced: usize,
}

/// Pieces of the pool and the open steps between them; merging moves one into another.
/// `basins`: the watershed basins each piece holds part of.
struct Graph {
    members: BTreeMap<usize, Vec<Place>>,
    links: HashMap<usize, BTreeMap<usize, usize>>,
    basins: HashMap<usize, BTreeSet<usize>>,
}

impl Graph {
    fn new(air: &Air, label: &HashMap<Place, usize>, basin_of: &HashMap<usize, usize>) -> Graph {
        let mut members: BTreeMap<usize, Vec<Place>> = BTreeMap::new();
        for (p, &l) in label {
            members.entry(l).or_default().push(*p);
        }
        for m in members.values_mut() {
            m.sort();
        }
        let mut links: HashMap<usize, BTreeMap<usize, usize>> = HashMap::new();
        for [a, b] in &air.links {
            let (Some(&i), Some(&j)) = (label.get(a), label.get(b)) else { continue };
            if i != j {
                *links.entry(i).or_default().entry(j).or_default() += 1;
                *links.entry(j).or_default().entry(i).or_default() += 1;
            }
        }
        let basins = members.keys().map(|&l| (l, BTreeSet::from([basin_of[&l]]))).collect();
        Graph { members, links, basins }
    }

    fn size(&self, r: usize) -> usize {
        self.members.get(&r).map_or(0, Vec::len)
    }

    fn merge(&mut self, from: usize, into: usize) {
        let moved = self.members.remove(&from).unwrap_or_default();
        self.members.entry(into).or_default().extend(moved);
        let b = self.basins.remove(&from).unwrap_or_default();
        self.basins.entry(into).or_default().extend(b);
        for (j, c) in self.links.remove(&from).unwrap_or_default() {
            if let Some(m) = self.links.get_mut(&j) {
                m.remove(&from);
            }
            if j != into {
                *self.links.entry(into).or_default().entry(j).or_default() += c;
                *self.links.entry(j).or_default().entry(into).or_default() += c;
            }
        }
    }
}

/// Whether two neighbours open onto each other as one space [design]: their open steps at
/// least [`WIDE`] times the smaller one's points to the power 2/3 (its cross-section, were
/// it a cube). A hall's chunks, or a room and a wide arch, join; a doorway or a tunnel's
/// cross-section does not.
pub fn wide_open(steps: usize, smaller: usize) -> bool {
    open_ratio(steps, smaller) >= WIDE
}

/// Open steps against the smaller piece's points to the power 2/3.
fn open_ratio(steps: usize, smaller: usize) -> f32 {
    steps as f32 / (smaller as f32).powf(2.0 / 3.0)
}

/// The pool's points split into pieces; each piece's points sorted, the biggest first.
/// 1. The watershed over clearance ([`narrows`]).
/// 2. Each basin cut into chunks no point of which is more steps of air from its chunk's
///    centre than the basin's reach ([`REACH_STEPS`]); the first centre the basin's most
///    open point, the next ones farthest-first: a long tunnel is not one space.
/// 3. Pieces that open wide onto each other join ([`wide_open`]), the widest for their
///    size first: a room and its arch. Lengths of one basin need twice as wide an opening
///    ([`WIDE_SAME_BASIN`]): a tunnel's stay apart, a hall's join again.
/// 4. Pieces under [`MIN_GROWN`] join the neighbour they share the most steps with.
fn grow_pieces(air: &Air, pool: &[Place]) -> Pieces {
    if pool.is_empty() {
        return Pieces { pieces: Vec::new(), cut: 0, joined: 0, merged: 0, unplaced: 0 };
    }
    let h = clearance(air);
    let adj = adjacency(air);
    let height = |p: &Place| h.get(p).copied().unwrap_or(1);
    let mut order = pool.to_vec();
    order.sort_by_key(|p| (Reverse(height(p)), *p));
    let mut basin: HashMap<Place, usize> = HashMap::new();
    let (mut parent, mut peak): (Vec<usize>, Vec<u32>) = (Vec::new(), Vec::new());
    for p in order {
        let hp = height(&p);
        let mut roots: Vec<usize> = Vec::new();
        for q in adj.get(&p).into_iter().flatten() {
            if let Some(&l) = basin.get(q) {
                let r = find(&mut parent, l);
                if !roots.contains(&r) {
                    roots.push(r);
                }
            }
        }
        roots.sort_by_key(|&r| (Reverse(peak[r]), r));
        let Some(&top) = roots.first() else {
            basin.insert(p, parent.len());
            parent.push(parent.len());
            peak.push(hp);
            continue;
        };
        for &r in &roots[1..] {
            if !narrows(peak[r], hp) {
                parent[r] = top;
            }
        }
        basin.insert(p, top);
    }
    let mut basins: BTreeMap<usize, Vec<Place>> = BTreeMap::new();
    for &p in pool {
        let r = find(&mut parent, basin[&p]);
        basins.entry(r).or_default().push(p);
    }

    // 2. Chunks.
    let mut label: HashMap<Place, usize> = HashMap::new();
    let mut basin_of: HashMap<usize, usize> = HashMap::new();
    let mut next = 0usize;
    let mut cut = 0;
    for (&b, pts) in &basins {
        let start = *pts.iter().max_by_key(|p| (height(p), Reverse(**p))).expect("a basin has points");
        let footprint = pts.iter().map(|p| [p[0], p[1]]).collect::<HashSet<_>>().len();
        let reach = REACH_STEPS.max((ELONGATED * (footprint as f32).sqrt()).ceil() as u32);
        let chunks = chunk(pts, &adj, start, reach);
        let n = chunks.values().collect::<BTreeSet<_>>().len();
        cut += n - 1;
        for (p, c) in chunks {
            label.insert(p, next + c);
            basin_of.insert(next + c, b);
        }
        next += pts.len();
    }
    let mut g = Graph::new(air, &label, &basin_of);

    // 3. Wide openings, the widest for its size first.
    let mut joined = 0;
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for (&a, m) in &g.links {
            for (&b, &c) in m {
                if a >= b {
                    continue;
                }
                let ratio = open_ratio(c, g.size(a).min(g.size(b)));
                let need = if g.basins[&a].is_disjoint(&g.basins[&b]) { WIDE } else { WIDE_SAME_BASIN };
                if ratio >= need && best.is_none_or(|x| ratio > x.0 || (ratio == x.0 && (a, b) < (x.1, x.2))) {
                    best = Some((ratio, a, b));
                }
            }
        }
        let Some((_, a, b)) = best else { break };
        let (from, into) = if (g.size(a), b) > (g.size(b), a) { (b, a) } else { (a, b) };
        g.merge(from, into);
        joined += 1;
    }

    // 4. Small pieces, smallest first.
    let mut small: BTreeSet<(usize, usize)> = g.members.iter().filter(|(_, m)| m.len() < MIN_GROWN).map(|(&r, m)| (m.len(), r)).collect();
    let mut merged = 0;
    while let Some((n, r)) = small.pop_first() {
        let best = g.links.get(&r).and_then(|m| m.iter().max_by_key(|(&j, &c)| (c, g.size(j), Reverse(j))).map(|(&j, _)| j));
        let Some(into) = best else { continue };
        let was = g.size(into);
        small.remove(&(was, into));
        g.merge(r, into);
        merged += 1;
        if was + n < MIN_GROWN {
            small.insert((was + n, into));
        }
    }
    let (mut unplaced, mut out) = (0, Vec::new());
    for (_, mut m) in g.members {
        if m.len() < MIN_POINTS {
            unplaced += m.len();
            continue;
        }
        m.sort();
        out.push(m);
    }
    out.sort_by_key(|m| (Reverse(m.len()), m[0]));
    Pieces { pieces: out, cut, joined, merged, unplaced }
}

/// `pts` (one basin) in chunks: centres from `start`, then farthest-first by steps of air
/// within the basin, until every point is within `reach` of one. Each point goes to the
/// centre nearest in a straight line among those within [`CHUNK_SLACK`] steps of air of
/// its nearest, so that lengths of a straight tunnel meet in a plane, not a staircase.
/// Chunk numbers from 0.
fn chunk(pts: &[Place], adj: &HashMap<Place, Vec<Place>>, start: Place, reach: u32) -> HashMap<Place, usize> {
    let inside: HashSet<Place> = pts.iter().copied().collect();
    let steps_from = |c: Place| {
        let mut d: HashMap<Place, u32> = HashMap::from([(c, 0)]);
        let mut queue = VecDeque::from([c]);
        while let Some(p) = queue.pop_front() {
            let next = d[&p] + 1;
            for q in adj.get(&p).into_iter().flatten().filter(|q| inside.contains(*q)) {
                if !d.contains_key(q) {
                    d.insert(*q, next);
                    queue.push_back(*q);
                }
            }
        }
        d
    };
    let mut centres: Vec<(Place, HashMap<Place, u32>)> = Vec::new();
    let mut nearest: HashMap<Place, u32> = HashMap::new();
    let mut centre = start;
    loop {
        let d = steps_from(centre);
        for (p, &n) in &d {
            let e = nearest.entry(*p).or_insert(u32::MAX);
            *e = (*e).min(n);
        }
        centres.push((centre, d));
        // The farthest point (unreached ones first: a basin is joined, so none are).
        let far = pts.iter().map(|p| (nearest.get(p).copied().unwrap_or(u32::MAX), Reverse(*p))).max();
        match far {
            Some((d, Reverse(p))) if d > reach => centre = p,
            _ => break,
        }
    }
    if centres.len() == 1 {
        return pts.iter().map(|p| (*p, 0)).collect();
    }
    let line = |a: Place, b: Place| (0..3).map(|k| ((a[k] - b[k]) as i64).pow(2)).sum::<i64>();
    pts.iter()
        .map(|p| {
            let least = nearest.get(p).copied().unwrap_or(u32::MAX);
            let c = (0..centres.len())
                .filter(|&c| centres[c].1.get(p).is_some_and(|&n| n <= least.saturating_add(CHUNK_SLACK)))
                .min_by_key(|&c| (line(*p, centres[c].0), c))
                .unwrap_or(0);
            (*p, c)
        })
        .collect()
}

/// `points` covered once by boxes of whole points, each as its lowest and highest place
/// (both in): a run along x, widened along y, then z, while every place is in and free.
pub fn cuboids(points: &[Place]) -> Vec<(Place, Place)> {
    let set: HashSet<Place> = points.iter().copied().collect();
    let mut used: HashSet<Place> = HashSet::new();
    let mut sorted = points.to_vec();
    sorted.sort_by_key(|p| [p[2], p[1], p[0]]);
    let mut out = Vec::new();
    for p in sorted {
        if used.contains(&p) {
            continue;
        }
        let free = |q: Place, used: &HashSet<Place>| set.contains(&q) && !used.contains(&q);
        let mut hi = p;
        while free([hi[0] + 1, p[1], p[2]], &used) {
            hi[0] += 1;
        }
        while (p[0]..=hi[0]).all(|x| free([x, hi[1] + 1, p[2]], &used)) {
            hi[1] += 1;
        }
        while (p[0]..=hi[0]).all(|x| (p[1]..=hi[1]).all(|y| free([x, y, hi[2] + 1], &used))) {
            hi[2] += 1;
        }
        for x in p[0]..=hi[0] {
            for y in p[1]..=hi[1] {
                for z in p[2]..=hi[2] {
                    used.insert([x, y, z]);
                }
            }
        }
        out.push((p, hi));
    }
    out
}

/// The box of the points' cubes from `lo` to `hi` (places), each cube a spacing wide.
fn cuboid_box(id: u32, lo: Place, hi: Place, spacing: f32) -> RoomBox {
    RoomBox {
        id,
        center: std::array::from_fn(|k| (lo[k] + hi[k]) as f32 * spacing / 2.0),
        rot: IDENTITY,
        half: std::array::from_fn(|k| (hi[k] - lo[k] + 1) as f32 * spacing / 2.0),
    }
}

/// The region `p` is in, by its place in `regions`: the smallest room marker's box holding
/// it (grown by `grow`); else a grown region with a box holding it; else one with a box
/// within `grow` of it. `shape` gives a region's kind (`true`: a marker) and its boxes.
pub fn region_at<R>(regions: &[R], shape: impl Fn(&R) -> (bool, &[RoomBox]), p: [f32; 3], grow: f32) -> Option<usize> {
    let marker = regions
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let (m, b) = shape(r);
            (m && b.iter().any(|x| x.contains(p, grow))).then(|| (i, b.iter().map(RoomBox::volume).fold(0.0, f32::max)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((i, _)) = marker {
        return Some(i);
    }
    [0.0, grow].into_iter().find_map(|g| {
        regions.iter().position(|r| {
            let (m, b) = shape(r);
            !m && b.iter().any(|x| x.contains(p, g))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{flood, FloodConfig};
    use crate::sound_filter;
    use crate::test_world::{room, world};

    fn box_of(id: u32, lo: [f32; 3], hi: [f32; 3]) -> RoomBox {
        RoomBox { id, center: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), rot: IDENTITY, half: std::array::from_fn(|k| (hi[k] - lo[k]) / 2.0) }
    }

    fn shape(r: &Region) -> (bool, &[RoomBox]) {
        (r.marker, &r.boxes)
    }

    fn points_in_boxes(r: &Region, spacing: f32) -> usize {
        r.boxes.iter().map(|b| (0..3).map(|k| (b.half[k] * 2.0 / spacing).round() as usize).product::<usize>()).sum()
    }

    /// A stone hall split by two markers into halves open to each other, a cloth closet
    /// apart, and a marker over no air.
    #[test]
    fn each_room_marker_gets_its_own_reverb() {
        let hall = room([0.0; 3], [2048.0, 1024.0, 512.0], 0);
        let closet = room([3000.0, 0.0, 0.0], [3256.0, 256.0, 256.0], 1);
        let mut w = world(vec![hall, closet]);
        let q = w.queries();
        let seeds = [[1000.0, 500.0, 200.0], [3128.0, 128.0, 128.0]];
        let air = flood(&q, &sound_filter(), &seeds, ([-500.0; 3], [4000.0; 3]), &FloodConfig { rays: 32, ..FloodConfig::default() });
        let rooms = [
            box_of(10, [0.0; 3], [1024.0, 1024.0, 512.0]),
            box_of(11, [1024.0, 0.0, 0.0], [2048.0, 1024.0, 512.0]),
            box_of(12, [3000.0, 0.0, 0.0], [3256.0, 256.0, 256.0]),
            box_of(13, [5000.0, 0.0, 0.0], [5100.0, 100.0, 100.0]),
        ];
        let Regions { regions, openings, split } = regions(&air, &rooms);
        assert_eq!(regions.iter().map(|r| (r.id, r.marker)).collect::<Vec<_>>(), vec![(10, true), (11, true), (12, true)]);
        assert_eq!((split.grown, split.empty_rooms, split.in_small_rooms, split.unplaced), (0, 1, 0, 0));
        assert_eq!(split.in_rooms, air.points.len());
        let (half_hall, closet) = (&regions[0], &regions[2]);
        // A half's surface counts the open side to the other half.
        let side = 7.0 * 15.0 * (64.0f32 / 70.0).powi(2);
        assert!(regions[0].estimate.surface_m2 > regions[1].estimate.surface_m2 - 1.0 && half_hall.estimate.surface_m2 > side);
        // The stone hall rings longer and louder than the cloth closet; the closet is dull.
        assert!(half_hall.params.decay_time > closet.params.decay_time);
        assert!(closet.params.room_hf < half_hall.params.room_hf);
        assert!(closet.params.reflections > half_hall.params.reflections, "walls closer: {:?} {:?}", closet.params, half_hall.params);
        // The halves' one opening: the plane between them, 7 × 15 steps.
        assert_eq!(openings.len(), 1);
        let o = openings[0];
        assert_eq!((o.a, o.b), (0, 1));
        assert!((o.center[0] - 1024.0).abs() < 40.0, "{o:?}");
        assert!((o.area_m2 - side).abs() < 1.0, "{o:?} {side}");
        // Where things are.
        let at = |p| region_at(&regions, shape, p, 0.0).map(|i| regions[i].id);
        assert_eq!(at([500.0, 500.0, 200.0]), Some(10));
        assert_eq!(at([1500.0, 500.0, 200.0]), Some(11));
        assert_eq!(at([3100.0, 100.0, 100.0]), Some(12));
        assert_eq!(at([2500.0, 500.0, 200.0]), None);
    }

    #[test]
    fn the_smaller_box_wins_where_two_overlap() {
        let mut w = world(vec![room([0.0; 3], [1024.0, 1024.0, 512.0], 0)]);
        let q = w.queries();
        let air = flood(&q, &sound_filter(), &[[500.0, 500.0, 200.0]], ([-500.0; 3], [2000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        let rooms = [box_of(1, [0.0; 3], [1024.0, 1024.0, 512.0]), box_of(2, [0.0; 3], [256.0, 256.0, 512.0])];
        let r = regions(&air, &rooms);
        assert_eq!(r.regions.len(), 2);
        // 4 × 4 columns of 7 points in the small box (64..256: grown by 32 it reaches 288).
        assert_eq!(r.regions[1].estimate.points, 4 * 4 * 7);
        assert_eq!(r.split.in_rooms, air.points.len());
        assert_eq!(region_at(&r.regions, shape, [100.0, 100.0, 200.0], 32.0), Some(1));
    }

    /// One plain room, no markers: one grown region, one box.
    #[test]
    fn a_room_without_markers_is_one_region() {
        let mut w = world(vec![room([0.0; 3], [1024.0, 768.0, 384.0], 0)]);
        let q = w.queries();
        let air = flood(&q, &sound_filter(), &[[500.0, 300.0, 200.0]], ([-500.0; 3], [2000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        let r = regions(&air, &[]);
        assert_eq!((r.regions.len(), r.openings.len()), (1, 0));
        let g = &r.regions[0];
        assert_eq!((g.id, g.marker, g.estimate.points), (1, false, air.points.len()));
        assert_eq!(g.boxes.len(), 1, "a box room is one box");
        assert_eq!(points_in_boxes(g, 64.0), air.points.len());
        assert_eq!(region_at(&r.regions, shape, [500.0, 300.0, 200.0], 0.0), Some(0));
        assert_eq!(region_at(&r.regions, shape, [5000.0, 300.0, 200.0], 32.0), None);
    }

    /// Two rooms, no markers, parted by a wall with a doorway 3 points wide: two grown
    /// regions and one opening, in the doorway.
    #[test]
    fn a_doorway_parts_two_rooms_without_markers() {
        let shell = room([0.0; 3], [2176.0, 1024.0, 512.0], 0);
        // The wall at x 1000..1112 (holding the places x = 1024 and 1088), the doorway
        // y 420..604 (places 448, 512, 576), up to z 288.
        let walls = [
            room([1000.0, 0.0, 0.0], [1112.0, 420.0, 512.0], 0),
            room([1000.0, 604.0, 0.0], [1112.0, 1024.0, 512.0], 0),
            room([1000.0, 420.0, 288.0], [1112.0, 604.0, 512.0], 0),
        ];
        let mut shapes = vec![shell];
        shapes.extend(walls);
        let mut w = world(shapes);
        let q = w.queries();
        let air = flood(&q, &sound_filter(), &[[500.0, 500.0, 200.0]], ([-500.0; 3], [3000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        assert!(air.points.keys().any(|p| p[0] * 64 > 1500), "the flood went through the doorway");
        let r = regions(&air, &[]);
        assert_eq!(r.split.grown_regions, 2, "{:?}", r.split);
        assert_eq!(r.split.grown + r.split.unplaced, air.points.len());
        assert_eq!(r.openings.len(), 1);
        let o = r.openings[0];
        assert!(o.center[0] > 950.0 && o.center[0] < 1160.0 && (o.center[1] - 512.0).abs() < 64.0 && o.center[2] < 288.0, "{o:?}");
        // The listener on each side is in its own region; each region's boxes hold its
        // points exactly.
        let at = |p| region_at(&r.regions, shape, p, 32.0);
        let (ia, ib) = (at([300.0, 300.0, 200.0]).unwrap(), at([1800.0, 700.0, 300.0]).unwrap());
        assert_ne!(ia, ib);
        for g in &r.regions {
            assert_eq!(points_in_boxes(g, 64.0), g.estimate.points);
        }
    }

    /// A tunnel 63 points long, 3 wide and 4 high is cut in lengths, each its own space,
    /// with tunnel-sized openings between; a hall 31 × 31 points is not cut.
    #[test]
    fn a_long_tunnel_is_cut_and_a_big_hall_is_not() {
        let mut w = world(vec![room([0.0; 3], [4096.0, 224.0, 288.0], 0)]);
        let air = flood(&w.queries(), &sound_filter(), &[[2000.0, 128.0, 128.0]], ([-500.0; 3], [5000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        assert_eq!(air.points.len(), 63 * 3 * 4);
        let r = regions(&air, &[]);
        assert!(r.regions.len() >= 2 && r.split.cut >= 2, "{:?}", r.split);
        assert_eq!(r.openings.len(), r.regions.len() - 1, "lengths in a row");
        // Each opening about the tunnel's cross-section (12 steps), ragged where the lengths
        // meet.
        let cross = 12.0 * (64.0f32 / 70.0).powi(2);
        assert!(r.openings.iter().all(|o| o.area_m2 >= cross - 0.1 && o.area_m2 <= 2.0 * cross), "{:?}", r.openings);
        let whole = crate::estimate::estimate(&air).unwrap();
        assert!(r.regions.iter().all(|g| g.estimate.t60[0] < whole.t60[0]), "a length rings shorter than the tunnel as one space");

        let mut w = world(vec![room([0.0; 3], [2048.0, 2048.0, 512.0], 0)]);
        let air = flood(&w.queries(), &sound_filter(), &[[1000.0, 1000.0, 200.0]], ([-500.0; 3], [3000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        let r = regions(&air, &[]);
        assert_eq!((r.regions.len(), r.split.cut), (1, 0), "{:?}", r.split);
        assert_eq!(r.regions[0].estimate.points, air.points.len());
    }

    #[test]
    fn wide_openings_join() {
        // A 10-point cube's face (100 steps) opens wide onto it; a 3 × 4 doorway does not.
        assert!(wide_open(100, 1000) && wide_open(60, 1000));
        assert!(!wide_open(12, 1000) && !wide_open(12, 250));
    }

    #[test]
    fn narrowing_rules() {
        // A doorway always parts; a tunnel half as wide as the smaller chamber's middle
        // parts; a slight waist does not.
        assert!(narrows(5, 1) && narrows(2, 1));
        assert!(narrows(6, 3) && narrows(4, 2));
        assert!(!narrows(5, 3) && !narrows(3, 2) && !narrows(2, 2));
    }

    #[test]
    fn cuboids_cover_points_once() {
        let mut pts: Vec<Place> = Vec::new();
        for x in 0..4 {
            for y in 0..3 {
                for z in 0..2 {
                    pts.push([x, y, z]);
                }
            }
        }
        pts.push([4, 0, 0]);
        let c = cuboids(&pts);
        let n: i32 = c.iter().map(|(lo, hi)| (0..3).map(|k| hi[k] - lo[k] + 1).product::<i32>()).sum();
        assert_eq!(n as usize, pts.len());
        assert!(c.len() <= 3, "{c:?}");
    }
}
