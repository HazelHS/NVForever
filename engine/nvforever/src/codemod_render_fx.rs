//! Code Mods 0.3 Pillar 3 (`render-fx` / `render.shader`) engine adapter (`engine/nvforever`).
//!
//! Implements:
//! 1. **Naga-validated sandboxed WGSL post-process shaders** executed in a real Bevy
//!    `Core3dSystems::PostProcess` render pass on the main gameplay camera ONLY (never
//!    recursively on RTT cameras), with strict IR safety validation (rejecting loops,
//!    recursion, storage/workgroup/push_constant/atomic globals, extra bindings/entry
//!    points, and excessive IR complexity) and `report_finished_handle` reclamation on
//!    validation failure.
//! 2. **Secondary Render-to-Texture (RTT) `Camera3d`s** rendering into bounded
//!    `64..=512` `Rgba8UnormSrgb` `Image`s throttled at `update-hz`, wired live to both
//!    2D PiP HUD frames (`bind-render-camera-to-hud`) and in-world `.glb`/`procedural:*`
//!    mesh materials (`bind-render-camera-to-mesh`).
//! 3. **Layered PBR Material Overrides** folding deterministically from per-entity
//!    unpatched `StandardMaterial` snapshots (never compounding across frames/re-folds)
//!    and restoring exact original materials on clear or `OwnerRetired`.

use bevy::asset::{AssetId, RenderAssetUsages};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Hdr, ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::fullscreen_material::fullscreen_material_system;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
    BufferDescriptor, BufferUsages, CachedRenderPipelineId, ColorTargetState, ColorWrites,
    Extent3d, FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderStages, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use bevy::window::PrimaryWindow;
use fnv_codemod::modifiers::OwnerScope;
use fnv_codemod::owned_handles::HandleToken;
use fnv_codemod::phase2b1::Rgba;
use fnv_codemod::phase3c::{
    MaterialOverrideSpec, MaterialTarget, MAX_GLOBAL_POST_SHADERS, MAX_WGSL_SOURCE_BYTES,
};
use nvf_play::codemod_p2a::fnv_codemod;
use nvf_play::codemod_p3c::{ActiveMaterialLayer, Phase3cBridge, Phase3cEngineOp};
use nvf_play::hud::HudView;
use nvf_play::RefVisual;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::codemod_vfx::CodemodVfxState;
use crate::fly::FlyCam;
use crate::imagespace::ImageSpaceGrade;
use crate::reflection::{ReflectionCamera, WATER_LAYER};
use crate::volumetric_clouds::FLAT_CLOUD_LAYER;

/// Maximum Naga IR complexity bounds for mod post-process shaders.
pub const MAX_NAGA_FUNCTIONS: usize = 8;
pub const MAX_NAGA_STATEMENTS: usize = 512;
pub const MAX_NAGA_DYNAMIC_STATEMENTS: usize = 1024;
pub const MAX_NAGA_EXPRESSIONS: usize = 2048;
pub const MAX_NAGA_LOCAL_ARRAY_LEN: u32 = 64;
pub const MAX_NAGA_VAR_BYTES: u32 = 4096;

/// Uniform buffer size in bytes for `ModPostUniforms`:
/// `time: f32` (4) + `dt: f32` (4) + `resolution: vec2<f32>` (8) + `params: array<vec4<f32>, 8>` (128) = 144.
const MOD_POST_UNIFORM_BYTES: u64 = 144;

/// Marker component on secondary RTT cameras spawned by `render-fx`.
#[derive(Component)]
pub struct CodemodRttCamera;

/// Marker component on the HUD PiP root container for `bind-render-camera-to-hud`.
#[derive(Component)]
pub struct CodemodHudRttRoot;

// ---------------------------------------------------------------------------
// 1. Naga WGSL Static Sandbox Validator
// ---------------------------------------------------------------------------

const WGSL_PRELUDE: &str = r#"
struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct ModPostUniforms {
    time: f32,
    dt: f32,
    resolution: vec2<f32>,
    params: array<vec4<f32>, 8>,
};

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> mod_uniforms: ModPostUniforms;
"#;

const WGSL_EPILOGUE: &str = r#"
@fragment
fn fs_main(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureSample(scene_tex, scene_sampler, in.uv);
    return mod_post(in.uv, scene, mod_uniforms);
}
"#;

/// Wrap a mod's WGSL snippet in the engine-owned fullscreen post-process template
/// and statically validate it with Naga (`parse_str` + `Validator` + IR walk).
///
/// Rejects:
/// - Empty or oversized (`> 16 KiB`) snippets
/// - Mod-declared `@group`, `@binding`, `@compute`, `@vertex`, `@fragment`, `storage`,
///   `workgroup`, `push_constant`, or `atomic`
/// - Any `Statement::Loop` (for/while/loop) to prevent GPU TDR hangs
/// - Any direct or mutual recursion
/// - Any global variable outside the 3 engine-owned bindings
/// - Excessive IR complexity (`> 8` functions, `> 512` statements, `> 2048` expressions)
/// - Missing or mismatched `mod_post(vec2<f32>, vec4<f32>, ModPostUniforms) -> vec4<f32>`
pub fn validate_and_wrap_mod_post_wgsl(snippet: &str) -> Result<String, String> {
    if snippet.trim().is_empty() {
        return Err("wgsl-source cannot be empty".into());
    }
    if snippet.len() > MAX_WGSL_SOURCE_BYTES {
        return Err(format!(
            "wgsl-source length {} exceeds maximum {MAX_WGSL_SOURCE_BYTES} bytes",
            snippet.len()
        ));
    }
    // Fast-fail text guard for forbidden attributes/declarations inside the mod snippet
    // (the Naga IR walk below enforces all semantic invariants regardless of formatting).
    for forbidden in [
        "@group",
        "@binding",
        "@compute",
        "@vertex",
        "@fragment",
        "var<storage",
        "var<workgroup",
        "var<push_constant",
        "atomic<",
    ] {
        if snippet.contains(forbidden) {
            return Err(format!(
                "forbidden WGSL construct {forbidden:?} in mod post-shader"
            ));
        }
    }

    let wrapped = format!("{WGSL_PRELUDE}\n{snippet}\n{WGSL_EPILOGUE}");
    let module = naga::front::wgsl::parse_str(&wrapped)
        .map_err(|err| format!("WGSL parse error: {}", err.emit_to_string(&wrapped)))?;

    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    );
    validator
        .validate(&module)
        .map_err(|err| format!("WGSL validation error: {}", err.emit_to_string(&wrapped)))?;

    // 1. Entry points: exactly one engine-owned `fs_main` fragment entry point.
    if module.entry_points.len() != 1
        || module.entry_points[0].stage != naga::ShaderStage::Fragment
        || module.entry_points[0].name != "fs_main"
    {
        return Err("mod post-shader must not declare custom entry points".into());
    }

    // 1b. Reject pipeline-overridable constants (`override`).
    if !module.overrides.is_empty() {
        return Err("pipeline overrides (`override`) are forbidden in mod post-shaders".into());
    }

    // 2. Global variables: only the 3 engine-owned bindings (`scene_tex`, `scene_sampler`, `mod_uniforms`).
    //    Disallow `AddressSpace::Private` as well as `Storage`/`WorkGroup`/etc. to prevent
    //    private-array memory bombs.
    let mut allowed_globals = 0usize;
    for (_, gv) in module.global_variables.iter() {
        if !matches!(
            gv.space,
            naga::AddressSpace::Uniform | naga::AddressSpace::Handle
        ) {
            return Err(format!("forbidden global address space {:?}", gv.space));
        }
        if type_contains_atomic(&module, gv.ty) {
            return Err("atomic types are forbidden in mod post-shaders".into());
        }
        let is_engine_global = matches!(
            gv.name.as_deref(),
            Some("scene_tex" | "scene_sampler" | "mod_uniforms")
        );
        if is_engine_global {
            allowed_globals += 1;
        } else {
            return Err("mod post-shader cannot declare custom global variables".into());
        }
    }
    if allowed_globals != 3 {
        return Err("mod post-shader tampered with engine-owned bindings".into());
    }

    // Check all module types for atomics.
    for (ty_handle, _) in module.types.iter() {
        if type_contains_atomic(&module, ty_handle) {
            return Err("atomic types are forbidden in mod post-shaders".into());
        }
    }

    // 3. Function count cap (`module.functions` excludes entry points).
    if module.functions.len() > MAX_NAGA_FUNCTIONS {
        return Err(format!(
            "mod post-shader declares {} functions (max {MAX_NAGA_FUNCTIONS})",
            module.functions.len()
        ));
    }

    // 4. Verify `mod_post` exists with exact signature:
    //    `(vec2<f32>, vec4<f32>, ModPostUniforms) -> vec4<f32>`.
    let (mod_post_handle, mod_post_fn) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("mod_post"))
        .ok_or_else(|| "mod post-shader must define `fn mod_post(uv: vec2<f32>, scene: vec4<f32>, uniforms: ModPostUniforms) -> vec4<f32>`".to_owned())?;
    verify_mod_post_signature(&module, mod_post_fn)?;

    // 5. Walk every function body (and `fs_main`) to reject loops/discard/barrier/image-store,
    //    bound local variable arrays/bytes, measure IR complexity (including global & entry-point
    //    expressions), and collect call edges for recursion + DAG cost checks.
    let mut total_statements = 0usize;
    let mut total_expressions =
        module.global_expressions.len() + module.entry_points[0].function.expressions.len();
    let mut local_stmts: HashMap<naga::Handle<naga::Function>, usize> = HashMap::new();
    let mut call_graph: HashMap<naga::Handle<naga::Function>, Vec<naga::Handle<naga::Function>>> =
        HashMap::new();

    for (fn_handle, func) in module.functions.iter() {
        validate_local_variables(&module, func)?;
        total_expressions += func.expressions.len();
        let before = total_statements;
        let mut callees = Vec::new();
        walk_block(&func.body, &mut total_statements, &mut callees)?;
        local_stmts.insert(fn_handle, total_statements - before);
        call_graph.insert(fn_handle, callees);
    }
    validate_local_variables(&module, &module.entry_points[0].function)?;
    let mut ep_callees = Vec::new();
    walk_block(
        &module.entry_points[0].function.body,
        &mut total_statements,
        &mut ep_callees,
    )?;

    if total_statements > MAX_NAGA_STATEMENTS {
        return Err(format!(
            "mod post-shader statement count {total_statements} exceeds max {MAX_NAGA_STATEMENTS}"
        ));
    }
    if total_expressions > MAX_NAGA_EXPRESSIONS {
        return Err(format!(
            "mod post-shader expression count {total_expressions} exceeds max {MAX_NAGA_EXPRESSIONS}"
        ));
    }

    // 6. Reject any direct or mutual recursion via DFS 3-color cycle detection.
    let mut color: HashMap<naga::Handle<naga::Function>, u8> = HashMap::new();
    for (fn_handle, _) in module.functions.iter() {
        if color.get(&fn_handle).copied().unwrap_or(0) == 0
            && has_call_cycle(fn_handle, &call_graph, &mut color)
        {
            return Err("recursion is forbidden in mod post-shaders".into());
        }
    }

    // 7. Compute memoized DAG expanded statement cost to prevent exponential call-graph TDR bombs.
    let mut cost_memo: HashMap<naga::Handle<naga::Function>, usize> = HashMap::new();
    let expanded_cost = dag_statement_cost(mod_post_handle, &local_stmts, &call_graph, &mut cost_memo);
    if expanded_cost > MAX_NAGA_DYNAMIC_STATEMENTS {
        return Err(format!(
            "mod post-shader expanded DAG statement cost {expanded_cost} exceeds max {MAX_NAGA_DYNAMIC_STATEMENTS}"
        ));
    }

    Ok(wrapped)
}

