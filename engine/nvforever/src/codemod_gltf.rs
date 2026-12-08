//! Strictly sandboxed glTF 2.0 (`.glb` / `.gltf`) mesh loader for Code Mods 0.2
//! `vfx-render` (`spawn-mesh-instance`).
//!
//! Confines every external buffer and texture URI strictly inside the calling
//! mod's `assets/` directory via [`Phase2aBridge::read_mod_asset`] (`AnchoredDir`
//! symlink-safe), rejects `..` / drive letters / `http:` / `file:` URIs, and
//! enforces hard memory, node, primitive, vertex, index, texture, and pixel
//! dimension budgets before creating any Bevy assets.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::DynamicSkinnedMeshBounds;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use nvf_play::codemod_p2a::fnv_codemod::phase2a::Rgb;
use nvf_play::codemod_p2a::{Phase2aBridge, MAX_MOD_ASSET_BYTES};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Maximum bytes for a single `.glb`, `.gltf`, `.bin`, or texture file.
pub const MAX_GLTF_FILE_BYTES: usize = MAX_MOD_ASSET_BYTES;
/// Maximum buffers in a single glTF asset.
pub const MAX_GLTF_BUFFERS: usize = 64;
/// Maximum cumulative buffer bytes across all buffers in one glTF asset.
pub const MAX_GLTF_TOTAL_BUFFER_BYTES: usize = 16 * 1024 * 1024;
/// Maximum nodes in a single glTF asset.
pub const MAX_GLTF_NODES: usize = 256;
/// Maximum primitives spawned across all nodes in one glTF asset.
pub const MAX_GLTF_PRIMITIVES: usize = 256;
/// Maximum cumulative vertices across all primitives in one glTF asset.
pub const MAX_GLTF_VERTICES: usize = 200_000;
/// Maximum cumulative indices across all primitives in one glTF asset.
pub const MAX_GLTF_INDICES: usize = 600_000;
/// Maximum textures decoded per glTF asset.
pub const MAX_GLTF_TEXTURES: usize = 32;
/// Maximum cumulative decoded RGBA8 texture bytes across all unique images in one glTF asset.
pub const MAX_GLTF_TOTAL_TEXTURE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum width or height (in pixels) for any glTF texture.
pub const MAX_GLTF_TEXTURE_DIM: u32 = 2048;
/// Maximum node hierarchy nesting depth (guards against cycles / stack overflow).
pub const MAX_GLTF_HIERARCHY_DEPTH: usize = 32;
/// Maximum skins in a single glTF asset (Code Mods 0.3 Pillar 5).
pub const MAX_GLTF_SKINS: usize = 16;
/// Maximum joints per skin in a single glTF asset.
pub const MAX_GLTF_JOINTS: usize = 128;
/// Maximum animation clips in a single glTF asset.
pub const MAX_GLTF_ANIMATIONS: usize = 32;
/// Maximum cumulative animation channels across all clips in one glTF asset.
pub const MAX_GLTF_ANIM_CHANNELS: usize = 256;
/// Maximum cumulative keyframes across all animation channels in one glTF asset.
pub const MAX_GLTF_KEYFRAMES: usize = 16_384;

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const GLB_VERSION_2: u32 = 2;
const GLB_CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const GLB_CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

const COMP_I8: u32 = 5120;
const COMP_U8: u32 = 5121;
const COMP_I16: u32 = 5122;
const COMP_U16: u32 = 5123;
const COMP_U32: u32 = 5125;
const COMP_F32: u32 = 5126;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfRoot {
    #[serde(default)]
    scene: Option<usize>,
    #[serde(default)]
    scenes: Vec<GltfScene>,
    #[serde(default)]
    nodes: Vec<GltfNode>,
    #[serde(default)]
    meshes: Vec<GltfMesh>,
    #[serde(default)]
    materials: Vec<GltfMaterial>,
    #[serde(default)]
    textures: Vec<GltfTexture>,
    #[serde(default)]
    images: Vec<GltfImage>,
    #[serde(default)]
    accessors: Vec<GltfAccessor>,
    #[serde(default)]
    buffer_views: Vec<GltfBufferView>,
    #[serde(default)]
    buffers: Vec<GltfBuffer>,
    #[serde(default)]
    skins: Vec<GltfSkin>,
    #[serde(default)]
    animations: Vec<GltfAnimation>,
}

#[derive(Deserialize)]
struct GltfScene {
    #[serde(default)]
    nodes: Vec<usize>,
}

#[derive(Deserialize)]
struct GltfNode {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    mesh: Option<usize>,
    #[serde(default)]
    skin: Option<usize>,
    #[serde(default)]
    children: Vec<usize>,
    #[serde(default)]
    matrix: Option<[f32; 16]>,
    #[serde(default)]
    translation: Option<[f32; 3]>,
    #[serde(default)]
    rotation: Option<[f32; 4]>,
    #[serde(default)]
    scale: Option<[f32; 3]>,
}

#[derive(Deserialize)]
struct GltfMesh {
    #[serde(default)]
    primitives: Vec<GltfPrimitive>,
}

