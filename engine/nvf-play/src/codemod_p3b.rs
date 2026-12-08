//! Code Mods 0.3 Pillar 2 (`world-builder` / `world.build`) engine bridge (`nvf-play`).
//!
//! Manages Zero-ESP interior cells (`0xFE7F_B000..0xFE7F_C000`), `[E]` door portals
//! (`0xFE7F_C000..0xFE7F_D000`), runtime local navmesh bake regions
//! (`0xFE7F_D000..0xFE7F_E000`), and scoped layered terrain sculpting with
//! deterministic folding, safe exterior player return on mod unload/reload, and
//! zero vanilla impact when no `world.build` mod is active.

use bevy::prelude::*;
use fnv_codemod::modifiers::OwnerScope;
use fnv_codemod::owned_handles::HandleToken;
use fnv_codemod::phase3a::EventV03;
use fnv_codemod::phase3b::{
    DoorPortalSpec, InteriorCellSpec, NavmeshRegionSpec, Phase3bAction, Phase3bCommand,
    Phase3bHost, TerrainBrushKind, TerrainSculptSpec, CODEMOD_DOOR_PORTAL_FORM_BASE,
    CODEMOD_DOOR_PORTAL_FORM_END, CODEMOD_INTERIOR_CELL_FORM_BASE,
    CODEMOD_INTERIOR_CELL_FORM_END, CODEMOD_NAVMESH_REGION_FORM_BASE,
    CODEMOD_NAVMESH_REGION_FORM_END,
};
use fnv_codemod::ScopeEvent;
use fnv_sim::FormId;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Location, Travel};

/// Saved exterior position so exiting a Zero-ESP interior (or unloading the mod
/// while the player is inside) always returns the player to valid exterior ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExteriorReturnPoint {
    pub world: u32,
    pub feet: [f32; 3],
    pub heading_deg: f32,
}

/// Active Zero-ESP interior cell definition with its allocated synthetic FormID.
#[derive(Clone, Debug)]
pub struct InteriorCellRecord {
    pub owner: OwnerScope,
    pub token: HandleToken,
    pub form_id: u32,
    pub spec: InteriorCellSpec,
}

/// Active `[E]` door portal definition with its allocated synthetic FormID.
#[derive(Clone, Debug)]
pub struct DoorPortalRecord {
    pub owner: OwnerScope,
    pub token: HandleToken,
    pub form_id: u32,
    pub spec: DoorPortalSpec,
}

/// Active runtime navmesh region with its allocated synthetic NAVM FormID.
#[derive(Clone, Debug)]
pub struct NavmeshRegionRecord {
    pub owner: OwnerScope,
    pub token: HandleToken,
    pub form_id: u32,
    pub cell_form_id: Option<u32>,
    pub spec: NavmeshRegionSpec,
}

/// Active scoped terrain sculpt layer.
#[derive(Clone, Debug)]
pub struct TerrainSculptRecord {
    pub owner: OwnerScope,
    pub layer: String,
    pub spec: TerrainSculptSpec,
}

/// Queued navmesh patch operation consumed by `nvforever::codemod_world_builder`.
#[derive(Clone, Debug)]
pub enum NavmeshPatchOp {
    Upsert {
        form_id: u32,
        owner_mod: String,
        cell_form_id: Option<u32>,
        spec: NavmeshRegionSpec,
    },
    Remove {
        form_id: u32,
    },
}

/// Queued travel transition requested by `teleport-to-interior`, `exit-interior`,
/// `[E]` door portal activation, or safe player return on `OwnerRetired`.
#[derive(Clone, Debug)]
pub struct PendingWorldTravel {
    pub travel: Travel,
    pub portal_event: Option<EventV03>,
}

/// Result of targeting a Zero-ESP door portal in `activate::find_target`.
#[derive(Clone, Debug)]
pub struct TargetedPortal {
    pub form_id: u32,
    pub prompt_text: String,
    pub distance: f32,
}

#[derive(Default)]
struct Phase3bState {
    next_interior_offset: u32,
    next_portal_offset: u32,
    next_navmesh_offset: u32,

    interior_cells: BTreeMap<(String, String), InteriorCellRecord>,
    interior_by_form: BTreeMap<u32, (String, String)>,
    interior_by_token: BTreeMap<HandleToken, (String, String)>,

    door_portals: BTreeMap<(String, String), DoorPortalRecord>,
    portal_by_form: BTreeMap<u32, (String, String)>,
    portal_by_token: BTreeMap<HandleToken, (String, String)>,

    navmesh_regions: BTreeMap<(String, String), NavmeshRegionRecord>,
    navmesh_by_form: BTreeMap<u32, (String, String)>,
    navmesh_by_token: BTreeMap<HandleToken, (String, String)>,