fn validate_type_bounds(module: &naga::Module, ty: naga::Handle<naga::Type>) -> Result<u32, String> {
    let inner = &module.types[ty].inner;
    match inner {
        naga::TypeInner::Array { base, size, stride } => {
            let elem_count = match size {
                naga::ArraySize::Constant(n) => n.get(),
                naga::ArraySize::Pending(_) | naga::ArraySize::Dynamic => {
                    return Err("dynamic/pending arrays are forbidden in mod post-shaders".into());
                }
            };
            if elem_count > MAX_NAGA_LOCAL_ARRAY_LEN {
                return Err(format!(
                    "array length {elem_count} exceeds maximum {MAX_NAGA_LOCAL_ARRAY_LEN} in mod post-shader"
                ));
            }
            let _ = validate_type_bounds(module, *base)?;
            let total = elem_count.saturating_mul(*stride);
            if total > MAX_NAGA_VAR_BYTES {
                return Err(format!(
                    "array byte size {total} exceeds maximum {MAX_NAGA_VAR_BYTES} in mod post-shader"
                ));
            }
            Ok(total)
        }
        naga::TypeInner::Struct { members, span } => {
            for m in members {
                let _ = validate_type_bounds(module, m.ty)?;
            }
            if *span > MAX_NAGA_VAR_BYTES {
                return Err(format!(
                    "struct byte size {span} exceeds maximum {MAX_NAGA_VAR_BYTES} in mod post-shader"
                ));
            }
            Ok(*span)
        }
        _ => Ok(inner.size(module.to_ctx())),
    }
}

fn validate_local_variables(module: &naga::Module, func: &naga::Function) -> Result<(), String> {
    let mut total_bytes = 0u32;
    for (_, lv) in func.local_variables.iter() {
        let sz = validate_type_bounds(module, lv.ty)?;
        total_bytes = total_bytes.saturating_add(sz);
        if total_bytes > MAX_NAGA_VAR_BYTES {
            return Err(format!(
                "local variable memory {total_bytes} B exceeds maximum {MAX_NAGA_VAR_BYTES} B"
            ));
        }
    }
    Ok(())
}

fn dag_statement_cost(
    node: naga::Handle<naga::Function>,
    local_stmts: &HashMap<naga::Handle<naga::Function>, usize>,
    graph: &HashMap<naga::Handle<naga::Function>, Vec<naga::Handle<naga::Function>>>,
    memo: &mut HashMap<naga::Handle<naga::Function>, usize>,
) -> usize {
    if let Some(&cached) = memo.get(&node) {
        return cached;
    }
    let mut cost = local_stmts.get(&node).copied().unwrap_or(0);
    if let Some(callees) = graph.get(&node) {
        for &callee in callees {
            let sub = dag_statement_cost(callee, local_stmts, graph, memo);
            cost = cost.saturating_add(sub);
        }
    }
    memo.insert(node, cost);
    cost
}

fn type_contains_atomic(module: &naga::Module, ty: naga::Handle<naga::Type>) -> bool {
    match &module.types[ty].inner {
        naga::TypeInner::Atomic(_) => true,
        naga::TypeInner::Array { base, .. }
        | naga::TypeInner::BindingArray { base, .. }
        | naga::TypeInner::Pointer { base, .. } => type_contains_atomic(module, *base),
        naga::TypeInner::Struct { members, .. } => {
            members.iter().any(|m| type_contains_atomic(module, m.ty))
        }
        _ => false,
    }
}

fn is_vec_f32(module: &naga::Module, ty: naga::Handle<naga::Type>, size: naga::VectorSize) -> bool {
    matches!(
        module.types[ty].inner,
        naga::TypeInner::Vector {
            size: s,
            scalar: naga::Scalar {
                kind: naga::ScalarKind::Float,
                width: 4,
            },
        } if s == size
    )
}

fn verify_mod_post_signature(module: &naga::Module, func: &naga::Function) -> Result<(), String> {
    if func.arguments.len() != 3 {
        return Err(format!(
            "mod_post must take 3 arguments (uv, scene, uniforms), got {}",
            func.arguments.len()
        ));
    }
    if !is_vec_f32(module, func.arguments[0].ty, naga::VectorSize::Bi) {
        return Err("mod_post arg 0 (`uv`) must be `vec2<f32>`".into());
    }
    if !is_vec_f32(module, func.arguments[1].ty, naga::VectorSize::Quad) {
        return Err("mod_post arg 1 (`scene`) must be `vec4<f32>`".into());
    }
    if module.types[func.arguments[2].ty].name.as_deref() != Some("ModPostUniforms") {
        return Err("mod_post arg 2 (`uniforms`) must be `ModPostUniforms`".into());
    }
    let Some(res) = &func.result else {
        return Err("mod_post must return `vec4<f32>`".into());
    };
    if !is_vec_f32(module, res.ty, naga::VectorSize::Quad) {
        return Err("mod_post return type must be `vec4<f32>`".into());
    }
    Ok(())
}