#[derive(Deserialize)]
struct GltfPrimitive {
    attributes: std::collections::HashMap<String, usize>,
    #[serde(default)]
    indices: Option<usize>,
    #[serde(default)]
    material: Option<usize>,
    #[serde(default)]
    mode: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfMaterial {
    #[serde(default)]
    pbr_metallic_roughness: Option<GltfPbr>,
    #[serde(default)]
    emissive_factor: Option<[f32; 3]>,
    #[serde(default)]
    alpha_mode: Option<String>,
    #[serde(default)]
    alpha_cutoff: Option<f32>,
    #[serde(default)]
    double_sided: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfPbr {
    #[serde(default)]
    base_color_factor: Option<[f32; 4]>,
    #[serde(default)]
    base_color_texture: Option<GltfTextureInfo>,
    #[serde(default)]
    metallic_factor: Option<f32>,
    #[serde(default)]
    roughness_factor: Option<f32>,
}

#[derive(Deserialize)]
struct GltfTextureInfo {
    index: usize,
}

#[derive(Deserialize)]
struct GltfTexture {
    #[serde(default)]
    source: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfImage {
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    buffer_view: Option<usize>,
    #[serde(default)]
    mime_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfAccessor {
    #[serde(default)]
    buffer_view: Option<usize>,
    #[serde(default)]
    byte_offset: usize,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    accessor_type: String,
    #[serde(default)]
    normalized: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfBufferView {
    buffer: usize,
    #[serde(default)]
    byte_offset: usize,
    byte_length: usize,
    #[serde(default)]
    byte_stride: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfBuffer {
    #[serde(default)]
    uri: Option<String>,
    byte_length: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfSkin {
    #[serde(default)]
    inverse_bind_matrices: Option<usize>,
    #[serde(default)]
    skeleton: Option<usize>,
    #[serde(default)]
    joints: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfAnimation {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    channels: Vec<GltfAnimChannel>,
    #[serde(default)]
    samplers: Vec<GltfAnimSampler>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfAnimChannel {
    sampler: usize,
    target: GltfAnimTarget,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfAnimTarget {
    #[serde(default)]
    node: Option<usize>,
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GltfAnimSampler {
    input: usize,
    #[serde(default)]
    interpolation: Option<String>,
    output: usize,
}

/// Ready-to-spawn parsed glTF primitive with its local transform relative to its
/// parent node and decoded Bevy `Mesh` + `StandardMaterial`.
pub struct ParsedGltfPrimitive {
    pub mesh: Mesh,
    pub material: StandardMaterial,
    pub base_color_image_idx: Option<usize>,
}

/// Flattened, validated glTF node tree ready to spawn under a root entity.
pub struct ParsedGltfNode {
    pub node_index: usize,
    pub name: Option<String>,
    pub transform: Transform,
    pub skin: Option<usize>,
    pub primitives: Vec<ParsedGltfPrimitive>,
    pub children: Vec<ParsedGltfNode>,
}

/// Validated glTF skin definition.
#[derive(Clone, Debug)]
pub struct ParsedGltfSkin {
    pub joints: Vec<usize>,
    pub inverse_bind_matrices: Vec<Mat4>,
    #[allow(dead_code)]
    pub skeleton: Option<usize>,
}

/// glTF animation sampler interpolation mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParsedGltfInterpolation {
    Step,
    Linear,
    CubicSpline,
}

/// Decoded animation channel track values.
/// For `CubicSpline`, values are triples `[in_tangent, value, out_tangent]` per keyframe (`len == 3 * timestamps.len()`).
#[derive(Clone, Debug)]
pub enum ParsedGltfAnimTrack {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
}

/// Validated animation channel targeting one glTF node index.
#[derive(Clone, Debug)]
pub struct ParsedGltfAnimChannel {
    pub target_node: usize,
    pub interpolation: ParsedGltfInterpolation,
    pub timestamps: Vec<f32>,
    pub track: ParsedGltfAnimTrack,
}

/// Validated glTF animation clip.
#[derive(Clone, Debug)]
pub struct ParsedGltfAnimation {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<ParsedGltfAnimChannel>,
}

pub struct ParsedGltfAsset {
    pub roots: Vec<ParsedGltfNode>,
    pub images: BTreeMap<usize, Image>,
    pub skins: Vec<ParsedGltfSkin>,
    pub animations: Vec<ParsedGltfAnimation>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub total_vertices: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub total_indices: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub total_primitives: usize,
}

/// Spawned skinned/animated glTF rig metadata returned by [`spawn_parsed_gltf_skinned`].
pub struct SpawnedGltfRig {
    pub root: Entity,
    pub node_entities: BTreeMap<usize, Entity>,
    pub node_base_transforms: BTreeMap<usize, Transform>,
    pub node_parents: BTreeMap<usize, Option<usize>>,
    pub named_nodes: BTreeMap<String, usize>,
    pub animations: Vec<ParsedGltfAnimation>,
}

/// Parse and validate a package-local `.glb` or `.gltf` asset using `bridge`
/// for confined reads of the primary file and any sibling `.bin`/`.png` URIs.
pub fn load_mod_gltf(
    bridge: &Phase2aBridge,
    mod_id: &str,
    asset_path: &str,
    tint: Option<Rgb>,
) -> Result<ParsedGltfAsset, String> {
    let bytes = bridge.read_mod_asset(mod_id, asset_path, &[".glb", ".gltf"], MAX_GLTF_FILE_BYTES)?;
    let parent_dir = asset_path.rsplit_once('/').map_or("assets", |(dir, _)| dir);
    let is_glb = asset_path.to_ascii_lowercase().ends_with(".glb");
    parse_gltf_bytes(
        &bytes,
        is_glb,
        parent_dir,
        tint,
        &|rel_path, exts| bridge.read_mod_asset(mod_id, rel_path, exts, MAX_GLTF_FILE_BYTES),
    )
}

/// Spawn a parsed glTF asset hierarchy as children of a single root entity so
/// despawning the root (`commands.entity(root).try_despawn()`) retires every
/// child entity, mesh handle, material handle, and texture handle cleanly.
pub fn spawn_parsed_gltf(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    asset: ParsedGltfAsset,
    root_transform: Transform,
    visibility: Visibility,
) -> Entity {
    spawn_parsed_gltf_named(commands, meshes, materials, images, asset, root_transform, visibility).0
}

/// Spawn a parsed glTF asset hierarchy and return `(root_entity, named_parts)` where
/// each named glTF node maps to `(entity, base_local_transform)` for live articulation.
pub fn spawn_parsed_gltf_named(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    asset: ParsedGltfAsset,
    root_transform: Transform,
    visibility: Visibility,
) -> (Entity, BTreeMap<String, (Entity, Transform)>) {
    let uploaded: BTreeMap<usize, Handle<Image>> = asset
        .images
        .into_iter()
        .map(|(idx, img)| (idx, images.add(img)))
        .collect();
    let root = commands.spawn((root_transform, visibility)).id();
    let mut named = BTreeMap::new();
    for node in asset.roots {
        spawn_node_recursive(commands, meshes, materials, &uploaded, root, node, &mut named);
    }
    (root, named)
}

fn spawn_node_recursive(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    uploaded: &BTreeMap<usize, Handle<Image>>,
    parent: Entity,
    node: ParsedGltfNode,
    named: &mut BTreeMap<String, (Entity, Transform)>,
) {
    let base_tf = node.transform;
    let entity = commands
        .spawn((base_tf, Visibility::Inherited, ChildOf(parent)))
        .id();
    if let Some(name) = node.name {
        if !name.is_empty() {
            commands.entity(entity).insert(Name::new(name.clone()));
            named.entry(name).or_insert((entity, base_tf));
        }
    }
    for mut prim in node.primitives {
        if let Some(img_idx) = prim.base_color_image_idx {
            prim.material.base_color_texture = uploaded.get(&img_idx).cloned();
        }
        let mesh_h = meshes.add(prim.mesh);
        let mat_h = materials.add(prim.material);
        commands.spawn((
            Mesh3d(mesh_h),
            MeshMaterial3d(mat_h),
            Transform::IDENTITY,
            Visibility::Inherited,
            ChildOf(entity),
        ));
    }
    for child in node.children {
        spawn_node_recursive(commands, meshes, materials, uploaded, entity, child, named);
    }
}

/// Spawn a parsed skinned/animated glTF rig under a single root entity, wiring
/// Bevy [`SkinnedMesh`] + [`SkinnedMeshInverseBindposes`] + [`DynamicSkinnedMeshBounds`]
/// on every skinned primitive and returning the complete node/joint entity map
/// and parsed animation clips for live playback and IK.
#[allow(clippy::too_many_arguments)]
pub fn spawn_parsed_gltf_skinned(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    inverse_bindposes: &mut Assets<SkinnedMeshInverseBindposes>,
    asset: ParsedGltfAsset,
    root_transform: Transform,
    visibility: Visibility,
) -> SpawnedGltfRig {
    let uploaded: BTreeMap<usize, Handle<Image>> = asset
        .images
        .into_iter()
        .map(|(idx, img)| (idx, images.add(img)))
        .collect();
    let root = commands.spawn((root_transform, visibility)).id();

    let mut node_entities: BTreeMap<usize, Entity> = BTreeMap::new();
    let mut node_base_transforms: BTreeMap<usize, Transform> = BTreeMap::new();
    let mut node_parents: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    let mut named_nodes: BTreeMap<String, usize> = BTreeMap::new();
    let mut skinned_prims: Vec<(Entity, usize)> = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn spawn_rec(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        uploaded: &BTreeMap<usize, Handle<Image>>,
        parent_entity: Entity,
        parent_idx: Option<usize>,
        node: ParsedGltfNode,
        node_entities: &mut BTreeMap<usize, Entity>,
        node_base_transforms: &mut BTreeMap<usize, Transform>,
        node_parents: &mut BTreeMap<usize, Option<usize>>,
        named_nodes: &mut BTreeMap<String, usize>,
        skinned_prims: &mut Vec<(Entity, usize)>,
    ) {
        let base_tf = node.transform;
        let entity = commands
            .spawn((base_tf, Visibility::Inherited, ChildOf(parent_entity)))
            .id();
        node_entities.insert(node.node_index, entity);
        node_base_transforms.insert(node.node_index, base_tf);
        node_parents.insert(node.node_index, parent_idx);
        if let Some(name) = node.name {
            if !name.is_empty() {
                commands.entity(entity).insert(Name::new(name.clone()));
                named_nodes.entry(name).or_insert(node.node_index);
            }
        }
        for mut prim in node.primitives {
            if let Some(img_idx) = prim.base_color_image_idx {
                prim.material.base_color_texture = uploaded.get(&img_idx).cloned();
            }
            let is_skinned = prim.mesh.contains_attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
                && prim.mesh.contains_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
            let mesh_h = meshes.add(prim.mesh);
            let mat_h = materials.add(prim.material);
            let prim_entity = commands
                .spawn((
                    Mesh3d(mesh_h),
                    MeshMaterial3d(mat_h),
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    ChildOf(entity),
                ))
                .id();
            if is_skinned {
                if let Some(skin_idx) = node.skin {
                    skinned_prims.push((prim_entity, skin_idx));
                }
            }
        }
        for child in node.children {
            spawn_rec(
                commands,
                meshes,
                materials,
                uploaded,
                entity,
                Some(node.node_index),
                child,
                node_entities,
                node_base_transforms,
                node_parents,
                named_nodes,
                skinned_prims,
            );
        }
    }

    for node in asset.roots {
        spawn_rec(
            commands,
            meshes,
            materials,
            &uploaded,
            root,
            None,
            node,
            &mut node_entities,
            &mut node_base_transforms,
            &mut node_parents,
            &mut named_nodes,
            &mut skinned_prims,
        );
    }

    // Attach SkinnedMesh components now that every joint node entity has been spawned.
    let skin_handles: Vec<Option<(Handle<SkinnedMeshInverseBindposes>, Vec<Entity>)>> = asset
        .skins
        .iter()
        .map(|skin| {
            let mut joint_entities = Vec::with_capacity(skin.joints.len());
            for &joint_node in &skin.joints {
                let ent = *node_entities.get(&joint_node)?;
                joint_entities.push(ent);
            }
            let ibp = inverse_bindposes.add(SkinnedMeshInverseBindposes::from(
                skin.inverse_bind_matrices.clone(),
            ));
            Some((ibp, joint_entities))
        })
        .collect();

    for (prim_entity, skin_idx) in skinned_prims {
        if let Some(Some((ibp, joints))) = skin_handles.get(skin_idx) {
            commands.entity(prim_entity).insert((
                SkinnedMesh {
                    inverse_bindposes: ibp.clone(),
                    joints: joints.clone(),
                },
                DynamicSkinnedMeshBounds,
            ));
        }
    }

    SpawnedGltfRig {
        root,
        node_entities,
        node_base_transforms,
        node_parents,
        named_nodes,
        animations: asset.animations,
    }
}

/// Pure, testable glTF 2.0 / GLB parser with pluggable confined URI reader.
pub fn parse_gltf_bytes<F>(
    bytes: &[u8],
    is_glb: bool,
    parent_dir: &str,
    tint: Option<Rgb>,
    read_sibling: &F,
) -> Result<ParsedGltfAsset, String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    if bytes.is_empty() || bytes.len() > MAX_GLTF_FILE_BYTES {
        return Err(format!(
            "glTF asset size {} exceeds budget {MAX_GLTF_FILE_BYTES}",
            bytes.len()
        ));
    }

    let (json_bytes, glb_bin) = if is_glb {
        split_glb_chunks(bytes)?
    } else {
        (bytes, None)
    };

    let root: GltfRoot =
        serde_json::from_slice(json_bytes).map_err(|e| format!("invalid glTF JSON: {e}"))?;

    if root.buffers.len() > MAX_GLTF_BUFFERS {
        return Err(format!(
            "glTF buffer count {} exceeds budget {MAX_GLTF_BUFFERS}",
            root.buffers.len()
        ));
    }
    if root.nodes.len() > MAX_GLTF_NODES {
        return Err(format!(
            "glTF node count {} exceeds budget {MAX_GLTF_NODES}",
            root.nodes.len()
        ));
    }
    if root.textures.len() > MAX_GLTF_TEXTURES || root.images.len() > MAX_GLTF_TEXTURES {
        return Err(format!(
            "glTF texture/image count exceeds budget {MAX_GLTF_TEXTURES}"
        ));
    }

    // Resolve buffers within cumulative budget.
    let mut buffers: Vec<Vec<u8>> = Vec::with_capacity(root.buffers.len());
    let mut total_buf_bytes: usize = 0;
    for (idx, buf) in root.buffers.iter().enumerate() {
        let data = match &buf.uri {
            None => {
                if idx == 0 {
                    glb_bin
                        .ok_or_else(|| "glTF buffer 0 missing URI and no GLB BIN chunk".to_owned())?
                        .to_vec()
                } else {
                    return Err(format!("glTF buffer {idx} missing URI"));
                }
            }
            Some(uri) => load_uri_bytes(uri, parent_dir, &[".bin"], read_sibling)?,
        };
        if data.len() < buf.byte_length {
            return Err(format!(
                "glTF buffer {idx} truncated ({} < {})",
                data.len(),
                buf.byte_length
            ));
        }
        total_buf_bytes = total_buf_bytes
            .checked_add(data.len())
            .ok_or_else(|| "glTF buffer size overflow".to_owned())?;
        if total_buf_bytes > MAX_GLTF_TOTAL_BUFFER_BYTES {
            return Err(format!(
                "glTF cumulative buffer size {total_buf_bytes} exceeds budget {MAX_GLTF_TOTAL_BUFFER_BYTES}"
            ));
        }
        buffers.push(data);
    }

    // Determine root node indices.
    let scene_roots: Vec<usize> = if !root.scenes.is_empty() {
        let scene_idx = root.scene.unwrap_or(0);
        root.scenes
            .get(scene_idx)
            .ok_or_else(|| format!("glTF scene index {scene_idx} out of bounds"))?
            .nodes
            .clone()
    } else if !root.nodes.is_empty() {
        // Fallback when scenes array is omitted: collect nodes not referenced as children.
        let mut is_child = vec![false; root.nodes.len()];
        for n in &root.nodes {
            for &c in &n.children {
                if let Some(slot) = is_child.get_mut(c) {
                    *slot = true;
                }
            }
        }
        is_child
            .iter()
            .enumerate()
            .filter_map(|(i, &c)| (!c).then_some(i))
            .collect()
    } else if !root.meshes.is_empty() {
        // Minimal mesh-only glTF without nodes/scenes: synthesize one root per mesh.
        if root.meshes.len() > MAX_GLTF_NODES {
            return Err(format!(
                "glTF mesh count {} exceeds budget {MAX_GLTF_NODES}",
                root.meshes.len()
            ));
        }
        let mut budget = BuildBudget::default();
        let mut decoded_images = BTreeMap::new();
        let mut roots = Vec::new();
        for mesh_idx in 0..root.meshes.len() {
            let prims = build_mesh_primitives(
                &root,
                &buffers,
                mesh_idx,
                None,
                &[],
                parent_dir,
                tint,
                read_sibling,
                &mut decoded_images,
                &mut budget,
            )?;
            roots.push(ParsedGltfNode {
                node_index: mesh_idx,
                name: None,
                transform: Transform::IDENTITY,
                skin: None,
                primitives: prims,
                children: Vec::new(),
            });
        }
        if budget.primitives == 0 {
            return Err("glTF asset contains no renderable triangle primitives".into());
        }
        return Ok(ParsedGltfAsset {
            roots,
            images: decoded_images,
            skins: Vec::new(),
            animations: Vec::new(),
            total_vertices: budget.vertices,
            total_indices: budget.indices,
            total_primitives: budget.primitives,
        });
    } else {
        return Err("glTF asset contains no scenes, nodes, or meshes".into());
    };

    let skins = parse_gltf_skins(&root, &buffers)?;
    let animations = parse_gltf_animations(&root, &buffers)?;

    let mut budget = BuildBudget::default();
    let mut decoded_images = BTreeMap::new();
    let mut visited = vec![false; root.nodes.len()];
    let mut roots = Vec::with_capacity(scene_roots.len());
    for &node_idx in &scene_roots {
        roots.push(build_node_recursive(
            &root,
            &buffers,
            &skins,
            node_idx,
            0,
            parent_dir,
            tint,
            read_sibling,
            &mut visited,
            &mut decoded_images,
            &mut budget,
        )?);
    }

    if budget.primitives == 0 {
        return Err("glTF asset contains no renderable triangle primitives".into());
    }

    Ok(ParsedGltfAsset {
        roots,
        images: decoded_images,
        skins,
        animations,
        total_vertices: budget.vertices,
        total_indices: budget.indices,
        total_primitives: budget.primitives,
    })
}

#[derive(Default)]
struct BuildBudget {
    primitives: usize,
    vertices: usize,
    indices: usize,
    texture_bytes: usize,
}

fn split_glb_chunks(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    if bytes.len() < 12 {
        return Err("GLB header truncated".into());
    }
    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let total_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    if magic != GLB_MAGIC {
        return Err("invalid GLB magic header".into());
    }
    if version != GLB_VERSION_2 {
        return Err(format!("unsupported GLB version {version} (expected 2)"));
    }
    if total_len > bytes.len() || total_len < 12 {
        return Err("GLB declared length exceeds file size".into());
    }

    let mut cursor = 12;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: Option<&[u8]> = None;
    while cursor < total_len {
        if cursor + 8 > total_len {
            return Err("GLB chunk header truncated".into());
        }
        let chunk_len = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
        let chunk_type = u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap());
        cursor += 8;
        let end = cursor
            .checked_add(chunk_len)
            .ok_or_else(|| "GLB chunk length overflow".to_owned())?;
        if end > total_len {
            return Err("GLB chunk body truncated".into());
        }
        let slice = &bytes[cursor..end];
        if chunk_type == GLB_CHUNK_JSON && json_chunk.is_none() {
            json_chunk = Some(slice);
        } else if chunk_type == GLB_CHUNK_BIN && bin_chunk.is_none() {
            bin_chunk = Some(slice);
        }
        cursor = end;
    }

    let json = json_chunk.ok_or_else(|| "GLB missing JSON chunk".to_owned())?;
    Ok((json, bin_chunk))
}

fn load_uri_bytes<F>(
    uri: &str,
    parent_dir: &str,
    allowed_exts: &[&str],
    read_sibling: &F,
) -> Result<Vec<u8>, String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    if let Some(rest) = uri.strip_prefix("data:") {
        let Some((meta, payload)) = rest.split_once(',') else {
            return Err("malformed glTF data URI".into());
        };
        if !meta.ends_with(";base64") {
            return Err("only base64 glTF data URIs are supported".into());
        }
        // Guard decoded size before allocating.
        let est_bytes = (payload.len() / 4).saturating_mul(3);
        if est_bytes > MAX_GLTF_FILE_BYTES {
            return Err("glTF data URI exceeds size budget".into());
        }
        return decode_base64(payload);
    }

    // Reject absolute paths, schemes (http:, https:, file:), backslashes, or traversal.
    if uri.is_empty()
        || uri.starts_with('/')
        || uri.contains(':')
        || uri.contains('\\')
        || uri.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(format!("glTF URI {uri:?} rejected by sandbox"));
    }

    let resolved = format!("{parent_dir}/{uri}");
    read_sibling(&resolved, allowed_exts)
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() / 4) * 3);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    let mut saw_pad = false;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            saw_pad = true;
            continue;
        }
        if saw_pad {
            return Err("invalid base64 padding".into());
        }
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("invalid base64 character".into()),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
            if out.len() > MAX_GLTF_FILE_BYTES {
                return Err("base64 payload exceeds size budget".into());
            }
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn build_node_recursive<F>(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    skins: &[ParsedGltfSkin],
    node_idx: usize,
    depth: usize,
    parent_dir: &str,
    tint: Option<Rgb>,
    read_sibling: &F,
    visited: &mut [bool],
    decoded_images: &mut BTreeMap<usize, Image>,
    budget: &mut BuildBudget,
) -> Result<ParsedGltfNode, String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    if depth >= MAX_GLTF_HIERARCHY_DEPTH {
        return Err(format!(
            "glTF node hierarchy exceeds max depth {MAX_GLTF_HIERARCHY_DEPTH}"
        ));
    }
    let node = root
        .nodes
        .get(node_idx)
        .ok_or_else(|| format!("glTF node index {node_idx} out of bounds"))?;
    if visited[node_idx] {
        return Err(format!("glTF node graph contains a cycle or duplicate ref at {node_idx}"));
    }
    visited[node_idx] = true;

    if let Some(skin_idx) = node.skin {
        if skin_idx >= skins.len() {
            return Err(format!("glTF node {node_idx} skin index {skin_idx} out of bounds"));
        }
    }

    let transform = parse_node_transform(node)?;
    let primitives = match node.mesh {
        Some(mesh_idx) => build_mesh_primitives(
            root,
            buffers,
            mesh_idx,
            node.skin,
            skins,
            parent_dir,
            tint,
            read_sibling,
            decoded_images,
            budget,
        )?,
        None => Vec::new(),
    };
    let mut children = Vec::with_capacity(node.children.len());
    for &child_idx in &node.children {
        children.push(build_node_recursive(
            root,
            buffers,
            skins,
            child_idx,
            depth + 1,
            parent_dir,
            tint,
            read_sibling,
            visited,
            decoded_images,
            budget,
        )?);
    }
    Ok(ParsedGltfNode {
        node_index: node_idx,
        name: node.name.clone(),
        transform,
        skin: node.skin,
        primitives,
        children,
    })
}

fn parse_node_transform(node: &GltfNode) -> Result<Transform, String> {
    if let Some(m) = node.matrix {
        if !m.iter().all(|v| v.is_finite()) {
            return Err("glTF node matrix has non-finite entry".into());
        }
        if m[3].abs() > 1e-4
            || m[7].abs() > 1e-4
            || m[11].abs() > 1e-4
            || (m[15] - 1.0).abs() > 1e-4
        {
            return Err("glTF node matrix is not affine".into());
        }
        let mat = Mat4::from_cols_array(&m);
        let det = mat.determinant();
        if !det.is_finite() || det.abs() <= 1e-12 {
            return Err("glTF node matrix is singular".into());
        }
        let (scale, rotation, translation) = mat.to_scale_rotation_translation();
        if !scale.is_finite()
            || !rotation.is_finite()
            || !translation.is_finite()
            || scale.x.abs() <= 1e-12
            || scale.y.abs() <= 1e-12
            || scale.z.abs() <= 1e-12
        {
            return Err("glTF node matrix decomposition is invalid".into());
        }
        return Ok(Transform {
            translation,
            rotation,
            scale,
        });
    }
    let translation = node.translation.map_or(Vec3::ZERO, Vec3::from_array);
    let rotation = node
        .rotation
        .map_or(Quat::IDENTITY, |q| Quat::from_xyzw(q[0], q[1], q[2], q[3]));
    let scale = node.scale.map_or(Vec3::ONE, Vec3::from_array);
    if !translation.is_finite() || !rotation.is_finite() || !scale.is_finite() {
        return Err("glTF node TRS has non-finite component".into());
    }
    if rotation.length_squared() <= 1e-12 {
        return Err("glTF node rotation quaternion is zero".into());
    }
    Ok(Transform {
        translation,
        rotation: rotation.normalize(),
        scale,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_mesh_primitives<F>(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    mesh_idx: usize,
    node_skin: Option<usize>,
    skins: &[ParsedGltfSkin],
    parent_dir: &str,
    tint: Option<Rgb>,
    read_sibling: &F,
    decoded_images: &mut BTreeMap<usize, Image>,
    budget: &mut BuildBudget,
) -> Result<Vec<ParsedGltfPrimitive>, String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    let gltf_mesh = root
        .meshes
        .get(mesh_idx)
        .ok_or_else(|| format!("glTF mesh index {mesh_idx} out of bounds"))?;
    let mut out = Vec::with_capacity(gltf_mesh.primitives.len());
    for prim in &gltf_mesh.primitives {
        // Default primitive mode in glTF 2.0 is 4 (TRIANGLES).
        let mode = prim.mode.unwrap_or(4);
        if mode != 4 {
            return Err(format!("unsupported glTF primitive mode {mode} (only TRIANGLES=4 supported)"));
        }

        let pos_acc_idx = *prim
            .attributes
            .get("POSITION")
            .ok_or_else(|| "glTF primitive missing POSITION attribute".to_owned())?;
        let remaining_verts = MAX_GLTF_VERTICES.saturating_sub(budget.vertices);
        let positions = read_vec3_f32(root, buffers, pos_acc_idx, remaining_verts)?;
        let vert_count = positions.len();
        if vert_count == 0 {
            continue;
        }
        budget.primitives += 1;
        if budget.primitives > MAX_GLTF_PRIMITIVES {
            return Err(format!(
                "glTF primitive count exceeds budget {MAX_GLTF_PRIMITIVES}"
            ));
        }
        budget.vertices = budget
            .vertices
            .checked_add(vert_count)
            .ok_or_else(|| "glTF vertex count overflow".to_owned())?;

        let remaining_indices = MAX_GLTF_INDICES.saturating_sub(budget.indices);
        let indices: Vec<u32> = match prim.indices {
            Some(idx_acc) => {
                let raw = read_indices(root, buffers, idx_acc, remaining_indices)?;
                for &i in &raw {
                    if (i as usize) >= vert_count {
                        return Err(format!(
                            "glTF index {i} out of bounds for {vert_count} vertices"
                        ));
                    }
                }
                raw
            }
            None => {
                if vert_count > remaining_indices {
                    return Err(format!(
                        "glTF index count exceeds budget {MAX_GLTF_INDICES}"
                    ));
                }
                (0..vert_count as u32).collect()
            }
        };
        if !indices.len().is_multiple_of(3) {
            return Err("glTF triangle index count is not a multiple of 3".into());
        }
        budget.indices = budget
            .indices
            .checked_add(indices.len())
            .ok_or_else(|| "glTF index count overflow".to_owned())?;

        let normals = match prim.attributes.get("NORMAL") {
            Some(&norm_idx) => {
                let n = read_vec3_f32(root, buffers, norm_idx, vert_count)?;
                if n.len() != vert_count {
                    return Err("glTF NORMAL count does not match POSITION count".into());
                }
                n
            }
            None => compute_smooth_normals(&positions, &indices),
        };

        let uvs = match prim.attributes.get("TEXCOORD_0") {
            Some(&uv_idx) => {
                let u = read_vec2_f32(root, buffers, uv_idx, vert_count)?;
                if u.len() != vert_count {
                    return Err("glTF TEXCOORD_0 count does not match POSITION count".into());
                }
                Some(u)
            }
            None => None,
        };

        let colors = match prim.attributes.get("COLOR_0") {
            Some(&col_idx) => {
                let c = read_color_rgba_f32(root, buffers, col_idx, vert_count)?;
                if c.len() != vert_count {
                    return Err("glTF COLOR_0 count does not match POSITION count".into());
                }
                Some(c)
            }
            None => None,
        };

        let joint_indices = match prim.attributes.get("JOINTS_0") {
            Some(&j_idx) => {
                let max_joint = node_skin
                    .and_then(|s| skins.get(s))
                    .map(|s| s.joints.len())
                    .unwrap_or(MAX_GLTF_JOINTS);
                let joints = read_joints_u16x4(root, buffers, j_idx, vert_count, max_joint)?;
                if joints.len() != vert_count {
                    return Err("glTF JOINTS_0 count does not match POSITION count".into());
                }
                Some(joints)
            }
            None => None,
        };

        let joint_weights = match prim.attributes.get("WEIGHTS_0") {
            Some(&w_idx) => {
                let weights = read_weights_f32x4(root, buffers, w_idx, vert_count)?;
                if weights.len() != vert_count {
                    return Err("glTF WEIGHTS_0 count does not match POSITION count".into());
                }
                Some(weights)
            }
            None => None,
        };

        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        if let Some(u) = uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, u);
        }
        if let Some(c) = colors {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, c);
        }
        match (joint_indices, joint_weights) {
            (Some(j), Some(w)) => {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_JOINT_INDEX,
                    VertexAttributeValues::Uint16x4(j),
                );
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_JOINT_WEIGHT,
                    VertexAttributeValues::Float32x4(w),
                );
            }
            (None, None) => {}
            _ => {
                return Err(
                    "glTF primitive must define both JOINTS_0 and WEIGHTS_0 or neither".into(),
                );
            }
        }
        mesh.insert_indices(Indices::U32(indices));

        let (material, base_color_image_idx) = build_material(
            root,
            buffers,
            prim.material,
            parent_dir,
            tint,
            read_sibling,
            decoded_images,
            budget,
        )?;

        out.push(ParsedGltfPrimitive {
            mesh,
            material,
            base_color_image_idx,
        });
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn build_material<F>(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    mat_idx: Option<usize>,
    parent_dir: &str,
    tint: Option<Rgb>,
    read_sibling: &F,
    decoded_images: &mut BTreeMap<usize, Image>,
    budget: &mut BuildBudget,
) -> Result<(StandardMaterial, Option<usize>), String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    let tint_rgb = tint.unwrap_or(Rgb::new(1.0, 1.0, 1.0));
    let gltf_mat = match mat_idx {
        Some(idx) => Some(
            root.materials
                .get(idx)
                .ok_or_else(|| format!("glTF material index {idx} out of bounds"))?,
        ),
        None => None,
    };

    let pbr = gltf_mat.and_then(|m| m.pbr_metallic_roughness.as_ref());
    let base_factor = pbr.and_then(|p| p.base_color_factor).unwrap_or([1.0; 4]);
    if !base_factor.iter().all(|c| c.is_finite()) {
        return Err("glTF baseColorFactor has non-finite component".into());
    }
    let metallic = pbr
        .and_then(|p| p.metallic_factor)
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let roughness = pbr
        .and_then(|p| p.roughness_factor)
        .unwrap_or(1.0)
        .clamp(0.04, 1.0);
    let emissive = gltf_mat
        .and_then(|m| m.emissive_factor)
        .unwrap_or([0.0; 3]);
    if !emissive.iter().all(|c| c.is_finite()) {
        return Err("glTF emissiveFactor has non-finite component".into());
    }
    let double_sided = gltf_mat.and_then(|m| m.double_sided).unwrap_or(false);
    let alpha_mode = match gltf_mat.and_then(|m| m.alpha_mode.as_deref()) {
        Some("MASK") => {
            let cutoff = gltf_mat
                .and_then(|m| m.alpha_cutoff)
                .unwrap_or(0.5)
                .clamp(0.0, 1.0);
            AlphaMode::Mask(cutoff)
        }
        Some("BLEND") => AlphaMode::Blend,
        _ => AlphaMode::Opaque,
    };

    let base_color_image_idx = if let Some(tex_info) = pbr.and_then(|p| p.base_color_texture.as_ref()) {
        let tex = root
            .textures
            .get(tex_info.index)
            .ok_or_else(|| format!("glTF texture index {} out of bounds", tex_info.index))?;
        if let Some(img_idx) = tex.source {
            if let std::collections::btree_map::Entry::Vacant(e) = decoded_images.entry(img_idx) {
                let img = decode_gltf_image(root, buffers, img_idx, parent_dir, read_sibling)?;
                let img_bytes = img.data.as_deref().map_or(0, <[u8]>::len);
                budget.texture_bytes = budget
                    .texture_bytes
                    .checked_add(img_bytes)
                    .ok_or_else(|| "glTF decoded texture size overflow".to_owned())?;
                if budget.texture_bytes > MAX_GLTF_TOTAL_TEXTURE_BYTES {
                    return Err(format!(
                        "glTF cumulative decoded texture size {} exceeds budget {MAX_GLTF_TOTAL_TEXTURE_BYTES}",
                        budget.texture_bytes
                    ));
                }
                e.insert(img);
            }
            Some(img_idx)
        } else {
            None
        }
    } else {
        None
    };

    let mat = StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(
            (base_factor[0] * tint_rgb.r).max(0.0),
            (base_factor[1] * tint_rgb.g).max(0.0),
            (base_factor[2] * tint_rgb.b).max(0.0),
            base_factor[3].clamp(0.0, 1.0),
        )),
        metallic,
        perceptual_roughness: roughness,
        emissive: LinearRgba::rgb(
            (emissive[0] * tint_rgb.r).max(0.0),
            (emissive[1] * tint_rgb.g).max(0.0),
            (emissive[2] * tint_rgb.b).max(0.0),
        ),
        alpha_mode,
        double_sided,
        cull_mode: if double_sided {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        ..default()
    };
    Ok((mat, base_color_image_idx))
}

