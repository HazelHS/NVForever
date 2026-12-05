//! Reflect the scene (#6035; docs/spec-notes/pbr-materials.md "The captured scene"): the
//! world camera's reflection cube captured from the scene around it instead of the synthetic
//! sky and room of Reflections on authored materials [design]. NVForever's own rendering:
//! the original draws no ambient reflection.
//!
//! - **Switch** ([`run_mode`]): the settings row Reflect the scene (`scene-reflections`, off
//!   in both looks, greyed without Reflections on authored materials), read once at the start
//!   (main.rs); main.rs adds [`SceneCubePlugin`] only when it is on with Reflections on
//!   authored materials and Authored materials, so off there is no camera, texture or render
//!   system. In a build with the developer aids `NVF_PLAY_DEBUG_SCENE_CUBE` overrides the
//!   row: `always` captures back to back (for measuring the cost), `0` or `off` turns it
//!   off, any other value on.
//! - **Where it acts** [design]: only once the world camera (`FlyCam`) shows its synthetic
//!   cube (nvf_assets `reflection_cube.rs`): its `ReflectionCube` filled and on the GPU and
//!   its `EnvironmentMapLight` that cube's. That is the case only with Reflections on
//!   authored materials and Authored materials on, a mount with an `_orm` set and the
//!   reflection gate installed (reflection_sky.rs `decide`). Under Physical lighting it does
//!   not act (the sky's image-based light and the cube share the environment map there,
//!   #5367; that path is left as it is). Until a full capture is filtered the synthetic cube
//!   stays bound, so a view never draws with an empty cube.
//! - **Capture** [design]: one extra `Camera3d` ([`SceneCubeCamera`], order
//!   [`CAPTURE_ORDER`], before the water mirror and the main camera) draws one face per frame
//!   into a 2D [`SIDE`] x [`SIDE`] `Rgba16Float` image (HDR, no tone mapping, no dither, no
//!   MSAA, no post effects); a render-world system recorded right after the camera driver
//!   copies that image into layer `face` of a raw cube texture ([`copy_face`]). Six frames
//!   make a full capture. The camera sees layer 0 and the flat cloud layer only: not the
//!   player's body or first-person arms, not water (whose pixel probe drives the water
//!   mirror, reflection.rs), not decals, not the volumetric clouds' layer. It opts out of the
//!   sun's shadow cascades (`NoDirectionalLightCascades`, minimap_render.rs's precedent), so
//!   the reflected world is sunlit without sun shadows and the main camera's held-cascade
//!   schedule (shadow_rate.rs) is not disturbed [design, #6035 asks the maintainer]. It has
//!   no `EnvironmentMapLight`, so authored materials it draws read no cube (no feedback;
//!   their metallic is held at 0 there, as in any view without a cube). World streaming does
//!   not count it as another camera beside the main view (world.rs `note_other_cameras`).
//! - **When** ([`refresh_reason`]): after a room is loaded (the first, an interior, a door's
//!   travel), [`SETTLE_SECS`] after that, when the eye has moved [`MOVE_REFRESH`] since the
//!   last capture, and when the synthetic cube's content was refilled since the last capture
//!   (reflection_sky.rs refills it when the hour, the weather, the room's light or its lamps
//!   moved past its steps: [`ReflectionCube::generation`] is that signal). The moved and
//!   refilled captures start at most every [`MIN_GAP_SECS`]. A capture under way is finished
//!   before the next starts; only a change of room drops it (its faces show the place left).
//! - **Filter** [design]: Bevy's runtime filter (`GeneratedEnvironmentMapLight`, bevy_pbr
//!   `light_probe/generate.rs`) on a plain entity ([`SceneCubeFilter`], no camera, no light
//!   probe, so its generated `EnvironmentMapLight` lights nothing itself). The component is
//!   put on only after the six faces are in and taken off once the render world has seen
//!   the filter run ([`observe_filter`]): Bevy filters such an entity every frame it is on.
//!   The generated specular cube (radiance levels from roughness 0 to 1, [`SIDE`] down to 1)
//!   is then bound on the world camera with the synthetic pair's black diffuse cube and the
//!   synthetic cube's intensity, so the ambient stays the game's flat colour and the units
//!   are the synthetic cube's (texel = what the main view writes before tone mapping).
//! - **Log** (grep `scene cube:`): one info line at the start and one when the capture
//!   starts (mechanism and face size); one debug line per finished refresh; an info line for
//!   each fall-back to the synthetic cube and why; the exit summary `scene cube summary: ...`.