fn walk_block(
    block: &naga::Block,
    stmt_count: &mut usize,
    callees: &mut Vec<naga::Handle<naga::Function>>,
) -> Result<(), String> {
    for stmt in block.iter() {
        *stmt_count += 1;
        if *stmt_count > MAX_NAGA_STATEMENTS {
            return Err(format!(
                "mod post-shader statement count exceeds max {MAX_NAGA_STATEMENTS}"
            ));
        }
        match stmt {
            naga::Statement::Loop { .. } => {
                return Err("loops (`loop`/`for`/`while`) are forbidden in mod post-shaders".into());
            }
            naga::Statement::Block(inner) => walk_block(inner, stmt_count, callees)?,
            naga::Statement::If { accept, reject, .. } => {
                walk_block(accept, stmt_count, callees)?;
                walk_block(reject, stmt_count, callees)?;
            }
            naga::Statement::Switch { cases, .. } => {
                for case in cases {
                    walk_block(&case.body, stmt_count, callees)?;
                }
            }
            naga::Statement::Call { function, .. } => {
                callees.push(*function);
            }
            naga::Statement::Atomic { .. }
            | naga::Statement::WorkGroupUniformLoad { .. }
            | naga::Statement::ControlBarrier(_)
            | naga::Statement::MemoryBarrier(_)
            | naga::Statement::ImageStore { .. }
            | naga::Statement::Kill => {
                return Err(
                    "atomic/workgroup/barrier/image-store/discard operations are forbidden in mod post-shaders"
                        .into(),
                );
            }
            _ => {}
        }
    }
    Ok(())
}

fn has_call_cycle(
    node: naga::Handle<naga::Function>,
    graph: &HashMap<naga::Handle<naga::Function>, Vec<naga::Handle<naga::Function>>>,
    color: &mut HashMap<naga::Handle<naga::Function>, u8>,
) -> bool {
    color.insert(node, 1);
    if let Some(neighbors) = graph.get(&node) {
        for &next in neighbors {
            match color.get(&next).copied().unwrap_or(0) {
                1 => return true,
                0 if has_call_cycle(next, graph, color) => return true,
                _ => {}
            }
        }
    }
    color.insert(node, 2);
    false
}

// ---------------------------------------------------------------------------
// 2. Extracted Component & Render World Post-Process Pass
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ActivePostPass {
    shader: Handle<Shader>,
    params: [f32; 32],
    time: f32,
    dt: f32,
    resolution: [f32; 2],
}

/// Extracted onto the main gameplay camera ONLY (`With<FlyCam>`, `Without<ReflectionCamera>`,
/// `Without<CodemodRttCamera>`).
#[derive(Component, Clone, Default, ExtractComponent)]
#[extract_app(RenderApp)]
struct CodemodPostShaders {
    passes: Vec<ActivePostPass>,
}

#[derive(Resource)]
struct CodemodPostPipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    vertex: bevy::render::render_resource::VertexState,
    by_shader_format: HashMap<(AssetId<Shader>, TextureFormat), CachedRenderPipelineId>,
    uniform_bufs: Vec<Buffer>,
}