fn decode_gltf_image<F>(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    img_idx: usize,
    parent_dir: &str,
    read_sibling: &F,
) -> Result<Image, String>
where
    F: Fn(&str, &[&str]) -> Result<Vec<u8>, String>,
{
    let img = root
        .images
        .get(img_idx)
        .ok_or_else(|| format!("glTF image index {img_idx} out of bounds"))?;
    let bytes: Vec<u8> = if let Some(bv_idx) = img.buffer_view {
        let slice = buffer_view_slice(root, buffers, bv_idx)?;
        if slice.len() > MAX_GLTF_FILE_BYTES {
            return Err("glTF embedded image exceeds size budget".into());
        }
        slice.to_vec()
    } else if let Some(uri) = &img.uri {
        load_uri_bytes(uri, parent_dir, &[".png"], read_sibling)?
    } else {
        return Err(format!("glTF image {img_idx} has neither bufferView nor uri"));
    };

    if let Some(mime) = img.mime_type.as_deref() {
        if mime != "image/png" {
            return Err(format!(
                "unsupported glTF image mimeType {mime:?} (use PNG textures for .glb/.gltf)"
            ));
        }
    }

    decode_bounded_png(&bytes)
}

fn decode_bounded_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("glTF PNG header decode failed: {e}"))?;
    let hdr = reader.info();
    if hdr.width == 0
        || hdr.height == 0
        || hdr.width > MAX_GLTF_TEXTURE_DIM
        || hdr.height > MAX_GLTF_TEXTURE_DIM
    {
        return Err(format!(
            "glTF texture {}x{} exceeds {}x{} budget",
            hdr.width, hdr.height, MAX_GLTF_TEXTURE_DIM, MAX_GLTF_TEXTURE_DIM
        ));
    }
    let out_size = reader
        .output_buffer_size()
        .ok_or_else(|| "glTF PNG output size overflow".to_owned())?;
    let mut buf = vec![0_u8; out_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("glTF PNG decode failed: {e}"))?;
    if info.width == 0
        || info.height == 0
        || info.width > MAX_GLTF_TEXTURE_DIM
        || info.height > MAX_GLTF_TEXTURE_DIM
    {
        return Err(format!(
            "glTF decoded PNG frame {}x{} exceeds {}x{} budget",
            info.width, info.height, MAX_GLTF_TEXTURE_DIM, MAX_GLTF_TEXTURE_DIM
        ));
    }
    let rgba: Vec<u8> = match info.color_type {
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
        other => return Err(format!("unsupported glTF PNG color type {other:?}")),
    };
    let expected = (info.width as usize)
        .checked_mul(info.height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "glTF PNG pixel count overflow".to_owned())?;
    if rgba.len() != expected {
        return Err(format!(
            "glTF decoded PNG length {} does not match {}x{} RGBA8",
            rgba.len(),
            info.width,
            info.height
        ));
    }
    Ok(Image::new(
        bevy::render::render_resource::Extent3d {
            width: info.width,
            height: info.height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

fn buffer_view_slice<'a>(
    root: &GltfRoot,
    buffers: &'a [Vec<u8>],
    bv_idx: usize,
) -> Result<&'a [u8], String> {
    let bv = root
        .buffer_views
        .get(bv_idx)
        .ok_or_else(|| format!("glTF bufferView {bv_idx} out of bounds"))?;
    let buf = buffers
        .get(bv.buffer)
        .ok_or_else(|| format!("glTF buffer {} out of bounds", bv.buffer))?;
    let end = bv
        .byte_offset
        .checked_add(bv.byte_length)
        .ok_or_else(|| "glTF bufferView offset overflow".to_owned())?;
    if end > buf.len() {
        return Err(format!("glTF bufferView {bv_idx} exceeds buffer length"));
    }
    Ok(&buf[bv.byte_offset..end])
}

fn accessor_layout<'a>(
    root: &'a GltfRoot,
    buffers: &'a [Vec<u8>],
    acc_idx: usize,
    elem_size: usize,
    max_count: usize,
) -> Result<(&'a GltfAccessor, &'a [u8], usize), String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF accessor {acc_idx} out of bounds"))?;
    if acc.count > max_count {
        return Err(format!(
            "glTF accessor {acc_idx} count {} exceeds remaining budget {max_count}",
            acc.count
        ));
    }
    let bv_idx = acc
        .buffer_view
        .ok_or_else(|| format!("glTF accessor {acc_idx} has no bufferView"))?;
    let bv = root
        .buffer_views
        .get(bv_idx)
        .ok_or_else(|| format!("glTF bufferView {bv_idx} out of bounds"))?;
    let slice = buffer_view_slice(root, buffers, bv_idx)?;
    let stride = bv.byte_stride.unwrap_or(elem_size);
    if stride < elem_size {
        return Err(format!("glTF bufferView {bv_idx} stride < element size"));
    }
    if acc.count > 0 {
        let last_end = acc
            .byte_offset
            .checked_add((acc.count - 1).checked_mul(stride).ok_or("stride overflow")?)
            .and_then(|v| v.checked_add(elem_size))
            .ok_or("accessor bounds overflow")?;
        if last_end > slice.len() {
            return Err(format!("glTF accessor {acc_idx} exceeds bufferView bounds"));
        }
    }
    Ok((acc, slice, stride))
}

