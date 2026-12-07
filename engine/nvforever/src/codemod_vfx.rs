//! Code Mods 0.2 Phase 2A `vfx-render` engine adapter (`engine/nvforever`).
//!
//! Owns per-frame `draw-beam` (capped at 256 per mod per frame), retained
//! `set-rope` (world & bone anchors), dynamic `PointLight`/`SpotLight` (with
//! flicker, per-mod quota, shadow cap), bounded CPU billboard particle emitters
//! & bursts, `ForwardDecal` spawning (with per-mod texture cache and normalized
//! PNG/DDS decoding), procedural mesh instances, and layered post-process
//! overrides (with an empty-layer fast path).

use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::pbr::decal::{ForwardDecal, ForwardDecalMaterial, ForwardDecalMaterialExt};
use bevy::prelude::*;
use nvf_play::codemod_p2a::fnv_codemod;
use fnv_codemod::modifiers::{BlendMode, LayerName, OwnerScope};
use fnv_codemod::owned_handles::{HandleKind, HandleToken};
use fnv_codemod::phase2a::{
    BeamAnchor, BeamSpec, LayerMeta, LightKind, LightSpec, MeshTransform, ParticleEmitterSpec,
    Phase2aAction, Phase2aCommand, PostProcessPatch, Rgb,
};
use fnv_codemod::ScopeEvent;
use nvf_assets::actor::LiveSkeleton;
use nvf_play::codemod_p2a::{Phase2aBridge, MAX_MOD_ASSET_BYTES};
use std::collections::{BTreeMap, HashMap};

use crate::limbs::ActorRig;
use crate::player_body::PlayerBody;
use crate::world::WorldRoot;

pub const MAX_LIGHTS_PER_MOD: usize = 64;
pub const MAX_SHADOW_CASTING_LIGHTS: usize = 8;
pub const MAX_CODEMOD_PARTICLES: usize = 1024;
pub const MAX_CODEMOD_DECALS: usize = 128;
pub const MAX_BEAMS_PER_MOD_PER_FRAME: usize = 256;
pub const MAX_DECAL_TEXTURES_PER_MOD: usize = 64;
pub const MAX_DECAL_TEXTURE_DIM: u32 = 2048;

/// Resolved post-process overrides folded from active mod layers.
/// `None` when zero layers are active (empty-layer fast path!).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolvedPostProcess {
    pub vignette_intensity: Option<f32>,
    pub chromatic_aberration: Option<f32>,
    pub radial_blur_intensity: Option<f32>,
    pub grade_tint: Option<[f32; 3]>,
    pub saturation: Option<f32>,
    pub contrast: Option<f32>,
    pub night_vision_intensity: Option<f32>,
}

#[derive(Clone, Debug)]
pub(crate) struct PostLayerEntry {
    load_ordinal: u32,
    spec: LayerMeta,
    patch: PostProcessPatch,
}

struct RopeEntry {
    spec: BeamSpec,
    entity: Entity,
    mesh: Handle<Mesh>,
}

struct LightEntry {
    spec: LightSpec,
    entity: Entity,
    casts_shadows: bool,
    age: f32,
}

struct EmitterEntry {
    spec: ParticleEmitterSpec,
    accumulator: f32,
    rng: u64,
}

struct LiveParticle {
    entity: Entity,
    material: Handle<StandardMaterial>,
    pos: Vec3,
    vel: Vec3,
    gravity: f32,
    age: f32,
    lifetime: f32,
    size_start: f32,
    size_end: f32,
    color_start: Rgb,
    color_end: Rgb,
    alpha: f32,
}

struct DecalEntry {
    entity: Entity,
    age: f32,
    lifetime_secs: f32,
}

struct MeshEntry {
    entity: Entity,
}

#[derive(Resource, Default)]
pub struct CodemodVfxState {
    frame_beams: Vec<Entity>,
    ropes: BTreeMap<(OwnerScope, HandleToken), RopeEntry>,
    lights: BTreeMap<(OwnerScope, HandleToken), LightEntry>,
    emitters: BTreeMap<(OwnerScope, HandleToken), EmitterEntry>,
    particles: Vec<LiveParticle>,
    particle_mesh: Option<Handle<Mesh>>,
    particle_tex: Option<Handle<Image>>,
    decal_tex_cache: BTreeMap<(String, String), Handle<Image>>,
    decals: BTreeMap<(OwnerScope, HandleToken), DecalEntry>,
    meshes: BTreeMap<(OwnerScope, HandleToken), MeshEntry>,
    post_layers: BTreeMap<(OwnerScope, LayerName), PostLayerEntry>,
    pub resolved_post: Option<ResolvedPostProcess>,
    pub beams_drawn: u32,
    pub lights_spawned: u32,
    pub particles_emitted: u32,
    pub decals_spawned: u32,
    pub meshes_spawned: u32,
}

impl CodemodVfxState {
    fn shadow_light_count(&self) -> usize {
        self.lights.values().filter(|l| l.casts_shadows).count()
    }

    fn mod_light_count(&self, mod_id: &str) -> usize {
        self.lights
            .keys()
            .filter(|(owner, _)| owner.mod_id.as_ref() == mod_id)
            .count()
    }
}

fn fold_opt_f32(acc: &mut Option<f32>, base: f32, val: Option<f32>, weight: f32, mode: BlendMode) {
    let Some(v) = val else { return };
    let cur = acc.unwrap_or(base);
    let next = mode.apply(f64::from(cur), f64::from(weight), f64::from(v)) as f32;
    if next.is_finite() {
        *acc = Some(next);
    }
}