fn init_codemod_post_pipeline(
    mut commands: Commands,
    device: Res<RenderDevice>,
    fullscreen: Res<FullscreenShader>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "codemod_post_fx_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer_sized(false, std::num::NonZeroU64::new(MOD_POST_UNIFORM_BYTES)),
            ),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    let mut uniform_bufs = Vec::with_capacity(MAX_GLOBAL_POST_SHADERS);
    for idx in 0..MAX_GLOBAL_POST_SHADERS {
        uniform_bufs.push(device.create_buffer(&BufferDescriptor {
            label: Some("codemod_post_fx_uniform"),
            size: MOD_POST_UNIFORM_BYTES,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        let _ = idx;
    }
    commands.insert_resource(CodemodPostPipelines {
        layout,
        sampler,
        vertex: fullscreen.to_vertex_state(),
        by_shader_format: HashMap::new(),
        uniform_bufs,
    });
}

fn prepare_codemod_post_pipelines(
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<CodemodPostPipelines>,
    views: Query<(&ExtractedView, &CodemodPostShaders)>,
) {
    let mut live_ids: BTreeSet<AssetId<Shader>> = BTreeSet::new();
    for (view, post) in &views {
        let format = view.target_format;
        for pass in post.passes.iter().take(MAX_GLOBAL_POST_SHADERS) {
            let shader_id = pass.shader.id();
            live_ids.insert(shader_id);
            let key = (shader_id, format);
            if !pipelines.by_shader_format.contains_key(&key) {
                let desc = RenderPipelineDescriptor {
                    label: Some("codemod_post_fx_pipeline".into()),
                    layout: vec![pipelines.layout.clone()],
                    vertex: pipelines.vertex.clone(),
                    fragment: Some(FragmentState {
                        shader: pass.shader.clone(),
                        entry_point: Some("fs_main".into()),
                        targets: vec![Some(ColorTargetState {
                            format,
                            blend: None,
                            write_mask: ColorWrites::ALL,
                        })],
                        ..default()
                    }),
                    ..default()
                };
                let pid = cache.queue_render_pipeline(desc);
                pipelines.by_shader_format.insert(key, pid);
            }
        }
    }
    // Hot-remove stale cached pipeline entries when shaders are unloaded/reloaded.
    pipelines
        .by_shader_format
        .retain(|(id, _), _| live_ids.contains(id));
}

fn codemod_post_pass(
    view: ViewQuery<(&ViewTarget, &ExtractedView, &CodemodPostShaders)>,
    pipelines: Res<CodemodPostPipelines>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (target, extracted, post) = view.into_inner();
    if post.passes.is_empty() {
        return;
    }
    let format = extracted.target_format;
    if !crate::ssao::format_matches(target, format) {
        return;
    }
    let layout = cache.get_bind_group_layout(&pipelines.layout);

    for (slot, pass_spec) in post.passes.iter().take(MAX_GLOBAL_POST_SHADERS).enumerate() {
        let Some(&pid) = pipelines
            .by_shader_format
            .get(&(pass_spec.shader.id(), format))
        else {
            continue;
        };
        let Some(pipeline) = cache.get_render_pipeline(pid) else {
            continue;
        };
        let Some(buf) = pipelines.uniform_bufs.get(slot) else {
            continue;
        };

        let mut bytes = [0u8; MOD_POST_UNIFORM_BYTES as usize];
        bytes[0..4].copy_from_slice(&pass_spec.time.to_le_bytes());
        bytes[4..8].copy_from_slice(&pass_spec.dt.to_le_bytes());
        bytes[8..12].copy_from_slice(&pass_spec.resolution[0].to_le_bytes());
        bytes[12..16].copy_from_slice(&pass_spec.resolution[1].to_le_bytes());
        for (i, v) in pass_spec.params.iter().enumerate() {
            let off = 16 + i * 4;
            bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        queue.write_buffer(buf, 0, &bytes);

        let post_write = target.post_process_write();
        let bind_group = device.create_bind_group(
            "codemod_post_fx_bind_group",
            &layout,
            &BindGroupEntries::sequential((
                post_write.source,
                &pipelines.sampler,
                buf.as_entire_binding(),
            )),
        );
        let mut rpass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("codemod_post_fx_pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: post_write.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rpass.set_pipeline(pipeline);
        rpass.set_bind_group(0, &bind_group, &[]);
        rpass.draw(0..3, 0..1);
    }
}

// ---------------------------------------------------------------------------
// 3. Main-World State: Post Shaders, RTT Cameras, HUD/Mesh Bindings, PBR Overrides
// ---------------------------------------------------------------------------

struct LivePostShader {
    shader_key: String,
    priority: i32,
    shader_handle: Handle<Shader>,
    params: [f32; 32],
    enabled: bool,
}

struct LiveRttCamera {
    camera_entity: Entity,
    image: Handle<Image>,
    update_hz: f32,
    accum_secs: f32,
    enabled: bool,
    rendered_once: bool,
}

struct LiveHudRtt {
    node_entity: Entity,
    cam_owner: OwnerScope,
    cam_token: HandleToken,
}

struct MeshRttBinding {
    owner: OwnerScope,
    cam_token: HandleToken,
    mesh_token: HandleToken,
    part_name: Option<String>,
    applied_entities: Vec<(Entity, Handle<StandardMaterial>)>,
}

/// Unpatched original `StandardMaterial` fields snapshotted before any override
/// so repeated folds NEVER compound and clearing restores exact original values.
#[derive(Clone, Debug)]
pub struct MaterialSnapshot {
    pub orig_handle: Handle<StandardMaterial>,
    pub cloned_handle: Handle<StandardMaterial>,
    pub base_color: Color,
    pub perceptual_roughness: f32,
    pub metallic: f32,
    pub emissive: LinearRgba,
    pub alpha_mode: AlphaMode,
}

#[derive(Resource, Default)]
pub struct CodemodRenderFxState {
    post_shaders: BTreeMap<(OwnerScope, HandleToken), LivePostShader>,
    rtt_cameras: BTreeMap<(OwnerScope, HandleToken), LiveRttCamera>,
    hud_root: Option<Entity>,
    hud_rtts: BTreeMap<(OwnerScope, HandleToken), LiveHudRtt>,
    mesh_rtt_bindings: Vec<MeshRttBinding>,
    material_snapshots: HashMap<Entity, MaterialSnapshot>,
    materials_dirty: bool,
    pending_mesh_layers: bool,
    elapsed_secs: f32,
}

fn fill_params(src: &[f32]) -> [f32; 32] {
    let mut out = [0.0f32; 32];
    for (i, &v) in src.iter().take(32).enumerate() {
        out[i] = if v.is_finite() { v } else { 0.0 };
    }
    out
}

fn rtt_camera_transform(pos: [f32; 3], rot: [f32; 4]) -> Transform {
    let translation = nvf_play::space::to_bevy(pos);
    let q = Quat::from_xyzw(rot[0], rot[1], rot[2], rot[3]);
    let q_norm = if q.length_squared() > 1e-8 && q.is_finite() {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    let z_to_y = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let bevy_rot = (z_to_y * q_norm * z_to_y.conjugate()).normalize();
    Transform {
        translation,
        rotation: bevy_rot,
        scale: Vec3::ONE,
    }
}

fn create_rtt_image(images: &mut Assets<Image>, width: u32, height: u32) -> Handle<Image> {
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage |=
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    images.add(image)
}

fn ensure_hud_rtt_root(
    commands: &mut Commands,
    state: &mut CodemodRenderFxState,
    shown: bool,
) -> Entity {
    if let Some(root) = state.hud_root {
        return root;
    }
    let root = commands
        .spawn((
            CodemodHudRttRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(205),
            if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
            Pickable::IGNORE,
        ))
        .id();
    state.hud_root = Some(root);
    root
}

fn rgba_to_color(c: Rgba) -> Color {
    Color::srgba(c.r, c.g, c.b, c.a)
}

/// Apply sorted active PBR material override layers onto a `StandardMaterial` starting
/// strictly from the unpatched [`MaterialSnapshot`] (never compounding!).
pub fn fold_material_from_snapshot(
    mat: &mut StandardMaterial,
    snap: &MaterialSnapshot,
    layers: &[&MaterialOverrideSpec],
    elapsed_secs: f32,
) {
    mat.base_color = snap.base_color;
    mat.perceptual_roughness = snap.perceptual_roughness;
    mat.metallic = snap.metallic;
    mat.emissive = snap.emissive;
    mat.alpha_mode = snap.alpha_mode;

    for spec in layers {
        if let Some(scale) = spec.roughness_scale {
            mat.perceptual_roughness = (mat.perceptual_roughness * scale).clamp(0.04, 1.0);
        }
        if let Some(metallic) = spec.metallic_override {
            mat.metallic = metallic.clamp(0.0, 1.0);
        }
        if let Some(wet) = spec.wetness {
            let w = wet.clamp(0.0, 1.0);
            mat.perceptual_roughness = mat.perceptual_roughness * (1.0 - w) + 0.08 * w;
            let s = mat.base_color.to_srgba();
            let darken = 1.0 - 0.25 * w;
            mat.base_color = Color::srgba(s.red * darken, s.green * darken, s.blue * darken, s.alpha);
        }
        if let Some(snow) = spec.snow_amount {
            let s_amt = snow.clamp(0.0, 1.0);
            let cur = mat.base_color.to_srgba();
            mat.base_color = Color::srgba(
                cur.red * (1.0 - s_amt) + 0.92 * s_amt,
                cur.green * (1.0 - s_amt) + 0.95 * s_amt,
                cur.blue * (1.0 - s_amt) + 0.98 * s_amt,
                cur.alpha,
            );
            mat.perceptual_roughness = mat.perceptual_roughness * (1.0 - s_amt) + 0.85 * s_amt;
        }
        if let Some(em) = spec.emissive_color {
            let pulse = match spec.emissive_pulse_hz {
                Some(hz) if hz > 0.0 => {
                    0.55 + 0.45 * (elapsed_secs * hz * std::f32::consts::TAU).sin()
                }
                _ => 1.0,
            };
            mat.emissive = LinearRgba::rgb(
                mat.emissive.red + em.r * pulse,
                mat.emissive.green + em.g * pulse,
                mat.emissive.blue + em.b * pulse,
            );
        }
        if let Some(dissolve) = spec.hologram_dissolve {
            let d = dissolve.clamp(0.0, 1.0);
            if d > 0.0 {
                let cur = mat.base_color.to_srgba();
                mat.alpha_mode = AlphaMode::Blend;
                mat.base_color = Color::srgba(
                    cur.red * (1.0 - 0.4 * d) + 0.1 * d,
                    cur.green * (1.0 - 0.2 * d) + 0.85 * d,
                    cur.blue * (1.0 - 0.1 * d) + 1.0 * d,
                    (cur.alpha * (1.0 - 0.65 * d)).clamp(0.15, 1.0),
                );
                mat.emissive = LinearRgba::rgb(
                    mat.emissive.red + 0.15 * d,
                    mat.emissive.green + 1.2 * d,
                    mat.emissive.blue + 1.8 * d,
                );
            }
        }
    }
}

fn collect_mesh_descendants(
    root: Entity,
    part_name: Option<&str>,
    children_q: &Query<&Children>,
    names_q: &Query<&Name>,
    mesh_mats: &Query<&MeshMaterial3d<StandardMaterial>>,
) -> Vec<Entity> {
    let mut start_roots = Vec::new();
    if let Some(target_part) = part_name {
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if names_q.get(e).is_ok_and(|n| n.as_str() == target_part) {
                start_roots.push(e);
            } else if let Ok(ch) = children_q.get(e) {
                stack.extend(ch.iter());
            }
        }
    } else {
        start_roots.push(root);
    }

    let mut out = Vec::new();
    let mut stack = start_roots;
    while let Some(e) = stack.pop() {
        if mesh_mats.get(e).is_ok() {
            out.push(e);
        }
        if let Ok(ch) = children_q.get(e) {
            stack.extend(ch.iter());
        }
    }
    out
}

fn restore_mesh_rtt_binding(
    binding: &mut MeshRttBinding,
    commands: &mut Commands,
) {
    for (entity, orig_mat) in binding.applied_entities.drain(..) {
        if let Ok(mut ec) = commands.get_entity(entity) {
            ec.insert(MeshMaterial3d(orig_mat));
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_render_fx(
    mut commands: Commands,
    bridge: Option<Res<Phase3cBridge>>,
    mut state: ResMut<CodemodRenderFxState>,
    (vfx_state, hud_view, sim, p2c): (
        Option<Res<CodemodVfxState>>,
        Option<Res<HudView>>,
        Option<Res<nvf_play::sim::SimState>>,
        Option<Res<nvf_play::codemod_p2c::Phase2cBridge>>,
    ),
    time: Res<Time>,
    mut shaders: ResMut<Assets<Shader>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut main_cams: Query<
        (Entity, Option<&mut CodemodPostShaders>, Option<&DistanceFog>),
        (With<FlyCam>, Without<ReflectionCamera>, Without<CodemodRttCamera>),
    >,
    mut rtt_cams: Query<
        (&mut Camera, &mut Projection, &mut Transform),
        (With<CodemodRttCamera>, Without<FlyCam>),
    >,
    mut hud_roots: Query<&mut Visibility, With<CodemodHudRttRoot>>,
    (children_q, names_q, mesh_mats, ref_visuals, added_refs): (
        Query<&Children>,
        Query<&Name>,
        Query<&MeshMaterial3d<StandardMaterial>>,
        Query<(Entity, &RefVisual)>,
        Query<(), Added<RefVisual>>,
    ),
) {
    let Some(bridge) = bridge else {
        return;
    };
    let dt = time.delta_secs();
    state.elapsed_secs += dt;

    let shown = hud_view.as_deref().is_none_or(|v| v.shown);
    if let Some(root) = state.hud_root {
        if let Ok(mut vis) = hud_roots.get_mut(root) {
            let want = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *vis != want {
                *vis = want;
            }
        }
    }

    let main_fog = main_cams
        .iter()
        .next()
        .and_then(|(_, _, f)| f.cloned());

    let ops = bridge.drain_engine_ops();
    for op in ops {
        match op {
            Phase3cEngineOp::RegisterPostShader { owner, token, spec } => {
                match validate_and_wrap_mod_post_wgsl(&spec.wgsl_source) {
                    Ok(wrapped_wgsl) => {
                        let path = format!("codemod://{}/{}", owner.mod_id, spec.shader_key);
                        let shader_handle = shaders.add(Shader::from_wgsl(wrapped_wgsl, path));
                        info!(
                            "render-fx[{}]: registered Naga-validated post-shader {:?} (priority {})",
                            owner.mod_id, spec.shader_key, spec.priority
                        );
                        state.post_shaders.insert(
                            (owner, token),
                            LivePostShader {
                                shader_key: spec.shader_key,
                                priority: spec.priority,
                                shader_handle,
                                params: fill_params(&spec.params),
                                enabled: true,
                            },
                        );
                    }
                    Err(err) => {
                        warn!(
                            "render-fx[{}]: rejected post-shader {:?}: {err}",
                            owner.mod_id, spec.shader_key
                        );
                        bridge.report_finished_handle(owner, token);
                    }
                }
            }
            Phase3cEngineOp::UpdatePostShaderUniforms {
                owner,
                token,
                params,
                enabled,
            } => {
                if let Some(live) = state.post_shaders.get_mut(&(owner, token)) {
                    live.params = fill_params(&params);
                    live.enabled = enabled;
                }
            }
            Phase3cEngineOp::RemovePostShader { owner, token } => {
                if let Some(live) = state.post_shaders.remove(&(owner, token)) {
                    shaders.remove(live.shader_handle.id());
                }
            }
            Phase3cEngineOp::CreateRenderCamera { owner, token, spec } => {
                let image = create_rtt_image(&mut images, spec.width, spec.height);
                let tf = rtt_camera_transform(spec.pos, spec.rot);
                let aspect = spec.width as f32 / spec.height.max(1) as f32;
                let order = -20 - (state.rtt_cameras.len() as isize);
                let mut ec = commands.spawn((
                    Name::new(format!("CodemodRttCamera {}:{}", owner.mod_id, spec.camera_key)),
                    CodemodRttCamera,
                    Camera3d::default(),
                    Camera {
                        order,
                        is_active: true,
                        ..default()
                    },
                    RenderTarget::Image(ImageRenderTarget::from(image.clone())),
                    Hdr,
                    bevy::core_pipeline::tonemapping::Tonemapping::ReinhardLuminance,
                    Msaa::Off,
                    Projection::Perspective(PerspectiveProjection {
                        fov: spec.fov_deg.to_radians(),
                        near: 5.0,
                        far: 40_000.0,
                        aspect_ratio: aspect,
                        ..default()
                    }),
                    RenderLayers::from_layers(&[0, WATER_LAYER, FLAT_CLOUD_LAYER]),
                    tf,
                ));
                if let Some(fog) = main_fog.clone() {
                    ec.insert(fog);
                }
                let camera_entity = ec.id();
                info!(
                    "render-fx[{}]: spawned RTT camera {:?} ({}x{}, {:.0} Hz)",
                    owner.mod_id, spec.camera_key, spec.width, spec.height, spec.update_hz
                );
                state.rtt_cameras.insert(
                    (owner, token),
                    LiveRttCamera {
                        camera_entity,
                        image,
                        update_hz: spec.update_hz,
                        accum_secs: 0.0,
                        enabled: true,
                        rendered_once: false,
                    },
                );
            }
            Phase3cEngineOp::UpdateRenderCamera {
                owner,
                token,
                pos,
                rot,
                fov_deg,
                enabled,
            } => {
                if let Some(live) = state.rtt_cameras.get_mut(&(owner, token)) {
                    live.enabled = enabled;
                    if let Ok((mut cam, mut proj, mut tf)) = rtt_cams.get_mut(live.camera_entity) {
                        *tf = rtt_camera_transform(pos, rot);
                        if let Projection::Perspective(p) = &mut *proj {
                            p.fov = fov_deg.to_radians();
                        }
                        if !enabled {
                            cam.is_active = false;
                        }
                    }
                }
            }
            Phase3cEngineOp::BindRenderCameraToHud {
                owner,
                hud_token,
                cam_token,
                rect,
            } => {
                let Some(cam_image) = state
                    .rtt_cameras
                    .get(&(owner.clone(), cam_token))
                    .map(|c| c.image.clone())
                else {
                    bridge.report_finished_handle(owner, hud_token);
                    continue;
                };
                let root = ensure_hud_rtt_root(&mut commands, &mut state, shown);
                let border_px = rect.border_width;
                let border_color = rect
                    .border_color
                    .map(rgba_to_color)
                    .unwrap_or(Color::srgba(0.2, 0.9, 0.4, 0.9));
                let node_entity = commands
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(rect.x * 100.0),
                            top: Val::Percent(rect.y * 100.0),
                            width: Val::Percent(rect.w * 100.0),
                            height: Val::Percent(rect.h * 100.0),
                            border: UiRect::all(Val::Px(border_px)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BorderColor::all(border_color),
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.92)),
                        ZIndex(rect.z_order),
                        Pickable::IGNORE,
                        ChildOf(root),
                    ))
                    .with_children(|parent| {
                        parent.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            ImageNode::new(cam_image),
                            Pickable::IGNORE,
                        ));
                        if let Some(label) = rect.label {
                            parent
                                .spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(4.0),
                                        top: Val::Px(3.0),
                                        padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.68)),
                                    Pickable::IGNORE,
                                ))
                                .with_children(|badge| {
                                    badge.spawn((
                                        Text::new(label),
                                        TextFont {
                                            font_size: FontSize::Px(13.0),
                                            ..default()
                                        },
                                        TextColor(Color::srgba(0.35, 1.0, 0.55, 1.0)),
                                        Pickable::IGNORE,
                                    ));
                                });
                        }
                    })
                    .id();
                state.hud_rtts.insert(
                    (owner.clone(), hud_token),
                    LiveHudRtt {
                        node_entity,
                        cam_owner: owner,
                        cam_token,
                    },
                );
            }
            Phase3cEngineOp::RemoveHudRtt { owner, hud_token } => {
                if let Some(live) = state.hud_rtts.remove(&(owner, hud_token)) {
                    commands.entity(live.node_entity).try_despawn();
                }
            }
            Phase3cEngineOp::BindRenderCameraToMesh {
                owner,
                cam_token,
                mesh_token,
                part_name,
            } => {
                // Remove any prior binding for the same (owner, mesh_token, part_name).
                let mut i = 0;
                while i < state.mesh_rtt_bindings.len() {
                    if state.mesh_rtt_bindings[i].owner == owner
                        && state.mesh_rtt_bindings[i].mesh_token == mesh_token
                        && state.mesh_rtt_bindings[i].part_name == part_name
                    {
                        let mut old = state.mesh_rtt_bindings.remove(i);
                        restore_mesh_rtt_binding(&mut old, &mut commands);
                    } else {
                        i += 1;
                    }
                }
                state.mesh_rtt_bindings.push(MeshRttBinding {
                    owner,
                    cam_token,
                    mesh_token,
                    part_name,
                    applied_entities: Vec::new(),
                });
            }
            Phase3cEngineOp::UnbindMeshRtt { owner, mesh_token } => {
                let mut i = 0;
                while i < state.mesh_rtt_bindings.len() {
                    if state.mesh_rtt_bindings[i].owner == owner
                        && state.mesh_rtt_bindings[i].mesh_token == mesh_token
                    {
                        let mut old = state.mesh_rtt_bindings.remove(i);
                        restore_mesh_rtt_binding(&mut old, &mut commands);
                    } else {
                        i += 1;
                    }
                }
            }
            Phase3cEngineOp::DestroyRenderCamera { owner, token } => {
                if let Some(live) = state.rtt_cameras.remove(&(owner.clone(), token)) {
                    commands.entity(live.camera_entity).try_despawn();
                }
                // Remove any HUD RTTs referencing this camera.
                let hud_keys: Vec<_> = state
                    .hud_rtts
                    .iter()
                    .filter(|(_, h)| h.cam_owner == owner && h.cam_token == token)
                    .map(|(k, _)| k.clone())
                    .collect();
                for k in hud_keys {
                    if let Some(h) = state.hud_rtts.remove(&k) {
                        commands.entity(h.node_entity).try_despawn();
                    }
                }
                // Restore any mesh RTT bindings referencing this camera.
                let mut i = 0;
                while i < state.mesh_rtt_bindings.len() {
                    if state.mesh_rtt_bindings[i].owner == owner
                        && state.mesh_rtt_bindings[i].cam_token == token
                    {
                        let mut old = state.mesh_rtt_bindings.remove(i);
                        restore_mesh_rtt_binding(&mut old, &mut commands);
                    } else {
                        i += 1;
                    }
                }
            }
            Phase3cEngineOp::MaterialLayersChanged => {
                state.materials_dirty = true;
            }
            Phase3cEngineOp::RetireOwner { owner } => {
                let shader_keys: Vec<_> = state
                    .post_shaders
                    .keys()
                    .filter(|(o, _)| o == &owner)
                    .cloned()
                    .collect();
                for k in shader_keys {
                    if let Some(s) = state.post_shaders.remove(&k) {
                        shaders.remove(s.shader_handle.id());
                    }
                }
                let hud_keys: Vec<_> = state
                    .hud_rtts
                    .keys()
                    .filter(|(o, _)| o == &owner)
                    .cloned()
                    .collect();
                for k in hud_keys {
                    if let Some(h) = state.hud_rtts.remove(&k) {
                        commands.entity(h.node_entity).try_despawn();
                    }
                }
                let cam_keys: Vec<_> = state
                    .rtt_cameras
                    .keys()
                    .filter(|(o, _)| o == &owner)
                    .cloned()
                    .collect();
                for k in cam_keys {
                    if let Some(c) = state.rtt_cameras.remove(&k) {
                        commands.entity(c.camera_entity).try_despawn();
                    }
                }
                let mut i = 0;
                while i < state.mesh_rtt_bindings.len() {
                    if state.mesh_rtt_bindings[i].owner == owner {
                        let mut old = state.mesh_rtt_bindings.remove(i);
                        restore_mesh_rtt_binding(&mut old, &mut commands);
                    } else {
                        i += 1;
                    }
                }
                state.materials_dirty = true;
            }
        }
    }

    // Apply any newly spawned mesh RTT bindings once their mesh root exists in `CodemodVfxState`.
    if let Some(vfx) = vfx_state.as_deref() {
        let mut to_bind: Vec<(usize, Handle<Image>, Vec<Entity>)> = Vec::new();
        for (idx, binding) in state.mesh_rtt_bindings.iter().enumerate() {
            if !binding.applied_entities.is_empty() {
                continue;
            }
            let Some(cam_image) = state
                .rtt_cameras
                .get(&(binding.owner.clone(), binding.cam_token))
                .map(|c| c.image.clone())
            else {
                continue;
            };
            let Some(root_entity) = vfx.mesh_root_entity(&binding.owner, binding.mesh_token) else {
                continue;
            };
            let targets = collect_mesh_descendants(
                root_entity,
                binding.part_name.as_deref(),
                &children_q,
                &names_q,
                &mesh_mats,
            );
            if !targets.is_empty() {
                to_bind.push((idx, cam_image, targets));
            }
        }
        for (idx, cam_image, targets) in to_bind {
            let mut applied = Vec::new();
            for entity in targets {
                if let Ok(mat_comp) = mesh_mats.get(entity) {
                    let orig = mat_comp.0.clone();
                    let rtt_mat = materials.add(StandardMaterial {
                        base_color: Color::WHITE,
                        base_color_texture: Some(cam_image.clone()),
                        emissive: LinearRgba::rgb(0.85, 0.85, 0.85),
                        emissive_texture: Some(cam_image.clone()),
                        perceptual_roughness: 0.25,
                        metallic: 0.05,
                        unlit: false,
                        ..default()
                    });
                    commands.entity(entity).insert(MeshMaterial3d(rtt_mat));
                    applied.push((entity, orig));
                }
            }
            state.mesh_rtt_bindings[idx].applied_entities = applied;
        }
    }

    // Throttle RTT cameras at `update_hz` (always render first frame so textures are never black!).
    for live in state.rtt_cameras.values_mut() {
        let Ok((mut cam, _, _)) = rtt_cams.get_mut(live.camera_entity) else {
            continue;
        };
        if !live.enabled {
            cam.is_active = false;
            continue;
        }
        let period = 1.0 / live.update_hz.max(1.0);
        if !live.rendered_once {
            cam.is_active = true;
            live.rendered_once = true;
            live.accum_secs = 0.0;
        } else {
            live.accum_secs += dt;
            if live.accum_secs >= period {
                cam.is_active = true;
                live.accum_secs %= period;
            } else {
                cam.is_active = false;
            }
        }
    }

    // Update `CodemodPostShaders` on the main gameplay camera ONLY.
    let res_px = windows
        .iter()
        .next()
        .map_or([1280.0, 720.0], |w| [w.width().max(1.0), w.height().max(1.0)]);
    let mut sorted_passes: Vec<(&OwnerScope, &LivePostShader)> = state
        .post_shaders
        .iter()
        .filter(|(_, s)| s.enabled)
        .map(|((o, _), s)| (o, s))
        .collect();
    sorted_passes.sort_by(|(oa, sa), (ob, sb)| {
        sa.priority
            .cmp(&sb.priority)
            .then_with(|| oa.mod_id.cmp(&ob.mod_id))
            .then_with(|| sa.shader_key.cmp(&sb.shader_key))
    });
    let active_passes: Vec<ActivePostPass> = sorted_passes
        .into_iter()
        .take(MAX_GLOBAL_POST_SHADERS)
        .map(|(_, s)| ActivePostPass {
            shader: s.shader_handle.clone(),
            params: s.params,
            time: state.elapsed_secs,
            dt,
            resolution: res_px,
        })
        .collect();

    for (cam_entity, existing, _) in &mut main_cams {
        match existing {
            Some(mut comp) => {
                comp.passes = active_passes.clone();
            }
            None => {
                if !active_passes.is_empty() {
                    commands.entity(cam_entity).insert(CodemodPostShaders {
                        passes: active_passes.clone(),
                    });
                }
            }
        }
    }

    // Always prune despawned entities from `material_snapshots` so cloned materials never leak.
    let dead_snapshots: Vec<Entity> = state
        .material_snapshots
        .keys()
        .copied()
        .filter(|&e| mesh_mats.get(e).is_err())
        .collect();
    for dead in dead_snapshots {
        if let Some(snap) = state.material_snapshots.remove(&dead) {
            materials.remove(snap.cloned_handle.id());
        }
    }

    // Layered PBR material overrides: fold from unpatched snapshots when dirty, pulsing,
    // waiting on a late-spawned mesh, or when newly streamed `RefVisual`s appear.
    let active_layers: Vec<ActiveMaterialLayer> = bridge.active_material_layers();
    let has_pulsing = active_layers
        .iter()
        .any(|l| l.spec.emissive_pulse_hz.is_some_and(|hz| hz > 0.0));
    let has_new_refs = !active_layers.is_empty() && !added_refs.is_empty();
    if state.materials_dirty
        || has_pulsing
        || state.pending_mesh_layers
        || has_new_refs
        || (!active_layers.is_empty() && state.material_snapshots.is_empty())
    {
        state.materials_dirty = false;
        state.pending_mesh_layers = false;
        let mut entity_layers: HashMap<Entity, Vec<&MaterialOverrideSpec>> = HashMap::new();

        for layer in &active_layers {
            let mut matched = Vec::new();
            match layer.spec.target {
                MaterialTarget::MeshHandle(mesh_token) => {
                    if let Some(vfx) = vfx_state.as_deref() {
                        if let Some(root) = vfx.mesh_root_entity(&layer.owner, mesh_token) {
                            matched.extend(collect_mesh_descendants(
                                root,
                                None,
                                &children_q,
                                &names_q,
                                &mesh_mats,
                            ));
                        }
                    }
                    if matched.is_empty() {
                        state.pending_mesh_layers = true;
                    }
                }
                MaterialTarget::WorldRef(ref_id) => {
                    let resolved = p2c.as_deref().map_or(ref_id, |b| b.resolve_world_ref(ref_id));
                    for (e, rv) in &ref_visuals {
                        if rv.0 == resolved {
                            matched.extend(collect_mesh_descendants(
                                e,
                                None,
                                &children_q,
                                &names_q,
                                &mesh_mats,
                            ));
                        }
                    }
                }
                MaterialTarget::Form(form_id) => {
                    if let Some(sim_state) = sim.as_deref() {
                        for (e, rv) in &ref_visuals {
                            if sim_state
                                .refs
                                .get(fnv_sim::FormId(rv.0))
                                .is_some_and(|r| r.base.0 == form_id)
                            {
                                matched.extend(collect_mesh_descendants(
                                    e,
                                    None,
                                    &children_q,
                                    &names_q,
                                    &mesh_mats,
                                ));
                            }
                        }
                    }
                }
                MaterialTarget::GlobalWetness => {
                    for (e, _) in &ref_visuals {
                        matched.extend(collect_mesh_descendants(
                            e,
                            None,
                            &children_q,
                            &names_q,
                            &mesh_mats,
                        ));
                    }
                }
            }
            for e in matched {
                entity_layers.entry(e).or_default().push(&layer.spec);
            }
        }

        // Restore any snapshotted entity no longer targeted by any active layer.
        let to_restore: Vec<Entity> = state
            .material_snapshots
            .keys()
            .copied()
            .filter(|e| !entity_layers.contains_key(e))
            .collect();
        for entity in to_restore {
            if let Some(snap) = state.material_snapshots.remove(&entity) {
                if let Ok(mut ec) = commands.get_entity(entity) {
                    ec.insert(MeshMaterial3d(snap.orig_handle));
                }
                materials.remove(snap.cloned_handle.id());
            }
        }

        // Snapshot & fold each targeted entity from its unpatched baseline.
        let elapsed = state.elapsed_secs;
        for (entity, specs) in entity_layers {
            if let std::collections::hash_map::Entry::Vacant(e) = state.material_snapshots.entry(entity) {
                let Ok(mat_comp) = mesh_mats.get(entity) else {
                    continue;
                };
                let orig_handle = mat_comp.0.clone();
                let Some(orig_mat) = materials.get(&orig_handle).cloned() else {
                    continue;
                };
                let snap = MaterialSnapshot {
                    base_color: orig_mat.base_color,
                    perceptual_roughness: orig_mat.perceptual_roughness,
                    metallic: orig_mat.metallic,
                    emissive: orig_mat.emissive,
                    alpha_mode: orig_mat.alpha_mode,
                    orig_handle,
                    cloned_handle: materials.add(orig_mat),
                };
                commands
                    .entity(entity)
                    .insert(MeshMaterial3d(snap.cloned_handle.clone()));
                e.insert(snap);
            }
            if let Some(snap) = state.material_snapshots.get(&entity) {
                if let Some(mut mat) = materials.get_mut(&snap.cloned_handle) {
                    fold_material_from_snapshot(&mut mat, snap, &specs, elapsed);
                }
            }
        }
    }
}