fn read_vec3_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<[f32; 3]>, String> {
    let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 12, max_count)?;
    if acc.accessor_type != "VEC3" || acc.component_type != COMP_F32 {
        return Err(format!(
            "glTF accessor {acc_idx}: expected VEC3 f32, got {} ({})",
            acc.accessor_type, acc.component_type
        ));
    }
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let off = acc.byte_offset + i * stride;
        let v = [
            f32::from_le_bytes(slice[off..off + 4].try_into().unwrap()),
            f32::from_le_bytes(slice[off + 4..off + 8].try_into().unwrap()),
            f32::from_le_bytes(slice[off + 8..off + 12].try_into().unwrap()),
        ];
        if !v.iter().all(|c| c.is_finite()) {
            return Err(format!("glTF accessor {acc_idx} contains non-finite vertex data"));
        }
        out.push(v);
    }
    Ok(out)
}

fn read_vec2_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<[f32; 2]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF accessor {acc_idx} out of bounds"))?;
    if acc.accessor_type != "VEC2" {
        return Err(format!("glTF UV accessor {acc_idx}: expected VEC2"));
    }
    match acc.component_type {
        COMP_F32 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 8, max_count)?;
            let mut out = Vec::with_capacity(acc.count);
            for i in 0..acc.count {
                let off = acc.byte_offset + i * stride;
                let u = f32::from_le_bytes(slice[off..off + 4].try_into().unwrap());
                let v = f32::from_le_bytes(slice[off + 4..off + 8].try_into().unwrap());
                if !u.is_finite() || !v.is_finite() {
                    return Err("glTF UV contains non-finite float".into());
                }
                out.push([u, v]);
            }
            Ok(out)
        }
        COMP_U8 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 2, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    [slice[off] as f32 / 255.0, slice[off + 1] as f32 / 255.0]
                })
                .collect())
        }
        COMP_U16 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    let u = u16::from_le_bytes(slice[off..off + 2].try_into().unwrap());
                    let v = u16::from_le_bytes(slice[off + 2..off + 4].try_into().unwrap());
                    [u as f32 / 65535.0, v as f32 / 65535.0]
                })
                .collect())
        }
        other => Err(format!("unsupported glTF UV componentType {other}")),
    }
}

