//! `fnvtool acoustics ...`: baked room reverb (docs/design/baked-room-reverb.md): an
//! interior's reachable air, what rays from each point meet, the reverb of the whole as
//! one space, and of each room its markers make a region (stage 2), from the physics world
//! (`fnv-acoustics`). JSON schemas:
//! docs/spec-notes/audio.md §14.9.

use crate::esm_cmd::open_load_order;
use crate::phys_cmd::{build, plugin_in_world, Meshes};
use crate::{AcousticsArgs, AcousticsCmd, WorldArgs};
use anyhow::{anyhow, bail, Context};
use fnv_acoustics::estimate::estimate;
use fnv_acoustics::bake::{bake_interior, Bake};
use fnv_acoustics::grid::FloodConfig;
use fnv_acoustics::outdoor::{self, bake_exterior, ProbeGrid};
use fnv_acoustics::params::{Outdoor, Params};
use fnv_acoustics::rooms;
use fnv_esm::decode::formid_str;
use fnv_esm::{LoadOrder, Schema};
use fnv_nav::NavRecords;
use fnv_phys::PhysParams;
use fnv_world::audio::{cell_audio, AudioForms};
use fnv_world::{Cell, WorldIndex};
use serde_json::{json, Value};
use std::time::Instant;


pub fn run(cmd: AcousticsCmd) -> anyhow::Result<Value> {
    match cmd {
        AcousticsCmd::Probe { w, a, cell, points } => {
            let mut meshes = a.meshes(&w)?;
            with_ctx(&w, |c| {
                let target = c.ix.cell_by_name(&cell).ok_or_else(|| anyhow!("no cell {cell}"))?;
                if !target.is_interior() {
                    bail!("{cell} is an exterior cell: use `acoustics outdoor --world <worldspace> --cell x,y`");
                }
                let (mut v, bake) = probe(c, target, meshes.as_mut(), &a.flood())?;
                let air = &bake.air;
                v["schema"] = json!("fnv.acoustics.probe/1");
                if points {
                    v["point_fields"] = json!(["x", "y", "z", "escape", "mean", "spread", "nearest", "early", "absorption_low", "absorption_high"]);
                    v["points"] = json!(air.points.iter().map(|(&p, m)| {
                        let [x, y, z] = air.at(p);
                        json!([x, y, z, r3(m.escape()), r1(m.mean), r1(m.spread), r1(m.nearest), r1(m.early), r3(m.absorption[0]), r3(m.absorption[1])])
                    }).collect::<Vec<_>>());
                }
                Ok(v)
            })
        }
        AcousticsCmd::Survey { w, a, only, limit } => {
            let mut meshes = a.meshes(&w)?;
            with_ctx(&w, |c| survey(c, meshes.as_mut(), &a.flood(), &only, limit))
        }
        AcousticsCmd::Outdoor { w, a, world, cell, probes } => {
            let mut meshes = a.meshes(&w)?;
            let at = square(&cell)?;
            with_ctx(&w, |c| {
                let ws = worldspace(c, &world)?;
                let (mut v, g) = outdoor(c, ws, at, meshes.as_mut())?.ok_or_else(|| anyhow!("{world} has no cell at {cell}"))?;
                v["schema"] = json!("fnv.acoustics.outdoor/1");
                if probes {
                    v["probe_fields"] = json!(["i", "j", "x", "y", "openness", "wall_distance", "walls", "cover", "plays"]);
                    v["probes"] = json!((0..outdoor::GRID * outdoor::GRID).map(|k| {
                        let (i, j) = (k % outdoor::GRID, k / outdoor::GRID);
                        let [x, y] = g.xy(i, j);
                        match g.at(i, j).probe() {
                            None => json!([i, j, x, y, null, null, null, null, "empty"]),
                            Some(p) => json!([i, j, x, y, r3(p.openness), r1(p.wall_distance), r3(p.walls), r3(p.cover), plays(&p)]),
                        }
                    }).collect::<Vec<_>>());
                }
                Ok(v)
            })
        }
        AcousticsCmd::OutdoorSurvey { w, a, world, from, to } => {
            let mut meshes = a.meshes(&w)?;
            let (a0, b0) = (square(&from)?, square(&to)?);
            with_ctx(&w, |c| {
                let ws = worldspace(c, &world)?;
                outdoor_survey(c, ws, (a0.0.min(b0.0), a0.1.min(b0.1)), (a0.0.max(b0.0), a0.1.max(b0.1)), meshes.as_mut())
            })
        }
    }
}