/// Bevy plugin wiring Code Mods 0.3 Pillar 3 (`render-fx`).
pub struct CodemodRenderFxPlugin;

impl Plugin for CodemodRenderFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CodemodRenderFxState>()
            .add_plugins(ExtractComponentPlugin::<CodemodPostShaders>::default())
            .add_systems(PostUpdate, sync_render_fx);

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_codemod_post_pipeline)
            .add_systems(
                Render,
                prepare_codemod_post_pipelines.in_set(RenderSystems::Prepare),
            )
            .add_systems(
                Core3d,
                codemod_post_pass
                    .in_set(Core3dSystems::PostProcess)
                    .after(tonemapping)
                    .after(fullscreen_material_system::<ImageSpaceGrade>),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_CRT_SHADER: &str = r#"
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    let strength = clamp(u.params[0].x, 0.0, 1.0);
    let scan = 0.92 + 0.08 * sin(uv.y * u.resolution.y * 1.5);
    let graded = vec3<f32>(scene.r * 0.85, scene.g * 1.15, scene.b * 0.95) * scan;
    return vec4<f32>(mix(scene.rgb, graded, strength), scene.a);
}
"#;

    #[test]
    fn naga_validator_accepts_valid_crt_post_shader() {
        let wrapped = validate_and_wrap_mod_post_wgsl(VALID_CRT_SHADER)
            .expect("valid CRT shader should pass Naga sandbox validation");
        assert!(wrapped.contains("fn fs_main"));
        assert!(wrapped.contains("fn mod_post"));
    }

    #[test]
    fn naga_validator_rejects_syntax_error() {
        let err = validate_and_wrap_mod_post_wgsl("fn mod_post( { broken wgsl")
            .expect_err("syntax error must be rejected");
        assert!(err.contains("WGSL parse error"));
    }

    #[test]
    fn naga_validator_rejects_loops_to_prevent_gpu_tdr() {
        let infinite_loop = r#"
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    var x: f32 = 0.0;
    loop {
        x = x + 1.0;
        if (x > 10.0) { break; }
    }
    return scene;
}
"#;
        let err = validate_and_wrap_mod_post_wgsl(infinite_loop)
            .expect_err("loop must be rejected");
        assert!(err.contains("loops"), "unexpected error: {err}");

        let for_loop = r#"
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    var acc: f32 = 0.0;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        acc = acc + 0.1;
    }
    return vec4<f32>(scene.rgb + acc, scene.a);
}
"#;
        let err = validate_and_wrap_mod_post_wgsl(for_loop)
            .expect_err("for loop lowers to Statement::Loop and must be rejected");
        assert!(err.contains("loops"), "unexpected error: {err}");
    }

    #[test]
    fn naga_validator_rejects_storage_extra_binding_and_entry_point() {
        let storage = r#"
@group(1) @binding(0) var<storage, read_write> bad: array<u32>;
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    return scene;
}
"#;
        assert!(validate_and_wrap_mod_post_wgsl(storage).is_err());

        let compute_ep = r#"