use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::cascade::NoDirectionalLightCascades;
use bevy::light::{EnvironmentMapLight, GeneratedEnvironmentMapLight, SimulationLightSystems};
use bevy::pbr::generate::{GeneratorBindGroups, GeneratorPipelines, RenderEnvironmentMap};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{CachedPipelineState, Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension};
use bevy::render::renderer::{RenderContext, RenderGraph, RenderGraphSystems};
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::GpuImage;
use bevy::render::view::{DebandDither, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::transform::TransformSystems;
use nvf_assets::reflection_cube::{self, ReflectionCube};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use crate::fly::FlyCam;

/// The developer aid's variable (module notes, "Switch").
pub const ENV: &str = "NVF_PLAY_DEBUG_SCENE_CUBE";
/// A face's side in texels (a power of two: Bevy's filter asks it, generate.rs).
pub const SIDE: u32 = 128;
/// The capture camera's order: before the water mirror (-1), the minimap (-2) and the
/// scope's lens cameras (-4, -5), after the extra cameras (-10 and below) [design].
pub const CAPTURE_ORDER: isize = -7;
/// Distance the world camera moves from the last capture's eye before the next capture,
/// game units (Bevy's are the same, world.rs `game_to_bevy`) [design: about a room's width;
/// not tuned].
pub const MOVE_REFRESH: f32 = 256.0;
/// Real seconds after a room's first capture starts before it is captured once more: models,
/// actors and pipelines that came in after the first capture are then in it [design].
pub const SETTLE_SECS: f64 = 2.0;
/// Real seconds from the start of one capture to the earliest start of a capture for a move
/// or a refill: at most two a second [design: a capture is six frames and the filter one or
/// two more, so at 60 frames a second this keeps the camera drawing in at most about a
/// quarter of the frames while the eye keeps moving or the hour turns the light; the main
/// session's runs of 2026-12-05 measured back-to-back capture at about 5 % of the frames in
/// a Goodsprings view (2105 against 2002 frames in 15 s), so this caps it near half that].
pub const MIN_GAP_SECS: f64 = 0.5;
/// Frames to wait for a scheduled face's copy before it is drawn again [design].
const RETRY_FRAMES: u64 = 4;
/// Real seconds without an attached synthetic cube before the waiting is logged once.
const WAIT_LOG_SECS: f64 = 30.0;
const FULL: u64 = 0b11_1111;

/// How captures are started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// By [`refresh_reason`]'s rules (the row's).
    Moved,
    /// Back to back, for measuring the cost.
    Always,
}

impl Mode {
    /// The developer aid's value: none for unset, empty, `0` or `off`.
    pub fn parse(value: Option<&str>) -> Option<Mode> {
        match value.map(str::trim) {
            None | Some("") | Some("0") => None,
            Some(v) if v.eq_ignore_ascii_case("off") => None,
            Some(v) if v.eq_ignore_ascii_case("always") => Some(Mode::Always),
            Some(_) => Some(Mode::Moved),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Mode::Moved => "room load, settle, move, light change",
            Mode::Always => "always: back to back",
        }
    }
}

/// Whether the run captures the scene, and how: the developer aid's value if this build reads
/// it (`dev_aids::var`; `aid` is that value), else the row `row` (Reflect the scene), which
/// needs `reflections` (the run's Reflections on authored materials) and `authored` (its
/// Authored materials) [design]. With the aid on, the rows below are not asked: the run
/// still waits for the synthetic cube, which needs them.
pub fn run_mode(row: bool, reflections: bool, authored: bool, aid: Option<&str>) -> Option<Mode> {
    match aid {
        Some(v) => Mode::parse(Some(v)),
        None => (row && reflections && authored).then_some(Mode::Moved),
    }
}

/// Add the plugin when `mode` is some (main.rs; [`run_mode`]); `source` says what turned it
/// on, for the start's log line. With none nothing is registered.
pub fn install(app: &mut App, mode: Option<Mode>, source: &str) {
    if let Some(mode) = mode {
        app.add_plugins(SceneCubePlugin { mode, source: source.to_string() });
    }
}

/// The orientation of the camera that draws cube layer `face` (+X, -X, +Y, -Y, +Z, -Z, as
/// `reflection_cube::cube_direction` orders them): its picture's texel at (s, t) (t down the
/// rows) looks along `reflection_cube::world_direction(face, s, t)`, the world direction
/// Bevy reads that texel for. The camera looks along -Z with +Y up and +X right, and a 90
/// degree square view sees (s, -t, -1) at that texel; so the columns are right, up and back
/// (= -forward). Every one is a proper rotation: no mirrored culling is needed.
pub fn face_rotation(face: usize) -> Quat {
    let (right, up, forward) = match face {
        0 => (Vec3::Z, Vec3::Y, Vec3::X),
        1 => (Vec3::NEG_Z, Vec3::Y, Vec3::NEG_X),
        2 => (Vec3::X, Vec3::Z, Vec3::Y),
        3 => (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
        4 => (Vec3::X, Vec3::Y, Vec3::NEG_Z),
        _ => (Vec3::NEG_X, Vec3::Y, Vec3::Z),
    };
    Quat::from_mat3(&Mat3::from_cols(right, up, -forward))
}

/// Why a refresh started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The first capture of the run.
    First,
    /// A room (interior, door travel) was loaded.
    Room,
    /// [`SETTLE_SECS`] after a first or room capture.
    Settle,
    /// The eye moved [`MOVE_REFRESH`].
    Moved,
    /// The synthetic cube was refilled (the hour, the weather, the room's light).
    Light,
    /// `always`.
    Always,
}