fn fold_opt_rgb(acc: &mut Option<[f32; 3]>, val: Option<Rgb>, weight: f32, mode: BlendMode) {
    let Some(v) = val else { return };
    let cur = acc.unwrap_or([1.0, 1.0, 1.0]);
    let next = [
        mode.apply(f64::from(cur[0]), f64::from(weight), f64::from(v.r)) as f32,
        mode.apply(f64::from(cur[1]), f64::from(weight), f64::from(v.g)) as f32,
        mode.apply(f64::from(cur[2]), f64::from(weight), f64::from(v.b)) as f32,
    ];
    if next.iter().all(|c| c.is_finite()) {
        *acc = Some([next[0].max(0.0), next[1].max(0.0), next[2].max(0.0)]);
    }
}

pub(crate) fn fold_post_layers(
    layers: &BTreeMap<(OwnerScope, LayerName), PostLayerEntry>,
) -> Option<ResolvedPostProcess> {
    if layers.is_empty() {
        return None;
    }
    let mut ordered: Vec<(&(OwnerScope, LayerName), &PostLayerEntry)> = layers.iter().collect();
    ordered.sort_by(|((a_owner, a_name), a), ((b_owner, b_name), b)| {
        (a.spec.priority, a.load_ordinal, &a_owner.mod_id, a_name, a_owner).cmp(&(
            b.spec.priority,
            b.load_ordinal,
            &b_owner.mod_id,
            b_name,
            b_owner,
        ))
    });
    let mut out = ResolvedPostProcess::default();
    for (_, entry) in ordered {
        let w = entry.spec.weight;
        let m = entry.spec.mode;
        let p = &entry.patch;
        fold_opt_f32(&mut out.vignette_intensity, 0.0, p.vignette_intensity, w, m);
        fold_opt_f32(
            &mut out.chromatic_aberration,
            0.0,
            p.chromatic_aberration,
            w,
            m,
        );
        fold_opt_f32(
            &mut out.radial_blur_intensity,
            0.0,
            p.radial_blur_intensity,
            w,
            m,
        );
        fold_opt_rgb(&mut out.grade_tint, p.grade_tint, w, m);
        fold_opt_f32(&mut out.saturation, 1.0, p.saturation, w, m);
        fold_opt_f32(&mut out.contrast, 1.0, p.contrast, w, m);
        fold_opt_f32(
            &mut out.night_vision_intensity,
            0.0,
            p.night_vision_intensity,
            w,
            m,
        );
    }
    if let Some(ref mut v) = out.vignette_intensity {
        *v = v.clamp(0.0, 1.0);
    }
    if let Some(ref mut v) = out.chromatic_aberration {
        *v = v.clamp(0.0, 1.0);
    }
    if let Some(ref mut v) = out.radial_blur_intensity {
        *v = v.clamp(0.0, 1.0);
    }
    if let Some(ref mut v) = out.saturation {
        *v = v.clamp(0.0, 4.0);
    }
    if let Some(ref mut v) = out.contrast {
        *v = v.clamp(0.0, 4.0);
    }
    if let Some(ref mut v) = out.night_vision_intensity {
        *v = v.clamp(0.0, 1.0);
    }
    Some(out)
}

fn next_lcg(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((*state >> 40) as f32) / (1_u32 << 24) as f32
}

/// Build a segmented ribbon/tube strip mesh between `start` and `end` in Bevy
/// world coordinates with optional downward parabolic `sag`.
fn build_beam_mesh(start: Vec3, end: Vec3, width: f32, sag: f32, segments: u16) -> Mesh {
    let segs = (segments as usize).clamp(1, 64);
    let half = (width * 0.5).max(0.05);
    let delta = end - start;
    let dir = delta.normalize_or(Vec3::X);
    let up = if dir.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
    let side_a = dir.cross(up).normalize_or(Vec3::X) * half;
    let side_b = dir.cross(side_a).normalize_or(Vec3::Y) * half;

    let mut positions = Vec::with_capacity((segs + 1) * 4);
    let mut normals = Vec::with_capacity((segs + 1) * 4);
    let mut uvs = Vec::with_capacity((segs + 1) * 4);
    let mut indices = Vec::with_capacity(segs * 12);

    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let droop = -4.0 * sag * t * (1.0 - t);
        let center = start.lerp(end, t) + Vec3::new(0.0, droop, 0.0);
        for (offset, n, u) in [
            (-side_a, -side_a.normalize_or(Vec3::X), 0.0),
            (side_a, side_a.normalize_or(Vec3::X), 1.0),
            (-side_b, -side_b.normalize_or(Vec3::Y), 0.0),
            (side_b, side_b.normalize_or(Vec3::Y), 1.0),
        ] {
            positions.push((center + offset).to_array());
            normals.push(n.to_array());
            uvs.push([u, t]);
        }
    }
    for i in 0..segs {
        let base = (i * 4) as u32;
        let next = ((i + 1) * 4) as u32;
        // Ribbon A (0-1)
        indices.extend_from_slice(&[base, base + 1, next + 1, base, next + 1, next]);
        // Orthogonal Ribbon B (2-3)
        indices.extend_from_slice(&[
            base + 2,
            base + 3,
            next + 3,
            base + 2,
            next + 3,
            next + 2,
        ]);
    }
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::MAIN_WORLD | bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(bevy::mesh::Indices::U32(indices));
    mesh
}