    sculpt_layers: BTreeMap<(String, String), TerrainSculptRecord>,

    /// Last known exterior player location (updated continuously while outdoors).
    last_exterior: Option<ExteriorReturnPoint>,
    /// Return point saved when entering a Zero-ESP interior cell.
    saved_exterior_return: Option<ExteriorReturnPoint>,
    /// Currently occupied Zero-ESP interior cell, if any.
    active_interior: Option<(String, String)>,

    pending_travels: VecDeque<PendingWorldTravel>,
    pending_navmesh_ops: VecDeque<NavmeshPatchOp>,
    pending_events: VecDeque<EventV03>,
    finished_handles: Vec<(OwnerScope, HandleToken)>,

    visual_generation: u64,
    sculpt_generation: u64,
}

impl Phase3bState {
    fn alloc_interior_form_id(&mut self) -> Option<u32> {
        let span = CODEMOD_INTERIOR_CELL_FORM_END - CODEMOD_INTERIOR_CELL_FORM_BASE;
        for _ in 0..span {
            let id = CODEMOD_INTERIOR_CELL_FORM_BASE + (self.next_interior_offset % span);
            self.next_interior_offset = self.next_interior_offset.wrapping_add(1);
            if !self.interior_by_form.contains_key(&id) {
                return Some(id);
            }
        }
        None
    }

    fn alloc_portal_form_id(&mut self) -> Option<u32> {
        let span = CODEMOD_DOOR_PORTAL_FORM_END - CODEMOD_DOOR_PORTAL_FORM_BASE;
        for _ in 0..span {
            let id = CODEMOD_DOOR_PORTAL_FORM_BASE + (self.next_portal_offset % span);
            self.next_portal_offset = self.next_portal_offset.wrapping_add(1);
            if !self.portal_by_form.contains_key(&id) {
                return Some(id);
            }
        }
        None
    }

    fn alloc_navmesh_form_id(&mut self) -> Option<u32> {
        let span = CODEMOD_NAVMESH_REGION_FORM_END - CODEMOD_NAVMESH_REGION_FORM_BASE;
        for _ in 0..span {
            let id = CODEMOD_NAVMESH_REGION_FORM_BASE + (self.next_navmesh_offset % span);
            self.next_navmesh_offset = self.next_navmesh_offset.wrapping_add(1);
            if !self.navmesh_by_form.contains_key(&id) {
                return Some(id);
            }
        }
        None
    }

    fn enqueue_safe_exterior_return(&mut self) {
        let ret = self
            .saved_exterior_return
            .or(self.last_exterior)
            .unwrap_or(ExteriorReturnPoint {
                world: 0x000D_A726, // WastelandNV
                feet: [-94_750.0, -14_550.0, 2_120.0],
                heading_deg: 0.0,
            });
        self.active_interior = None;
        self.saved_exterior_return = None;
        self.pending_travels.push_back(PendingWorldTravel {
            travel: Travel {
                world: Some(ret.world),
                interior: None,
                feet: ret.feet,
                heading_deg: ret.heading_deg,
                pitch_deg: None,
            },
            portal_event: None,
        });
    }