impl Reason {
    const ALL: [Reason; 6] = [Reason::First, Reason::Room, Reason::Settle, Reason::Moved, Reason::Light, Reason::Always];
    fn name(self) -> &'static str {
        match self {
            Reason::First => "first",
            Reason::Room => "room",
            Reason::Settle => "settle",
            Reason::Moved => "moved",
            Reason::Light => "light",
            Reason::Always => "always",
        }
    }
}

/// What [`refresh_reason`] weighs, with no capture running.
#[derive(Clone, Copy, Debug, Default)]
pub struct Due {
    /// A room load not yet captured.
    pub room_pending: bool,
    /// Its cells are in.
    pub loaded: bool,
    /// No capture yet this run.
    pub first: bool,
    /// The settle time passed.
    pub settle_due: bool,
    /// The eye's distance from the last capture's.
    pub moved: f32,
    /// The synthetic cube was refilled since the last capture started.
    pub refilled: bool,
    /// Real seconds since the last capture started (infinite before the first).
    pub since_last: f64,
}

/// Whether to start a capture now (module notes, "When"): a room first, then the settle, then
/// back to back under `always`; a refill or a move only [`MIN_GAP_SECS`] after the last
/// capture started.
pub fn refresh_reason(mode: Mode, due: Due) -> Option<Reason> {
    if due.room_pending {
        return due.loaded.then_some(if due.first { Reason::First } else { Reason::Room });
    }
    if due.settle_due {
        return Some(Reason::Settle);
    }
    if mode == Mode::Always {
        return Some(Reason::Always);
    }
    if due.since_last < MIN_GAP_SECS {
        return None;
    }
    if due.refilled {
        return Some(Reason::Light);
    }
    (due.moved > MOVE_REFRESH).then_some(Reason::Moved)
}

/// The faces copied for `refresh`, from the render world's packed word (refresh << 8 | mask).
pub fn copied_mask(word: u64, refresh: u64) -> u64 {
    if word >> 8 == refresh { word & FULL } else { 0 }
}

/// The capture camera.
#[derive(Component)]
pub struct SceneCubeCamera;

/// The entity Bevy's filter runs on.
#[derive(Component)]
pub struct SceneCubeFilter;

/// What the render world reports back.
#[derive(Default)]
struct Shared {
    /// refresh << 8 | the faces copied for it.
    copied: AtomicU64,
    /// The last refresh whose filter the render world saw run.
    filtered: AtomicU64,
    /// Bevy's filter: 0 not known yet, 1 ready, 2 unavailable (no compute), 3 a pipeline
    /// failed.
    filter: AtomicU8,
}

/// The main world's order for this frame, extracted ([`extract_order`]).
#[derive(Resource, Clone, Default)]
struct Order {
    refresh: u64,
    face: Option<u8>,
    filter_refresh: Option<u64>,
    camera: Option<Entity>,
    target: Option<AssetId<Image>>,
    raw: Option<AssetId<Image>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    /// Faces asked for (a mask) and the frame the last was asked in.
    Capturing { scheduled: u64, last: u64 },
    Filtering { since: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Waiting,
    Off(&'static str),
    On,
}

#[derive(Resource)]
struct SceneCube {
    mode: Mode,
    phase: Phase,
    stage: Stage,
    shared: Arc<Shared>,
    raw: Handle<Image>,
    target: Handle<Image>,
    camera: Option<Entity>,
    filter: Option<Entity>,
    refresh: u64,
    reason: Option<Reason>,
    started_frame: u64,
    /// Real time the last capture started.
    started_at: Option<f64>,
    /// The synthetic cube's generation when the last capture started.
    generation: Option<u64>,
    eye: Vec3,
    room: Option<(Option<u32>, u64)>,
    room_pending: bool,
    settle_at: Option<f64>,
    /// A filtered capture of the current room exists.
    has_result: bool,
    /// The world camera our cube is bound on.
    bound: Option<Entity>,
    frame: u64,
    waiting_since: Option<f64>,
    told_waiting: bool,
    told_filter_wait: bool,
    // The summary's counts.
    refreshes: [u64; 6],
    faces: u64,
    retries: u64,
    fallbacks: u64,
}

impl SceneCube {
    fn new(mode: Mode, shared: Arc<Shared>) -> Self {
        SceneCube {
            mode,
            phase: Phase::Waiting,
            stage: Stage::Idle,
            shared,
            raw: Handle::default(),
            target: Handle::default(),
            camera: None,
            filter: None,
            refresh: 0,
            reason: None,
            started_frame: 0,
            started_at: None,
            generation: None,
            eye: Vec3::ZERO,
            room: None,
            room_pending: true,
            settle_at: None,
            has_result: false,
            bound: None,
            frame: 0,
            waiting_since: None,
            told_waiting: false,
            told_filter_wait: false,
            refreshes: [0; 6],
            faces: 0,
            retries: 0,
            fallbacks: 0,
        }
    }

    fn line(&self) -> String {
        match self.phase {
            Phase::Off(reason) => format!("off ({reason})"),
            Phase::Waiting => "never started (no synthetic cube attached to the world camera)".to_string(),
            Phase::On => {
                let reasons: Vec<String> = Reason::ALL.iter().zip(self.refreshes).map(|(r, n)| format!("{n} {}", r.name())).collect();
                format!(
                    "{} refreshes finished ({}), {} faces drawn, {} faces drawn again, {} fall-backs to the synthetic cube; captures on {}",
                    self.refreshes.iter().sum::<u64>(),
                    reasons.join(", "),
                    self.faces,
                    self.retries,
                    self.fallbacks,
                    self.mode.name()
                )
            }
        }
    }
}

/// The raw cube (six layers, one level; the filter's source) and the face picture.
fn images(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let mut raw = Image::new_uninit(Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 6 }, TextureDimension::D2, TextureFormat::Rgba16Float, default());
    raw.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    raw.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    let mut face = Image::new_uninit(Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba16Float, default());
    face.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
    (images.add(raw), images.add(face))
}

type World3d<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static GlobalTransform, Option<&'static ReflectionCube>, Option<&'static EnvironmentMapLight>, &'static Projection, Option<&'static DistanceFog>),
    (With<FlyCam>, With<Camera3d>, Without<SceneCubeCamera>),