fn beam_material(spec: &BeamSpec) -> StandardMaterial {
    let lin = LinearRgba::new(spec.color.r, spec.color.g, spec.color.b, spec.alpha);
    StandardMaterial {
        base_color: Color::LinearRgba(lin),
        emissive: if spec.emissive {
            LinearRgba::rgb(spec.color.r * 3.0, spec.color.g * 3.0, spec.color.b * 3.0)
        } else {
            LinearRgba::BLACK
        },
        alpha_mode: if spec.alpha < 0.999 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        unlit: spec.emissive,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

fn game_transform_to_bevy(tf: MeshTransform) -> Transform {
    let pos = nvf_play::space::to_bevy(tf.translation);
    let q = Quat::from_xyzw(tf.rotation[0], tf.rotation[1], tf.rotation[2], tf.rotation[3])
        .normalize();
    let bevy_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * q;
    Transform {
        translation: pos,
        rotation: bevy_rot,
        scale: Vec3::splat(tf.scale),
    }
}

fn procedural_mesh(asset: &str) -> Option<Mesh> {
    match asset {
        "procedural:box" => Some(Mesh::from(Cuboid::new(32.0, 32.0, 32.0))),
        "procedural:sphere" => Some(Mesh::from(Sphere::new(16.0))),
        "procedural:cylinder" => Some(Mesh::from(Cylinder::new(12.0, 32.0))),
        "procedural:plane" => Some(Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(32.0)))),
        _ => None,
    }
}

fn decode_mod_texture_bytes(path: &str, bytes: &[u8]) -> Option<Image> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".dds") {
        let dds = fnv_dds::Dds::parse(bytes).ok()?;
        let (w, h) = (dds.header.width, dds.header.height);
        if w == 0 || h == 0 || w > MAX_DECAL_TEXTURE_DIM || h > MAX_DECAL_TEXTURE_DIM {
            return None;
        }
        let top = dds.levels.first()?.first()?;
        let rgba = fnv_dds::decode_blocks(dds.format, w, h, top)
            .or_else(|| fnv_dds::to_rgba8(dds.format, top))?;
        let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if rgba.len() != expected {
            return None;
        }
        return Some(Image::new(
            bevy::render::render_resource::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            rgba,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        ));
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info_hdr = reader.info();
    if info_hdr.width == 0
        || info_hdr.height == 0
        || info_hdr.width > MAX_DECAL_TEXTURE_DIM
        || info_hdr.height > MAX_DECAL_TEXTURE_DIM
    {
        return None;
    }
    let mut buf = vec![0_u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.width == 0
        || info.height == 0
        || info.width > MAX_DECAL_TEXTURE_DIM
        || info.height > MAX_DECAL_TEXTURE_DIM
    {
        return None;
    }
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => buf[..info.buffer_size()]
            .iter()
            .flat_map(|&g| [g, g, g, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf[..info.buffer_size()]
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        _ => return None,
    };
    let expected = (info.width as usize)
        .checked_mul(info.height as usize)?
        .checked_mul(4)?;
    if rgba.len() != expected {
        return None;
    }
    Some(Image::new(
        bevy::render::render_resource::Extent3d {
            width: info.width,
            height: info.height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ))
}

fn load_mod_texture(
    state: &mut CodemodVfxState,
    bridge: &Phase2aBridge,
    mod_id: &str,
    path: &str,
    images: &mut Assets<Image>,
) -> Option<Handle<Image>> {
    let key = (mod_id.to_owned(), path.to_owned());
    if let Some(cached) = state.decal_tex_cache.get(&key) {
        return Some(cached.clone());
    }
    let mod_cache_count = state
        .decal_tex_cache
        .keys()
        .filter(|(m, _)| m == mod_id)
        .count();
    let bytes = bridge
        .read_mod_asset(mod_id, path, &[".dds", ".png"], MAX_MOD_ASSET_BYTES)
        .ok()?;
    let image = decode_mod_texture_bytes(path, &bytes)?;
    let handle = images.add(image);
    if mod_cache_count < MAX_DECAL_TEXTURES_PER_MOD {
        state.decal_tex_cache.insert(key, handle.clone());
    }
    Some(handle)
}

fn resolve_anchor_world(
    anchor: &BeamAnchor,
    rigs: &Query<(Entity, &ActorRig, &LiveSkeleton)>,
    player_body: Option<&PlayerBody>,
    skeletons: &Query<&LiveSkeleton>,
    globals: &Query<&GlobalTransform>,
) -> Option<Vec3> {
    match anchor {
        BeamAnchor::World(p) => Some(nvf_play::space::to_bevy(*p)),
        BeamAnchor::Bone { actor, bone } => {
            let skel = if *actor == fnv_sim::FormId::PLAYER_REF.0 {
                player_body
                    .and_then(PlayerBody::third_person_root)
                    .and_then(|e| skeletons.get(e).ok())
            } else {
                rigs.iter()
                    .find(|(_, rig, _)| rig.reference == *actor)
                    .map(|(_, _, skel)| skel)
            }?;
            let idx = skel.bone(bone)?;
            let bone_entity = skel.get(idx)?.entity;
            Some(globals.get(bone_entity).ok()?.translation())
        }
    }
}

fn spawn_one_particle(
    commands: &mut Commands,
    state: &mut CodemodVfxState,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    cam_rot: Quat,
    spec: &ParticleEmitterSpec,
    rng: &mut u64,
) {
    if state.particles.len() >= MAX_CODEMOD_PARTICLES {
        return;
    }
    let mesh = state
        .particle_mesh
        .get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0)))
        .clone();
    let tex = state
        .particle_tex
        .get_or_insert_with(|| images.add(crate::codemod_weather::soft_radial_puff_image()))
        .clone();
    let peak_alpha = spec.alpha.clamp(0.0, 0.85);
    let mat = materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(
            spec.color_start.r.clamp(0.0, 1.0),
            spec.color_start.g.clamp(0.0, 1.0),
            spec.color_start.b.clamp(0.0, 1.0),
            0.0,
        )),
        base_color_texture: Some(tex),
        emissive: LinearRgba::BLACK,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let base_pos = nvf_play::space::to_bevy(spec.position);
    let base_vel = nvf_play::space::to_bevy(spec.velocity);
    if !base_pos.is_finite() || !base_vel.is_finite() || !cam_rot.is_finite() {
        return;
    }
    let rx = (next_lcg(rng) - 0.5) * 2.0 * spec.spread_angle;
    let ry = (next_lcg(rng) - 0.5) * 2.0 * spec.spread_angle;
    let rz = (next_lcg(rng) - 0.5) * 2.0 * spec.spread_angle;
    let spread_rot = Quat::from_euler(EulerRot::YXZ, ry, rx, rz);
    let vel = spread_rot * base_vel;
    if !vel.is_finite() {
        return;
    }
    let entity = commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(base_pos)
                .with_rotation(cam_rot)
                .with_scale(Vec3::splat(spec.size_start.max(0.05))),
            NotShadowCaster,
        ))
        .id();
    state.particles.push(LiveParticle {
        entity,
        material: mat,
        pos: base_pos,
        vel,
        gravity: spec.gravity,
        age: 0.0,
        lifetime: spec.lifetime.max(0.01),
        size_start: spec.size_start,
        size_end: spec.size_end,
        color_start: spec.color_start,
        color_end: spec.color_end,
        alpha: peak_alpha,
    });
    state.particles_emitted += 1;
}

