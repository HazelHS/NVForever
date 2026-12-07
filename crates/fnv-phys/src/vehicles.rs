//! Unified first-class rigid-body vehicle physics for Code Mods 0.2 Phase 2D
//! (`DriveKind::{Wheeled, Bike, HoverBoat, VtolAircraft}`).
//!
//! Runs inside [`PhysWorld::step`] once per fixed substep (across regular, seated, and
//! noclip player branches — never double-stepped). All public coordinates, extents,
//! radii, and velocities are in Fallout New Vegas game units (Z-up, +Y forward, +X right),
//! converted internally to Rapier metres via `self.k = 1.0 / params.units_per_metre`.

use crate::layers;
use crate::world::{Filter, Key, Owner, PhysWorld};
use rapier3d::math::{Pose, Rotation, Vector};
use rapier3d::prelude::*;
use std::collections::BTreeSet;

/// Dedicated synthetic FormID range for vehicle physics bodies (strictly below
/// `CODEMOD_RUNTIME_FORM_BASE = 0xFE7F_8000` and above `CODEMOD_RECIPE_FORM_END = 0xFE7F_6000`).
pub const VEHICLE_PHYS_ID_BASE: u32 = 0xFE7F_6000;

pub const MAX_VEHICLES_IN_WORLD: usize = 128;
pub const MAX_VEHICLE_WHEELS: usize = 8;
pub const MAX_VEHICLE_LINVEL_MPS: f32 = 120.0;
pub const MAX_VEHICLE_ANGVEL_RAD: f32 = 12.0;
pub const MAX_VEHICLE_FORCE_N: f32 = 1_000_000.0;
pub const MAX_VEHICLE_TORQUE_NM: f32 = 500_000.0;
pub const MAX_IMPACT_EVENTS_PER_WORLD: usize = 64;
pub const DEFAULT_IMPACT_IMPULSE_NS: f32 = 350.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DriveKind {
    Wheeled,
    Bike,
    HoverBoat,
    VtolAircraft,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelSpec {
    /// Wheel suspension mount in vehicle-local game units (+X right, +Y forward, +Z up).
    pub mount: [f32; 3],
    /// Wheel radius in game units (> 0).
    pub radius: f32,
    /// Maximum suspension travel in game units (> 0).
    pub travel: f32,
    /// Suspension spring stiffness (N/m).
    pub stiffness: f32,
    /// Suspension damper coefficient (N·s/m).
    pub damping: f32,
    pub steerable: bool,
    pub driven: bool,
    /// Maximum steering angle in radians (`0.0..=1.2`).
    pub max_steer_rad: f32,
    /// Tire friction coefficient (`0.1..=5.0`).
    pub grip: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleTuning {
    /// Total peak drive force across driven wheels or thrust (Newtons).
    pub engine_force: f32,
    /// Total peak braking force across all wheels (Newtons).
    pub brake_force: f32,
    /// Soft top speed in game units/s.
    pub max_speed_units: f32,
    /// Anti-roll bar stiffness (N/m across left/right wheel compression delta).
    pub anti_roll: f32,
    /// Maximum lean angle for `DriveKind::Bike` (radians).
    pub bike_lean_max_rad: f32,
    /// Target hover cushion clearance above water/ground for `DriveKind::HoverBoat` (game units).
    pub hover_height: f32,
    /// Buoyancy multiplier relative to gravity for `DriveKind::HoverBoat`.
    pub buoyancy_strength: f32,
    /// Peak collective vertical lift force for `DriveKind::VtolAircraft` (Newtons).
    /// At `lift == 0.0`, 50% of this value is applied (so `2 * mass * g` hovers cleanly at `lift == 0`).
    pub vtol_lift_force: f32,
    /// Pitch/roll/yaw control torque magnitude for `DriveKind::VtolAircraft` (N·m).
    pub vtol_torque: f32,
    /// Linear aerodynamic/rolling damping coefficient (1/s).
    pub linear_drag: f32,
    /// Angular damping coefficient (1/s).
    pub angular_drag: f32,
    /// Minimum collision impulse (N·s) required to emit a [`VehicleImpact`].
    pub impact_threshold: f32,
}

impl Default for VehicleTuning {
    fn default() -> Self {
        Self {
            engine_force: 14_000.0,
            brake_force: 22_000.0,
            max_speed_units: 1400.0,
            anti_roll: 4_000.0,
            bike_lean_max_rad: 0.45,
            hover_height: 28.0,
            buoyancy_strength: 1.8,
            vtol_lift_force: 22_000.0,
            vtol_torque: 5_000.0,
            linear_drag: 0.18,
            angular_drag: 1.6,
            impact_threshold: DEFAULT_IMPACT_IMPULSE_NS,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VehicleSpawnSpec {
    pub drive_kind: DriveKind,
    /// Chassis mass in kg (`10.0..=100_000.0`).
    pub mass: f32,
    /// Chassis box collider half-extents in game units.
    pub half_extents: [f32; 3],
    /// Local center-of-mass offset in game units.
    pub com_offset: [f32; 3],
    pub wheels: Vec<WheelSpec>,
    pub tuning: VehicleTuning,
    /// Initial world position in game units.
    pub position: [f32; 3],
    /// Initial world orientation quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleControls {
    pub throttle: f32,
    pub steer: f32,
    pub brake: f32,
    pub handbrake: bool,
    pub pitch: f32,
    pub roll: f32,
    pub lift: f32,
}

impl VehicleControls {
    pub fn sanitized(self) -> Self {
        let clamp = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
        Self {
            throttle: clamp(self.throttle, -1.0, 1.0),
            steer: clamp(self.steer, -1.0, 1.0),
            brake: clamp(self.brake, 0.0, 1.0),
            handbrake: self.handbrake,
            pitch: clamp(self.pitch, -1.0, 1.0),
            roll: clamp(self.roll, -1.0, 1.0),
            lift: clamp(self.lift, -1.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelTelemetry {
    pub grounded: bool,
    pub slip: f32,
    pub travel: f32,
    pub contact_pos: [f32; 3],
    pub spin_rad: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VehicleTelemetry {
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub linear_vel: [f32; 3],
    pub angular_vel: [f32; 3],
    pub speed_kmh: f32,
    pub rpm: f32,
    pub altitude: f32,
    pub submerged: f32,
    pub wheels: Vec<WheelTelemetry>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleImpact {
    pub vehicle_id: u32,
    pub hit_ref: Option<u32>,
    pub impulse: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
struct PendingForce {
    force_n: [f32; 3],
    local_point_units: [f32; 3],
}

#[derive(Clone)]
pub(crate) struct VehicleBody {
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
    pub spec: VehicleSpawnSpec,
    pub controls: VehicleControls,
    pub occupants: BTreeSet<u32>,
    pub wheel_state: Vec<WheelTelemetry>,
    prev_compression_m: Vec<f32>,
    pub rpm: f32,
    pub altitude: f32,
    pub submerged: f32,
    pending_forces: Vec<PendingForce>,
    pending_torques: Vec<[f32; 3]>,
}

fn finite3(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn sanitize_quat(q: [f32; 4]) -> Option<Rotation> {
    if !q.iter().all(|x| x.is_finite()) {
        return None;
    }
    let max_abs = q.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    if max_abs == 0.0 {
        return Some(Rotation::IDENTITY);
    }
    let s = [q[0] / max_abs, q[1] / max_abs, q[2] / max_abs, q[3] / max_abs];
    let s_len = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2] + s[3] * s[3]).sqrt();
    if max_abs < 1e-4 && max_abs * s_len < 1e-4 {
        return Some(Rotation::IDENTITY);
    }
    let inv = s_len.recip();
    Some(Rotation::from_xyzw(s[0] * inv, s[1] * inv, s[2] * inv, s[3] * inv))
}

fn clamp_vec3(v: Vector, max_len: f32) -> Vector {
    if !v.is_finite() {
        return Vector::ZERO;
    }
    let max_abs = v.x.abs().max(v.y.abs()).max(v.z.abs());
    if max_abs == 0.0 {
        return v;
    }
    let s = v / max_abs;
    let s_len = s.length();
    let len = max_abs * s_len;
    if !len.is_finite() || len > max_len {
        s * (max_len / s_len)
    } else {
        v
    }
}

impl PhysWorld {
    /// Spawn a dynamic rigid-body vehicle in this physics world.
    /// Returns `Err` if the world is at capacity or the spec has non-finite/out-of-range values.
    pub fn add_vehicle(&mut self, vehicle_id: u32, spec: VehicleSpawnSpec) -> Result<(), String> {
        if self.vehicles.len() >= MAX_VEHICLES_IN_WORLD && !self.vehicles.contains_key(&vehicle_id) {
            return Err(format!("vehicle physics capacity ({MAX_VEHICLES_IN_WORLD}) exceeded"));
        }
        if !spec.mass.is_finite() || !(10.0..=100_000.0).contains(&spec.mass) {
            return Err("vehicle mass must be finite and in 10..=100000 kg".into());
        }
        if !finite3(spec.half_extents)
            || spec.half_extents.iter().any(|&e| !(2.0..=1000.0).contains(&e))
        {
            return Err("vehicle half_extents must be finite and in 2..=1000 game units".into());
        }
        if !finite3(spec.com_offset) || !finite3(spec.position) {
            return Err("vehicle com_offset and position must be finite".into());
        }
        let rot = sanitize_quat(spec.rotation)
            .ok_or_else(|| "vehicle rotation quaternion must be finite".to_owned())?;
        if spec.wheels.len() > MAX_VEHICLE_WHEELS {
            return Err(format!("vehicle wheel count {} exceeds {MAX_VEHICLE_WHEELS}", spec.wheels.len()));
        }
        for (idx, w) in spec.wheels.iter().enumerate() {
            if !finite3(w.mount)
                || !w.radius.is_finite()
                || w.radius <= 0.5
                || !w.travel.is_finite()
                || w.travel <= 0.5
                || !w.stiffness.is_finite()
                || w.stiffness < 0.0
                || !w.damping.is_finite()
                || w.damping < 0.0
                || !w.max_steer_rad.is_finite()
                || !w.grip.is_finite()
                || w.grip <= 0.0
            {
                return Err(format!("vehicle wheel {idx} has invalid parameters"));
            }
        }

        // Replace any existing body with the same id cleanly.
        self.remove_vehicle(vehicle_id);

        let k = self.k;
        let hx = spec.half_extents[0] * k;
        let hy = spec.half_extents[1] * k;
        let hz = spec.half_extents[2] * k;

        // Compute box principal moments of inertia for stability, slightly widened for suspension.
        let m = spec.mass;
        let ix = (m / 12.0) * ((2.0 * hy).powi(2) + (2.0 * hz).powi(2)) * 1.15;
        let iy = (m / 12.0) * ((2.0 * hx).powi(2) + (2.0 * hz).powi(2)) * 1.15;
        let iz = (m / 12.0) * ((2.0 * hx).powi(2) + (2.0 * hy).powi(2)) * 1.15;
        let com = Vector::new(
            spec.com_offset[0] * k,
            spec.com_offset[1] * k,
            spec.com_offset[2] * k,
        );
        let mass_props = MassProperties::new(com, m, Vector::new(ix.max(1.0), iy.max(1.0), iz.max(1.0)));

        let owner = Owner::Ref {
            form_id: vehicle_id,
            object: 0,
            layer: layers::PROPS,
        };
        let pose = Pose::from_parts(
            Vector::new(spec.position[0] * k, spec.position[1] * k, spec.position[2] * k),
            rot,
        );
        let rb = RigidBodyBuilder::dynamic()
            .pose(pose)
            .additional_mass_properties(mass_props)
            .ccd_enabled(true)
            .can_sleep(false)
            .linear_damping(spec.tuning.linear_drag.clamp(0.0, 20.0))
            .angular_damping(spec.tuning.angular_drag.clamp(0.0, 20.0))
            .user_data(owner.encode())
            .build();
        let body_handle = self.insert_body(rb);

        let groups = InteractionGroups::new(
            Group::ALL,
            Group::ALL.difference(crate::character::CHARACTER_SOLVER),
            InteractionTestMode::And,
        );
        let collider = ColliderBuilder::cuboid(hx, hy, hz)
            .density(0.0)
            .friction(0.35)
            .restitution(0.05)
            .collision_groups(groups)
            .solver_groups(groups)
            .user_data(owner.encode())
            .build();
        let collider_handle = self.w.insert_collider(collider, Some(body_handle));
        self.mark_dirty(crate::world::DirtyBy::Other);

        let wheel_count = spec.wheels.len();
        self.vehicle_bodies.insert(body_handle, vehicle_id);
        self.vehicles.insert(
            vehicle_id,
            VehicleBody {
                body: body_handle,
                collider: collider_handle,
                spec,
                controls: VehicleControls::default(),
                occupants: BTreeSet::new(),
                wheel_state: vec![WheelTelemetry::default(); wheel_count],
                prev_compression_m: vec![0.0; wheel_count],
                rpm: 800.0,
                altitude: 0.0,
                submerged: 0.0,
                pending_forces: Vec::new(),
                pending_torques: Vec::new(),
            },
        );
        Ok(())
    }

    /// Remove a vehicle rigid body and collider from the physics world.
    pub fn remove_vehicle(&mut self, vehicle_id: u32) -> bool {
        let Some(v) = self.vehicles.remove(&vehicle_id) else {
            return false;
        };
        self.vehicle_bodies.remove(&v.body);
        self.before.forget(v.body);
        self.w.remove_body(v.body);
        self.mark_dirty(crate::world::DirtyBy::Other);
        true
    }

    pub(crate) fn is_vehicle_body(&self, h: RigidBodyHandle) -> bool {
        self.vehicle_bodies.contains_key(&h)
    }

    pub fn set_vehicle_controls(&mut self, vehicle_id: u32, controls: VehicleControls) -> bool {
        let Some(v) = self.vehicles.get_mut(&vehicle_id) else {
            return false;
        };
        v.controls = controls.sanitized();
        if let Some(b) = self.w.bodies.get_mut(v.body) {
            b.wake_up(true);
        }
        true
    }

    pub fn set_vehicle_occupants(&mut self, vehicle_id: u32, occupants: impl IntoIterator<Item = u32>) -> bool {
        let Some(v) = self.vehicles.get_mut(&vehicle_id) else {
            return false;
        };
        v.occupants = occupants.into_iter().collect();
        true
    }

    /// Queue a bounded world-space force (Newtons) at a vehicle-local point (game units),
    /// integrated on the next physics substep.
    pub fn apply_vehicle_force(
        &mut self,
        vehicle_id: u32,
        force_n: [f32; 3],
        local_point_units: [f32; 3],
    ) -> Result<(), String> {
        if !finite3(force_n) || !finite3(local_point_units) {
            return Err("force and local_point must be finite".into());
        }
        let v = self
            .vehicles
            .get_mut(&vehicle_id)
            .ok_or_else(|| format!("unknown vehicle {vehicle_id}"))?;
        let clamped = clamp_vec3(Vector::new(force_n[0], force_n[1], force_n[2]), MAX_VEHICLE_FORCE_N);
        if v.pending_forces.len() < 16 {
            v.pending_forces.push(PendingForce {
                force_n: [clamped.x, clamped.y, clamped.z],
                local_point_units,
            });
        }
        if let Some(b) = self.w.bodies.get_mut(v.body) {
            b.wake_up(true);
        }
        Ok(())
    }

    /// Queue a bounded world-space torque (N·m), integrated on the next physics substep.
    pub fn apply_vehicle_torque(&mut self, vehicle_id: u32, torque_nm: [f32; 3]) -> Result<(), String> {
        if !finite3(torque_nm) {
            return Err("torque must be finite".into());
        }
        let v = self
            .vehicles
            .get_mut(&vehicle_id)
            .ok_or_else(|| format!("unknown vehicle {vehicle_id}"))?;
        let clamped = clamp_vec3(
            Vector::new(torque_nm[0], torque_nm[1], torque_nm[2]),
            MAX_VEHICLE_TORQUE_NM,
        );
        if v.pending_torques.len() < 16 {
            v.pending_torques.push([clamped.x, clamped.y, clamped.z]);
        }
        if let Some(b) = self.w.bodies.get_mut(v.body) {
            b.wake_up(true);
        }
        Ok(())
    }

    /// Snapshot committed vehicle telemetry (game units).
    pub fn vehicle_state(&self, vehicle_id: u32) -> Option<VehicleTelemetry> {
        let v = self.vehicles.get(&vehicle_id)?;
        let body = self.w.bodies.get(v.body)?;
        let k = self.k;
        let pose = body.position();
        let pos = [pose.translation.x / k, pose.translation.y / k, pose.translation.z / k];
        let q = pose.rotation;
        let rot = [q.x, q.y, q.z, q.w];
        let lv = body.linvel();
        let linear_vel = [lv.x / k, lv.y / k, lv.z / k];
        let av = body.angvel();
        let angular_vel = [av.x, av.y, av.z];
        let speed_mps = lv.length();
        let speed_kmh = speed_mps * 3.6;
        Some(VehicleTelemetry {
            pos,
            rot,
            linear_vel,
            angular_vel,
            speed_kmh,
            rpm: v.rpm,
            altitude: v.altitude,
            submerged: v.submerged,
            wheels: v.wheel_state.clone(),
        })
    }

    /// Drain collected vehicle impact events since the last call.
    pub fn drain_vehicle_impacts(&mut self) -> Vec<VehicleImpact> {
        std::mem::take(&mut self.vehicle_impacts)
    }

    /// Solve suspension, tires, bike gyro, hover/buoyancy, VTOL flight, and queued
    /// forces/torques for every active vehicle. Called ONCE per fixed substep in `PhysWorld::step`.
    pub(crate) fn drive_vehicles(&mut self) {
        if self.vehicles.is_empty() {
            return;
        }
        // Ensure queries see static/terrain geometry before casting wheel/altitude rays.
        if self.dirty {
            self.update_queries_no_hitvol();
        }
        let dt = self.params.dt.max(1e-4);
        let k = self.k;
        let gravity_mps2 = self.params.gravity * k;
        let vehicle_ids: Vec<u32> = self.vehicles.keys().copied().collect();

        for vid in vehicle_ids {
            let Some((body_h, drive_kind, mass, half_extents, wheels, tuning, controls, occupants, prev_comp, prev_spins, pending_forces, pending_torques)) =
                self.vehicles.get_mut(&vid).map(|v| {
                    let spins: Vec<f32> = v.wheel_state.iter().map(|w| w.spin_rad).collect();
                    (
                        v.body,
                        v.spec.drive_kind,
                        v.spec.mass,
                        v.spec.half_extents,
                        v.spec.wheels.clone(),
                        v.spec.tuning,
                        v.controls,
                        v.occupants.clone(),
                        v.prev_compression_m.clone(),
                        spins,
                        std::mem::take(&mut v.pending_forces),
                        std::mem::take(&mut v.pending_torques),
                    )
                })
            else {
                continue;
            };

            let Some((pose, com_m, linvel, angvel)) = self.w.bodies.get(body_h).map(|b| {
                (*b.position(), b.center_of_mass(), b.linvel(), b.angvel())
            }) else {
                continue;
            };

            let rot = pose.rotation;
            let pos_m = pose.translation;
            let right_w = rot * Vector::new(1.0, 0.0, 0.0);
            let fwd_w = rot * Vector::new(0.0, 1.0, 0.0);
            let up_w = rot * Vector::new(0.0, 0.0, 1.0);

            // Filter out self and any mounted occupant actors/characters from raycasts.
            let mut filter = Filter {
                exclude: vec![Key::Ref(vid)],
                exclude_layers: layers::character_ignores(),
                no_actors: true,
                ..Filter::default()
            };
            for occ in &occupants {
                filter.exclude.push(Key::Character(*occ));
                filter.exclude.push(Key::Actor(*occ));
            }

            // Cast wheel rays (read-only borrow of self via Queries).
            let mut wheel_hits: Vec<Option<crate::world::RayHit>> = Vec::with_capacity(wheels.len());
            let chassis_altitude: f32;
            {
                let q = self.queries_no_hitvol();
                for w in &wheels {
                    let mount_m = pos_m + rot * Vector::new(w.mount[0] * k, w.mount[1] * k, w.mount[2] * k);
                    let origin_u = [mount_m.x / k, mount_m.y / k, mount_m.z / k];
                    let dir = [-up_w.x, -up_w.y, -up_w.z];
                    let hit = q.ray(origin_u, dir, w.travel + w.radius, &filter);
                    wheel_hits.push(hit);
                }
                let center_u = [pos_m.x / k, pos_m.y / k, pos_m.z / k];
                chassis_altitude = q
                    .ray(center_u, [0.0, 0.0, -1.0], 20_000.0, &filter)
                    .map(|h| (h.distance - half_extents[2]).max(0.0))
                    .unwrap_or(0.0);
            }

            let mut total_impulse = Vector::ZERO;
            let mut total_torque_impulse = Vector::ZERO;
            let mut new_wheel_state = Vec::with_capacity(wheels.len());
            let mut new_prev_comp = vec![0.0f32; wheels.len()];
            let mut grounded_count = 0usize;
            let mut driven_count = 0usize;
            for w in &wheels {
                if w.driven {
                    driven_count += 1;
                }
            }
            for h in &wheel_hits {
                if h.is_some() {
                    grounded_count += 1;
                }
            }

            let max_speed_mps = (tuning.max_speed_units * k).clamp(1.0, MAX_VEHICLE_LINVEL_MPS);
            let fwd_speed_mps = linvel.dot(fwd_w);

            // 1. Raycast N-wheel suspension + combined-traction tire solver.
            for (idx, w) in wheels.iter().enumerate() {
                let prev_c = prev_comp.get(idx).copied().unwrap_or(0.0);
                let prev_spin = prev_spins.get(idx).copied().unwrap_or(0.0);
                let Some(hit) = wheel_hits[idx] else {
                    new_wheel_state.push(WheelTelemetry {
                        grounded: false,
                        slip: 0.0,
                        travel: 0.0,
                        contact_pos: [0.0; 3],
                        spin_rad: prev_spin,
                    });
                    continue;
                };

                let comp_u = (w.travel + w.radius - hit.distance).clamp(0.0, w.travel);
                let comp_m = comp_u * k;
                new_prev_comp[idx] = comp_m;
                let comp_vel = (comp_m - prev_c) / dt;

                let spring_f = w.stiffness * comp_m + w.damping * comp_vel;
                let f_n = spring_f.clamp(0.0, mass * gravity_mps2 * 4.0);

                let contact_m = Vector::new(hit.point[0] * k, hit.point[1] * k, hit.point[2] * k);
                let r_arm = contact_m - com_m;
                let v_pt = linvel + angvel.cross(r_arm);

                // Suspension force along world hit normal / chassis up.
                let hit_n = Vector::new(hit.normal[0], hit.normal[1], hit.normal[2])
                    .try_normalize()
                    .unwrap_or(up_w);
                let susp_imp = hit_n * (f_n * dt);
                total_impulse += susp_imp;
                total_torque_impulse += r_arm.cross(susp_imp);

                // Steered wheel basis on the contact plane.
                let steer_angle = if w.steerable {
                    -controls.steer * w.max_steer_rad.clamp(0.0, 1.2)
                } else {
                    0.0
                };
                let steer_rot = Rotation::from_axis_angle(up_w, steer_angle);
                let mut wheel_fwd = steer_rot * fwd_w;
                wheel_fwd = (wheel_fwd - hit_n * wheel_fwd.dot(hit_n))
                    .try_normalize()
                    .unwrap_or(fwd_w);
                let wheel_right = wheel_fwd.cross(hit_n).try_normalize().unwrap_or(right_w);

                let v_long = v_pt.dot(wheel_fwd);
                let v_lat = v_pt.dot(wheel_right);

                let grip_eff = if controls.handbrake && !w.steerable {
                    w.grip * 0.3
                } else {
                    w.grip
                };
                let max_tire_f = f_n * grip_eff.clamp(0.1, 5.0);

                // Lateral friction.
                let denom = (grounded_count.max(1) as f32) * dt;
                let raw_lat = (-v_lat * mass / denom) * 0.7;
                let mut f_lat = raw_lat.clamp(-max_tire_f, max_tire_f);

                // Longitudinal drive, brake & rolling resistance.
                let mut f_long = 0.0f32;
                if w.driven && controls.throttle.abs() > 1e-3 && !controls.handbrake {
                    let speed_ratio = (fwd_speed_mps.abs() / max_speed_mps).clamp(0.0, 1.0);
                    let same_dir = controls.throttle * fwd_speed_mps >= 0.0;
                    let taper = if same_dir { (1.0 - speed_ratio).max(0.05) } else { 1.0 };
                    f_long += controls.throttle * (tuning.engine_force / (driven_count.max(1) as f32)) * taper;
                }
                let brake_eff = if controls.handbrake { 1.0 } else { controls.brake };
                if brake_eff > 1e-3 {
                    let brake_cap = (tuning.brake_force / (wheels.len().max(1) as f32)) * brake_eff;
                    let stop_f = (-v_long * mass / denom).clamp(-brake_cap, brake_cap);
                    f_long += stop_f;
                } else {
                    // Gentle rolling resistance when coasting.
                    f_long += (-v_long * 0.15 * f_n).clamp(-max_tire_f * 0.25, max_tire_f * 0.25);
                }

                // Combined traction circle clamp.
                let combined = f_long.hypot(f_lat);
                let mut slip = 0.0f32;
                if combined > max_tire_f && combined > 1e-4 {
                    let scale = max_tire_f / combined;
                    f_long *= scale;
                    f_lat *= scale;
                    slip = ((combined - max_tire_f) / max_tire_f.max(1.0)).clamp(0.0, 1.0);
                } else if v_lat.abs() > 1.0 {
                    slip = (v_lat.abs() / (v_long.abs() + 4.0)).clamp(0.0, 1.0);
                }

                let tire_imp = (wheel_fwd * f_long + wheel_right * f_lat) * dt;
                // Apply slightly closer to COM height to keep high-grip cornering from flipping cars.
                let tire_arm = Vector::new(r_arm.x, r_arm.y, r_arm.z * 0.35);
                total_impulse += tire_imp;
                total_torque_impulse += tire_arm.cross(tire_imp);

                let wheel_r_m = (w.radius * k).max(0.05);
                let spin_rad = (prev_spin + (v_long / wheel_r_m) * dt) % std::f32::consts::TAU;
                new_wheel_state.push(WheelTelemetry {
                    grounded: true,
                    slip,
                    travel: comp_u,
                    contact_pos: hit.point,
                    spin_rad,
                });
            }

            // Anti-roll bar for multi-wheel vehicles.
            if matches!(drive_kind, DriveKind::Wheeled) && wheels.len() >= 2 && tuning.anti_roll > 0.0 {
                for i in 0..wheels.len() {
                    if wheels[i].mount[0] >= 0.0 {
                        continue;
                    }
                    // Find right-side partner with closest Y coordinate.
                    if let Some((j, _)) = wheels
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| w.mount[0] > 0.0)
                        .min_by(|(_, a), (_, b)| {
                            (a.mount[1] - wheels[i].mount[1])
                                .abs()
                                .total_cmp(&(b.mount[1] - wheels[i].mount[1]).abs())
                        })
                    {
                        let diff = new_prev_comp[i] - new_prev_comp[j];
                        let anti_f = (diff * tuning.anti_roll).clamp(-mass * gravity_mps2, mass * gravity_mps2);
                        let arm_l = rot * Vector::new(wheels[i].mount[0] * k, wheels[i].mount[1] * k, 0.0);
                        let arm_r = rot * Vector::new(wheels[j].mount[0] * k, wheels[j].mount[1] * k, 0.0);
                        total_torque_impulse += arm_l.cross(-up_w * (anti_f * dt));
                        total_torque_impulse += arm_r.cross(up_w * (anti_f * dt));
                    }
                }
            }

            // 2. DriveKind::Bike speed-dependent lean-banking gyro stabilization.
            if matches!(drive_kind, DriveKind::Bike) {
                let speed_factor = (linvel.length() / 10.0).clamp(0.0, 1.0);
                let target_lean = controls.steer * tuning.bike_lean_max_rad.clamp(0.0, 0.9) * speed_factor;
                // Roll angle: dot(right_w, world_up) ≈ -sin(roll).
                let current_roll = (-right_w.z).clamp(-1.0, 1.0).asin();
                let roll_rate = angvel.dot(fwd_w);
                let kp = mass * 18.0;
                let kd = mass * 4.5;
                let lean_torque = ((target_lean - current_roll) * kp - roll_rate * kd)
                    .clamp(-MAX_VEHICLE_TORQUE_NM, MAX_VEHICLE_TORQUE_NM);
                total_torque_impulse += fwd_w * (lean_torque * dt);
            }

            // 3. DriveKind::HoverBoat multi-point buoyancy / hover cushion + thrust/rudder.
            let mut submerged_frac = 0.0f32;
            if matches!(drive_kind, DriveKind::HoverBoat) {
                let corners_local = [
                    [-half_extents[0] * 0.75, half_extents[1] * 0.75, -half_extents[2]],
                    [half_extents[0] * 0.75, half_extents[1] * 0.75, -half_extents[2]],
                    [-half_extents[0] * 0.75, -half_extents[1] * 0.75, -half_extents[2]],
                    [half_extents[0] * 0.75, -half_extents[1] * 0.75, -half_extents[2]],
                ];
                let hover_h_u = tuning.hover_height.max(4.0);
                let corner_force_cap = mass * gravity_mps2 * tuning.buoyancy_strength.clamp(0.5, 6.0) * 0.5;
                let mut submerged_hits = 0u32;
                let mut corner_support: [(Vector, f32); 4] = [(Vector::ZERO, 0.0); 4];

                let mut corner_water: [Option<f32>; 4] = [None; 4];
                let mut corner_p_m: [Vector; 4] = [Vector::ZERO; 4];
                let mut corner_p_u: [[f32; 3]; 4] = [[0.0; 3]; 4];
                for (ci, cl) in corners_local.iter().enumerate() {
                    let p_m = pos_m + rot * Vector::new(cl[0] * k, cl[1] * k, cl[2] * k);
                    let p_u = [p_m.x / k, p_m.y / k, p_m.z / k];
                    corner_p_m[ci] = p_m;
                    corner_p_u[ci] = p_u;
                    corner_water[ci] = self.water_surface_for(p_u);
                }

                {
                    let q = self.queries_no_hitvol();
                    for ci in 0..4 {
                        let p_m = corner_p_m[ci];
                        let p_u = corner_p_u[ci];
                        let water_z = corner_water[ci];
                        let ground_z = q
                            .ray(p_u, [0.0, 0.0, -1.0], hover_h_u + half_extents[2] * 2.0, &filter)
                            .map(|h| p_u[2] - h.distance);
                        let support_z = match (water_z, ground_z) {
                            (Some(wz), Some(gz)) => Some(wz.max(gz)),
                            (Some(wz), None) => Some(wz),
                            (None, Some(gz)) => Some(gz),
                            (None, None) => None,
                        };
                        if let Some(wz) = water_z {
                            if p_u[2] <= wz + hover_h_u * 0.25 {
                                submerged_hits += 1;
                            }
                        }
                        if let Some(sz) = support_z {
                            let target_z = sz + hover_h_u;
                            let depth_u = (target_z - p_u[2]).clamp(0.0, hover_h_u * 2.5);
                            if depth_u > 0.0 {
                                let ratio = depth_u / hover_h_u;
                                let r_arm = p_m - com_m;
                                let v_z = (linvel + angvel.cross(r_arm)).z;
                                let f_up = (mass * gravity_mps2 * 0.25 * tuning.buoyancy_strength * ratio
                                    - v_z * mass * 0.85)
                                    .clamp(0.0, corner_force_cap);
                                corner_support[ci] = (r_arm, f_up);
                            }
                        }
                    }
                }
                submerged_frac = (submerged_hits as f32) / 4.0;
                for (r_arm, f_up) in corner_support {
                    if f_up > 0.0 {
                        let imp = Vector::new(0.0, 0.0, f_up * dt);
                        total_impulse += imp;
                        total_torque_impulse += r_arm.cross(imp);
                    }
                }
                // Horizontal thrust & rudder torque.
                let flat_fwd = Vector::new(fwd_w.x, fwd_w.y, 0.0)
                    .try_normalize()
                    .unwrap_or(Vector::new(0.0, 1.0, 0.0));
                let flat_right = Vector::new(flat_fwd.y, -flat_fwd.x, 0.0);
                let speed_ratio = (linvel.length() / max_speed_mps).clamp(0.0, 1.0);
                let thrust_f = controls.throttle * tuning.engine_force * (1.0 - speed_ratio * 0.85);
                total_impulse += flat_fwd * (thrust_f * dt);
                // Keel lateral drag.
                let lat_v = linvel.dot(flat_right);
                total_impulse += flat_right * (-lat_v * mass * 1.4 * dt);
                // Rudder yaw.
                let yaw_t = -controls.steer * tuning.vtol_torque.max(mass * 3.5);
                total_torque_impulse += Vector::new(0.0, 0.0, yaw_t * dt);
            }

            // 4. DriveKind::VtolAircraft collective lift + cyclic pitch/roll/yaw + aero drag.
            if matches!(drive_kind, DriveKind::VtolAircraft) {
                let collective = (0.5 + 0.5 * controls.lift).clamp(0.0, 1.0);
                let lift_f = collective * tuning.vtol_lift_force.clamp(0.0, MAX_VEHICLE_FORCE_N);
                total_impulse += up_w * (lift_f * dt);
                // Forward cruise thrust.
                if controls.throttle.abs() > 1e-3 {
                    total_impulse += fwd_w * (controls.throttle * tuning.engine_force * dt);
                }
                // Cyclic pitch (around +X right), roll (around +Y forward), yaw (around +Z up).
                let t_mag = tuning.vtol_torque.clamp(0.0, MAX_VEHICLE_TORQUE_NM);
                let ctrl_torque = right_w * (controls.pitch * t_mag)
                    + fwd_w * (controls.roll * t_mag)
                    + up_w * (-controls.steer * t_mag);
                total_torque_impulse += ctrl_torque * dt;
                // Gentle auto-leveling when cyclic pitch/roll inputs are neutral.
                if controls.pitch.abs() < 0.05 && controls.roll.abs() < 0.05 {
                    let level_axis = up_w.cross(Vector::new(0.0, 0.0, 1.0));
                    total_torque_impulse += level_axis * (mass * 6.0 * dt);
                }
            }

            // 5. Queued external forces & torques from `apply-force` / `apply-torque`.
            for pf in pending_forces {
                let f = Vector::new(pf.force_n[0], pf.force_n[1], pf.force_n[2]);
                let p_w = pos_m + rot * Vector::new(
                    pf.local_point_units[0] * k,
                    pf.local_point_units[1] * k,
                    pf.local_point_units[2] * k,
                );
                let imp = f * dt;
                total_impulse += imp;
                total_torque_impulse += (p_w - com_m).cross(imp);
            }
            for pt in pending_torques {
                let t = Vector::new(pt[0], pt[1], pt[2]);
                total_torque_impulse += t * dt;
            }

            // Apply impulses and enforce strict finite velocity clamps.
            if let Some(body) = self.w.bodies.get_mut(body_h) {
                if total_impulse.length_squared() > 1e-12 && total_impulse.is_finite() {
                    body.apply_impulse(total_impulse, true);
                }
                if total_torque_impulse.length_squared() > 1e-12 && total_torque_impulse.is_finite() {
                    body.apply_torque_impulse(total_torque_impulse, true);
                }
                let lv = clamp_vec3(body.linvel(), MAX_VEHICLE_LINVEL_MPS);
                let av = clamp_vec3(body.angvel(), MAX_VEHICLE_ANGVEL_RAD);
                body.set_linvel(lv, false);
                body.set_angvel(av, false);
            }

            // Update telemetry (RPM, altitude, submerged, wheels).
            let target_rpm = 800.0
                + (controls.throttle.abs() * 2400.0)
                + ((linvel.length() / max_speed_mps).clamp(0.0, 1.2) * 3800.0);
            if let Some(v) = self.vehicles.get_mut(&vid) {
                v.wheel_state = new_wheel_state;
                v.prev_compression_m = new_prev_comp;
                v.rpm = v.rpm + (target_rpm - v.rpm) * (8.0 * dt).clamp(0.0, 1.0);
                v.altitude = chassis_altitude;
                v.submerged = submerged_frac;
            }
        }
    }

    /// Collect significant collision impulses on vehicle bodies after `step_world()`.
    pub(crate) fn collect_vehicle_impacts(&mut self) {
        if self.vehicles.is_empty() {
            return;
        }
        let k = self.k;
        let mut events = Vec::new();
        for (&vid, v) in &self.vehicles {
            let threshold = v.spec.tuning.impact_threshold.max(10.0);
            for pair in self.w.contact_pairs_with(v.collider) {
                let other_c = if pair.collider1 == v.collider {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let other_owner = self
                    .w
                    .colliders
                    .get(other_c)
                    .and_then(|co| Owner::decode(co.user_data));
                let hit_ref = match other_owner {
                    Some(Owner::Ref { form_id, .. }) if form_id == vid => continue,
                    Some(Owner::Ref { form_id, .. }) => Some(form_id),
                    Some(Owner::Actor { form_id, .. }) => {
                        if v.occupants.contains(&form_id) {
                            continue;
                        }
                        Some(form_id)
                    }
                    Some(Owner::Character { id }) => {
                        if v.occupants.contains(&id) {
                            continue;
                        }
                        Some(id)
                    }
                    _ => None,
                };
                let mut best_imp = 0.0f32;
                let mut best_point = [0.0f32; 3];
                let mut best_normal = [0.0f32, 0.0, 1.0];
                for manifold in pair.manifolds() {
                    let n = if pair.collider1 == v.collider {
                        manifold.data.normal
                    } else {
                        -manifold.data.normal
                    };
                    for pt in &manifold.points {
                        let imp = pt.data.impulse.abs();
                        if imp > best_imp {
                            best_imp = imp;
                            let world_p = if pair.collider1 == v.collider {
                                self.w.colliders.get(v.collider).map(|c| c.position().transform_point(pt.local_p1))
                            } else {
                                self.w.colliders.get(v.collider).map(|c| c.position().transform_point(pt.local_p2))
                            };
                            if let Some(wp) = world_p {
                                best_point = [wp.x / k, wp.y / k, wp.z / k];
                            }
                            best_normal = [n.x, n.y, n.z];
                        }
                    }
                }
                if best_imp >= threshold && best_imp.is_finite() {
                    events.push(VehicleImpact {
                        vehicle_id: vid,
                        hit_ref,
                        impulse: best_imp,
                        point: best_point,
                        normal: best_normal,
                    });
                }
            }
        }
        for ev in events {
            if self.vehicle_impacts.len() < MAX_IMPACT_EVENTS_PER_WORLD {
                self.vehicle_impacts.push(ev);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitive::{primitive_object, BoundsMeaning, Primitive, PrimitiveKind};
    use crate::world::{PhysParams, RefPose};

    fn static_box(half_extents: [f32; 3], layer: u8) -> fnv_collide::CollisionObject {
        primitive_object(
            &Primitive {
                bounds: half_extents,
                kind: PrimitiveKind::Box,
                layer: Some(u32::from(layer)),
            },
            BoundsMeaning::HalfExtents,
        )
        .expect("static box")
    }

    fn flat_ground_world() -> PhysWorld {
        let mut w = PhysWorld::new(PhysParams::default());
        let floor = static_box([5000.0, 5000.0, 20.0], layers::GROUND);
        w.add_ref(
            &RefPose {
                form_id: 1,
                position: [0.0, 0.0, -20.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                scale: 1.0,
            },
            &[floor],
        );
        w.update_queries();
        w
    }

    fn buggy_wheels() -> Vec<WheelSpec> {
        let mk = |x: f32, y: f32, steerable: bool, driven: bool| WheelSpec {
            mount: [x, y, -20.0],
            radius: 22.0,
            travel: 24.0,
            stiffness: 24_000.0,
            damping: 3_200.0,
            steerable,
            driven,
            max_steer_rad: 0.55,
            grip: 1.6,
        };
        vec![
            mk(-46.0, 72.0, true, false),
            mk(46.0, 72.0, true, false),
            mk(-46.0, -68.0, false, true),
            mk(46.0, -68.0, false, true),
        ]
    }

    #[test]
    fn wheeled_buggy_suspension_accelerates_steers_and_brakes_without_nan() {
        let mut w = flat_ground_world();
        let vid = VEHICLE_PHYS_ID_BASE + 1;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::Wheeled,
                mass: 900.0,
                half_extents: [52.0, 96.0, 28.0],
                com_offset: [0.0, 0.0, -8.0],
                wheels: buggy_wheels(),
                tuning: VehicleTuning::default(),
                position: [0.0, 0.0, 60.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn buggy");

        // Settle onto suspension.
        for _ in 0..90 {
            w.step();
        }
        let settled = w.vehicle_state(vid).expect("state");
        assert!(settled.wheels.iter().all(|wh| wh.grounded), "all 4 wheels should be grounded: {:?}", settled.wheels);
        assert!(settled.pos[2] > 20.0 && settled.pos[2] < 80.0, "resting height z={}", settled.pos[2]);

        // Accelerate forward (+Y).
        w.set_vehicle_controls(vid, VehicleControls { throttle: 1.0, ..Default::default() });
        for _ in 0..120 {
            w.step();
        }
        let driving = w.vehicle_state(vid).expect("driving state");
        assert!(driving.pos[1] > 120.0, "buggy should accelerate along +Y, got y={}", driving.pos[1]);
        assert!(driving.speed_kmh > 10.0, "speed_kmh should exceed 10, got {}", driving.speed_kmh);
        assert!(driving.rpm > 1200.0);

        // Brake to a stop.
        w.set_vehicle_controls(vid, VehicleControls { brake: 1.0, ..Default::default() });
        for _ in 0..180 {
            w.step();
        }
        let braked = w.vehicle_state(vid).expect("braked state");
        assert!(braked.speed_kmh < driving.speed_kmh * 0.4, "braking should slow buggy: {} vs {}", braked.speed_kmh, driving.speed_kmh);
        assert!(braked.pos.iter().all(|v| v.is_finite()));
        assert!(braked.rot.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn bike_stays_upright_with_lean_gyro() {
        let mut w = flat_ground_world();
        let vid = VEHICLE_PHYS_ID_BASE + 2;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::Bike,
                mass: 240.0,
                half_extents: [18.0, 65.0, 24.0],
                com_offset: [0.0, 0.0, -8.0],
                wheels: vec![
                    WheelSpec {
                        mount: [0.0, 52.0, -14.0],
                        radius: 20.0,
                        travel: 18.0,
                        stiffness: 12_000.0,
                        damping: 1_800.0,
                        steerable: true,
                        driven: false,
                        max_steer_rad: 0.5,
                        grip: 1.8,
                    },
                    WheelSpec {
                        mount: [0.0, -52.0, -14.0],
                        radius: 20.0,
                        travel: 18.0,
                        stiffness: 12_000.0,
                        damping: 1_800.0,
                        steerable: false,
                        driven: true,
                        max_steer_rad: 0.0,
                        grip: 1.8,
                    },
                ],
                tuning: VehicleTuning {
                    engine_force: 5_500.0,
                    brake_force: 8_000.0,
                    ..Default::default()
                },
                position: [0.0, 0.0, 48.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn bike");

        w.set_vehicle_controls(vid, VehicleControls { throttle: 0.7, steer: 0.3, ..Default::default() });
        for _ in 0..120 {
            w.step();
        }
        let st = w.vehicle_state(vid).expect("bike state");
        let q = Rotation::from_xyzw(st.rot[0], st.rot[1], st.rot[2], st.rot[3]);
        let up = q * Vector::new(0.0, 0.0, 1.0);
        assert!(up.z > 0.75, "bike should stay upright while banking, up.z={}", up.z);
        assert!(st.pos[1] > 40.0, "bike should advance forward, y={}", st.pos[1]);
    }

    #[test]
    fn hover_boat_floats_at_water_equilibrium_and_thrusts() {
        let mut w = PhysWorld::new(PhysParams::default());
        w.set_water(crate::water::WaterArea::Interior, Some(100.0));
        let vid = VEHICLE_PHYS_ID_BASE + 3;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::HoverBoat,
                mass: 650.0,
                half_extents: [60.0, 110.0, 24.0],
                com_offset: [0.0, 0.0, -6.0],
                wheels: vec![],
                tuning: VehicleTuning {
                    engine_force: 8_000.0,
                    hover_height: 26.0,
                    buoyancy_strength: 1.8,
                    ..Default::default()
                },
                position: [0.0, 0.0, 130.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn boat");

        w.set_vehicle_controls(vid, VehicleControls { throttle: 0.8, ..Default::default() });
        for _ in 0..150 {
            w.step();
        }
        let st = w.vehicle_state(vid).expect("boat state");
        assert!(st.pos[2] > 95.0 && st.pos[2] < 185.0, "hover-boat should float near water z=100, got {}", st.pos[2]);
        assert!(st.pos[1] > 60.0, "hover-boat should thrust forward, y={}", st.pos[1]);
    }

    #[test]
    fn vtol_aircraft_climbs_and_hovers() {
        let mut w = flat_ground_world();
        let vid = VEHICLE_PHYS_ID_BASE + 4;
        let mass = 1200.0;
        let g_mps2 = w.params.gravity / w.params.units_per_metre;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::VtolAircraft,
                mass,
                half_extents: [80.0, 120.0, 40.0],
                com_offset: [0.0, 0.0, 0.0],
                wheels: vec![],
                tuning: VehicleTuning {
                    vtol_lift_force: mass * g_mps2 * 2.0,
                    vtol_torque: mass * 4.0,
                    engine_force: 10_000.0,
                    ..Default::default()
                },
                position: [0.0, 0.0, 60.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn vtol");

        w.set_vehicle_controls(vid, VehicleControls { lift: 0.8, throttle: 0.4, ..Default::default() });
        for _ in 0..90 {
            w.step();
        }
        let st = w.vehicle_state(vid).expect("vtol state");
        assert!(st.pos[2] > 180.0, "vtol should climb with positive lift, z={}", st.pos[2]);
        assert!(st.altitude > 100.0, "vtol altitude should reflect climb, alt={}", st.altitude);
    }

    #[test]
    fn apply_force_torque_and_impact_collection_work() {
        let mut w = flat_ground_world();
        // Place a solid wall at y = 160.
        let wall = static_box([300.0, 20.0, 200.0], layers::STATIC);
        w.add_ref(
            &RefPose {
                form_id: 99,
                position: [0.0, 160.0, 100.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                scale: 1.0,
            },
            &[wall],
        );
        w.update_queries();

        let vid = VEHICLE_PHYS_ID_BASE + 5;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::Wheeled,
                mass: 800.0,
                half_extents: [45.0, 60.0, 24.0],
                com_offset: [0.0, 0.0, 0.0],
                wheels: vec![],
                tuning: VehicleTuning {
                    impact_threshold: 50.0,
                    ..Default::default()
                },
                position: [0.0, 0.0, 40.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn");

        // Push into the wall with apply_vehicle_force & apply_vehicle_torque.
        let mut saw_wall_hit = false;
        for _ in 0..90 {
            w.apply_vehicle_force(vid, [0.0, 40_000.0, 0.0], [0.0, 0.0, 0.0]).unwrap();
            w.apply_vehicle_torque(vid, [0.0, 0.0, 500.0]).unwrap();
            w.step();
            for imp in w.drain_vehicle_impacts() {
                if imp.vehicle_id == vid && imp.hit_ref == Some(99) && imp.impulse >= 50.0 {
                    saw_wall_hit = true;
                }
            }
        }
        assert!(saw_wall_hit, "vehicle colliding with wall ref 99 should emit VehicleImpact");
        assert!(w.remove_vehicle(vid));
        assert!(w.vehicle_state(vid).is_none());
    }

    #[test]
    fn wheeled_vehicle_accelerates_smoothly_with_character_in_seat() {
        let mut w = flat_ground_world();
        let vid = VEHICLE_PHYS_ID_BASE + 6;
        w.add_vehicle(
            vid,
            VehicleSpawnSpec {
                drive_kind: DriveKind::Wheeled,
                mass: 900.0,
                half_extents: [52.0, 96.0, 28.0],
                com_offset: [0.0, 0.0, -8.0],
                wheels: buggy_wheels(),
                tuning: VehicleTuning::default(),
                position: [0.0, 0.0, 50.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
            },
        )
        .expect("spawn buggy");

        let mut ch = w.add_character(0x14, crate::CharacterParams::default(), [0.0, 0.0, 50.0]);
        w.set_vehicle_occupants(vid, [0x14]);
        w.set_vehicle_controls(vid, VehicleControls { throttle: 1.0, ..Default::default() });
        for _ in 0..120 {
            if let Some(st) = w.vehicle_state(vid) {
                // Place kinematic character capsule directly inside the chassis seat every substep.
                w.place_character(&mut ch, st.pos);
            }
            w.step();
        }
        let st = w.vehicle_state(vid).expect("driving state with occupant");
        assert!(st.pos[1] > 150.0, "occupant capsule must not impede forward drive, y={}", st.pos[1]);
        assert!(st.speed_kmh > 15.0, "speed_kmh should exceed 15 with occupant seated, got {}", st.speed_kmh);
        assert!(st.pos[2] > 15.0 && st.pos[2] < 80.0, "occupant capsule must not catapult vehicle, z={}", st.pos[2]);
    }

    #[test]
    fn huge_finite_quat_and_force_torque_rescale_without_overflow() {
        let q = sanitize_quat([1e20, 0.0, 0.0, 0.0]).expect("huge finite quat must normalize");
        let len = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
        assert!((len - 1.0).abs() < 1e-5, "expected unit quat, got {q:?}");
        assert!((q.x - 1.0).abs() < 1e-5, "expected [1,0,0,0], got {q:?}");

        let f = clamp_vec3(Vector::new(1e20, 0.0, 0.0), MAX_VEHICLE_FORCE_N);
        assert!(f.is_finite());
        assert!((f.x - MAX_VEHICLE_FORCE_N).abs() < 1.0, "got {f:?}");

        let t = clamp_vec3(Vector::new(1e20, 0.0, 0.0), MAX_VEHICLE_TORQUE_NM);
        assert!(t.is_finite());
        assert!((t.x - MAX_VEHICLE_TORQUE_NM).abs() < 1.0, "got {t:?}");
    }
}