fn read_color_rgba_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<[f32; 4]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF accessor {acc_idx} out of bounds"))?;
    let comps = match acc.accessor_type.as_str() {
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return Err(format!("glTF COLOR_0 accessor {acc_idx}: expected VEC3/VEC4")),
    };
    let comp_bytes = match acc.component_type {
        COMP_F32 => 4,
        COMP_U16 => 2,
        COMP_U8 => 1,
        other => return Err(format!("unsupported glTF COLOR_0 componentType {other}")),
    };
    let (acc, slice, stride) =
        accessor_layout(root, buffers, acc_idx, comps * comp_bytes, max_count)?;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let off = acc.byte_offset + i * stride;
        let mut rgba = [1.0_f32; 4];
        for (c, slot) in rgba.iter_mut().take(comps).enumerate() {
            let co = off + c * comp_bytes;
            let val = match acc.component_type {
                COMP_F32 => f32::from_le_bytes(slice[co..co + 4].try_into().unwrap()),
                COMP_U16 => {
                    u16::from_le_bytes(slice[co..co + 2].try_into().unwrap()) as f32 / 65535.0
                }
                COMP_U8 => slice[co] as f32 / 255.0,
                _ => 1.0,
            };
            if !val.is_finite() {
                return Err("glTF COLOR_0 contains non-finite value".into());
            }
            *slot = val;
        }
        out.push(rgba);
    }
    Ok(out)
}

fn read_indices(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<u32>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF index accessor {acc_idx} out of bounds"))?;
    if acc.accessor_type != "SCALAR" {
        return Err("glTF index accessor must be SCALAR".into());
    }
    match acc.component_type {
        COMP_U8 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 1, max_count)?;
            Ok((0..acc.count)
                .map(|i| u32::from(slice[acc.byte_offset + i * stride]))
                .collect())
        }
        COMP_U16 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 2, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    u32::from(u16::from_le_bytes(slice[off..off + 2].try_into().unwrap()))
                })
                .collect())
        }
        COMP_U32 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    u32::from_le_bytes(slice[off..off + 4].try_into().unwrap())
                })
                .collect())
        }
        COMP_I8 | COMP_I16 | COMP_F32 => {
            Err("glTF index accessor must use unsigned integer componentType".into())
        }
        other => Err(format!("unsupported glTF index componentType {other}")),
    }
}

fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let p0 = Vec3::from_array(positions[i0]);
        let p1 = Vec3::from_array(positions[i1]);
        let p2 = Vec3::from_array(positions[i2]);
        let n = (p1 - p0).cross(p2 - p0);
        accum[i0] += n;
        accum[i1] += n;
        accum[i2] += n;
    }
    accum
        .into_iter()
        .map(|n| n.normalize_or(Vec3::Y).to_array())
        .collect()
}

fn parse_gltf_skins(root: &GltfRoot, buffers: &[Vec<u8>]) -> Result<Vec<ParsedGltfSkin>, String> {
    if root.skins.len() > MAX_GLTF_SKINS {
        return Err(format!(
            "glTF skin count {} exceeds budget {MAX_GLTF_SKINS}",
            root.skins.len()
        ));
    }
    let mut out = Vec::with_capacity(root.skins.len());
    for (skin_idx, skin) in root.skins.iter().enumerate() {
        if skin.joints.is_empty() || skin.joints.len() > MAX_GLTF_JOINTS {
            return Err(format!(
                "glTF skin {skin_idx} joint count {} outside 1..={MAX_GLTF_JOINTS}",
                skin.joints.len()
            ));
        }
        for &joint_node in &skin.joints {
            if joint_node >= root.nodes.len() {
                return Err(format!(
                    "glTF skin {skin_idx} joint node index {joint_node} out of bounds"
                ));
            }
        }
        if let Some(skel) = skin.skeleton {
            if skel >= root.nodes.len() {
                return Err(format!(
                    "glTF skin {skin_idx} skeleton node index {skel} out of bounds"
                ));
            }
        }
        let inverse_bind_matrices = match skin.inverse_bind_matrices {
            Some(acc_idx) => {
                let mats = read_mat4_f32(root, buffers, acc_idx, skin.joints.len())?;
                if mats.len() != skin.joints.len() {
                    return Err(format!(
                        "glTF skin {skin_idx} inverseBindMatrices count {} != joints count {}",
                        mats.len(),
                        skin.joints.len()
                    ));
                }
                mats
            }
            None => vec![Mat4::IDENTITY; skin.joints.len()],
        };
        out.push(ParsedGltfSkin {
            joints: skin.joints.clone(),
            inverse_bind_matrices,
            skeleton: skin.skeleton,
        });
    }
    Ok(out)
}