fn spawn_light_entity(commands: &mut Commands, spec: &LightSpec, casts_shadows: bool) -> Entity {
    let pos = nvf_play::space::to_bevy(spec.position);
    let color = Color::LinearRgba(LinearRgba::rgb(spec.color.r, spec.color.g, spec.color.b));
    let lumens = (spec.intensity * 80.0).clamp(0.0, 5_000_000.0);
    match spec.kind {
        LightKind::Point => commands
            .spawn((
                PointLight {
                    color,
                    intensity: lumens,
                    range: spec.radius.max(1.0),
                    shadow_maps_enabled: casts_shadows,
                    ..default()
                },
                Transform::from_translation(pos),
            ))
            .id(),
        LightKind::Spot => {
            let dir = spec
                .direction
                .map(|d| nvf_play::space::to_bevy(d).normalize_or(Vec3::NEG_Z))
                .unwrap_or(Vec3::NEG_Z);
            commands
                .spawn((
                    SpotLight {
                        color,
                        intensity: lumens,
                        range: spec.radius.max(1.0),
                        inner_angle: spec.inner_angle,
                        outer_angle: spec.outer_angle.max(spec.inner_angle + 0.01),
                        shadow_maps_enabled: casts_shadows,
                        ..default()
                    },
                    Transform::from_translation(pos).looking_to(dir, Vec3::Y),
                ))
                .id()
        }
    }
}