>;
type Capture<'w, 's> = Query<'w, 's, (&'static mut Camera, &'static mut Transform, &'static mut GlobalTransform, &'static mut Projection, &'static mut DistanceFog), (With<SceneCubeCamera>, Without<FlyCam>)>;

/// The main world's part (module notes): wait for the synthetic cube, then schedule faces,
/// start the filter and bind its result.
#[allow(clippy::too_many_arguments)]
fn drive(
    mut commands: Commands,
    mut state: ResMut<SceneCube>,
    mut order: ResMut<SceneCubeOrder>,
    mut assets: ResMut<Assets<Image>>,
    world: World3d,
    mut capture: Capture,
    filters: Query<Option<&EnvironmentMapLight>, (With<SceneCubeFilter>, Without<FlyCam>)>,
    streamer: Option<Res<crate::world::Streamer>>,
    time: Res<Time<Real>>,
) {
    state.frame += 1;
    let frame = state.frame;
    order.0.face = None;
    order.0.filter_refresh = None;
    if let Phase::Off(_) = state.phase {
        return;
    }
    let now = time.elapsed_secs_f64();
    let fly = world.single().ok();
    // The world camera's synthetic cube and whether its light is the one bound. Not asked to
    // be `ready`: a refill of the synthetic cube makes it not ready for a frame, which must
    // not unbind the capture (the start below asks it).
    let synthetic = fly.and_then(|(_, _, cube, env, ..)| {
        let cube = cube?;
        Some((cube, env.is_some_and(|l| l.specular_map.id() == cube.specular.id())))
    });
    if state.phase == Phase::Waiting {
        if frame % 120 == 1 {
            debug!("scene cube: waiting: {} world camera(s) match, cube {:?}, filter state {}", world.iter().count(), synthetic.map(|(c, attached)| (c.ready(), c.generation(), attached)), state.shared.filter.load(Ordering::Acquire));
        }
        if nvf_assets::authored::physical_pbr() {
            state.phase = Phase::Off("Physical lighting: its sky light and the cube share the environment map, #5367; left as it is");
            info!("scene cube: falls back to the synthetic cube (Physical lighting: left as it is, #5367); nothing is captured");
            return;
        }
        match state.shared.filter.load(Ordering::Acquire) {
            2 => {
                state.phase = Phase::Off("Bevy's environment map filter is unavailable on this GPU (no compute)");
                info!("scene cube: falls back to the synthetic cube (Bevy's environment map filter is unavailable: no compute support); nothing is captured");
                return;
            }
            3 => {
                state.phase = Phase::Off("a filter pipeline failed");
                info!("scene cube: falls back to the synthetic cube (a pipeline of Bevy's environment map filter failed); nothing is captured");
                return;
            }
            0 => return,
            _ => {}
        }
        let Some((_, gt, _, _, projection, fog)) = fly.filter(|_| synthetic.is_some_and(|(cube, attached)| attached && cube.ready())) else {
            let since = *state.waiting_since.get_or_insert(now);
            if !state.told_waiting && now - since > WAIT_LOG_SECS {
                state.told_waiting = true;
                info!("scene cube: still waiting after {WAIT_LOG_SECS:.0} s: the world camera has no attached synthetic cube (Reflections on authored materials or Authored materials off, no `_orm` set in the mount, or the gate not installed); nothing is captured");
            }
            return;
        };
        let (raw, target) = images(&mut assets);
        let (near, far) = match projection {
            Projection::Perspective(p) => (p.near, p.far),
            _ => (5.0, crate::sky::OUTDOOR_FAR),
        };
        let camera = commands
            .spawn((
                Name::new("Scene cube camera"),
                SceneCubeCamera,
                Camera3d::default(),
                Camera { order: CAPTURE_ORDER, is_active: false, ..default() },
                RenderTarget::Image(target.clone().into()),
                Hdr,
                Tonemapping::None,
                // Bevy dithers only in its tone mapping pass, which this camera skips (and warns
                // about the pair otherwise).
                DebandDither::Disabled,
                Msaa::Off,
                NoDirectionalLightCascades,
                Projection::Perspective(PerspectiveProjection { fov: std::f32::consts::FRAC_PI_2, aspect_ratio: 1.0, near, far, ..default() }),
                fog.cloned().unwrap_or_else(crate::sky::initial_fog),
                // The world and the weather's flat clouds (when the volumetric clouds take
                // their place in the main view, as for the water mirror): not the water, the
                // player's body or arms, decals, the camera overlays or the volume.
                RenderLayers::from_layers(&[0, crate::volumetric_clouds::FLAT_CLOUD_LAYER]),
                Transform::from_translation(gt.translation()),
            ))
            .id();
        let filter = commands.spawn((Name::new("Scene cube filter"), SceneCubeFilter, bevy::render::sync_world::SyncToRenderWorld::default())).id();
        order.0.camera = Some(camera);
        order.0.target = Some(target.id());
        order.0.raw = Some(raw.id());
        state.raw = raw;
        state.target = target;
        state.camera = Some(camera);
        state.filter = Some(filter);
        state.phase = Phase::On;
        info!(
            "scene cube: on ({}): one camera (order {CAPTURE_ORDER}) turned to one face per frame, drawing a {SIDE}x{SIDE} Rgba16Float HDR picture copied into that layer of a {SIDE}x{SIDE} cube after the camera driver; six frames a capture; filtered by Bevy's GeneratedEnvironmentMapLight into {} radiance levels and bound on the world camera in place of the synthetic cube once filtered; no sun shadow cascades, no water, body, arms or decals in it",
            state.mode.name(),
            SIDE.trailing_zeros() + 1
        );
        return;
    }
    let Ok((mut camera, mut transform, mut global, mut projection, mut capture_fog)) = capture.single_mut() else { return };
    let Some((fly_entity, gt, _, env, fly_projection, fly_fog)) = fly else {
        camera.is_active = false;
        return;
    };
    let Some((cube, attached)) = synthetic else {
        // The world camera lost its synthetic cube (replaced, or a new camera): drop ours too
        // until the synthetic one is back.
        camera.is_active = false;
        if state.bound.is_some() {
            state.bound = None;
            state.fallbacks += 1;
            if env.is_some() {
                commands.entity(fly_entity).remove::<EnvironmentMapLight>();
            }
            info!("scene cube: falls back to the synthetic cube (the world camera's synthetic cube is gone or not yet filled)");
        }
        return;
    };
    let eye = gt.translation();
    // A room change (interior, door travel) shows the synthetic cube until the new room is
    // captured: the old capture shows another place.
    let room = streamer.as_ref().map(|s| (s.interior, s.travels));
    if room != state.room {
        let first = state.room.is_none();
        state.room = room;
        state.room_pending = true;
        state.has_result = false;
        state.settle_at = None;
        // A capture under way is dropped (its faces show the place left); a filter left on
        // would run every frame.
        if let (Stage::Filtering { .. }, Some(filter)) = (state.stage, state.filter) {
            commands.entity(filter).remove::<GeneratedEnvironmentMapLight>();
        }
        state.stage = Stage::Idle;
        if !first && state.bound.is_some() {
            commands.entity(fly_entity).insert(cube.light());
            state.bound = None;
            state.fallbacks += 1;
            info!("scene cube: falls back to the synthetic cube (the room changed) until the new room's capture is filtered");
        }
    }
    let loaded = streamer.as_ref().is_none_or(|s| s.settled && s.spawning.is_empty());
    match state.stage {
        Stage::Idle => {
            let due = Due {
                room_pending: state.room_pending,
                loaded,
                first: state.refresh == 0,
                settle_due: state.settle_at.is_some_and(|t| now >= t),
                moved: if state.has_result { eye.distance(state.eye) } else { 0.0 },
                refilled: state.has_result && state.generation.is_some_and(|g| g != cube.generation()),
                since_last: state.started_at.map_or(f64::INFINITY, |t| now - t),
            };
            if let Some(reason) = refresh_reason(state.mode, due) {
                state.refresh += 1;
                state.reason = Some(reason);
                state.started_frame = frame;
                state.started_at = Some(now);
                state.generation = Some(cube.generation());
                state.eye = eye;
                state.room_pending = false;
                state.settle_at = match reason {
                    Reason::First | Reason::Room => Some(now + SETTLE_SECS),
                    Reason::Settle => None,
                    _ => state.settle_at,
                };
                state.stage = Stage::Capturing { scheduled: 0, last: frame };
                state.told_filter_wait = false;
            }
        }
        Stage::Capturing { .. } | Stage::Filtering { .. } => {}
    }
    order.0.refresh = state.refresh;
    match state.stage {
        Stage::Idle => {
            camera.is_active = false;
            // A finished capture not yet on this world camera (a new camera entity): bind it.
            if state.has_result && state.bound != Some(fly_entity) && attached {
                bind(&mut commands, &mut state, &filters, fly_entity, cube);
            }
        }
        Stage::Capturing { mut scheduled, mut last } => {
            let copied = copied_mask(state.shared.copied.load(Ordering::Acquire), state.refresh);
            if copied == FULL {
                camera.is_active = false;
                if let Some(filter) = state.filter {
                    commands.entity(filter).insert(GeneratedEnvironmentMapLight {
                        environment_map: state.raw.clone(),
                        intensity: reflection_cube::light_unit(),
                        ..default()
                    });
                }
                state.stage = Stage::Filtering { since: frame };
                return;
            }
            if scheduled == FULL && frame - last >= RETRY_FRAMES {
                state.retries += u64::from((FULL & !copied).count_ones());
                scheduled = copied;
            }
            let Some(face) = (0..6u8).find(|f| scheduled & (1 << f) == 0) else {
                camera.is_active = false;
                return;
            };
            scheduled |= 1 << face;
            last = frame;
            state.faces += 1;
            state.stage = Stage::Capturing { scheduled, last };
            camera.is_active = true;
            *transform = Transform { translation: state.eye, rotation: face_rotation(face as usize), scale: Vec3::ONE };
            *global = GlobalTransform::from(*transform);
            if let (Projection::Perspective(p), Projection::Perspective(main)) = (&mut *projection, fly_projection) {
                if p.near != main.near || p.far != main.far {
                    p.near = main.near;
                    p.far = main.far;
                }
            }
            if let Some(f) = fly_fog {
                *capture_fog = f.clone();
            }
            order.0.face = Some(face);
        }
        Stage::Filtering { since } => {
            camera.is_active = false;
            order.0.filter_refresh = Some(state.refresh);
            if state.shared.filtered.load(Ordering::Acquire) >= state.refresh {
                if let Some(filter) = state.filter {
                    commands.entity(filter).remove::<GeneratedEnvironmentMapLight>();
                }
                state.stage = Stage::Idle;
                state.has_result = true;
                if let Some(reason) = state.reason {
                    if let Some(i) = Reason::ALL.iter().position(|r| *r == reason) {
                        state.refreshes[i] += 1;
                    }
                }
                debug!(
                    "scene cube: refresh {} done ({}; {} frames from the first face to the filter, eye {:.0?})",
                    state.refresh,
                    state.reason.map_or("?", Reason::name),
                    frame - state.started_frame,
                    eye.to_array()
                );
                if attached || state.bound == Some(fly_entity) {
                    bind(&mut commands, &mut state, &filters, fly_entity, cube);
                }
            } else if !state.told_filter_wait && frame - since > 600 {
                state.told_filter_wait = true;
                info!("scene cube: still on the synthetic cube: the filter of refresh {} has not run after 600 frames (pipelines or the blue-noise texture not ready)", state.refresh);
            }
        }
    }
}

/// Put the filtered cube on the world camera: the generated specular cube, the synthetic
/// pair's black diffuse cube, the synthetic cube's intensity (module notes).
fn bind(commands: &mut Commands, state: &mut SceneCube, filters: &Query<Option<&EnvironmentMapLight>, (With<SceneCubeFilter>, Without<FlyCam>)>, fly: Entity, cube: &ReflectionCube) {
    let Some(generated) = state.filter.and_then(|f| filters.get(f).ok().flatten()) else { return };
    commands.entity(fly).insert(EnvironmentMapLight {
        diffuse_map: cube.diffuse.clone(),
        specular_map: generated.specular_map.clone(),
        intensity: reflection_cube::light_unit(),
        ..default()
    });
    if state.bound != Some(fly) {
        info!("scene cube: bound on the world camera {fly} (refresh {}), in place of the synthetic cube", state.refresh);
    }
    state.bound = Some(fly);
}

/// The exit summary.
fn report(mut exit: MessageReader<AppExit>, state: Res<SceneCube>) {
    if exit.read().last().is_none() {
        return;
    }
    info!("scene cube summary: {}", state.line());
}

/// The main world's order (render world copy: [`Order`]).
#[derive(Resource, Default)]
struct SceneCubeOrder(Order);

#[derive(Resource)]
struct RenderShared(Arc<Shared>);

fn extract_order(source: Extract<Res<SceneCubeOrder>>, cameras: Extract<Query<RenderEntity, With<SceneCubeCamera>>>, mut order: ResMut<Order>) {
    *order = source.0.clone();
    order.camera = source.0.camera.and_then(|c| cameras.get(c).ok());
}

/// Copy this frame's face picture into its layer of the raw cube, after the camera driver
/// recorded the capture camera's passes (the copy is recorded behind them and submitted in
/// the same order), and record which faces of the refresh are in. Only when the camera was
/// drawn this frame (its extracted camera and view target are there).
fn copy_face(order: Res<Order>, shared: Res<RenderShared>, images: Res<RenderAssets<GpuImage>>, drawn: Query<(), (With<ExtractedCamera>, With<ViewTarget>)>, mut ctx: RenderContext) {
    let (Some(face), Some(camera), Some(target), Some(raw)) = (order.face, order.camera, order.target, order.raw) else { return };
    if drawn.get(camera).is_err() {
        return;
    }
    let (Some(src), Some(dst)) = (images.get(target), images.get(raw)) else { return };
    let size = Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 };
    if src.texture_descriptor.size != size || dst.texture_descriptor.size.width != SIDE || src.texture_descriptor.format != dst.texture_descriptor.format {
        return;
    }
    let mut to = dst.texture.as_image_copy();
    to.origin.z = u32::from(face);
    ctx.command_encoder().copy_texture_to_texture(src.texture.as_image_copy(), to, size);
    let word = shared.0.copied.load(Ordering::Acquire);
    let mask = copied_mask(word, order.refresh) | (1 << face);
    shared.0.copied.store(order.refresh << 8 | mask, Ordering::Release);
}