fn parse_gltf_animations(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
) -> Result<Vec<ParsedGltfAnimation>, String> {
    if root.animations.len() > MAX_GLTF_ANIMATIONS {
        return Err(format!(
            "glTF animation count {} exceeds budget {MAX_GLTF_ANIMATIONS}",
            root.animations.len()
        ));
    }
    let mut total_channels: usize = 0;
    let mut total_keyframes: usize = 0;
    let mut out = Vec::with_capacity(root.animations.len());

    for (anim_idx, anim) in root.animations.iter().enumerate() {
        let name = anim
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("clip_{anim_idx}"));
        let mut channels = Vec::new();
        let mut duration: f32 = 0.0;

        for ch in &anim.channels {
            let Some(target_node) = ch.target.node else {
                continue;
            };
            if target_node >= root.nodes.len() {
                return Err(format!(
                    "glTF animation {name:?} target node {target_node} out of bounds"
                ));
            }
            if !matches!(
                ch.target.path.as_str(),
                "translation" | "rotation" | "scale"
            ) {
                continue;
            }
            total_channels += 1;
            if total_channels > MAX_GLTF_ANIM_CHANNELS {
                return Err(format!(
                    "glTF animation channel count exceeds budget {MAX_GLTF_ANIM_CHANNELS}"
                ));
            }
            let sampler = anim.samplers.get(ch.sampler).ok_or_else(|| {
                format!(
                    "glTF animation {name:?} sampler index {} out of bounds",
                    ch.sampler
                )
            })?;
            let interpolation = match sampler.interpolation.as_deref().unwrap_or("LINEAR") {
                "STEP" => ParsedGltfInterpolation::Step,
                "LINEAR" => ParsedGltfInterpolation::Linear,
                "CUBICSPLINE" => ParsedGltfInterpolation::CubicSpline,
                other => {
                    return Err(format!(
                        "unsupported glTF animation interpolation {other:?}"
                    ))
                }
            };
            let remaining_kf = MAX_GLTF_KEYFRAMES.saturating_sub(total_keyframes);
            let timestamps = read_scalar_f32(root, buffers, sampler.input, remaining_kf)?;
            if timestamps.is_empty() {
                return Err(format!("glTF animation {name:?} channel has 0 keyframes"));
            }
            for i in 0..timestamps.len() {
                if timestamps[i] < 0.0 {
                    return Err(format!(
                        "glTF animation {name:?} has negative keyframe timestamp"
                    ));
                }
                if i > 0 && timestamps[i] < timestamps[i - 1] {
                    return Err(format!(
                        "glTF animation {name:?} timestamps must be non-decreasing"
                    ));
                }
            }
            total_keyframes += timestamps.len();
            if let Some(&last_t) = timestamps.last() {
                duration = duration.max(last_t);
            }
            let expected_out = match interpolation {
                ParsedGltfInterpolation::CubicSpline => timestamps
                    .len()
                    .checked_mul(3)
                    .ok_or_else(|| "glTF animation keyframe count overflow".to_owned())?,
                ParsedGltfInterpolation::Step | ParsedGltfInterpolation::Linear => timestamps.len(),
            };
            let track = match ch.target.path.as_str() {
                "translation" => {
                    let vals = read_vec3_f32(root, buffers, sampler.output, expected_out)?;
                    if vals.len() != expected_out {
                        return Err(format!(
                            "glTF animation {name:?} translation output count {} != expected {expected_out}",
                            vals.len()
                        ));
                    }
                    ParsedGltfAnimTrack::Translation(vals)
                }
                "scale" => {
                    let vals = read_vec3_f32(root, buffers, sampler.output, expected_out)?;
                    if vals.len() != expected_out {
                        return Err(format!(
                            "glTF animation {name:?} scale output count {} != expected {expected_out}",
                            vals.len()
                        ));
                    }
                    ParsedGltfAnimTrack::Scale(vals)
                }
                "rotation" => {
                    let vals = read_vec4_f32(root, buffers, sampler.output, expected_out)?;
                    if vals.len() != expected_out {
                        return Err(format!(
                            "glTF animation {name:?} rotation output count {} != expected {expected_out}",
                            vals.len()
                        ));
                    }
                    ParsedGltfAnimTrack::Rotation(vals)
                }
                _ => unreachable!(),
            };
            channels.push(ParsedGltfAnimChannel {
                target_node,
                interpolation,
                timestamps,
                track,
            });
        }
        out.push(ParsedGltfAnimation {
            name,
            duration,
            channels,
        });
    }
    Ok(out)
}

fn read_joints_u16x4(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
    max_joint_exclusive: usize,
) -> Result<Vec<[u16; 4]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF JOINTS_0 accessor {acc_idx} out of bounds"))?;
    if acc.accessor_type != "VEC4" {
        return Err(format!(
            "glTF JOINTS_0 accessor {acc_idx}: expected VEC4, got {}",
            acc.accessor_type
        ));
    }
    let out = match acc.component_type {
        COMP_U8 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            let mut v = Vec::with_capacity(acc.count);
            for i in 0..acc.count {
                let off = acc.byte_offset + i * stride;
                let j = [
                    u16::from(slice[off]),
                    u16::from(slice[off + 1]),
                    u16::from(slice[off + 2]),
                    u16::from(slice[off + 3]),
                ];
                v.push(j);
            }
            v
        }
        COMP_U16 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 8, max_count)?;
            let mut v = Vec::with_capacity(acc.count);
            for i in 0..acc.count {
                let off = acc.byte_offset + i * stride;
                let j = [
                    u16::from_le_bytes(slice[off..off + 2].try_into().unwrap()),
                    u16::from_le_bytes(slice[off + 2..off + 4].try_into().unwrap()),
                    u16::from_le_bytes(slice[off + 4..off + 6].try_into().unwrap()),
                    u16::from_le_bytes(slice[off + 6..off + 8].try_into().unwrap()),
                ];
                v.push(j);
            }
            v
        }
        other => {
            return Err(format!(
                "unsupported glTF JOINTS_0 componentType {other} (expected u8 or u16)"
            ))
        }
    };
    for joints in &out {
        for &j in joints {
            if usize::from(j) >= max_joint_exclusive {
                return Err(format!(
                    "glTF JOINTS_0 index {j} out of bounds for skin with {max_joint_exclusive} joints"
                ));
            }
        }
    }
    Ok(out)
}

fn read_weights_f32x4(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<[f32; 4]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF WEIGHTS_0 accessor {acc_idx} out of bounds"))?;
    if acc.accessor_type != "VEC4" {
        return Err(format!(
            "glTF WEIGHTS_0 accessor {acc_idx}: expected VEC4, got {}",
            acc.accessor_type
        ));
    }
    let raw = match acc.component_type {
        COMP_F32 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 16, max_count)?;
            let mut v = Vec::with_capacity(acc.count);
            for i in 0..acc.count {
                let off = acc.byte_offset + i * stride;
                let w = [
                    f32::from_le_bytes(slice[off..off + 4].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 4..off + 8].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 8..off + 12].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 12..off + 16].try_into().unwrap()),
                ];
                if !w.iter().all(|c| c.is_finite()) {
                    return Err("glTF WEIGHTS_0 contains non-finite float".into());
                }
                v.push(w);
            }
            v
        }
        COMP_U8 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            (0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    [
                        slice[off] as f32 / 255.0,
                        slice[off + 1] as f32 / 255.0,
                        slice[off + 2] as f32 / 255.0,
                        slice[off + 3] as f32 / 255.0,
                    ]
                })
                .collect()
        }
        COMP_U16 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 8, max_count)?;
            (0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    [
                        u16::from_le_bytes(slice[off..off + 2].try_into().unwrap()) as f32 / 65535.0,
                        u16::from_le_bytes(slice[off + 2..off + 4].try_into().unwrap()) as f32 / 65535.0,
                        u16::from_le_bytes(slice[off + 4..off + 6].try_into().unwrap()) as f32 / 65535.0,
                        u16::from_le_bytes(slice[off + 6..off + 8].try_into().unwrap()) as f32 / 65535.0,
                    ]
                })
                .collect()
        }
        other => {
            return Err(format!(
                "unsupported glTF WEIGHTS_0 componentType {other} (expected f32, u8, or u16)"
            ))
        }
    };
    Ok(raw
        .into_iter()
        .map(|w| {
            let clamped = [w[0].max(0.0), w[1].max(0.0), w[2].max(0.0), w[3].max(0.0)];
            let sum = clamped[0] + clamped[1] + clamped[2] + clamped[3];
            if sum > 1e-6 {
                let inv = sum.recip();
                [
                    clamped[0] * inv,
                    clamped[1] * inv,
                    clamped[2] * inv,
                    clamped[3] * inv,
                ]
            } else {
                [1.0, 0.0, 0.0, 0.0]
            }
        })
        .collect())
}

fn read_mat4_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<Mat4>, String> {
    let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 64, max_count)?;
    if acc.accessor_type != "MAT4" || acc.component_type != COMP_F32 {
        return Err(format!(
            "glTF accessor {acc_idx}: expected MAT4 f32, got {} ({})",
            acc.accessor_type, acc.component_type
        ));
    }
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let off = acc.byte_offset + i * stride;
        let mut cols = [0.0_f32; 16];
        for (k, slot) in cols.iter_mut().enumerate() {
            let fo = off + k * 4;
            let v = f32::from_le_bytes(slice[fo..fo + 4].try_into().unwrap());
            if !v.is_finite() {
                return Err(format!("glTF MAT4 accessor {acc_idx} contains non-finite float"));
            }
            *slot = v;
        }
        out.push(Mat4::from_cols_array(&cols));
    }
    Ok(out)
}