fn retire_vfx_handle(
    commands: &mut Commands,
    state: &mut CodemodVfxState,
    owner: &OwnerScope,
    token: HandleToken,
    kind: HandleKind,
) {
    let key = (owner.clone(), token);
    match kind {
        HandleKind::Light => {
            if let Some(entry) = state.lights.remove(&key) {
                commands.entity(entry.entity).try_despawn();
            }
        }
        HandleKind::Rope => {
            if let Some(entry) = state.ropes.remove(&key) {
                commands.entity(entry.entity).try_despawn();
            }
        }
        HandleKind::ParticleEmitter => {
            state.emitters.remove(&key);
        }
        HandleKind::Decal => {
            if let Some(entry) = state.decals.remove(&key) {
                commands.entity(entry.entity).try_despawn();
            }
        }
        HandleKind::MeshInstance => {
            if let Some(entry) = state.meshes.remove(&key) {
                commands.entity(entry.entity).try_despawn();
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
pub fn drive_vfx(
    mut commands: Commands,
    bridge: Option<Res<Phase2aBridge>>,
    mut state: ResMut<CodemodVfxState>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut decal_mats: ResMut<Assets<ForwardDecalMaterial<StandardMaterial>>>,
    mut images: ResMut<Assets<Image>>,
    cam: Query<&GlobalTransform, With<crate::FlyCam>>,
    world_root: Query<Entity, With<WorldRoot>>,
    mut point_lights: Query<&mut PointLight>,
    mut spot_lights: Query<&mut SpotLight>,
    mut transforms: Query<(&mut Transform, &mut Visibility)>,
) {
    // Expire previous frame's one-shot `draw-beam` meshes.
    for e in state.frame_beams.drain(..) {
        commands.entity(e).try_despawn();
    }

    let dt = time.delta_secs().clamp(0.0, 0.25);
    let cam_rot = cam
        .single()
        .ok()
        .map_or(Quat::IDENTITY, |gt| gt.to_scale_rotation_translation().1);

    if let Some(bridge) = bridge.as_deref() {
        let actions = bridge.drain_vfx();
        let mut post_dirty = false;
        let mut beams_this_frame: HashMap<String, usize> = HashMap::new();
        for action in actions {
            match action {
                Phase2aAction::Command(cmd) => match cmd {
                    Phase2aCommand::DrawBeam { owner, spec } => {
                        let count = beams_this_frame.entry(owner.mod_id.to_string()).or_insert(0);
                        if *count >= MAX_BEAMS_PER_MOD_PER_FRAME {
                            continue;
                        }
                        if let (BeamAnchor::World(a), BeamAnchor::World(b)) =
                            (&spec.start, &spec.end)
                        {
                            let start_b = nvf_play::space::to_bevy(*a);
                            let end_b = nvf_play::space::to_bevy(*b);
                            if !start_b.is_finite() || !end_b.is_finite() {
                                continue;
                            }
                            let mesh = meshes.add(build_beam_mesh(
                                start_b,
                                end_b,
                                spec.width,
                                spec.sag,
                                spec.segments,
                            ));
                            let mat = materials.add(beam_material(&spec));
                            let e = commands
                                .spawn((
                                    Mesh3d(mesh),
                                    MeshMaterial3d(mat),
                                    Transform::IDENTITY,
                                    NotShadowCaster,
                                ))
                                .id();
                            state.frame_beams.push(e);
                            state.beams_drawn += 1;
                            *count += 1;
                        }
                    }
                    Phase2aCommand::SetRope { owner, token, spec } => {
                        let key = (owner, token);
                        if let Some(existing) = state.ropes.get_mut(&key) {
                            existing.spec = spec;
                        } else {
                            let start = match &spec.start {
                                BeamAnchor::World(p) => nvf_play::space::to_bevy(*p),
                                BeamAnchor::Bone { .. } => Vec3::ZERO,
                            };
                            let end = match &spec.end {
                                BeamAnchor::World(p) => nvf_play::space::to_bevy(*p),
                                BeamAnchor::Bone { .. } => Vec3::Y,
                            };
                            if !start.is_finite() || !end.is_finite() {
                                continue;
                            }
                            let mesh = meshes.add(build_beam_mesh(
                                start,
                                end,
                                spec.width,
                                spec.sag,
                                spec.segments,
                            ));
                            let mat = materials.add(beam_material(&spec));
                            let entity = commands
                                .spawn((
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(mat),
                                    Transform::IDENTITY,
                                    NotShadowCaster,
                                ))
                                .id();
                            state.ropes.insert(key, RopeEntry { spec, entity, mesh });
                        }
                    }
                    Phase2aCommand::SpawnLight { owner, token, spec } => {
                        if state.mod_light_count(&owner.mod_id) >= MAX_LIGHTS_PER_MOD {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        }
                        if !nvf_play::space::to_bevy(spec.position).is_finite() {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        }
                        let casts_shadows = spec.casts_shadows
                            && state.shadow_light_count() < MAX_SHADOW_CASTING_LIGHTS;
                        let entity = spawn_light_entity(&mut commands, &spec, casts_shadows);
                        state.lights.insert(
                            (owner, token),
                            LightEntry {
                                spec,
                                entity,
                                casts_shadows,
                                age: 0.0,
                            },
                        );
                        state.lights_spawned += 1;
                    }
                    Phase2aCommand::UpdateLight { owner, token, spec } => {
                        if let Some(entry) = state.lights.get_mut(&(owner, token)) {
                            let pos = nvf_play::space::to_bevy(spec.position);
                            if !pos.is_finite() {
                                continue;
                            }
                            entry.spec = spec;
                            let color = Color::LinearRgba(LinearRgba::rgb(
                                spec.color.r,
                                spec.color.g,
                                spec.color.b,
                            ));
                            let lumens = (spec.intensity * 80.0).clamp(0.0, 5_000_000.0);
                            if let Ok((mut tf, _)) = transforms.get_mut(entry.entity) {
                                tf.translation = pos;
                                if let Some(dir) = spec.direction {
                                    let d = nvf_play::space::to_bevy(dir).normalize_or(Vec3::NEG_Z);
                                    if d.is_finite() {
                                        *tf = Transform::from_translation(pos).looking_to(d, Vec3::Y);
                                    }
                                }
                            }
                            if let Ok(mut pl) = point_lights.get_mut(entry.entity) {
                                pl.color = color;
                                pl.intensity = lumens;
                                pl.range = spec.radius.max(1.0);
                            }
                            if let Ok(mut sl) = spot_lights.get_mut(entry.entity) {
                                sl.color = color;
                                sl.intensity = lumens;
                                sl.range = spec.radius.max(1.0);
                                sl.inner_angle =
                                    spec.inner_angle.clamp(0.0, std::f32::consts::FRAC_PI_2);
                                sl.outer_angle = spec
                                    .outer_angle
                                    .clamp(sl.inner_angle, std::f32::consts::FRAC_PI_2);
                            }
                        }
                    }
                    Phase2aCommand::SpawnParticleEmitter { owner, token, spec } => {
                        let seed = token.get().wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_5A5A;
                        state.emitters.insert(
                            (owner, token),
                            EmitterEntry {
                                spec,
                                accumulator: 0.0,
                                rng: seed,
                            },
                        );
                    }
                    Phase2aCommand::BurstParticles { spec, .. } => {
                        let mut rng = 0xD1B5_4A32_D192_ED03_u64
                            ^ (state.particles_emitted as u64).wrapping_mul(0x9E37_79B9);
                        let count = spec.burst_count.min(256);
                        for _ in 0..count {
                            spawn_one_particle(
                                &mut commands,
                                &mut state,
                                &mut meshes,
                                &mut images,
                                &mut materials,
                                cam_rot,
                                &spec,
                                &mut rng,
                            );
                        }
                    }
                    Phase2aCommand::SpawnDecal { owner, token, spec } => {
                        if state.decals.len() >= MAX_CODEMOD_DECALS {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        }
                        let tex = load_mod_texture(
                            &mut state,
                            bridge,
                            &owner.mod_id,
                            &spec.texture,
                            &mut images,
                        );
                        let mat = decal_mats.add(ForwardDecalMaterial {
                            base: StandardMaterial {
                                base_color: Color::LinearRgba(LinearRgba::new(
                                    spec.color.r,
                                    spec.color.g,
                                    spec.color.b,
                                    spec.alpha,
                                )),
                                base_color_texture: tex,
                                alpha_mode: AlphaMode::Blend,
                                ..default()
                            },
                            extension: ForwardDecalMaterialExt {
                                depth_fade_factor: 4.0,
                                before_transmission: false,
                            },
                        });
                        let normal = Vec3::from_array(spec.normal).normalize_or(Vec3::Z);
                        let place = Transform {
                            translation: Vec3::from_array(spec.position),
                            rotation: Quat::from_rotation_arc(Vec3::Y, normal)
                                * Quat::from_rotation_y(spec.rotation),
                            scale: Vec3::new(spec.size, 1.0, spec.size),
                        };
                        if !place.translation.is_finite()
                            || !place.rotation.is_finite()
                            || !place.scale.is_finite()
                        {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        }
                        let entity = if let Ok(root) = world_root.single() {
                            commands
                                .spawn((
                                    ForwardDecal,
                                    MeshMaterial3d(mat),
                                    place,
                                    Visibility::default(),
                                    RenderLayers::layer(crate::decals::DECAL_LAYER),
                                    ChildOf(root),
                                ))
                                .id()
                        } else {
                            commands
                                .spawn((
                                    ForwardDecal,
                                    MeshMaterial3d(mat),
                                    place,
                                    Visibility::default(),
                                    RenderLayers::layer(crate::decals::DECAL_LAYER),
                                ))
                                .id()
                        };
                        state.decals.insert(
                            (owner, token),
                            DecalEntry {
                                entity,
                                age: 0.0,
                                lifetime_secs: spec.lifetime_secs,
                            },
                        );
                        state.decals_spawned += 1;
                    }
                    Phase2aCommand::SetPostProcessLayer {
                        owner,
                        load_ordinal,
                        spec,
                        patch,
                    } => {
                        let name = spec.name.clone();
                        state.post_layers.insert(
                            (owner, name),
                            PostLayerEntry {
                                load_ordinal,
                                spec,
                                patch,
                            },
                        );
                        post_dirty = true;
                    }
                    Phase2aCommand::ClearPostProcessLayer { owner, name } => {
                        if state.post_layers.remove(&(owner, name)).is_some() {
                            post_dirty = true;
                        }
                    }
                    Phase2aCommand::SpawnMeshInstance { owner, token, spec } => {
                        let tf = game_transform_to_bevy(spec.transform);
                        if !tf.translation.is_finite()
                            || !tf.rotation.is_finite()
                            || !tf.scale.is_finite()
                        {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        }
                        let vis = if spec.visible {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                        let Some(mesh) = procedural_mesh(&spec.asset) else {
                            bridge.report_finished_handle(owner, token);
                            continue;
                        };
                        let tint = spec.tint.unwrap_or(Rgb::new(1.0, 1.0, 1.0));
                        let mat = materials.add(StandardMaterial {
                            base_color: Color::LinearRgba(LinearRgba::rgb(tint.r, tint.g, tint.b)),
                            ..default()
                        });
                        let entity = commands
                            .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), tf, vis))
                            .id();
                        state.meshes.insert((owner, token), MeshEntry { entity });
                        state.meshes_spawned += 1;
                    }
                    Phase2aCommand::UpdateMeshInstance {
                        owner,
                        token,
                        transform,
                        visible,
                    } => {
                        let next_tf = game_transform_to_bevy(transform);
                        if !next_tf.translation.is_finite()
                            || !next_tf.rotation.is_finite()
                            || !next_tf.scale.is_finite()
                        {
                            continue;
                        }
                        if let Some(entry) = state.meshes.get(&(owner, token)) {
                            if let Ok((mut tf, mut vis)) = transforms.get_mut(entry.entity) {
                                *tf = next_tf;
                                *vis = if visible {
                                    Visibility::Inherited
                                } else {
                                    Visibility::Hidden
                                };
                            }
                        }
                    }
                    _ => {}
                },
                Phase2aAction::Scope(event) => match event {
                    ScopeEvent::LayersCleared { owner, name, .. } => {
                        if state.post_layers.remove(&(owner, name)).is_some() {
                            post_dirty = true;
                        }
                    }
                    ScopeEvent::HandlesReleased { owner, released } => {
                        for (token, res) in released {
                            retire_vfx_handle(&mut commands, &mut state, &owner, token, res.kind);
                        }
                    }
                    ScopeEvent::OwnerRetired { owner, .. } => {
                        let light_keys: Vec<_> = state
                            .lights
                            .keys()
                            .filter(|(o, _)| o == &owner)
                            .cloned()
                            .collect();
                        for (_, t) in light_keys {
                            retire_vfx_handle(
                                &mut commands,
                                &mut state,
                                &owner,
                                t,
                                HandleKind::Light,
                            );
                        }
                        let rope_keys: Vec<_> = state
                            .ropes
                            .keys()
                            .filter(|(o, _)| o == &owner)
                            .cloned()
                            .collect();
                        for (_, t) in rope_keys {
                            retire_vfx_handle(
                                &mut commands,
                                &mut state,
                                &owner,
                                t,
                                HandleKind::Rope,
                            );
                        }
                        state.emitters.retain(|(o, _), _| o != &owner);
                        let decal_keys: Vec<_> = state
                            .decals
                            .keys()
                            .filter(|(o, _)| o == &owner)
                            .cloned()
                            .collect();
                        for (_, t) in decal_keys {
                            retire_vfx_handle(
                                &mut commands,
                                &mut state,
                                &owner,
                                t,
                                HandleKind::Decal,
                            );
                        }
                        let mesh_keys: Vec<_> = state
                            .meshes
                            .keys()
                            .filter(|(o, _)| o == &owner)
                            .cloned()
                            .collect();
                        for (_, t) in mesh_keys {
                            retire_vfx_handle(
                                &mut commands,
                                &mut state,
                                &owner,
                                t,
                                HandleKind::MeshInstance,
                            );
                        }
                        state
                            .decal_tex_cache
                            .retain(|(m, _), _| m != owner.mod_id.as_ref());
                        let before = state.post_layers.len();
                        state.post_layers.retain(|(o, _), _| o != &owner);
                        if state.post_layers.len() != before {
                            post_dirty = true;
                        }
                    }
                },
            }
        }
        if post_dirty {
            state.resolved_post = fold_post_layers(&state.post_layers);
        }
    }

    // Update flickering dynamic lights.
    for entry in state.lights.values_mut() {
        entry.age += dt;
        if entry.spec.flicker_amplitude > 0.0 && entry.spec.flicker_hz > 0.0 {
            let wave = (entry.age * entry.spec.flicker_hz * std::f32::consts::TAU).sin();
            let factor = (1.0_f32 + wave * entry.spec.flicker_amplitude).max(0.0);
            let lumens = (entry.spec.intensity * 80.0 * factor).clamp(0.0, 5_000_000.0);
            if let Ok(mut pl) = point_lights.get_mut(entry.entity) {
                pl.intensity = lumens;
            }
            if let Ok(mut sl) = spot_lights.get_mut(entry.entity) {
                sl.intensity = lumens;
            }
        }
    }

    // Emit from retained particle emitters.
    let mut to_spawn: Vec<(ParticleEmitterSpec, u64)> = Vec::new();
    for emitter in state.emitters.values_mut() {
        if emitter.spec.rate <= 0.0 {
            continue;
        }
        emitter.accumulator += emitter.spec.rate * dt;
        let count = (emitter.accumulator.floor() as u32).min(16);
        emitter.accumulator -= count as f32;
        for _ in 0..count {
            let _ = next_lcg(&mut emitter.rng);
            to_spawn.push((emitter.spec.clone(), emitter.rng));
        }
    }
    for (spec, mut seed) in to_spawn {
        spawn_one_particle(
            &mut commands,
            &mut state,
            &mut meshes,
            &mut images,
            &mut materials,
            cam_rot,
            &spec,
            &mut seed,
        );
    }

    // Simulate active soft-sprite billboard particles with smooth lifetime fade.
    let mut expired_particles = Vec::new();
    state.particles.retain_mut(|p| {
        p.age += dt;
        if p.age >= p.lifetime {
            expired_particles.push(p.entity);
            return false;
        }
        p.vel.y += p.gravity * dt;
        p.pos += p.vel * dt;
        if !p.pos.is_finite() || !p.vel.is_finite() {
            expired_particles.push(p.entity);
            return false;
        }
        let t = (p.age / p.lifetime).clamp(0.0, 1.0);
        let size = p.size_start + (p.size_end - p.size_start) * t;
        let fade = (t * std::f32::consts::PI).sin().clamp(0.0, 1.0);
        if let Some(mut mat) = materials.get_mut(&p.material) {
            let r = (p.color_start.r + (p.color_end.r - p.color_start.r) * t).clamp(0.0, 1.0);
            let g = (p.color_start.g + (p.color_end.g - p.color_start.g) * t).clamp(0.0, 1.0);
            let b = (p.color_start.b + (p.color_end.b - p.color_start.b) * t).clamp(0.0, 1.0);
            mat.base_color = Color::LinearRgba(LinearRgba::new(r, g, b, p.alpha * fade));
        }
        if let Ok((mut tf, _)) = transforms.get_mut(p.entity) {
            if size.is_finite() && cam_rot.is_finite() {
                tf.translation = p.pos;
                tf.rotation = cam_rot;
                tf.scale = Vec3::splat(size.clamp(0.05, 1e5));
            }
        }
        true
    });
    for e in expired_particles {
        commands.entity(e).try_despawn();
    }

    // Age & expire timed decals, reporting expired handles back to the host.
    let mut expired_decals = Vec::new();
    for (key, entry) in &mut state.decals {
        if entry.lifetime_secs > 0.0 {
            entry.age += dt;
            if entry.age >= entry.lifetime_secs {
                expired_decals.push((key.clone(), entry.entity));
            }
        }
    }
    for (key, entity) in expired_decals {
        state.decals.remove(&key);
        commands.entity(entity).try_despawn();
        if let Some(bridge) = bridge.as_deref() {
            bridge.report_finished_handle(key.0, key.1);
        }
    }
}

/// Update retained ropes (including bone-anchored ropes) in `PostUpdate` after
/// `TransformSystems::Propagate` so bone world positions are authoritative.
pub fn update_ropes_post_propagate(
    state: Res<CodemodVfxState>,
    mut meshes: ResMut<Assets<Mesh>>,
    rigs: Query<(Entity, &ActorRig, &LiveSkeleton)>,
    player_body: Option<Res<PlayerBody>>,
    skeletons: Query<&LiveSkeleton>,
    globals: Query<&GlobalTransform>,
) {
    if state.ropes.is_empty() {
        return;
    }
    for entry in state.ropes.values() {
        let Some(start) = resolve_anchor_world(
            &entry.spec.start,
            &rigs,
            player_body.as_deref(),
            &skeletons,
            &globals,
        ) else {
            continue;
        };
        let Some(end) = resolve_anchor_world(
            &entry.spec.end,
            &rigs,
            player_body.as_deref(),
            &skeletons,
            &globals,
        ) else {
            continue;
        };
        if let Some(mut mesh) = meshes.get_mut(&entry.mesh) {
            *mesh = build_beam_mesh(
                start,
                end,
                entry.spec.width,
                entry.spec.sag,
                entry.spec.segments,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_play::codemod_p2a::fnv_codemod::modifiers::{InstanceGeneration, SessionEpoch, TierKind};

    fn owner(id: &str, gen: u64) -> OwnerScope {
        OwnerScope::new(
            SessionEpoch::FIRST,
            id,
            InstanceGeneration(gen),
            TierKind::Gameplay,
        )
    }

    #[test]
    fn empty_post_layers_take_fast_path() {
        let layers = BTreeMap::new();
        assert!(fold_post_layers(&layers).is_none());
    }

    #[test]
    fn post_process_layers_fold_deterministically() {
        let mut layers = BTreeMap::new();
        let a = owner("weather", 1);
        let name = LayerName::new("dust-vignette").unwrap();
        layers.insert(
            (a, name.clone()),
            PostLayerEntry {
                load_ordinal: 0,
                spec: LayerMeta {
                    name,
                    priority: 5,
                    weight: 0.8,
                    mode: BlendMode::Override,
                },
                patch: PostProcessPatch {
                    vignette_intensity: Some(0.5),
                    chromatic_aberration: Some(0.25),
                    saturation: Some(0.5),
                    ..default()
                },
            },
        );
        let folded = fold_post_layers(&layers).unwrap();
        assert!((folded.vignette_intensity.unwrap() - 0.4).abs() < 1e-4);
        assert!((folded.chromatic_aberration.unwrap() - 0.2).abs() < 1e-4);
        assert!((folded.saturation.unwrap() - 0.6).abs() < 1e-4);
        layers.clear();
        assert!(fold_post_layers(&layers).is_none());
    }

    #[test]
    fn beam_mesh_geometry_respects_segments_and_sag() {
        let mesh = build_beam_mesh(Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0), 2.0, 5.0, 8);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing vertex positions");
        };
        assert_eq!(pos.len(), (8 + 1) * 4);
        // Midpoint vertices (index 4 * 4 = 16) should droop by ~-5.0 on Y.
        let mid_y = (pos[16][1] + pos[17][1]) * 0.5;
        assert!((mid_y + 5.0).abs() < 1e-3, "mid_y={mid_y}");
    }

    fn encode_test_png(
        width: u32,
        height: u32,
        color_type: png::ColorType,
        depth: png::BitDepth,
        palette: Option<&[u8]>,
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(color_type);
        enc.set_depth(depth);
        if let Some(pal) = palette {
            enc.set_palette(pal);
        }
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        drop(writer);
        out
    }

    #[test]
    fn decode_mod_texture_normalizes_16bit_and_indexed_pngs_and_rejects_oversized() {
        // 16-bit RGBA PNG must strip cleanly to RGBA8 without panicking.
        let png16 = encode_test_png(
            2,
            2,
            png::ColorType::Rgba,
            png::BitDepth::Sixteen,
            None,
            &[0xFF, 0x00, 0x80, 0x00, 0x40, 0x00, 0xFF, 0x00].repeat(4),
        );
        let img16 = decode_mod_texture_bytes("assets/decals/p16.png", &png16).unwrap();
        assert_eq!(img16.width(), 2);
        assert_eq!(img16.height(), 2);
        assert_eq!(img16.data.as_deref().unwrap().len(), 16);

        // Indexed-palette PNG must expand cleanly to RGBA8.
        let pal_png = encode_test_png(
            2,
            1,
            png::ColorType::Indexed,
            png::BitDepth::Eight,
            Some(&[255, 0, 0, 0, 255, 0]),
            &[0, 1],
        );
        let img_pal = decode_mod_texture_bytes("assets/decals/pal.png", &pal_png).unwrap();
        assert_eq!(
            img_pal.data.as_deref().unwrap(),
            &[255, 0, 0, 255, 0, 255, 0, 255]
        );

        // Corrupted / oversized PNGs must return None cleanly.
        assert!(decode_mod_texture_bytes("assets/decals/bad.png", b"not a png").is_none());
        let huge_header = encode_test_png(
            MAX_DECAL_TEXTURE_DIM + 1,
            1,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            None,
            &vec![0_u8; (MAX_DECAL_TEXTURE_DIM + 1) as usize],
        );
        assert!(decode_mod_texture_bytes("assets/decals/huge.png", &huge_header).is_none());
    }
}