impl AcousticsArgs {
    fn flood(&self) -> FloodConfig {
        FloodConfig { spacing: self.spacing, rays: self.rays, reach: self.reach, most_points: self.most_points, most_escape: self.most_escape }
    }

    fn meshes(&self, w: &WorldArgs) -> anyhow::Result<Option<Meshes>> {
        if self.no_meshes {
            return Ok(None);
        }
        Meshes::open(&w.lo.data_dir, &w.schema, self.nif_schema.as_deref())
    }
}

/// "x,y" as a square.
fn square(s: &str) -> anyhow::Result<(i32, i32)> {
    let (x, y) = s.split_once(',').ok_or_else(|| anyhow!("a square is \"x,y\", not {s}"))?;
    Ok((x.trim().parse()?, y.trim().parse()?))
}

fn worldspace<'a>(c: &Ctx<'a>, name: &str) -> anyhow::Result<&'a fnv_world::index::Worldspace> {
    c.ix.worldspaces
        .values()
        .find(|w| w.edid.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(name)) || formid_str(w.form_id).eq_ignore_ascii_case(name))
        .ok_or_else(|| anyhow!("no worldspace {name}"))
}

/// What a probe plays, in short: "dry", or decay, reflections and reverb.
fn plays(p: &outdoor::Probe) -> Value {
    match Params::from_probe(p) {
        Outdoor::Dry => json!("dry"),
        Outdoor::Reverb(q) => json!({"decay": r3(q.decay_time), "reflections": q.reflections, "reflections_ms": r1(q.reflections_delay * 1000.0), "reverb": q.reverb}),
    }
}

/// Build the square's 3 x 3 world and bake its probes; `None` where the worldspace has no
/// cell.
fn outdoor(c: &Ctx, ws: &fnv_world::index::Worldspace, at: (i32, i32), meshes: Option<&mut Meshes>) -> anyhow::Result<Option<(Value, ProbeGrid)>> {
    let Some(cell) = ws.grid.get(&at).and_then(|id| c.ix.cells.get(id)) else { return Ok(None) };
    let t0 = Instant::now();
    let mut b = build(c.lo, c.schema, c.ix, cell, 1, &[], PhysParams::default(), meshes, &plugin_in_world(c.lo, c.schema));
    let built_ms = t0.elapsed().as_millis();
    let t1 = Instant::now();
    let g = bake_exterior(&mut b.world, ws.form_id, at);
    let bake_ms = t1.elapsed().as_millis();
    let probes: Vec<outdoor::Probe> = g.probes.iter().filter_map(|b| b.probe()).collect();
    let plays: Vec<Outdoor> = probes.iter().map(Params::from_probe).collect();
    let wet: Vec<&Params> = plays.iter().filter_map(|o| if let Outdoor::Reverb(p) = o { Some(p) } else { None }).collect();
    let v = json!({
        "world": {"formid": fid(ws.form_id), "edid": ws.edid},
        "cell": {"formid": fid(cell.form_id), "edid": cell.edid, "grid": [at.0, at.1]},
        "acoustic_space": acoustic_space(c, cell),
        "probes_total": g.probes.len(),
        "empty": g.probes.len() - probes.len(),
        "dry": plays.len() - wet.len(),
        "with_reverb": wet.len(),
        "measures": {
            "openness": quantiles(probes.iter().map(|p| p.openness).collect()),
            "walls": quantiles(probes.iter().map(|p| p.walls).collect()),
            "wall_distance": quantiles(probes.iter().filter(|p| p.walls > 0.0).map(|p| p.wall_distance).collect()),
            "cover": quantiles(probes.iter().map(|p| p.cover).collect()),
        },
        "reverb": {
            "decay": quantiles(wet.iter().map(|p| p.decay_time).collect()),
            "reflections": quantiles(wet.iter().map(|p| p.reflections as f32).collect()),
            "reflections_ms": quantiles(wet.iter().map(|p| p.reflections_delay * 1000.0).collect()),
            "reverb": quantiles(wet.iter().map(|p| p.reverb as f32).collect()),
        },
        "colliders": b.world.stats().colliders.values().sum::<usize>(),
        "timing_ms": {"build": built_ms, "bake": bake_ms},
    });
    Ok(Some((v, g)))
}

