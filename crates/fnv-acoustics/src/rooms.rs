//! An interior's room markers, and where a player stands in it: what the baker starts from
//! (docs/design/baked-room-reverb.md, "Interiors" steps 1 and 3).
//!
//! Room markers are references of base `0x1F` whose `XPRM` holds the box's half extents
//! [observed: level-design.md §3.1 "Data"], read as the renderer's room culling reads them
//! (`engine/nvforever/src/rooms.rs`).

use fnv_esm::{LoadOrder, Schema};
use fnv_nav::NavRecords;
use fnv_world::fields::{num, winner, Fields};
use fnv_world::placed::placement;
use fnv_world::transform::ref_rotation;
use fnv_world::Cell;
use serde::Serialize;

/// Room markers' base form [observed: level-design.md §3.1].
pub const ROOM_MARKER: u32 = 0x1F;
/// Seeds stand this far above a navmesh triangle or a door's position, game units
/// [design: a spacing up, so the grid cube about a seed is above the floor].
pub const SEED_HEIGHT: f32 = 64.0;

/// A room box: the marker, its centre, rotation (row-major, game space, `v' = R v`) and
/// half extents. Game units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RoomBox {
    pub id: u32,
    pub center: [f32; 3],
    pub rot: [f32; 9],
    pub half: [f32; 3],
}

impl RoomBox {
    /// `p` in the box's own frame (`Rᵀ (p − centre)`).
    pub fn local(&self, p: [f32; 3]) -> [f32; 3] {
        let d = [p[0] - self.center[0], p[1] - self.center[1], p[2] - self.center[2]];
        std::array::from_fn(|i| (0..3).map(|r| self.rot[r * 3 + i] * d[r]).sum())
    }

    /// Whether `p` is inside, the box grown by `grow`.
    pub fn contains(&self, p: [f32; 3], grow: f32) -> bool {
        let l = self.local(p);
        (0..3).all(|k| l[k].abs() <= self.half[k] + grow)
    }

    pub fn volume(&self) -> f32 {
        8.0 * self.half[0] * self.half[1] * self.half[2]
    }
}

/// The room markers of a cell that are in the world (not deleted or initially disabled),
/// with a box.
pub fn room_markers(lo: &LoadOrder, schema: &Schema, cell: &Cell) -> Vec<RoomBox> {
    let mut out = Vec::new();
    for &r in &cell.refs {
        let Some(p) = placement(lo, schema, r) else { continue };
        if p.base.map(|b| b & 0x00FF_FFFF) != Some(ROOM_MARKER) || p.deleted() || p.initially_disabled() {
            continue;
        }
        let Some((pi, rec)) = winner(lo, r) else { continue };
        let Ok(f) = Fields::new(rec, pi, schema) else { continue };
        let Some(b) = f.get(b"XPRM").and_then(|v| v.get("bounds").cloned()) else { continue };
        let (Some(x), Some(y), Some(z)) = (num(&b, "x"), num(&b, "y"), num(&b, "z")) else { continue };
        let half = [x as f32, y as f32, z as f32].map(f32::abs);
        if half.iter().any(|h| *h <= 0.0) {
            continue;
        }
        out.push(RoomBox { id: r, center: p.position, rot: ref_rotation(p.rotation), half });
    }
    out.sort_by_key(|r| r.id);
    out
}

/// Where a player stands in a cell, lifted by [`SEED_HEIGHT`]: the centre of each triangle
/// of the cell's navmeshes, and each door (not deleted or initially disabled).
#[derive(Debug, Clone, Default)]
pub struct Seeds {
    pub points: Vec<[f32; 3]>,
    pub navmesh_triangles: usize,
    pub doors: usize,
}

pub fn seeds(lo: &LoadOrder, schema: &Schema, cell: &Cell, nav: &NavRecords) -> Seeds {
    let mut out = Seeds::default();
    for m in nav.navmeshes.values().filter(|m| m.cell == Some(cell.form_id) && !m.deleted() && !m.initially_disabled()) {
        for t in &m.triangles {
            let [Some(a), Some(b), Some(c)] = t.v.map(|i| m.vertices.get(i as usize).copied()) else { continue };
            out.points.push([(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0 + SEED_HEIGHT]);
            out.navmesh_triangles += 1;
        }
    }
    for &r in &cell.refs {
        let Some(pl) = placement(lo, schema, r) else { continue };
        if pl.deleted() || pl.initially_disabled() {
            continue;
        }
        if pl.base.and_then(|b| lo.winner(b)).is_some_and(|(_, rec)| &rec.header.sig == b"DOOR") {
            let [x, y, z] = pl.position;
            out.points.push([x, y, z + SEED_HEIGHT]);
            out.doors += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_box_holds_what_lies_along_its_turned_axes() {
        // A quarter turn about z: the box's x axis lies along the world's y.
        let rot = ref_rotation([0.0, 0.0, std::f32::consts::FRAC_PI_2]);
        let b = RoomBox { id: 1, center: [100.0, 0.0, 0.0], rot, half: [300.0, 50.0, 100.0] };
        assert!(b.contains([100.0, 250.0, 0.0], 0.0));
        assert!(!b.contains([350.0, 0.0, 0.0], 0.0));
        assert!(b.contains([100.0, 0.0, 120.0], 32.0) && !b.contains([100.0, 0.0, 120.0], 0.0));
        assert_eq!(b.volume(), 8.0 * 300.0 * 50.0 * 100.0);
    }
}