fn read_scalar_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<f32>, String> {
    let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
    if acc.accessor_type != "SCALAR" || acc.component_type != COMP_F32 {
        return Err(format!(
            "glTF accessor {acc_idx}: expected SCALAR f32, got {} ({})",
            acc.accessor_type, acc.component_type
        ));
    }
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let off = acc.byte_offset + i * stride;
        let v = f32::from_le_bytes(slice[off..off + 4].try_into().unwrap());
        if !v.is_finite() {
            return Err(format!("glTF SCALAR accessor {acc_idx} contains non-finite float"));
        }
        out.push(v);
    }
    Ok(out)
}

fn read_vec4_f32(
    root: &GltfRoot,
    buffers: &[Vec<u8>],
    acc_idx: usize,
    max_count: usize,
) -> Result<Vec<[f32; 4]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or_else(|| format!("glTF VEC4 accessor {acc_idx} out of bounds"))?;
    if acc.accessor_type != "VEC4" {
        return Err(format!(
            "glTF accessor {acc_idx}: expected VEC4, got {}",
            acc.accessor_type
        ));
    }
    match acc.component_type {
        COMP_F32 => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 16, max_count)?;
            let mut out = Vec::with_capacity(acc.count);
            for i in 0..acc.count {
                let off = acc.byte_offset + i * stride;
                let v = [
                    f32::from_le_bytes(slice[off..off + 4].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 4..off + 8].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 8..off + 12].try_into().unwrap()),
                    f32::from_le_bytes(slice[off + 12..off + 16].try_into().unwrap()),
                ];
                if !v.iter().all(|c| c.is_finite()) {
                    return Err(format!("glTF VEC4 accessor {acc_idx} contains non-finite float"));
                }
                out.push(v);
            }
            Ok(out)
        }
        COMP_I8 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    [
                        ((slice[off] as i8) as f32 / 127.0).max(-1.0),
                        ((slice[off + 1] as i8) as f32 / 127.0).max(-1.0),
                        ((slice[off + 2] as i8) as f32 / 127.0).max(-1.0),
                        ((slice[off + 3] as i8) as f32 / 127.0).max(-1.0),
                    ]
                })
                .collect())
        }
        COMP_U8 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 4, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    [
                        slice[off] as f32 / 255.0,
                        slice[off + 1] as f32 / 255.0,
                        slice[off + 2] as f32 / 255.0,
                        slice[off + 3] as f32 / 255.0,
                    ]
                })
                .collect())
        }
        COMP_I16 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 8, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    let r = |o: usize| {
                        (i16::from_le_bytes(slice[o..o + 2].try_into().unwrap()) as f32 / 32767.0)
                            .max(-1.0)
                    };
                    [r(off), r(off + 2), r(off + 4), r(off + 6)]
                })
                .collect())
        }
        COMP_U16 if acc.normalized => {
            let (acc, slice, stride) = accessor_layout(root, buffers, acc_idx, 8, max_count)?;
            Ok((0..acc.count)
                .map(|i| {
                    let off = acc.byte_offset + i * stride;
                    let r = |o: usize| {
                        u16::from_le_bytes(slice[o..o + 2].try_into().unwrap()) as f32 / 65535.0
                    };
                    [r(off), r(off + 2), r(off + 4), r(off + 6)]
                })
                .collect())
        }
        other => Err(format!("unsupported glTF VEC4 componentType {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_minimal_glb(emissive: [f32; 3]) -> Vec<u8> {
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let indices: [u16; 3] = [0, 1, 2];
        let mut bin = Vec::new();
        for p in &positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let idx_offset = bin.len();
        for i in &indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let json = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0, "translation": [1.0, 2.0, 3.0] }],
            "meshes": [{
                "primitives": [{
                    "attributes": { "POSITION": 0 },
                    "indices": 1,
                    "material": 0
                }]
            }],
            "materials": [{
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.2, 0.8, 1.0, 1.0],
                    "metallicFactor": 0.25,
                    "roughnessFactor": 0.35
                },
                "emissiveFactor": emissive,
                "doubleSided": true
            }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": idx_offset, "byteLength": 6 }
            ],
            "buffers": [{ "byteLength": bin.len() }]
        });
        let mut json_bytes = serde_json::to_vec(&json).unwrap();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }
        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        out.extend_from_slice(&GLB_VERSION_2.to_le_bytes());
        out.extend_from_slice(&(total_len as u32).to_le_bytes());
        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
        out.extend_from_slice(&json_bytes);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&bin);
        out
    }

    #[test]
    fn parses_valid_glb_with_normal_fallback_and_pbr_tint() {
        let glb = build_minimal_glb([0.1, 0.5, 0.8]);
        let parsed = parse_gltf_bytes(
            &glb,
            true,
            "assets/meshes",
            Some(Rgb::new(0.5, 1.0, 1.0)),
            &|_, _| Err("unexpected sibling read".into()),
        )
        .expect("valid GLB should parse");
        assert_eq!(parsed.roots.len(), 1);
        assert_eq!(parsed.total_vertices, 3);
        assert_eq!(parsed.total_indices, 3);
        assert_eq!(parsed.total_primitives, 1);
        assert_eq!(parsed.roots[0].transform.translation, Vec3::new(1.0, 2.0, 3.0));
        let prim = &parsed.roots[0].primitives[0];
        assert!(prim.mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_some());
        assert!(prim.material.double_sided);
        assert!((prim.material.metallic - 0.25).abs() < 1e-5);
    }

    #[test]
    fn rejects_external_and_traversal_uris_in_gltf() {
        for bad_uri in [
            "http://example.com/evil.bin",
            "file:///etc/passwd",
            "../secret.bin",
            "drive:\\system\\win.ini",
            "/absolute/path.bin",
        ] {
            let gltf = serde_json::json!({
                "asset": { "version": "2.0" },
                "buffers": [{ "uri": bad_uri, "byteLength": 4 }]
            });
            let bytes = serde_json::to_vec(&gltf).unwrap();
            let err = parse_gltf_bytes(&bytes, false, "assets/meshes", None, &|_, _| {
                panic!("sandbox must reject {bad_uri:?} before reading")
            })
            .err()
            .expect("expected sandbox rejection");
            assert!(
                err.contains("sandbox"),
                "expected sandbox error for {bad_uri:?}, got {err}"
            );
        }
    }

    #[test]
    fn rejects_node_cycles_and_out_of_bounds_indices() {
        let cyclic = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "children": [0] }]
        });
        let err = parse_gltf_bytes(
            &serde_json::to_vec(&cyclic).unwrap(),
            false,
            "assets/meshes",
            None,
            &|_, _| Err("none".into()),
        )
        .err()
        .expect("expected cycle rejection");
        assert!(err.contains("cycle"), "got: {err}");

        // Out-of-bounds vertex index (index 99 on 3-vertex mesh).
        let mut glb = build_minimal_glb([0.0; 3]);
        // Corrupt the last u16 index inside the BIN chunk.
        let len = glb.len();
        glb[len - 4] = 99;
        glb[len - 3] = 0;
        assert!(parse_gltf_bytes(&glb, true, "assets/meshes", None, &|_, _| Err("none".into())).is_err());
    }

    #[test]
    fn rejects_oob_buffer_view_singular_matrix_buffer_cap_and_oversized_accessor() {
        // Finding #1: OOB accessor.bufferView returns Err instead of panicking.
        let oob_bv = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "accessors": [{ "bufferView": 99, "componentType": 5126, "count": 3, "type": "VEC3" }],
            "bufferViews": [],
            "buffers": []
        });
        let err = parse_gltf_bytes(&serde_json::to_vec(&oob_bv).unwrap(), false, "assets", None, &|_, _| Err("none".into()))
            .err()
            .expect("OOB bufferView must return Err");
        assert!(err.contains("bufferView"), "got: {err}");

        // Finding #2: singular zero matrix returns Err without glam_assert panic.
        let singular = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "matrix": [0.0,0.0,0.0,0.0, 0.0,0.0,0.0,0.0, 0.0,0.0,0.0,0.0, 0.0,0.0,0.0,1.0] }]
        });
        let err = parse_gltf_bytes(&serde_json::to_vec(&singular).unwrap(), false, "assets", None, &|_, _| Err("none".into()))
            .err()
            .expect("singular matrix must return Err");
        assert!(err.contains("singular"), "got: {err}");

        // Finding #3a: > MAX_GLTF_BUFFERS rejected before reading.
        let many_bufs = serde_json::json!({
            "asset": { "version": "2.0" },
            "buffers": vec![serde_json::json!({"byteLength": 0}); MAX_GLTF_BUFFERS + 1]
        });
        assert!(parse_gltf_bytes(&serde_json::to_vec(&many_bufs).unwrap(), false, "assets", None, &|_, _| Err("none".into())).is_err());

        // Finding #3b: oversized accessor.count rejected before Vec::with_capacity.
        let huge_acc = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": MAX_GLTF_VERTICES + 1, "type": "VEC3" }],
            "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 4 }],
            "buffers": [{ "uri": "data:application/octet-stream;base64,AAAAAA==", "byteLength": 4 }]
        });
        let err = parse_gltf_bytes(&serde_json::to_vec(&huge_acc).unwrap(), false, "assets", None, &|_, _| Err("none".into()))
            .err()
            .expect("oversized accessor must fail before allocation");
        assert!(err.contains("exceeds remaining budget"), "got: {err}");
    }

    #[test]
    fn deduplicates_shared_images_across_multiple_primitives() {
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 2, 2);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255_u8; 16]).unwrap();
        }
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mut bin = Vec::new();
        for p in &positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let img_off = bin.len();
        bin.extend_from_slice(&png_bytes);
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let json = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{
                "primitives": [
                    { "attributes": { "POSITION": 0 }, "material": 0 },
                    { "attributes": { "POSITION": 0 }, "material": 0 }
                ]
            }],
            "materials": [{
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": 0 }
                }
            }],
            "textures": [{ "source": 0 }],
            "images": [{ "bufferView": 1, "mimeType": "image/png" }],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": img_off, "byteLength": png_bytes.len() }
            ],
            "buffers": [{ "byteLength": bin.len() }]
        });
        let mut jb = serde_json::to_vec(&json).unwrap();
        while !jb.len().is_multiple_of(4) {
            jb.push(b' ');
        }
        let total = 12 + 8 + jb.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        glb.extend_from_slice(&GLB_VERSION_2.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(jb.len() as u32).to_le_bytes());
        glb.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
        glb.extend_from_slice(&jb);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
        glb.extend_from_slice(&bin);

        let parsed = parse_gltf_bytes(&glb, true, "assets/meshes", None, &|_, _| Err("none".into()))
            .expect("shared texture GLB should parse");
        assert_eq!(parsed.roots[0].primitives.len(), 2);
        assert_eq!(parsed.images.len(), 1, "shared image must be decoded once");
        assert_eq!(parsed.roots[0].primitives[0].base_color_image_idx, Some(0));
        assert_eq!(parsed.roots[0].primitives[1].base_color_image_idx, Some(0));
    }

    fn build_skinned_animated_glb(oob_joint: bool, interp: &str) -> Vec<u8> {
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let joints: [[u8; 4]; 3] = if oob_joint {
            [[0, 0, 0, 0], [5, 0, 0, 0], [0, 0, 0, 0]]
        } else {
            [[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0]]
        };
        let weights: [[f32; 4]; 3] = [
            [2.0, 0.0, 0.0, 0.0],
            [0.5, 0.5, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
        ];
        let ibms: [Mat4; 2] = [
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)),
        ];
        let times: [f32; 2] = [0.0, 1.0];
        let rots: Vec<[f32; 4]> = if interp == "CUBICSPLINE" {
            vec![
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.70710677, 0.0, 0.70710677],
                [0.0, 0.0, 0.0, 0.0],
            ]
        } else {
            vec![[0.0, 0.0, 0.0, 1.0], [0.0, 0.70710677, 0.0, 0.70710677]]
        };

        let mut bin = Vec::new();
        let pos_off = bin.len();
        for p in &positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let pos_len = bin.len() - pos_off;

        let j_off = bin.len();
        for j in &joints {
            bin.extend_from_slice(j);
        }
        let j_len = bin.len() - j_off;

        let w_off = bin.len();
        for w in &weights {
            for c in w {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let w_len = bin.len() - w_off;

        let ibm_off = bin.len();
        for m in &ibms {
            for c in m.to_cols_array() {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let ibm_len = bin.len() - ibm_off;

        let t_off = bin.len();
        for t in &times {
            bin.extend_from_slice(&t.to_le_bytes());
        }
        let t_len = bin.len() - t_off;

        let r_off = bin.len();
        for r in &rots {
            for c in r {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let r_len = bin.len() - r_off;
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }

        let json = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0, 1] }],
            "nodes": [
                { "name": "MeshNode", "mesh": 0, "skin": 0 },
                { "name": "RootJoint", "children": [2] },
                { "name": "TipJoint", "translation": [0.0, 1.0, 0.0] }
            ],
            "skins": [{
                "inverseBindMatrices": 3,
                "skeleton": 1,
                "joints": [1, 2]
            }],
            "meshes": [{
                "primitives": [{
                    "attributes": { "POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2 }
                }]
            }],
            "animations": [{
                "name": "wave",
                "samplers": [{ "input": 4, "interpolation": interp, "output": 5 }],
                "channels": [{ "sampler": 0, "target": { "node": 2, "path": "rotation" } }]
            }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4" },
                { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4" },
                { "bufferView": 3, "componentType": 5126, "count": 2, "type": "MAT4" },
                { "bufferView": 4, "componentType": 5126, "count": 2, "type": "SCALAR" },
                { "bufferView": 5, "componentType": 5126, "count": rots.len(), "type": "VEC4" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": pos_off, "byteLength": pos_len },
                { "buffer": 0, "byteOffset": j_off, "byteLength": j_len },
                { "buffer": 0, "byteOffset": w_off, "byteLength": w_len },
                { "buffer": 0, "byteOffset": ibm_off, "byteLength": ibm_len },
                { "buffer": 0, "byteOffset": t_off, "byteLength": t_len },
                { "buffer": 0, "byteOffset": r_off, "byteLength": r_len }
            ],
            "buffers": [{ "byteLength": bin.len() }]
        });
        let mut jb = serde_json::to_vec(&json).unwrap();
        while !jb.len().is_multiple_of(4) {
            jb.push(b' ');
        }
        let total = 12 + 8 + jb.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        glb.extend_from_slice(&GLB_VERSION_2.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(jb.len() as u32).to_le_bytes());
        glb.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
        glb.extend_from_slice(&jb);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
        glb.extend_from_slice(&bin);
        glb
    }

    #[test]
    fn parses_skinned_and_animated_glb_linear_step_and_cubicspline() {
        for (interp, expected_mode) in [
            ("LINEAR", ParsedGltfInterpolation::Linear),
            ("STEP", ParsedGltfInterpolation::Step),
            ("CUBICSPLINE", ParsedGltfInterpolation::CubicSpline),
        ] {
            let glb = build_skinned_animated_glb(false, interp);
            let parsed = parse_gltf_bytes(&glb, true, "assets", None, &|_, _| Err("none".into()))
                .expect("skinned animated GLB should parse");
            assert_eq!(parsed.skins.len(), 1);
            assert_eq!(parsed.skins[0].joints, vec![1, 2]);
            assert_eq!(parsed.skins[0].inverse_bind_matrices.len(), 2);
            assert_eq!(parsed.animations.len(), 1);
            assert_eq!(parsed.animations[0].name, "wave");
            assert!((parsed.animations[0].duration - 1.0).abs() < 1e-5);
            assert_eq!(parsed.animations[0].channels[0].interpolation, expected_mode);
            let mesh = &parsed.roots[0].primitives[0].mesh;
            assert!(mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_some());
            let Some(VertexAttributeValues::Float32x4(weights)) =
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
            else {
                panic!("expected Float32x4 joint weights");
            };
            // Vertex 0 had [2,0,0,0] -> re-normalized to [1,0,0,0]; vertex 2 had [0,0,0,0] -> [1,0,0,0]
            assert!((weights[0][0] - 1.0).abs() < 1e-5);
            assert!((weights[2][0] - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn rejects_oob_joint_index_in_skinned_glb() {
        let glb = build_skinned_animated_glb(true, "LINEAR");
        let err = parse_gltf_bytes(&glb, true, "assets", None, &|_, _| Err("none".into()))
            .err()
            .expect("OOB JOINTS_0 must fail");
        assert!(err.contains("JOINTS_0 index 5 out of bounds"), "err={err}");
    }

    #[test]
    fn rejects_partial_skin_attributes_and_skips_unskinned_primitive_in_skinned_node() {
        // 1. Primitive with JOINTS_0 but missing WEIGHTS_0 must be rejected.
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let joints: [[u8; 4]; 3] = [[0, 0, 0, 0]; 3];
        let mut bin = Vec::new();
        for p in &positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let j_off = bin.len();
        for j in &joints {
            bin.extend_from_slice(j);
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let json_partial = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0, 1] }],
            "nodes": [
                { "name": "MeshNode", "mesh": 0, "skin": 0 },
                { "name": "RootJoint" }
            ],
            "skins": [{ "joints": [1] }],
            "meshes": [{
                "primitives": [{ "attributes": { "POSITION": 0, "JOINTS_0": 1 } }]
            }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": j_off, "byteLength": 12 }
            ],
            "buffers": [{ "byteLength": bin.len() }]
        });
        let make_glb = |val: serde_json::Value| {
            let mut jb = serde_json::to_vec(&val).unwrap();
            while !jb.len().is_multiple_of(4) {
                jb.push(b' ');
            }
            let total = 12 + 8 + jb.len() + 8 + bin.len();
            let mut glb = Vec::with_capacity(total);
            glb.extend_from_slice(&GLB_MAGIC.to_le_bytes());
            glb.extend_from_slice(&GLB_VERSION_2.to_le_bytes());
            glb.extend_from_slice(&(total as u32).to_le_bytes());
            glb.extend_from_slice(&(jb.len() as u32).to_le_bytes());
            glb.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
            glb.extend_from_slice(&jb);
            glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
            glb.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
            glb.extend_from_slice(&bin);
            glb
        };
        let err = parse_gltf_bytes(&make_glb(json_partial), true, "assets", None, &|_, _| {
            Err("none".into())
        })
        .err()
        .expect("partial JOINTS_0 without WEIGHTS_0 must fail");
        assert!(err.contains("JOINTS_0 and WEIGHTS_0"), "err={err}");

        // 2. Primitive with neither JOINTS_0 nor WEIGHTS_0 inside a node with skin: Some(0)
        // must spawn WITHOUT SkinnedMesh attached.
        let json_unskinned = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0, 1] }],
            "nodes": [
                { "name": "MeshNode", "mesh": 0, "skin": 0 },
                { "name": "RootJoint" }
            ],
            "skins": [{ "joints": [1] }],
            "meshes": [{
                "primitives": [{ "attributes": { "POSITION": 0 } }]
            }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 }
            ],
            "buffers": [{ "byteLength": bin.len() }]
        });
        let parsed =
            parse_gltf_bytes(&make_glb(json_unskinned), true, "assets", None, &|_, _| {
                Err("none".into())
            })
            .expect("unskinned primitive in skinned node should parse");

        let mut world = World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(Assets::<Image>::default());
        world.insert_resource(Assets::<SkinnedMeshInverseBindposes>::default());
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
                world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                    world.resource_scope(
                        |world, mut ibps: Mut<Assets<SkinnedMeshInverseBindposes>>| {
                            let mut commands = world.commands();
                            let _ = spawn_parsed_gltf_skinned(
                                &mut commands,
                                &mut meshes,
                                &mut materials,
                                &mut images,
                                &mut ibps,
                                parsed,
                                Transform::IDENTITY,
                                Visibility::Visible,
                            );
                        },
                    );
                });
            });
        });
        world.flush();
        let mesh_count = world.query::<&Mesh3d>().iter(&world).count();
        let skinned_count = world.query::<&SkinnedMesh>().iter(&world).count();
        assert_eq!(mesh_count, 1);
        assert_eq!(
            skinned_count, 0,
            "unskinned primitive must not receive SkinnedMesh"
        );
    }
}