/// Whether Bevy's filter ran this frame on the raw cube: its render-world component and
/// bind groups are there and all five pipelines are compiled (generate.rs runs its passes
/// only then, between the bind groups and the camera passes). Also reports whether the
/// filter is there at all.
fn observe_filter(order: Res<Order>, shared: Res<RenderShared>, images: Res<RenderAssets<GpuImage>>, maps: Query<(&RenderEnvironmentMap, Has<GeneratorBindGroups>)>, pipelines: Option<Res<GeneratorPipelines>>, cache: Res<PipelineCache>) {
    let Some(pipelines) = pipelines else {
        shared.0.filter.store(2, Ordering::Release);
        return;
    };
    let ids = [pipelines.downsample_first, pipelines.downsample_second, pipelines.copy, pipelines.radiance, pipelines.irradiance];
    // Not yet loaded shaders are a passing state (found in the first run), not a failure.
    let failed = |id: &_| match cache.get_compute_pipeline_state(*id) {
        CachedPipelineState::Err(bevy::shader::ShaderCacheError::ShaderNotLoaded(_) | bevy::shader::ShaderCacheError::ShaderImportNotYetAvailable) => false,
        CachedPipelineState::Err(e) => {
            error!("scene cube: a filter pipeline failed: {e}");
            true
        }
        _ => false,
    };
    if ids.iter().any(failed) {
        shared.0.filter.store(3, Ordering::Release);
        return;
    }
    shared.0.filter.store(1, Ordering::Release);
    let (Some(refresh), Some(raw)) = (order.filter_refresh, order.raw) else { return };
    let Some(raw) = images.get(raw) else { return };
    let ran = ids.iter().all(|id| cache.get_compute_pipeline(*id).is_some())
        && maps.iter().any(|(map, bound)| bound && map.environment_map.texture.id() == raw.texture.id());
    if ran {
        shared.0.filtered.fetch_max(refresh, Ordering::AcqRel);
    }
}