@compute @workgroup_size(1)
fn evil() {}
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    return scene;
}
"#;
        assert!(validate_and_wrap_mod_post_wgsl(compute_ep).is_err());
    }

    #[test]
    fn naga_validator_rejects_oversized_and_wrong_signature() {
        let huge = " ".repeat(MAX_WGSL_SOURCE_BYTES + 1);
        assert!(validate_and_wrap_mod_post_wgsl(&huge).is_err());

        let wrong_sig = r#"
fn mod_post(uv: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(uv, 0.0, 1.0);
}
"#;
        assert!(validate_and_wrap_mod_post_wgsl(wrong_sig).is_err());
    }

    #[test]
    fn material_fold_from_snapshot_never_compounds_and_restores_exact_baseline() {
        let orig = StandardMaterial {
            base_color: Color::srgba(0.8, 0.6, 0.4, 1.0),
            perceptual_roughness: 0.7,
            metallic: 0.1,
            emissive: LinearRgba::BLACK,
            alpha_mode: AlphaMode::Opaque,
            ..default()
        };
        let snap = MaterialSnapshot {
            orig_handle: Handle::default(),
            cloned_handle: Handle::default(),
            base_color: orig.base_color,
            perceptual_roughness: orig.perceptual_roughness,
            metallic: orig.metallic,
            emissive: orig.emissive,
            alpha_mode: orig.alpha_mode,
        };
        let layer = MaterialOverrideSpec {
            target: MaterialTarget::GlobalWetness,
            roughness_scale: Some(0.5),
            metallic_override: Some(0.4),
            wetness: Some(0.5),
            snow_amount: None,
            emissive_color: Some(Rgba {
                r: 0.0,
                g: 1.0,
                b: 1.2,
                a: 1.0,
            }),
            emissive_pulse_hz: None,
            hologram_dissolve: Some(0.5),
        };
        let mut mat = orig.clone();
        fold_material_from_snapshot(&mut mat, &snap, &[&layer], 1.0);
        let first_roughness = mat.perceptual_roughness;
        let first_color = mat.base_color;
        let first_emissive = mat.emissive;

        // Re-folding 10 times must produce bit-identical results (zero compounding!).
        for _ in 0..10 {
            fold_material_from_snapshot(&mut mat, &snap, &[&layer], 1.0);
        }
        assert_eq!(mat.perceptual_roughness, first_roughness);
        assert_eq!(mat.base_color, first_color);
        assert_eq!(mat.emissive, first_emissive);
        assert_eq!(mat.alpha_mode, AlphaMode::Blend);

        // Folding empty layers restores exact original baseline.
        fold_material_from_snapshot(&mut mat, &snap, &[], 1.0);
        assert_eq!(mat.base_color, orig.base_color);
        assert_eq!(mat.perceptual_roughness, orig.perceptual_roughness);
        assert_eq!(mat.metallic, orig.metallic);
        assert_eq!(mat.emissive, orig.emissive);
        assert_eq!(mat.alpha_mode, orig.alpha_mode);
    }

    #[test]
    fn naga_validator_rejects_exponential_dag_call_bomb() {
        // 8 functions where each calls the next 4 times => 4^7 = 16,384 leaf calls!
        let dag_bomb = r#"
fn f7(x: vec4<f32>) -> vec4<f32> { return x * 1.01 + vec4<f32>(0.01); }
fn f6(x: vec4<f32>) -> vec4<f32> { return f7(f7(f7(f7(x)))); }
fn f5(x: vec4<f32>) -> vec4<f32> { return f6(f6(f6(f6(x)))); }
fn f4(x: vec4<f32>) -> vec4<f32> { return f5(f5(f5(f5(x)))); }
fn f3(x: vec4<f32>) -> vec4<f32> { return f4(f4(f4(f4(x)))); }
fn f2(x: vec4<f32>) -> vec4<f32> { return f3(f3(f3(f3(x)))); }
fn f1(x: vec4<f32>) -> vec4<f32> { return f2(f2(f2(f2(x)))); }
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    return f1(f1(f1(f1(scene))));
}
"#;
        let err = validate_and_wrap_mod_post_wgsl(dag_bomb)
            .expect_err("exponential DAG call bomb must be rejected");
        assert!(
            err.contains("DAG statement cost"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn naga_validator_rejects_private_global_and_oversized_local_array() {
        let priv_global = r#"
var<private> scratch: array<vec4<f32>, 16>;
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    scratch[0] = scene;
    return scratch[0];
}
"#;
        let err = validate_and_wrap_mod_post_wgsl(priv_global)
            .expect_err("var<private> must be rejected");
        assert!(
            err.contains("address space") || err.contains("global"),
            "unexpected error: {err}"
        );

        let big_local = r#"
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    var huge: array<vec4<f32>, 128>;
    huge[0] = scene;
    return huge[0];
}
"#;
        let err2 = validate_and_wrap_mod_post_wgsl(big_local)
            .expect_err("oversized local array must be rejected");
        assert!(
            err2.contains("array length") || err2.contains("byte size"),
            "unexpected error: {err2}"
        );
    }

    #[test]
    fn naga_validator_rejects_pipeline_override_and_discard() {
        let with_override = r#"
override gain: f32 = 1.0;
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    return scene * gain;
}
"#;
        let err = validate_and_wrap_mod_post_wgsl(with_override)
            .expect_err("override must be rejected");
        assert!(err.contains("override"), "unexpected error: {err}");

        let with_discard = r#"
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    if (uv.x < 0.5) { discard; }
    return scene;
}
"#;
        let err2 = validate_and_wrap_mod_post_wgsl(with_discard)
            .expect_err("discard must be rejected");
        assert!(err2.contains("discard"), "unexpected error: {err2}");
    }

    #[test]
    fn sync_render_fx_prunes_despawned_snapshots_and_applies_to_late_ref_visual() {
        use fnv_codemod::modifiers::{InstanceGeneration, LayerName, SessionEpoch, TierKind};
        use fnv_codemod::phase3c::{Phase3cAction, Phase3cCommand, Phase3cHost};

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Assets<Shader>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<CodemodRenderFxState>();
        let bridge = Phase3cBridge::new();
        let owner = OwnerScope::new(
            SessionEpoch::FIRST,
            "m",
            InstanceGeneration(1),
            TierKind::Gameplay,
        );
        // Set a material override targeting WorldRef(0x1234) BEFORE the RefVisual exists!
        bridge.apply_actions(&[Phase3cAction::Command {
            owner: owner.clone(),
            command: Phase3cCommand::SetMaterialOverrideLayer {
                layer: LayerName::new("wet_ref").unwrap(),
                spec: MaterialOverrideSpec {
                    target: MaterialTarget::WorldRef(0x1234),
                    roughness_scale: None,
                    metallic_override: Some(0.9),
                    wetness: None,
                    snow_amount: None,
                    emissive_color: None,
                    emissive_pulse_hz: None,
                    hologram_dissolve: None,
                },
            },
        }]);
        app.insert_resource(bridge.clone());
        app.add_systems(Update, sync_render_fx);

        // Tick 1: RefVisual not spawned yet -> 0 snapshots.
        app.update();
        assert_eq!(
            app.world().resource::<CodemodRenderFxState>().material_snapshots.len(),
            0
        );

        // Tick 2: RefVisual(0x1234) streams in late -> Added<RefVisual> triggers fold!
        let orig_mat = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                metallic: 0.1,
                ..default()
            });
        let e = app
            .world_mut()
            .spawn((RefVisual(0x1234), MeshMaterial3d(orig_mat.clone())))
            .id();
        app.update();
        {
            let st = app.world().resource::<CodemodRenderFxState>();
            assert_eq!(st.material_snapshots.len(), 1);
            let snap = st.material_snapshots.get(&e).unwrap();
            let cloned = app
                .world()
                .resource::<Assets<StandardMaterial>>()
                .get(&snap.cloned_handle)
                .unwrap();
            assert!((cloned.metallic - 0.9).abs() < 1e-4);
        }

        // Tick 3: Despawn entity -> snapshot & cloned StandardMaterial asset are pruned!
        let cloned_id = app
            .world()
            .resource::<CodemodRenderFxState>()
            .material_snapshots
            .get(&e)
            .unwrap()
            .cloned_handle
            .id();
        app.world_mut().despawn(e);
        app.update();
        assert_eq!(
            app.world().resource::<CodemodRenderFxState>().material_snapshots.len(),
            0
        );
        assert!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(cloned_id)
                .is_none(),
            "despawned entity's cloned StandardMaterial must be removed from Assets"
        );
    }
}