fn outdoor_survey(c: &Ctx, ws: &fnv_world::index::Worldspace, lo: (i32, i32), hi: (i32, i32), mut meshes: Option<&mut Meshes>) -> anyhow::Result<Value> {
    let t0 = Instant::now();
    let mut rows = Vec::new();
    let (mut probes, mut empty, mut dry, mut wet, mut bake_ms) = (0usize, 0usize, 0usize, 0usize, 0u128);
    for y in lo.1..=hi.1 {
        for x in lo.0..=hi.0 {
            let Some((v, _)) = outdoor(c, ws, (x, y), meshes.as_deref_mut())? else { continue };
            let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
            probes += n("probes_total");
            empty += n("empty");
            dry += n("dry");
            wet += n("with_reverb");
            bake_ms += v["timing_ms"]["bake"].as_u64().unwrap_or(0) as u128;
            rows.push(json!({
                "grid": [x, y],
                "edid": v["cell"]["edid"],
                "empty": v["empty"],
                "dry": v["dry"],
                "with_reverb": v["with_reverb"],
                "openness_p50": v["measures"]["openness"]["p50"],
                "decay_p50": v["reverb"]["decay"]["p50"],
                "reverb_p50": v["reverb"]["reverb"]["p50"],
                "ms": v["timing_ms"],
            }));
        }
    }
    let squares = rows.len();
    Ok(json!({
        "schema": "fnv.acoustics.outdoor-survey/1",
        "world": {"formid": fid(ws.form_id), "edid": ws.edid},
        "summary": {
            "squares": squares,
            "probes": probes,
            "empty": empty,
            "dry": dry,
            "with_reverb": wet,
            "bake_ms_mean": if squares > 0 { bake_ms / squares as u128 } else { 0 },
            "seconds": r1(t0.elapsed().as_secs_f32()),
        },
        "squares": rows,
    }))
}

/// What every cell's probe reads once.
struct Ctx<'a> {
    lo: &'a LoadOrder<'a>,
    schema: &'a Schema,
    ix: &'a WorldIndex,
    nav: NavRecords,
    audio: AudioForms,
}