/// The captured scene (module notes); added only by [`install`].
pub struct SceneCubePlugin {
    pub mode: Mode,
    /// What turned it on (the row, or the developer aid's value), for the start's line.
    pub source: String,
}

impl Plugin for SceneCubePlugin {
    fn build(&self, app: &mut App) {
        let shared = Arc::new(Shared::default());
        let (mode, source) = (self.mode, self.source.clone());
        app.insert_resource(SceneCube::new(mode, shared))
            .init_resource::<SceneCubeOrder>()
            .add_systems(Startup, move || info!("scene cube: switched on by {source} (captures on {}); acts once the world camera's synthetic reflection cube is attached", mode.name()))
            .add_systems(
                PostUpdate,
                drive
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::UpdateFrusta)
                    .before(SimulationLightSystems::UpdateDirectionalLightCascades),
            )
            .add_systems(Last, report);
    }

    // In `finish`: main.rs adds this plugin before DefaultPlugins, so the render app does
    // not exist yet in `build` (found in the first run: the render systems were never added).
    fn finish(&self, app: &mut App) {
        let shared = app.world().resource::<SceneCube>().shared.clone();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(RenderShared(shared))
                .init_resource::<Order>()
                .add_systems(ExtractSchedule, extract_order)
                .add_systems(Render, observe_filter.after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render))
                .add_systems(RenderGraph, copy_face.in_set(RenderGraphSystems::Render).after(camera_driver));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_assets::reflection_cube::world_direction;

    #[test]
    fn each_face_camera_looks_where_bevy_reads_its_texels() {
        for face in 0..6 {
            let r = face_rotation(face);
            for (s, t) in [(0.0, 0.0), (0.5, -0.25), (-0.75, 0.6), (0.9, 0.9)] {
                let seen = (r * Vec3::new(s, -t, -1.0)).normalize();
                let read = world_direction(face, s, t);
                assert!(seen.distance(read) < 1e-5, "face {face} at ({s}, {t}): camera {seen:?}, cube {read:?}");
            }
        }
    }

    #[test]
    fn face_rotations_are_proper() {
        for face in 0..6 {
            let m = Mat3::from_quat(face_rotation(face));
            assert!((m.determinant() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn the_switch_reads_off_moved_and_always() {
        assert_eq!(Mode::parse(None), None);
        assert_eq!(Mode::parse(Some("")), None);
        assert_eq!(Mode::parse(Some("0")), None);
        assert_eq!(Mode::parse(Some("OFF")), None);
        assert_eq!(Mode::parse(Some("1")), Some(Mode::Moved));
        assert_eq!(Mode::parse(Some("always")), Some(Mode::Always));
    }

    /// Idle and long after the last capture, nothing else due.
    fn idle() -> Due {
        Due { loaded: true, since_last: 10.0, ..Due::default() }
    }

    #[test]
    fn refreshes_wait_for_the_room_then_settle_move_or_always() {
        let m = Mode::Moved;
        assert_eq!(refresh_reason(m, Due { room_pending: true, loaded: false, first: true, ..idle() }), None, "the room's cells first");
        assert_eq!(refresh_reason(m, Due { room_pending: true, first: true, ..idle() }), Some(Reason::First));
        assert_eq!(refresh_reason(m, Due { room_pending: true, ..idle() }), Some(Reason::Room));
        assert_eq!(refresh_reason(m, Due { settle_due: true, ..idle() }), Some(Reason::Settle));
        assert_eq!(refresh_reason(m, Due { moved: MOVE_REFRESH, ..idle() }), None);
        assert_eq!(refresh_reason(m, Due { moved: MOVE_REFRESH + 1.0, ..idle() }), Some(Reason::Moved));
        assert_eq!(refresh_reason(m, idle()), None, "nothing due");
        assert_eq!(refresh_reason(Mode::Always, idle()), Some(Reason::Always));
    }

    #[test]
    fn a_refill_of_the_synthetic_cube_captures_again() {
        assert_eq!(refresh_reason(Mode::Moved, Due { refilled: true, ..idle() }), Some(Reason::Light));
        assert_eq!(refresh_reason(Mode::Moved, Due { refilled: true, moved: MOVE_REFRESH + 1.0, ..idle() }), Some(Reason::Light), "one capture for both");
        assert_eq!(refresh_reason(Mode::Moved, Due { refilled: true, room_pending: true, loaded: false, ..idle() }), None, "a room load waits for its cells, refill or not");
    }

    #[test]
    fn moves_and_refills_start_at_most_two_captures_a_second() {
        let soon = MIN_GAP_SECS - 0.01;
        assert!((MIN_GAP_SECS - 0.5).abs() < 1e-9, "about two a second");
        assert_eq!(refresh_reason(Mode::Moved, Due { moved: 10.0 * MOVE_REFRESH, since_last: soon, ..idle() }), None);
        assert_eq!(refresh_reason(Mode::Moved, Due { refilled: true, since_last: soon, ..idle() }), None);
        assert_eq!(refresh_reason(Mode::Moved, Due { moved: 10.0 * MOVE_REFRESH, since_last: MIN_GAP_SECS, ..idle() }), Some(Reason::Moved));
        // The room, the settle and the cost-measuring mode are not held back.
        assert_eq!(refresh_reason(Mode::Moved, Due { room_pending: true, since_last: 0.0, ..idle() }), Some(Reason::Room));
        assert_eq!(refresh_reason(Mode::Moved, Due { settle_due: true, since_last: 0.0, ..idle() }), Some(Reason::Settle));
        assert_eq!(refresh_reason(Mode::Always, Due { since_last: 0.0, ..idle() }), Some(Reason::Always));
        assert_eq!(refresh_reason(Mode::Moved, Due { moved: MOVE_REFRESH + 1.0, since_last: f64::INFINITY, ..idle() }), Some(Reason::Moved), "before the first capture");
    }

    #[test]
    fn the_row_is_off_by_default_and_needs_the_reflections_row() {
        assert!(!crate::graphics::Graphics::preset(crate::graphics::Preset::Vanilla).scene_reflections);
        assert!(!crate::graphics::Graphics::preset(crate::graphics::Preset::Enhanced).scene_reflections);
        assert_eq!(run_mode(false, true, true, None), None, "off by default");
        assert_eq!(run_mode(true, true, true, None), Some(Mode::Moved));
        assert_eq!(run_mode(true, false, true, None), None, "needs Reflections on authored materials");
        assert_eq!(run_mode(true, true, false, None), None, "and Authored materials");
        // The developer aid overrides the row both ways.
        assert_eq!(run_mode(false, true, true, Some("always")), Some(Mode::Always));
        assert_eq!(run_mode(false, false, false, Some("1")), Some(Mode::Moved));
        assert_eq!(run_mode(true, true, true, Some("off")), None);
    }

    #[test]
    fn off_nothing_is_registered() {
        let mut app = App::new();
        install(&mut app, None, "the row");
        assert!(!app.world().contains_resource::<SceneCube>());
        assert!(!app.world().contains_resource::<SceneCubeOrder>());
        assert!(!app.is_plugin_added::<SceneCubePlugin>());
        let mut on = App::new();
        install(&mut on, Some(Mode::Moved), "the row");
        assert!(on.is_plugin_added::<SceneCubePlugin>() && on.world().contains_resource::<SceneCube>());
    }

    #[test]
    fn copied_faces_belong_to_their_refresh() {
        assert_eq!(copied_mask(3 << 8 | 0b101, 3), 0b101);
        assert_eq!(copied_mask(3 << 8 | 0b101, 4), 0);
    }
}