    fn apply_command(&mut self, owner: &OwnerScope, command: &Phase3bCommand) {
        match command {
            Phase3bCommand::DefineInteriorCell { token, spec } => {
                let Some(form_id) = self.alloc_interior_form_id() else {
                    self.finished_handles.push((owner.clone(), *token));
                    return;
                };
                let key = (owner.mod_id.to_string(), spec.cell_key.clone());
                self.interior_cells.insert(
                    key.clone(),
                    InteriorCellRecord {
                        owner: owner.clone(),
                        token: *token,
                        form_id,
                        spec: spec.clone(),
                    },
                );
                self.interior_by_form.insert(form_id, key.clone());
                self.interior_by_token.insert(*token, key);
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
            Phase3bCommand::RegisterDoorPortal { token, spec } => {
                let Some(form_id) = self.alloc_portal_form_id() else {
                    self.finished_handles.push((owner.clone(), *token));
                    return;
                };
                let key = (owner.mod_id.to_string(), spec.portal_key.clone());
                self.door_portals.insert(
                    key.clone(),
                    DoorPortalRecord {
                        owner: owner.clone(),
                        token: *token,
                        form_id,
                        spec: spec.clone(),
                    },
                );
                self.portal_by_form.insert(form_id, key.clone());
                self.portal_by_token.insert(*token, key);
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
            Phase3bCommand::TeleportToInterior { cell_key, pos, yaw } => {
                let key = (owner.mod_id.to_string(), cell_key.clone());
                let Some(cell) = self.interior_cells.get(&key).cloned() else {
                    return;
                };
                if self.active_interior.is_none() {
                    self.saved_exterior_return = self.last_exterior;
                }
                self.active_interior = Some(key);
                let feet = pos.unwrap_or(cell.spec.default_spawn.pos);
                let heading_deg = yaw.unwrap_or(cell.spec.default_spawn.yaw);
                self.pending_travels.push_back(PendingWorldTravel {
                    travel: Travel {
                        world: None,
                        interior: Some(cell.form_id),
                        feet,
                        heading_deg,
                        pitch_deg: None,
                    },
                    portal_event: None,
                });
            }
            Phase3bCommand::ExitInterior => {
                if self
                    .active_interior
                    .as_ref()
                    .is_some_and(|(m, _)| m == owner.mod_id.as_ref())
                {
                    self.enqueue_safe_exterior_return();
                }
            }
            Phase3bCommand::BakeNavmeshRegion { token, spec } => {
                let Some(form_id) = self.alloc_navmesh_form_id() else {
                    self.finished_handles.push((owner.clone(), *token));
                    return;
                };
                let cell_form_id = spec.cell.as_ref().and_then(|c| {
                    self.interior_cells
                        .get(&(owner.mod_id.to_string(), c.clone()))
                        .map(|r| r.form_id)
                });
                let key = (owner.mod_id.to_string(), spec.region_key.clone());
                self.navmesh_regions.insert(
                    key.clone(),
                    NavmeshRegionRecord {
                        owner: owner.clone(),
                        token: *token,
                        form_id,
                        cell_form_id,
                        spec: spec.clone(),
                    },
                );
                self.navmesh_by_form.insert(form_id, key.clone());
                self.navmesh_by_token.insert(*token, key);
                self.pending_navmesh_ops.push_back(NavmeshPatchOp::Upsert {
                    form_id,
                    owner_mod: owner.mod_id.to_string(),
                    cell_form_id,
                    spec: spec.clone(),
                });
            }
            Phase3bCommand::ClearNavmeshRegion { token } => {
                self.remove_navmesh_by_token(*token);
            }
            Phase3bCommand::SetTerrainSculptLayer { layer, spec } => {
                let key = (owner.mod_id.to_string(), layer.as_str().to_owned());
                self.sculpt_layers.insert(
                    key,
                    TerrainSculptRecord {
                        owner: owner.clone(),
                        layer: layer.as_str().to_owned(),
                        spec: spec.clone(),
                    },
                );
                self.sculpt_generation = self.sculpt_generation.wrapping_add(1);
            }
            Phase3bCommand::ClearTerrainSculptLayer { layer } => {
                let key = (owner.mod_id.to_string(), layer.as_str().to_owned());
                if self.sculpt_layers.remove(&key).is_some() {
                    self.sculpt_generation = self.sculpt_generation.wrapping_add(1);
                }
            }
        }
    }

    fn remove_navmesh_by_token(&mut self, token: HandleToken) {
        if let Some(key) = self.navmesh_by_token.remove(&token) {
            if let Some(rec) = self.navmesh_regions.remove(&key) {
                self.navmesh_by_form.remove(&rec.form_id);
                self.pending_navmesh_ops.push_back(NavmeshPatchOp::Remove {
                    form_id: rec.form_id,
                });
            }
        }
    }

    fn remove_handle(&mut self, token: HandleToken) {
        if let Some(key) = self.interior_by_token.remove(&token) {
            if let Some(rec) = self.interior_cells.remove(&key) {
                self.interior_by_form.remove(&rec.form_id);
                if self.active_interior.as_ref() == Some(&key) {
                    self.enqueue_safe_exterior_return();
                }
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
        }
        if let Some(key) = self.portal_by_token.remove(&token) {
            if let Some(rec) = self.door_portals.remove(&key) {
                self.portal_by_form.remove(&rec.form_id);
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
        }
        self.remove_navmesh_by_token(token);
    }

    fn retire_owner(&mut self, owner: &OwnerScope) {
        let mod_id = owner.mod_id.as_ref();

        // If player is currently inside a Zero-ESP interior cell owned by this retiring mod,
        // immediately schedule a safe return to exterior ground!
        if self
            .active_interior
            .as_ref()
            .is_some_and(|(m, _)| m == mod_id)
        {
            self.enqueue_safe_exterior_return();
        }

        let cell_keys: Vec<_> = self
            .interior_cells
            .iter()
            .filter(|(_, r)| r.owner == *owner)
            .map(|(k, _)| k.clone())
            .collect();
        for k in cell_keys {
            if let Some(rec) = self.interior_cells.remove(&k) {
                self.interior_by_form.remove(&rec.form_id);
                self.interior_by_token.remove(&rec.token);
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
        }

        let portal_keys: Vec<_> = self
            .door_portals
            .iter()
            .filter(|(_, r)| r.owner == *owner)
            .map(|(k, _)| k.clone())
            .collect();
        for k in portal_keys {
            if let Some(rec) = self.door_portals.remove(&k) {
                self.portal_by_form.remove(&rec.form_id);
                self.portal_by_token.remove(&rec.token);
                self.visual_generation = self.visual_generation.wrapping_add(1);
            }
        }

        let nav_keys: Vec<_> = self
            .navmesh_regions
            .iter()
            .filter(|(_, r)| r.owner == *owner)
            .map(|(k, _)| k.clone())
            .collect();
        for k in nav_keys {
            if let Some(rec) = self.navmesh_regions.remove(&k) {
                self.navmesh_by_form.remove(&rec.form_id);
                self.navmesh_by_token.remove(&rec.token);
                self.pending_navmesh_ops.push_back(NavmeshPatchOp::Remove {
                    form_id: rec.form_id,
                });
            }
        }

        let sculpt_keys: Vec<_> = self
            .sculpt_layers
            .iter()
            .filter(|(_, r)| r.owner == *owner)
            .map(|(k, _)| k.clone())
            .collect();
        if !sculpt_keys.is_empty() {
            for k in sculpt_keys {
                self.sculpt_layers.remove(&k);
            }
            self.sculpt_generation = self.sculpt_generation.wrapping_add(1);
        }
    }
}

/// Thread-safe engine bridge for API 0.3 Pillar 2 (`world-builder`).
#[derive(Resource, Clone, Default)]
pub struct Phase3bBridge {
    state: Arc<Mutex<Phase3bState>>,
}

impl Phase3bBridge {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Phase3bState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Record the player's latest valid exterior coordinates so entering a Zero-ESP
    /// interior or retiring its mod always has a safe exterior return point.
    pub fn record_exterior_position(&self, world: u32, feet: [f32; 3], heading_deg: f32) {
        if feet.iter().all(|v| v.is_finite()) && heading_deg.is_finite() {
            self.lock().last_exterior = Some(ExteriorReturnPoint {
                world,
                feet,
                heading_deg,
            });
        }
    }

    /// Sync active interior tracking whenever a `Travel` moves the player.
    pub fn on_travel(&self, destination: Location) {
        let mut s = self.lock();
        match destination.interior {
            Some(id) => {
                s.active_interior = s.interior_by_form.get(&id).cloned();
            }
            None => {
                s.active_interior = None;
                s.saved_exterior_return = None;
            }
        }
    }

    /// Whether `form_id` is an active Zero-ESP interior cell (`0xFE7F_B000..0xFE7F_C000`).
    pub fn interior_cell_by_form(&self, form_id: u32) -> Option<InteriorCellRecord> {
        let s = self.lock();
        let key = s.interior_by_form.get(&form_id)?;
        s.interior_cells.get(key).cloned()
    }

    /// Snapshot all currently registered door portals for rendering.
    pub fn snapshot_portals(&self) -> (u64, Vec<DoorPortalRecord>) {
        let s = self.lock();
        (s.visual_generation, s.door_portals.values().cloned().collect())
    }

    /// Snapshot all currently registered interior cells.
    pub fn snapshot_interiors(&self) -> (u64, Vec<InteriorCellRecord>) {
        let s = self.lock();
        (s.visual_generation, s.interior_cells.values().cloned().collect())
    }

    /// Snapshot all currently registered runtime baked navmesh regions for DevTools gizmos.
    pub fn snapshot_navmesh_regions(&self) -> Vec<NavmeshRegionRecord> {
        self.lock().navmesh_regions.values().cloned().collect()
    }

    /// Snapshot all active terrain sculpt layers in deterministic ascending `(mod_id, layer)` order.
    pub fn snapshot_sculpt_layers(&self) -> (u64, Vec<TerrainSculptRecord>) {
        let s = self.lock();
        (s.sculpt_generation, s.sculpt_layers.values().cloned().collect())
    }

    /// Evaluate the folded terrain height at `(x, y)` starting from `base_z`.
    /// Empty-layer fast path returns `base_z` immediately.
    pub fn evaluate_terrain_sculpt(&self, x: f32, y: f32, base_z: f32) -> f32 {
        let s = self.lock();
        if s.sculpt_layers.is_empty() {
            return base_z;
        }
        fold_terrain_sculpt_layers(s.sculpt_layers.values(), x, y, base_z)
    }

    /// Whether any terrain sculpt layer is currently active.
    pub fn has_sculpt_layers(&self) -> bool {
        !self.lock().sculpt_layers.is_empty()
    }

    /// Find a targeted `[E]` door portal in the player's current space.
    pub fn find_targeted_portal(
        &self,
        current_interior: Option<u32>,
        eye: [f32; 3],
        look_dir: [f32; 3],
        feet: [f32; 3],
        picked_ref: Option<u32>,
        picked_bridge_ref: Option<u32>,
    ) -> Option<TargetedPortal> {
        let s = self.lock();
        if s.door_portals.is_empty() {
            return None;
        }
        let current_cell_key = current_interior.and_then(|id| s.interior_by_form.get(&id));
        let mut best: Option<TargetedPortal> = None;
        for portal in s.door_portals.values() {
            // Check source space matches current space.
            let space_matches = match (&portal.spec.src_cell, current_cell_key) {
                (None, None) => true,
                (Some(src), Some((m, k))) => m == portal.owner.mod_id.as_ref() && k == src,
                _ => false,
            };
            if !space_matches {
                continue;
            }
            // Match via explicit src_ref first (supporting both raw world FormID and Phase 2C bridge ref ID).
            if let Some(want_ref) = portal.spec.src_ref {
                if picked_ref == Some(want_ref) || picked_bridge_ref == Some(want_ref) {
                    return Some(TargetedPortal {
                        form_id: portal.form_id,
                        prompt_text: portal.spec.prompt_text.clone(),
                        distance: dist3(eye, portal.spec.src_pos),
                    });
                }
            }
            // Ray-sphere intersection or close proximity within src_radius.
            let to_portal = [
                portal.spec.src_pos[0] - eye[0],
                portal.spec.src_pos[1] - eye[1],
                portal.spec.src_pos[2] - eye[2],
            ];
            let dist = (to_portal[0] * to_portal[0]
                + to_portal[1] * to_portal[1]
                + to_portal[2] * to_portal[2])
                .sqrt();
            let max_reach = (portal.spec.src_radius * 2.5).max(160.0);
            if dist > max_reach {
                continue;
            }
            let feet_dist = dist3(feet, portal.spec.src_pos);
            let proj = to_portal[0] * look_dir[0]
                + to_portal[1] * look_dir[1]
                + to_portal[2] * look_dir[2];
            let ray_hit = if proj > 0.0 {
                let perp_sq = (dist * dist - proj * proj).max(0.0);
                perp_sq <= portal.spec.src_radius * portal.spec.src_radius
            } else {
                false
            };
            if (ray_hit || feet_dist <= portal.spec.src_radius)
                && best.as_ref().is_none_or(|b| dist < b.distance)
            {
                best = Some(TargetedPortal {
                    form_id: portal.form_id,
                    prompt_text: portal.spec.prompt_text.clone(),
                    distance: dist,
                });
            }
        }
        best
    }

    /// Activate a Zero-ESP door portal by its synthetic FormID (`0xFE7F_C000..0xFE7F_D000`).
    /// Returns the resulting [`Travel`] and `events-v03::portal-traversed` payload.
    pub fn activate_portal(
        &self,
        portal_form_id: u32,
        current_location: Location,
        player_feet: [f32; 3],
        player_heading_deg: f32,
    ) -> Option<(Travel, EventV03)> {
        let mut s = self.lock();
        let key = s.portal_by_form.get(&portal_form_id)?.clone();
        let portal = s.door_portals.get(&key)?.clone();

        let travel = match &portal.spec.dst_cell {
            Some(dst_cell_key) => {
                let dst_key = (portal.owner.mod_id.to_string(), dst_cell_key.clone());
                let dst_cell = s.interior_cells.get(&dst_key)?.clone();
                if current_location.interior.is_none() {
                    s.saved_exterior_return = Some(ExteriorReturnPoint {
                        world: current_location.world,
                        feet: player_feet,
                        heading_deg: player_heading_deg,
                    });
                }
                s.active_interior = Some(dst_key);
                Travel {
                    world: None,
                    interior: Some(dst_cell.form_id),
                    feet: portal.spec.dst_pos,
                    heading_deg: portal.spec.dst_yaw,
                    pitch_deg: None,
                }
            }
            None => {
                let world = s
                    .saved_exterior_return
                    .or(s.last_exterior)
                    .map(|r| r.world)
                    .unwrap_or(current_location.world);
                s.active_interior = None;
                s.saved_exterior_return = None;
                Travel {
                    world: Some(world),
                    interior: None,
                    feet: portal.spec.dst_pos,
                    heading_deg: portal.spec.dst_yaw,
                    pitch_deg: None,
                }
            }
        };

        let event = EventV03::PortalTraversed {
            target_mod_id: Some(portal.owner.mod_id.to_string()),
            portal_handle: portal.token.get(),
            actor: FormId::PLAYER_REF.0,
            dst_cell: portal.spec.dst_cell.clone(),
        };
        Some((travel, event))
    }

    /// Drain queued travel transitions (from `teleport-to-interior`, `exit-interior`, or `OwnerRetired`).
    pub fn drain_pending_travels(&self) -> Vec<PendingWorldTravel> {
        self.lock().pending_travels.drain(..).collect()
    }

    /// Whether any runtime navmesh patch operations are queued.
    pub fn has_pending_navmesh_ops(&self) -> bool {
        !self.lock().pending_navmesh_ops.is_empty()
    }

    /// Drain queued runtime navmesh patch operations.
    pub fn drain_navmesh_ops(&self) -> Vec<NavmeshPatchOp> {
        self.lock().pending_navmesh_ops.drain(..).collect()
    }

    /// Report that a `.glb` visual/shell asset failed to load for `token` so the
    /// failed portal or interior cell record is removed and its quota handle reclaimed.
    pub fn report_load_failed(&self, token: HandleToken) {
        let mut s = self.lock();
        if let Some(key) = s.portal_by_token.remove(&token) {
            if let Some(rec) = s.door_portals.remove(&key) {
                s.portal_by_form.remove(&rec.form_id);
                s.finished_handles.push((rec.owner, token));
                s.visual_generation = s.visual_generation.wrapping_add(1);
            }
        }
        if let Some(key) = s.interior_by_token.remove(&token) {
            if let Some(rec) = s.interior_cells.remove(&key) {
                s.interior_by_form.remove(&rec.form_id);
                if s.active_interior.as_ref() == Some(&key) {
                    s.enqueue_safe_exterior_return();
                }
                s.finished_handles.push((rec.owner, token));
                s.visual_generation = s.visual_generation.wrapping_add(1);
            }
        }
    }

    /// Queue a `portal-traversed` event for dispatch on the next codemod tick.
    pub fn push_event(&self, event: EventV03) {
        self.lock().pending_events.push_back(event);
    }

    /// Drain queued `events-v03` payloads.
    pub fn drain_events(&self) -> Vec<EventV03> {
        self.lock().pending_events.drain(..).collect()
    }
}

impl Phase3bHost for Phase3bBridge {
    fn apply_actions(&self, actions: &[Phase3bAction]) {
        let mut s = self.lock();
        for action in actions {
            match action {
                Phase3bAction::Command { owner, command } => s.apply_command(owner, command),
                Phase3bAction::Scope(ScopeEvent::OwnerRetired { owner, .. }) => {
                    s.retire_owner(owner);
                }
                Phase3bAction::Scope(ScopeEvent::HandlesReleased { released, .. }) => {
                    for (token, _) in released {
                        s.remove_handle(*token);
                    }
                }
                Phase3bAction::Scope(_) => {}
            }
        }
    }

    fn has_interior_cell(&self, mod_id: &str, cell_key: &str) -> bool {
        self.lock()
            .interior_cells
            .contains_key(&(mod_id.to_owned(), cell_key.to_owned()))
    }

    fn has_door_portal(&self, mod_id: &str, portal_key: &str) -> bool {
        self.lock()
            .door_portals
            .contains_key(&(mod_id.to_owned(), portal_key.to_owned()))
    }

    fn has_navmesh_region(&self, mod_id: &str, region_key: &str) -> bool {
        self.lock()
            .navmesh_regions
            .contains_key(&(mod_id.to_owned(), region_key.to_owned()))
    }

    fn committed_sculpt_layer_count(&self, mod_id: &str) -> usize {
        self.lock()
            .sculpt_layers
            .keys()
            .filter(|(m, _)| m == mod_id)
            .count()
    }

    fn has_sculpt_layer(&self, mod_id: &str, layer: &str) -> bool {
        self.lock()
            .sculpt_layers
            .contains_key(&(mod_id.to_owned(), layer.to_owned()))
    }

    fn drain_finished_handles(&self) -> Vec<(OwnerScope, HandleToken)> {
        std::mem::take(&mut self.lock().finished_handles)
    }
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Deterministic smooth-falloff weight in `[0.0, 1.0]` for a circular terrain sculpt brush.
pub fn sculpt_brush_weight(dist: f32, radius: f32, falloff: f32) -> f32 {
    if dist >= radius || radius <= 0.0 {
        return 0.0;
    }
    let inner = radius * (1.0 - falloff.clamp(0.0, 1.0));
    if dist <= inner {
        return 1.0;
    }
    let span = (radius - inner).max(1e-4);
    let t = ((radius - dist) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fold an ordered sequence of terrain sculpt layers over `base_z` at `(x, y)`.
pub fn fold_terrain_sculpt_layers<'a>(
    layers: impl Iterator<Item = &'a TerrainSculptRecord>,
    x: f32,
    y: f32,
    base_z: f32,
) -> f32 {
    let mut z = base_z;
    for rec in layers {
        let dx = x - rec.spec.center[0];
        let dy = y - rec.spec.center[1];
        let d = dx.hypot(dy);
        let w = sculpt_brush_weight(d, rec.spec.radius, rec.spec.falloff);
        if w <= 0.0 {
            continue;
        }
        match rec.spec.brush {
            TerrainBrushKind::Raise => {
                z += rec.spec.delta_height * w;
            }
            TerrainBrushKind::Lower => {
                z -= rec.spec.delta_height.abs() * w;
            }
            TerrainBrushKind::Flatten => {
                let target = rec.spec.center[2] + rec.spec.delta_height;
                z += (target - z) * w;
            }
            TerrainBrushKind::Smooth => {
                let target = rec.spec.center[2] + rec.spec.delta_height;
                z += (target - z) * (w * 0.5);
            }
        }
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_codemod::modifiers::{InstanceGeneration, LayerName, SessionEpoch, TierKind};
    use fnv_codemod::phase2b1::Rgba;
    use fnv_codemod::phase3b::{SpawnPoint, TerrainBrushKind};
    use fnv_codemod::RetireReason;

    fn test_owner(mod_id: &str) -> OwnerScope {
        OwnerScope::new(
            SessionEpoch(1),
            mod_id,
            InstanceGeneration(1),
            TierKind::Gameplay,
        )
    }

    #[test]
    fn terrain_sculpt_folds_deterministically_and_reverts_on_retire() {
        let bridge = Phase3bBridge::new();
        let owner = test_owner("mod.sculpt");
        bridge.apply_actions(&[Phase3bAction::Command {
            owner: owner.clone(),
            command: Phase3bCommand::SetTerrainSculptLayer {
                layer: LayerName::new("pad").unwrap(),
                spec: TerrainSculptSpec {
                    brush: TerrainBrushKind::Raise,
                    center: [100.0, 100.0, 50.0],
                    radius: 200.0,
                    delta_height: 40.0,
                    falloff: 0.5,
                    splat_color: Some(Rgba { r: 0.5, g: 0.5, b: 0.5, a: 1.0 }),
                },
            },
        }]);
        assert!((bridge.evaluate_terrain_sculpt(100.0, 100.0, 50.0) - 90.0).abs() < 1e-3);
        assert!((bridge.evaluate_terrain_sculpt(500.0, 500.0, 50.0) - 50.0).abs() < 1e-3);

        // Retire owner -> 100% auto-reverts to base_z.
        bridge.apply_actions(&[Phase3bAction::Scope(ScopeEvent::OwnerRetired {
            owner,
            reason: RetireReason::Unload,
            targets: Vec::new(),
            released: Vec::new(),
        })]);
        assert!((bridge.evaluate_terrain_sculpt(100.0, 100.0, 50.0) - 50.0).abs() < 1e-3);
        assert!(!bridge.has_sculpt_layers());
    }

    #[test]
    fn safe_player_return_on_owner_retired_while_inside_zero_esp_interior() {
        let bridge = Phase3bBridge::new();
        let owner = test_owner("mod.bunker");
        bridge.record_exterior_position(0x000D_A726, [-94750.0, -14550.0, 2120.0], 90.0);

        let cell_tok = HandleToken::new(1).unwrap();
        bridge.apply_actions(&[
            Phase3bAction::Command {
                owner: owner.clone(),
                command: Phase3bCommand::DefineInteriorCell {
                    token: cell_tok,
                    spec: InteriorCellSpec {
                        cell_key: "bunker".into(),
                        name: "Vault Bunker".into(),
                        bounds_min: [-256.0, -256.0, -64.0],
                        bounds_max: [256.0, 256.0, 256.0],
                        ambient_color: Rgba { r: 0.2, g: 0.3, b: 0.4, a: 1.0 },
                        ambient_intensity: 1.0,
                        fog_color: Rgba { r: 0.05, g: 0.08, b: 0.1, a: 1.0 },
                        fog_near: 64.0,
                        fog_far: 512.0,
                        ambient_audio: None,
                        default_spawn: SpawnPoint { pos: [0.0, 0.0, 4.0], yaw: 45.0 },
                        shell_asset: None,
                        allow_fast_travel: false,
                    },
                },
            },
            Phase3bAction::Command {
                owner: owner.clone(),
                command: Phase3bCommand::TeleportToInterior {
                    cell_key: "bunker".into(),
                    pos: None,
                    yaw: None,
                },
            },
        ]);

        let travels = bridge.drain_pending_travels();
        assert_eq!(travels.len(), 1);
        let interior_id = travels[0].travel.interior.expect("should enter synthetic interior");
        assert!((CODEMOD_INTERIOR_CELL_FORM_BASE..CODEMOD_INTERIOR_CELL_FORM_END).contains(&interior_id));

        // Now unload/retire the mod while the player is inside -> must emit safe exterior return!
        bridge.apply_actions(&[Phase3bAction::Scope(ScopeEvent::OwnerRetired {
            owner,
            reason: RetireReason::Unload,
            targets: Vec::new(),
            released: Vec::new(),
        })]);
        let returns = bridge.drain_pending_travels();
        assert_eq!(returns.len(), 1);
        assert_eq!(returns[0].travel.interior, None);
        assert_eq!(returns[0].travel.feet, [-94750.0, -14550.0, 2120.0]);
    }

    #[test]
    fn cross_mod_exit_interior_is_blocked_and_load_failure_reclaims_handle() {
        let bridge = Phase3bBridge::new();
        let mod_a = test_owner("mod.alpha");
        let mod_b = test_owner("mod.beta");
        bridge.record_exterior_position(0x000D_A726, [-67200.0, 3000.0, 8344.0], 300.0);

        let cell_tok = HandleToken::new(10).unwrap();
        let portal_tok = HandleToken::new(11).unwrap();
        bridge.apply_actions(&[
            Phase3bAction::Command {
                owner: mod_a.clone(),
                command: Phase3bCommand::DefineInteriorCell {
                    token: cell_tok,
                    spec: InteriorCellSpec {
                        cell_key: "alpha_room".into(),
                        name: "Alpha Room".into(),
                        bounds_min: [-256.0, -256.0, -64.0],
                        bounds_max: [256.0, 256.0, 256.0],
                        ambient_color: Rgba { r: 0.2, g: 0.3, b: 0.4, a: 1.0 },
                        ambient_intensity: 1.0,
                        fog_color: Rgba { r: 0.05, g: 0.08, b: 0.1, a: 1.0 },
                        fog_near: 64.0,
                        fog_far: 512.0,
                        ambient_audio: None,
                        default_spawn: SpawnPoint { pos: [0.0, 0.0, 4.0], yaw: 0.0 },
                        shell_asset: None,
                        allow_fast_travel: false,
                    },
                },
            },
            Phase3bAction::Command {
                owner: mod_a.clone(),
                command: Phase3bCommand::RegisterDoorPortal {
                    token: portal_tok,
                    spec: fnv_codemod::phase3b::DoorPortalSpec {
                        portal_key: "alpha_door".into(),
                        src_cell: None,
                        src_pos: [100.0, 200.0, 0.0],
                        src_radius: 64.0,
                        src_ref: Some(0xFE7F_8042),
                        dst_cell: Some("alpha_room".into()),
                        dst_pos: [0.0, 0.0, 4.0],
                        dst_yaw: 0.0,
                        prompt_text: "Enter Alpha".into(),
                        visual_asset: Some("assets/missing.glb".into()),
                    },
                },
            },
            Phase3bAction::Command {
                owner: mod_a.clone(),
                command: Phase3bCommand::TeleportToInterior {
                    cell_key: "alpha_room".into(),
                    pos: None,
                    yaw: None,
                },
            },
        ]);
        assert_eq!(bridge.drain_pending_travels().len(), 1);

        // src_ref matches via picked_bridge_ref (Phase 2C spawned ref resolution).
        let targeted = bridge
            .find_targeted_portal(
                None,
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                Some(0xFF00_0001),
                Some(0xFE7F_8042),
            )
            .expect("src_ref must match via picked_bridge_ref");
        assert_eq!(targeted.prompt_text, "Enter Alpha");

        // Mod B calling ExitInterior must NOT eject the player from Mod A's interior!
        bridge.apply_actions(&[Phase3bAction::Command {
            owner: mod_b,
            command: Phase3bCommand::ExitInterior,
        }]);
        assert!(
            bridge.drain_pending_travels().is_empty(),
            "Mod B must not be able to exit Mod A's Zero-ESP interior"
        );

        // Mod A calling ExitInterior succeeds.
        bridge.apply_actions(&[Phase3bAction::Command {
            owner: mod_a.clone(),
            command: Phase3bCommand::ExitInterior,
        }]);
        assert_eq!(bridge.drain_pending_travels().len(), 1);

        // report_load_failed removes the broken portal and queues (owner, token) for handle reclaim.
        bridge.report_load_failed(portal_tok);
        assert!(!bridge.has_door_portal("mod.alpha", "alpha_door"));
        assert_eq!(bridge.drain_finished_handles(), vec![(mod_a, portal_tok)]);
    }
}