fn with_ctx(w: &WorldArgs, f: impl FnOnce(&Ctx) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    let schema = Schema::load_dir(&w.schema).with_context(|| w.schema.display().to_string())?;
    let plugins = open_load_order(&w.lo)?;
    let lo = LoadOrder::new(&plugins)?;
    let ix = WorldIndex::build(&lo, &schema);
    let nav = NavRecords::read(&lo);
    let audio = AudioForms::build(&lo, &schema);
    let mut v = f(&Ctx { lo: &lo, schema: &schema, ix: &ix, nav, audio })?;
    v["load_order"] = json!(plugins.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
    Ok(v)
}

fn fid(v: u32) -> Value {
    json!(formid_str(v))
}

fn r1(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

fn r3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

/// The cell's acoustic space (XCAS) and the environment it names.
fn acoustic_space(c: &Ctx, cell: &Cell) -> Value {
    match cell_audio(c.lo, c.schema, cell.form_id).acoustic_space {
        None => Value::Null,
        Some(a) => {
            let s = c.audio.spaces.get(&a);
            json!({"formid": fid(a), "edid": s.and_then(|s| s.edid.clone()), "environment": s.and_then(|s| s.environment.clone())})
        }
    }
}

/// Quantiles 10, 50 and 90 of some values.
fn quantiles(mut v: Vec<f32>) -> Value {
    if v.is_empty() {
        return Value::Null;
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| r1(v[((v.len() - 1) as f32 * q).round() as usize]);
    json!({"p10": at(0.1), "p50": at(0.5), "p90": at(0.9)})
}

/// The lowest and highest corner over a region's boxes (each box's corners, turned).
fn region_bounds(r: &fnv_acoustics::region::Region) -> [[f32; 3]; 2] {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for b in &r.boxes {
        for corner in 0..8 {
            let l: [f32; 3] = std::array::from_fn(|k| if corner >> k & 1 == 0 { -b.half[k] } else { b.half[k] });
            for k in 0..3 {
                let v = b.center[k] + (0..3).map(|i| b.rot[k * 3 + i] * l[i]).sum::<f32>();
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
    }
    [lo, hi]
}

/// Build the cell's world, flood its air and split it into regions.
fn probe(c: &Ctx, cell: &Cell, meshes: Option<&mut Meshes>, cfg: &FloodConfig) -> anyhow::Result<(Value, Bake)> {
    let t0 = Instant::now();
    let mut b = build(c.lo, c.schema, c.ix, cell, 0, &[], PhysParams::default(), meshes, &plugin_in_world(c.lo, c.schema));
    let built_ms = t0.elapsed().as_millis();
    let seeds = rooms::seeds(c.lo, c.schema, cell, &c.nav);
    let markers = rooms::room_markers(c.lo, c.schema, cell);
    let t1 = Instant::now();
    let bake = bake_interior(&mut b.world, &seeds.points, &markers, cfg);
    let flood_ms = t1.elapsed().as_millis();
    let air = &bake.air;
    let ms: Vec<_> = air.points.values().collect();
    let v = json!({
        "cell": fid(cell.form_id),
        "edid": cell.edid,
        "name": cell.name,
        "acoustic_space": acoustic_space(c, cell),
        "room_markers": markers.len(),
        "seeds": {"navmesh_triangles": seeds.navmesh_triangles, "doors": seeds.doors},
        "config": cfg,
        "coverage": air.coverage,
        "boundary_faces": if air.points.is_empty() { 0 } else { air.boundary_faces() },
        "estimate": estimate(air),
        "measures": {
            "escape": quantiles(ms.iter().map(|m| m.escape()).collect()),
            "mean": quantiles(ms.iter().map(|m| m.mean).collect()),
            "nearest": quantiles(ms.iter().map(|m| m.nearest).collect()),
            "early": quantiles(ms.iter().map(|m| m.early).collect()),
        },
        "split": bake.split,
        "regions": bake.regions.iter().map(|r| json!({
            "id": if r.marker { fid(r.id) } else { json!(r.id) },
            "marker": r.marker,
            "boxes": r.boxes.len(),
            "bounds": region_bounds(r).map(|b| b.map(r1)),
            "points": r.estimate.points,
            "volume_m3": r1(r.estimate.volume_m3),
            "t60": r.estimate.t60.map(r3),
            "escape": r3(r.estimate.escape),
            "params": r.params,
        })).collect::<Vec<_>>(),
        "openings": bake.openings.iter().map(|o| json!({
            "a": o.a, "b": o.b, "center": o.center.map(r1), "area_m2": r1(o.area_m2),
        })).collect::<Vec<_>>(),
        "colliders": b.world.stats().colliders.values().sum::<usize>(),
        "timing_ms": {"build": built_ms, "flood": flood_ms},
    });
    Ok((v, bake))
}

/// Every interior cell (or those named), one line each, and the totals.
fn survey(c: &Ctx, mut meshes: Option<&mut Meshes>, cfg: &FloodConfig, only: &[String], limit: Option<usize>) -> anyhow::Result<Value> {
    let t0 = Instant::now();
    let mut cells: Vec<&Cell> = c.ix.cells.values().filter(|x| x.is_interior()).collect();
    if !only.is_empty() {
        cells.retain(|x| only.iter().any(|o| x.edid.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(o)) || formid_str(x.form_id).eq_ignore_ascii_case(o)));
    }
    cells.sort_by(|a, b| a.edid.cmp(&b.edid).then(a.form_id.cmp(&b.form_id)));
    if let Some(n) = limit {
        cells.truncate(n);
    }
    let mut rows = Vec::new();
    let (mut points, mut rays, mut no_air, mut full, mut with_markers) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut regions, mut with_regions, mut openings) = (0usize, 0usize, 0usize);
    let (mut marker_t60, mut grown_t60, mut grown_points, mut unplaced) = (Vec::new(), Vec::new(), 0usize, 0usize);
    let mut by_env: std::collections::BTreeMap<String, Vec<f32>> = Default::default();
    for cell in cells {
        let (v, bake) = probe(c, cell, meshes.as_deref_mut(), cfg)?;
        let air = &bake.air;
        regions += bake.regions.len();
        with_regions += !bake.regions.is_empty() as usize;
        openings += bake.openings.len();
        marker_t60.extend(bake.regions.iter().filter(|r| r.marker).map(|r| r.params.decay_time));
        grown_t60.extend(bake.regions.iter().filter(|r| !r.marker).map(|r| r.params.decay_time));
        grown_points += bake.split.grown;
        unplaced += bake.split.unplaced;
        points += air.coverage.reached;
        rays += air.coverage.measured * cfg.rays;
        no_air += air.points.is_empty() as usize;
        full += air.coverage.full as usize;
        with_markers += (v["room_markers"].as_u64().unwrap_or(0) > 0) as usize;
        let e = &v["estimate"];
        let env = v["acoustic_space"]["environment"].as_str().unwrap_or("(none)").to_string();
        if let Some(t) = e["t60"][0].as_f64() {
            by_env.entry(env.clone()).or_default().push(t as f32);
        }
        rows.push(json!({
            "cell": v["cell"],
            "edid": v["edid"],
            "environment": env,
            "room_markers": v["room_markers"],
            "regions": bake.regions.len(),
            "grown_regions": bake.split.grown_regions,
            "openings": bake.openings.len(),
            "seeds": v["seeds"],
            "reached": air.coverage.reached,
            "inside": air.coverage.inside,
            "full": air.coverage.full,
            "volume_m3": e["volume_m3"].as_f64().map(|x| x.round()),
            "t60": e["t60"],
            "hf_ratio": e["hf_ratio"],
            "escape": e["escape"],
            "ms": v["timing_ms"]["build"].as_u64().unwrap_or(0) + v["timing_ms"]["flood"].as_u64().unwrap_or(0),
        }));
    }
    let by_env: serde_json::Map<String, Value> = by_env
        .into_iter()
        .map(|(k, t)| {
            let n = t.len();
            (k, json!({"cells": n, "t60_low": quantiles(t)}))
        })
        .collect();
    Ok(json!({
        "schema": "fnv.acoustics.survey/1",
        "config": cfg,
        "summary": {
            "cells": rows.len(),
            "no_air": no_air,
            "full": full,
            "with_room_markers": with_markers,
            "with_regions": with_regions,
            "regions": regions,
            "marker_regions": marker_t60.len(),
            "grown_regions": grown_t60.len(),
            "openings": openings,
            "points_in_grown_regions": grown_points,
            "points_in_no_region": unplaced,
            "marker_region_decay": quantiles(marker_t60),
            "grown_region_decay": quantiles(grown_t60),
            "points": points,
            "rays": rays,
            "seconds": r1(t0.elapsed().as_secs_f32()),
        },
        "by_environment": by_env,
        "cells": rows,
    }))
}
