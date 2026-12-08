// SPDX-License-Identifier: MIT OR Apache-2.0
//! JavaScript API 0.3 Pillar 1 modules (`nvforever.coopNet`, `nvforever.eventsV03`),
//! installed strictly when `codemod.api-version() == "0.3"`.

use crate::api::{error_code_str, throw_coded_error};
use nvforever_codemod::types::{Error as HostError, ErrorCode, Vec3};
use nvforever_codemod::v02::{Quat, Rgba, TextAlign};
use nvforever_codemod::v03::{
    anim_ik, coop_net, events_v03, mod_interop, render_fx, ui_menus, world_builder, world_sim,
    ActiveRagdollSpec, ActiveReverbInfo, AnimIkOwnedHandle, DoorPortalSpec, EventKindV03,
    EventV03, ExportedFnInfo, HudRttSpec, IkLimb, IkSolver, IkSubject, IkTargetSpec,
    InteriorCellSpec, LoadedModInfo, LobbyStatus, MaterialOverrideSpec, MaterialTarget,
    ModSyncEntry, NavmeshQuad, NavmeshRegionSpec, NetOwnedHandle, PeerInfo, PostShaderSpec,
    RagdollBoneGroup, RenderCameraSpec, RenderFxOwnedHandle, ReplicatedEntityKind,
    ReplicatedEntitySpec, ReplicatedEntityState, ReverbPreset, ReverbZoneShape, ReverbZoneSpec,
    SimAgentEvent, SimAgentKind, SimAgentSnapshot, SimAgentSpec, SimAgentState, SkinnedRigSpec,
    SpawnPoint, TerrainBrushKind, TerrainSculptSpec, UiButtonSpec, UiGridSlot,
    UiInventoryGridSpec, UiLabelSpec, UiLayoutMode, UiListItem, UiMenuEventKind,
    UiMenuOwnedHandle, UiPanelSpec, UiPreview3dSpec, UiPreviewAngles, UiScrollListSpec,
    UiSliderSpec, UiTabsSpec, UiTextInputSpec, UiToggleSpec, UiWidgetKind, UiWidgetSpec,
    UiWidgetValue, WorldOwnedHandle, WorldSimOwnedHandle,
};
use rquickjs::{
    class::Trace, function::Opt, Array, Class, Ctx, Exception, Function, JsLifetime, Object,
    Result, TypedArray, Value,
};

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "NetOwnedHandle")]
pub struct JsNetOwnedHandle {
    #[qjs(skip_trace)]
    inner: NetOwnedHandle,
}

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "WorldOwnedHandle")]
pub struct JsWorldOwnedHandle {
    #[qjs(skip_trace)]
    inner: WorldOwnedHandle,
}

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "RenderFxOwnedHandle")]
pub struct JsRenderFxOwnedHandle {
    #[qjs(skip_trace)]
    inner: RenderFxOwnedHandle,
}

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "AnimIkOwnedHandle")]
pub struct JsAnimIkOwnedHandle {
    #[qjs(skip_trace)]
    inner: AnimIkOwnedHandle,
}

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "UiMenuOwnedHandle")]
pub struct JsUiMenuOwnedHandle {
    #[qjs(skip_trace)]
    inner: UiMenuOwnedHandle,
}

#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "WorldSimOwnedHandle")]
pub struct JsWorldSimOwnedHandle {
    #[qjs(skip_trace)]
    inner: WorldSimOwnedHandle,
}

fn extract_world_sim_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<WorldSimOwnedHandle> {
    let cls = Class::<JsWorldSimOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a worldSim agent handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_world_sim_handle<'js>(
    ctx: Ctx<'js>,
    inner: WorldSimOwnedHandle,
) -> Result<Class<'js, JsWorldSimOwnedHandle>> {
    Class::instance(ctx, JsWorldSimOwnedHandle { inner })
}

fn parse_sim_agent_kind(ctx: &Ctx<'_>, name: &str) -> Result<SimAgentKind> {
    match name {
        "caravan" => Ok(SimAgentKind::Caravan),
        "squad" => Ok(SimAgentKind::Squad),
        "creature" => Ok(SimAgentKind::Creature),
        "vehicle" => Ok(SimAgentKind::Vehicle),
        "economy-node" => Ok(SimAgentKind::EconomyNode),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown sim agent kind {name:?}"),
        )),
    }
}

fn sim_agent_kind_str(kind: SimAgentKind) -> &'static str {
    match kind {
        SimAgentKind::Caravan => "caravan",
        SimAgentKind::Squad => "squad",
        SimAgentKind::Creature => "creature",
        SimAgentKind::Vehicle => "vehicle",
        SimAgentKind::EconomyNode => "economy-node",
    }
}

fn sim_agent_state_str(state: SimAgentState) -> &'static str {
    match state {
        SimAgentState::VirtualOffscreen => "virtual-offscreen",
        SimAgentState::MaterializedOnline => "materialized-online",
    }
}

fn parse_reverb_zone_shape(ctx: &Ctx<'_>, name: &str) -> Result<ReverbZoneShape> {
    match name {
        "box" => Ok(ReverbZoneShape::Box),
        "sphere" => Ok(ReverbZoneShape::Sphere),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown reverb zone shape {name:?}"),
        )),
    }
}

fn parse_reverb_preset(ctx: &Ctx<'_>, name: &str) -> Result<ReverbPreset> {
    match name {
        "none" => Ok(ReverbPreset::None),
        "cave" => Ok(ReverbPreset::Cave),
        "canyon" => Ok(ReverbPreset::Canyon),
        "metal-vault" => Ok(ReverbPreset::MetalVault),
        "stone-corridor" => Ok(ReverbPreset::StoneCorridor),
        "sewer-pipe" => Ok(ReverbPreset::SewerPipe),
        "auditorium" => Ok(ReverbPreset::Auditorium),
        "hangar" => Ok(ReverbPreset::Hangar),
        "underwater" => Ok(ReverbPreset::Underwater),
        "mountains" => Ok(ReverbPreset::Mountains),
        "city" => Ok(ReverbPreset::City),
        "small-room" => Ok(ReverbPreset::SmallRoom),
        "large-room" => Ok(ReverbPreset::LargeRoom),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown reverb preset {name:?}"),
        )),
    }
}

fn reverb_preset_str(preset: ReverbPreset) -> &'static str {
    match preset {
        ReverbPreset::None => "none",
        ReverbPreset::Cave => "cave",
        ReverbPreset::Canyon => "canyon",
        ReverbPreset::MetalVault => "metal-vault",
        ReverbPreset::StoneCorridor => "stone-corridor",
        ReverbPreset::SewerPipe => "sewer-pipe",
        ReverbPreset::Auditorium => "auditorium",
        ReverbPreset::Hangar => "hangar",
        ReverbPreset::Underwater => "underwater",
        ReverbPreset::Mountains => "mountains",
        ReverbPreset::City => "city",
        ReverbPreset::SmallRoom => "small-room",
        ReverbPreset::LargeRoom => "large-room",
    }
}

fn parse_vec3_list(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<Vec3>> {
    if v.is_undefined() || v.is_null() {
        return Ok(Vec::new());
    }
    let Some(arr) = v.as_array() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected array for {field}"),
        ));
    };
    let mut out = Vec::with_capacity(arr.len());
    for i in 0..arr.len() {
        let elem: Value<'_> = arr.get(i)?;
        out.push(parse_vec3(ctx, &elem, field)?);
    }
    Ok(out)
}

fn sim_agent_snapshot_obj<'js>(
    ctx: &Ctx<'js>,
    s: &SimAgentSnapshot,
) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("handle", wrap_world_sim_handle(ctx.clone(), s.handle)?)?;
    o.set("agentKey", s.agent_key.as_str())?;
    o.set("kind", sim_agent_kind_str(s.kind))?;
    o.set("state", sim_agent_state_str(s.state))?;
    o.set("worldId", f64::from(s.world_id))?;
    o.set("pos", vec3_obj(ctx, s.pos)?)?;
    o.set("yaw", f64::from(s.yaw))?;
    o.set("waypointIndex", f64::from(s.waypoint_index))?;
    match s.materialized_ref {
        Some(r) => o.set("materializedRef", f64::from(r))?,
        None => o.set("materializedRef", Value::new_null(ctx.clone()))?,
    }
    o.set("payload", bytes_to_js(ctx, &s.payload)?)?;
    Ok(o)
}

fn fill_sim_agent_event_obj<'js>(
    ctx: &Ctx<'js>,
    o: &Object<'js>,
    kind: &str,
    info: &SimAgentEvent,
) -> Result<()> {
    o.set("kind", kind)?;
    o.set("handle", wrap_world_sim_handle(ctx.clone(), info.handle)?)?;
    o.set("agentKey", info.agent_key.as_str())?;
    o.set("agentKind", sim_agent_kind_str(info.kind))?;
    o.set("state", sim_agent_state_str(info.state))?;
    o.set("pos", vec3_obj(ctx, info.pos)?)?;
    o.set("yaw", f64::from(info.yaw))?;
    o.set("waypointIndex", f64::from(info.waypoint_index))?;
    match info.materialized_ref {
        Some(r) => o.set("materializedRef", f64::from(r))?,
        None => o.set("materializedRef", Value::new_null(ctx.clone()))?,
    }
    o.set("payload", bytes_to_js(ctx, &info.payload)?)?;
    Ok(())
}

fn active_reverb_obj<'js>(ctx: &Ctx<'js>, info: &ActiveReverbInfo) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("modId", info.mod_id.as_str())?;
    o.set("layer", info.layer.as_str())?;
    o.set("preset", reverb_preset_str(info.preset))?;
    o.set("wetScale", f64::from(info.wet_scale))?;
    o.set("occlusionBoost", f64::from(info.occlusion_boost))?;
    o.set("blendFactor", f64::from(info.blend_factor))?;
    Ok(o)
}

fn extract_ui_menu_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<UiMenuOwnedHandle> {
    let cls = Class::<JsUiMenuOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a uiMenus panel handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_ui_menu_handle<'js>(
    ctx: Ctx<'js>,
    inner: UiMenuOwnedHandle,
) -> Result<Class<'js, JsUiMenuOwnedHandle>> {
    Class::instance(ctx, JsUiMenuOwnedHandle { inner })
}

fn ui_menu_event_kind_str(kind: UiMenuEventKind) -> &'static str {
    match kind {
        UiMenuEventKind::Clicked => "clicked",
        UiMenuEventKind::TabChanged => "tab-changed",
        UiMenuEventKind::SliderChanged => "slider-changed",
        UiMenuEventKind::ToggleChanged => "toggle-changed",
        UiMenuEventKind::TextChanged => "text-changed",
        UiMenuEventKind::TextSubmitted => "text-submitted",
        UiMenuEventKind::ListSelected => "list-selected",
        UiMenuEventKind::GridDropped => "grid-dropped",
        UiMenuEventKind::PanelClosed => "panel-closed",
    }
}

fn parse_ui_layout_mode(ctx: &Ctx<'_>, name: &str) -> Result<UiLayoutMode> {
    match name {
        "flex-column" => Ok(UiLayoutMode::FlexColumn),
        "flex-row" => Ok(UiLayoutMode::FlexRow),
        "grid" => Ok(UiLayoutMode::Grid),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown ui layout mode {name:?}"),
        )),
    }
}

fn parse_text_align(ctx: &Ctx<'_>, name: &str) -> Result<TextAlign> {
    match name {
        "left" => Ok(TextAlign::Left),
        "center" => Ok(TextAlign::Center),
        "right" => Ok(TextAlign::Right),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown text align {name:?}"),
        )),
    }
}

fn checked_bool(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<bool> {
    v.as_bool()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected boolean for {field}")))
}

fn opt_checked_bool(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str, default: bool) -> Result<bool> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(default);
    }
    checked_bool(ctx, &v, key)
}

fn req_string(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<String> {
    let v: Value<'_> = obj.get(key)?;
    let Some(s) = v.as_string() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected string for {key}"),
        ));
    };
    s.to_string()
}

fn parse_ui_grid_slots(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<UiGridSlot>> {
    if v.is_undefined() || v.is_null() {
        return Ok(Vec::new());
    }
    let Some(arr) = v.as_array() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected array for {field}"),
        ));
    };
    let mut out = Vec::with_capacity(arr.len());
    for i in 0..arr.len() {
        let elem: Value<'_> = arr.get(i)?;
        let Some(st) = elem.as_object() else {
            return Err(Exception::throw_type(
                ctx,
                &format!("expected object element in {field}"),
            ));
        };
        let index = checked_u32(ctx, &st.get::<_, Value<'_>>("index")?, "slot.index")?;
        let item_id = req_string(ctx, st, "itemId")?;
        let label = opt_js_string(ctx, st, "label")?.unwrap_or_default();
        let cnt_v: Value<'_> = st.get("count")?;
        let count = if cnt_v.is_undefined() || cnt_v.is_null() {
            1
        } else {
            checked_u32(ctx, &cnt_v, "slot.count")?
        };
        let icon_path = opt_js_string(ctx, st, "iconPath")?;
        let tint_v: Value<'_> = st.get("tint")?;
        let tint = if tint_v.is_undefined() || tint_v.is_null() {
            None
        } else {
            Some(parse_rgba(ctx, &tint_v, "slot.tint")?)
        };
        out.push(UiGridSlot {
            index,
            item_id,
            label,
            count,
            icon_path,
            tint,
        });
    }
    Ok(out)
}

fn extract_anim_ik_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<AnimIkOwnedHandle> {
    let cls = Class::<JsAnimIkOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected an animIk handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_anim_ik_handle<'js>(
    ctx: Ctx<'js>,
    inner: AnimIkOwnedHandle,
) -> Result<Class<'js, JsAnimIkOwnedHandle>> {
    Class::instance(ctx, JsAnimIkOwnedHandle { inner })
}

fn parse_ik_solver(ctx: &Ctx<'_>, name: &str) -> Result<IkSolver> {
    match name {
        "two-bone" => Ok(IkSolver::TwoBone),
        "fabrik" => Ok(IkSolver::Fabrik),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown ik solver {name:?}"),
        )),
    }
}

fn parse_ik_limb(ctx: &Ctx<'_>, name: &str) -> Result<IkLimb> {
    match name {
        "left-arm" => Ok(IkLimb::LeftArm),
        "right-arm" => Ok(IkLimb::RightArm),
        "left-leg" => Ok(IkLimb::LeftLeg),
        "right-leg" => Ok(IkLimb::RightLeg),
        "head-look" => Ok(IkLimb::HeadLook),
        "custom-chain" => Ok(IkLimb::CustomChain),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown ik limb {name:?}"),
        )),
    }
}

fn parse_ragdoll_bone_group(ctx: &Ctx<'_>, name: &str) -> Result<RagdollBoneGroup> {
    match name {
        "upper-body" => Ok(RagdollBoneGroup::UpperBody),
        "head" => Ok(RagdollBoneGroup::Head),
        "left-arm" => Ok(RagdollBoneGroup::LeftArm),
        "right-arm" => Ok(RagdollBoneGroup::RightArm),
        "torso" => Ok(RagdollBoneGroup::Torso),
        "full-body" => Ok(RagdollBoneGroup::FullBody),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown ragdoll bone group {name:?}"),
        )),
    }
}

fn parse_string_array(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<String>> {
    if v.is_undefined() || v.is_null() {
        return Ok(Vec::new());
    }
    let Some(arr) = v.as_array() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected array for {field}"),
        ));
    };
    let mut out = Vec::with_capacity(arr.len());
    for i in 0..arr.len() {
        let elem: Value = arr.get(i)?;
        let Some(s) = elem.as_string() else {
            return Err(Exception::throw_type(
                ctx,
                &format!("expected string element in {field}"),
            ));
        };
        out.push(s.to_string()?);
    }
    Ok(out)
}

fn extract_render_fx_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<RenderFxOwnedHandle> {
    let cls = Class::<JsRenderFxOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a renderFx handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_render_fx_handle<'js>(
    ctx: Ctx<'js>,
    inner: RenderFxOwnedHandle,
) -> Result<Class<'js, JsRenderFxOwnedHandle>> {
    Class::instance(ctx, JsRenderFxOwnedHandle { inner })
}

fn checked_i32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<i32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {field}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} must be an i32 integer"),
        ));
    }
    Ok(n as i32)
}

fn parse_f32_array(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<f32>> {
    if v.is_undefined() || v.is_null() {
        return Ok(Vec::new());
    }
    let Some(arr) = v.as_array() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected array for {field}"),
        ));
    };
    let mut out = Vec::with_capacity(arr.len());
    for i in 0..arr.len() {
        let elem: Value = arr.get(i)?;
        out.push(checked_f32(ctx, &elem, field)?);
    }
    Ok(out)
}

fn opt_checked_f32<'js>(ctx: &Ctx<'js>, obj: &Object<'js>, key: &str) -> Result<Option<f32>> {
    let v: Value<'js> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        Ok(None)
    } else {
        Ok(Some(checked_f32(ctx, &v, key)?))
    }
}

fn host_err(ctx: &Ctx<'_>, e: HostError) -> rquickjs::Error {
    throw_coded_error(ctx, error_code_str(e.code), &e.message)
}

fn extract_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<NetOwnedHandle> {
    let cls = Class::<JsNetOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a coopNet replicated-entity handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_handle<'js>(
    ctx: Ctx<'js>,
    inner: NetOwnedHandle,
) -> Result<Class<'js, JsNetOwnedHandle>> {
    Class::instance(ctx, JsNetOwnedHandle { inner })
}

fn checked_u32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<u32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {field}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > f64::from(u32::MAX) {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} must be a non-negative u32 integer"),
        ));
    }
    Ok(n as u32)
}

fn checked_f32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<f32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected number for {field}"),
        ));
    };
    if !n.is_finite() || n < f64::from(f32::MIN) || n > f64::from(f32::MAX) {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} must be a finite f32"),
        ));
    }
    Ok(n as f32)
}

fn parse_bytes(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<u8>> {
    if let Some(s) = v.as_string() {
        return Ok(s.to_string()?.into_bytes());
    }
    if let Ok(ta) = TypedArray::<u8>::from_value(v.clone()) {
        // SAFETY: QuickJS runs single-threaded on Wasm; slice is copied immediately.
        if let Some(slice) = unsafe { ta.as_bytes() } {
            return Ok(slice.to_vec());
        }
    }
    if let Some(arr) = v.as_array() {
        let mut out = Vec::with_capacity(arr.len());
        for i in 0..arr.len() {
            let elem: Value<'_> = arr.get(i)?;
            let n = checked_u32(ctx, &elem, field)?;
            let byte = u8::try_from(n).map_err(|_| {
                Exception::throw_range(ctx, &format!("{field} byte out of 0..=255 range"))
            })?;
            out.push(byte);
        }
        return Ok(out);
    }
    Err(Exception::throw_type(
        ctx,
        &format!("expected Uint8Array, byte array, or string for {field}"),
    ))
}

fn bytes_to_js<'js>(ctx: &Ctx<'js>, bytes: &[u8]) -> Result<Value<'js>> {
    let ta = TypedArray::<u8>::new(ctx.clone(), bytes)?;
    Ok(ta.into_value())
}

fn parse_vec3(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec3> {
    let obj = v
        .as_object()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected vec3 object for {field}")))?;
    let x = checked_f32(ctx, &obj.get::<_, Value<'_>>("x")?, "x")?;
    let y = checked_f32(ctx, &obj.get::<_, Value<'_>>("y")?, "y")?;
    let z = checked_f32(ctx, &obj.get::<_, Value<'_>>("z")?, "z")?;
    Ok(Vec3 { x, y, z })
}

fn parse_quat(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Quat> {
    let obj = v
        .as_object()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected quat object for {field}")))?;
    let x = checked_f32(ctx, &obj.get::<_, Value<'_>>("x")?, "x")?;
    let y = checked_f32(ctx, &obj.get::<_, Value<'_>>("y")?, "y")?;
    let z = checked_f32(ctx, &obj.get::<_, Value<'_>>("z")?, "z")?;
    let w = checked_f32(ctx, &obj.get::<_, Value<'_>>("w")?, "w")?;
    Ok(Quat { x, y, z, w })
}

fn vec3_obj<'js>(ctx: &Ctx<'js>, v: Vec3) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", f64::from(v.x))?;
    o.set("y", f64::from(v.y))?;
    o.set("z", f64::from(v.z))?;
    Ok(o)
}

fn quat_obj<'js>(ctx: &Ctx<'js>, q: Quat) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", f64::from(q.x))?;
    o.set("y", f64::from(q.y))?;
    o.set("z", f64::from(q.z))?;
    o.set("w", f64::from(q.w))?;
    Ok(o)
}

fn peer_obj<'js>(ctx: &Ctx<'js>, p: &PeerInfo) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("peerId", f64::from(p.peer_id))?;
    o.set("name", p.name.as_str())?;
    o.set("isHost", p.is_host)?;
    o.set("pingMs", f64::from(p.ping_ms))?;
    Ok(o)
}

fn mod_sync_obj<'js>(ctx: &Ctx<'js>, e: &ModSyncEntry) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("peerId", f64::from(e.peer_id))?;
    o.set("modId", e.mod_id.as_str())?;
    o.set("version", e.version.as_str())?;
    o.set("sha256", e.sha256.as_str())?;
    o.set("status", e.status.name())?;
    Ok(o)
}

fn lobby_status_obj<'js>(ctx: &Ctx<'js>, s: &LobbyStatus) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("connected", s.connected)?;
    o.set("isHost", s.is_host)?;
    o.set("localPeerId", f64::from(s.local_peer_id))?;
    let peers = Array::new(ctx.clone())?;
    for (i, p) in s.peers.iter().enumerate() {
        peers.set(i, peer_obj(ctx, p)?)?;
    }
    o.set("peers", peers)?;
    let sync = Array::new(ctx.clone())?;
    for (i, e) in s.mod_sync.iter().enumerate() {
        sync.set(i, mod_sync_obj(ctx, e)?)?;
    }
    o.set("modSync", sync)?;
    Ok(o)
}

fn entity_state_obj<'js>(ctx: &Ctx<'js>, s: &ReplicatedEntityState) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("entityKey", s.entity_key.as_str())?;
    o.set("ownerMod", s.owner_mod.as_str())?;
    o.set("kind", s.kind.name())?;
    o.set("pos", vec3_obj(ctx, s.pos)?)?;
    o.set("rot", quat_obj(ctx, s.rot)?)?;
    o.set("vel", vec3_obj(ctx, s.vel)?)?;
    o.set("meta", bytes_to_js(ctx, &s.meta)?)?;
    o.set("seq", f64::from(s.seq))?;
    Ok(o)
}

fn extract_world_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<WorldOwnedHandle> {
    let cls = Class::<JsWorldOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a worldBuilder handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_world_handle<'js>(
    ctx: Ctx<'js>,
    inner: WorldOwnedHandle,
) -> Result<Class<'js, JsWorldOwnedHandle>> {
    Class::instance(ctx, JsWorldOwnedHandle { inner })
}

fn parse_rgba(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Rgba> {
    let obj = v
        .as_object()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected rgba object for {field}")))?;
    let r = checked_f32(ctx, &obj.get::<_, Value<'_>>("r")?, "r")?;
    let g = checked_f32(ctx, &obj.get::<_, Value<'_>>("g")?, "g")?;
    let b = checked_f32(ctx, &obj.get::<_, Value<'_>>("b")?, "b")?;
    let av: Value<'_> = obj.get("a")?;
    let a = if av.is_undefined() || av.is_null() {
        1.0
    } else {
        checked_f32(ctx, &av, "a")?
    };
    Ok(Rgba { r, g, b, a })
}

fn opt_js_string(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<String>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let Some(s) = v.as_string() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected string or null for {key}"),
        ));
    };
    Ok(Some(s.to_string()?))
}

fn parse_event_kind_v03(ctx: &Ctx<'_>, name: &str) -> Result<EventKindV03> {
    match name {
        "net-message" => Ok(EventKindV03::NetMessage),
        "replicated-state-changed" => Ok(EventKindV03::ReplicatedStateChanged),
        "replicated-entity-updated" => Ok(EventKindV03::ReplicatedEntityUpdated),
        "peer-joined" => Ok(EventKindV03::PeerJoined),
        "peer-left" => Ok(EventKindV03::PeerLeft),
        "portal-traversed" => Ok(EventKindV03::PortalTraversed),
        "interop-topic" => Ok(EventKindV03::InteropTopic),
        "ui-menu" => Ok(EventKindV03::UiMenu),
        "sim-agent-tick" => Ok(EventKindV03::SimAgentTick),
        "sim-agent-materialized" => Ok(EventKindV03::SimAgentMaterialized),
        "sim-agent-dematerialized" => Ok(EventKindV03::SimAgentDematerialized),
        _ => Err(Exception::throw_range(
            ctx,
            &format!("unknown eventsV03 kind {name:?}"),
        )),
    }
}

pub fn event_v03_args<'js>(ctx: &Ctx<'js>, event: EventV03) -> Result<Vec<Value<'js>>> {
    let o = Object::new(ctx.clone())?;
    match event {
        EventV03::NetMessage(info) => {
            o.set("kind", "net-message")?;
            o.set("senderPeer", f64::from(info.sender_peer))?;
            o.set("channel", info.channel)?;
            o.set("payload", bytes_to_js(ctx, &info.payload)?)?;
            o.set("reliable", info.reliable)?;
        }
        EventV03::ReplicatedStateChanged(info) => {
            o.set("kind", "replicated-state-changed")?;
            o.set("tableKey", info.table_key)?;
            o.set("entryKey", info.entry_key)?;
            match info.value {
                Some(v) => o.set("value", bytes_to_js(ctx, &v)?)?,
                None => o.set("value", Value::new_null(ctx.clone()))?,
            }
        }
        EventV03::ReplicatedEntityUpdated(info) => {
            o.set("kind", "replicated-entity-updated")?;
            o.set("entityKey", info.entity_key)?;
            o.set("removed", info.removed)?;
            match info.state {
                Some(s) => o.set("state", entity_state_obj(ctx, &s)?)?,
                None => o.set("state", Value::new_null(ctx.clone()))?,
            }
        }
        EventV03::PeerJoined(info) => {
            o.set("kind", "peer-joined")?;
            o.set("peer", peer_obj(ctx, &info.peer)?)?;
        }
        EventV03::PeerLeft(info) => {
            o.set("kind", "peer-left")?;
            o.set("peerId", f64::from(info.peer_id))?;
        }
        EventV03::PortalTraversed(info) => {
            o.set("kind", "portal-traversed")?;
            o.set("portalHandle", info.portal_handle as f64)?;
            o.set("actor", f64::from(info.actor))?;
            match info.dst_cell {
                Some(c) => o.set("dstCell", c)?,
                None => o.set("dstCell", Value::new_null(ctx.clone()))?,
            }
        }
        EventV03::InteropTopic(info) => {
            o.set("kind", "interop-topic")?;
            o.set("publisherModId", info.publisher_mod_id)?;
            o.set("topic", info.topic)?;
            o.set("payload", bytes_to_js(ctx, &info.payload)?)?;
        }
        EventV03::UiMenu(info) => {
            o.set("kind", "ui-menu")?;
            o.set("panel", wrap_ui_menu_handle(ctx.clone(), info.panel)?)?;
            o.set("panelKey", info.panel_key)?;
            o.set("widgetId", info.widget_id)?;
            o.set("eventKind", ui_menu_event_kind_str(info.kind))?;
            o.set("intValue", f64::from(info.int_value))?;
            o.set("floatValue", f64::from(info.float_value))?;
            o.set("textValue", info.text_value)?;
            o.set("fromSlot", f64::from(info.from_slot))?;
            o.set("toSlot", f64::from(info.to_slot))?;
        }
        EventV03::SimAgentTick(info) => {
            fill_sim_agent_event_obj(ctx, &o, "sim-agent-tick", &info)?;
        }
        EventV03::SimAgentMaterialized(info) => {
            fill_sim_agent_event_obj(ctx, &o, "sim-agent-materialized", &info)?;
        }
        EventV03::SimAgentDematerialized(info) => {
            fill_sim_agent_event_obj(ctx, &o, "sim-agent-dematerialized", &info)?;
        }
    }
    Ok(vec![o.into_value()])
}

const JS_INTEROP_HANDLER_KEY: &str = "__nvfInteropCallHandler";

/// Strict byte conversion for `modInterop`: accepts ONLY `Uint8Array` or `string`.
fn parse_interop_bytes(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec<u8>> {
    if let Some(s) = v.as_string() {
        return Ok(s.to_string()?.into_bytes());
    }
    if let Ok(ta) = TypedArray::<u8>::from_value(v.clone()) {
        // SAFETY: QuickJS runs single-threaded on Wasm; slice is copied immediately.
        if let Some(slice) = unsafe { ta.as_bytes() } {
            return Ok(slice.to_vec());
        }
    }
    Err(Exception::throw_type(
        ctx,
        &format!("expected Uint8Array or string for {field}"),
    ))
}

fn exported_fn_obj<'js>(ctx: &Ctx<'js>, info: &ExportedFnInfo) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("modId", info.mod_id.as_str())?;
    o.set("fnName", info.fn_name.as_str())?;
    o.set("schemaHint", info.schema_hint.as_str())?;
    Ok(o)
}

fn loaded_mod_obj<'js>(ctx: &Ctx<'js>, info: &LoadedModInfo) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("modId", info.mod_id.as_str())?;
    o.set("version", info.version.as_str())?;
    o.set("api", info.api.as_str())?;
    Ok(o)
}

pub fn invoke_interop_call<'js>(
    ctx: &Ctx<'js>,
    caller_mod_id: &str,
    fn_name: &str,
    payload: &[u8],
) -> Result<std::result::Result<Vec<u8>, HostError>> {
    let globals = ctx.globals();
    let registered: Value<'js> = globals.get(JS_INTEROP_HANDLER_KEY)?;
    let handler = if registered.is_function() {
        registered
    } else {
        globals.get::<_, Value<'js>>("onInteropCall")?
    };
    let Some(func) = handler.into_function() else {
        return Ok(Err(HostError {
            code: ErrorCode::NotFound,
            message: "onInteropCall handler is not registered".into(),
        }));
    };
    let caller_js = rquickjs::String::from_str(ctx.clone(), caller_mod_id)?.into_value();
    let fn_js = rquickjs::String::from_str(ctx.clone(), fn_name)?.into_value();
    let payload_js = bytes_to_js(ctx, payload)?;
    let ret: Value<'js> = func.call((caller_js, fn_js, payload_js))?;
    let bytes = parse_interop_bytes(ctx, &ret, "onInteropCall return")?;
    Ok(Ok(bytes))
}

pub fn install<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let coop = Object::new(ctx.clone())?;

    coop.set(
        "getLobbyStatus",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| {
            lobby_status_obj(&ctx, &coop_net::get_lobby_status())
        })?,
    )?;

    coop.set(
        "sendToPeer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, peer_id: Value<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let peer_id = checked_u32(&ctx, &peer_id, "peerId")?;
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::send_to_peer(peer_id, &channel, &bytes, reliable)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "sendToHost",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::send_to_host(&channel, &bytes, reliable).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "broadcast",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, channel: String, payload: Value<'js>, reliable: bool| {
                let bytes = parse_bytes(&ctx, &payload, "payload")?;
                coop_net::broadcast(&channel, &bytes, reliable).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "setReplicatedState",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, table_key: String, entry_key: String, value: Value<'js>| {
                let bytes = parse_bytes(&ctx, &value, "value")?;
                coop_net::set_replicated_state(&table_key, &entry_key, &bytes)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "deleteReplicatedState",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String, entry_key: String| {
            coop_net::delete_replicated_state(&table_key, &entry_key)
                .map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    coop.set(
        "getReplicatedState",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String, entry_key: String| {
            match coop_net::get_replicated_state(&table_key, &entry_key) {
                Some(bytes) => bytes_to_js(&ctx, &bytes),
                None => Ok(Value::new_null(ctx)),
            }
        })?,
    )?;

    coop.set(
        "listReplicatedKeys",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, table_key: String| -> Result<Array<'js>> {
            let arr = Array::new(ctx)?;
            for (i, k) in coop_net::list_replicated_keys(&table_key)
                .into_iter()
                .enumerate()
            {
                arr.set(i, k)?;
            }
            Ok(arr)
        })?,
    )?;

    coop.set(
        "registerReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let entity_key: String = spec.get("entityKey")?;
            let kind_str: String = spec.get("kind")?;
            let kind = ReplicatedEntityKind::from_name(&kind_str).ok_or_else(|| {
                Exception::throw_range(
                    &ctx,
                    &format!("unknown replicated entity kind {kind_str:?}"),
                )
            })?;
            let pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("pos")?, "pos")?;
            let rot = parse_quat(&ctx, &spec.get::<_, Value<'js>>("rot")?, "rot")?;
            let vel_val: Value<'js> = spec.get("vel")?;
            let vel = if vel_val.is_undefined() || vel_val.is_null() {
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                }
            } else {
                parse_vec3(&ctx, &vel_val, "vel")?
            };
            let meta_val: Value<'js> = spec.get("meta")?;
            let meta = if meta_val.is_undefined() || meta_val.is_null() {
                Vec::new()
            } else {
                parse_bytes(&ctx, &meta_val, "meta")?
            };
            let h = coop_net::register_replicated_entity(&ReplicatedEntitySpec {
                entity_key,
                kind,
                pos,
                rot,
                vel,
                meta,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_handle(ctx, h)
        })?,
    )?;

    coop.set(
        "updateReplicatedEntity",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             handle: Value<'js>,
             pos_v: Value<'js>,
             rot_v: Value<'js>,
             vel_v: Value<'js>,
             meta_v: Opt<Value<'js>>| {
                let h = extract_handle(&ctx, handle)?;
                let pos = parse_vec3(&ctx, &pos_v, "pos")?;
                let rot = parse_quat(&ctx, &rot_v, "rot")?;
                let vel = parse_vec3(&ctx, &vel_v, "vel")?;
                let meta = match meta_v.0 {
                    Some(v) if !v.is_undefined() && !v.is_null() => {
                        Some(parse_bytes(&ctx, &v, "meta")?)
                    }
                    _ => None,
                };
                coop_net::update_replicated_entity(h, pos, rot, vel, meta.as_deref())
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    coop.set(
        "removeReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_handle(&ctx, handle)?;
            coop_net::remove_replicated_entity(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    coop.set(
        "getReplicatedEntity",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, entity_key: String| -> Result<Value<'js>> {
            match coop_net::get_replicated_entity(&entity_key) {
                Some(state) => Ok(entity_state_obj(&ctx, &state)?.into_value()),
                None => Ok(Value::new_null(ctx)),
            }
        })?,
    )?;

    coop.set(
        "listReplicatedEntities",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| -> Result<Array<'js>> {
            let arr = Array::new(ctx.clone())?;
            for (i, state) in coop_net::list_replicated_entities().iter().enumerate() {
                arr.set(i, entity_state_obj(&ctx, state)?)?;
            }
            Ok(arr)
        })?,
    )?;

    let ev = Object::new(ctx.clone())?;
    ev.set(
        "subscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, kind: String| {
            let k = parse_event_kind_v03(&ctx, &kind)?;
            events_v03::subscribe_v03(k);
            Ok::<(), rquickjs::Error>(())
        })?,
    )?;
    ev.set(
        "unsubscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, kind: String| {
            let k = parse_event_kind_v03(&ctx, &kind)?;
            events_v03::unsubscribe_v03(k);
            Ok::<(), rquickjs::Error>(())
        })?,
    )?;

    let wb = Object::new(ctx.clone())?;

    wb.set(
        "defineInteriorCell",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let cell_key: String = spec.get("cellKey")?;
            let name: String = spec.get("name")?;
            let bounds_min = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("boundsMin")?, "boundsMin")?;
            let bounds_max = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("boundsMax")?, "boundsMax")?;
            let ambient_color =
                parse_rgba(&ctx, &spec.get::<_, Value<'js>>("ambientColor")?, "ambientColor")?;
            let ambient_intensity = checked_f32(
                &ctx,
                &spec.get::<_, Value<'js>>("ambientIntensity")?,
                "ambientIntensity",
            )?;
            let fog_color =
                parse_rgba(&ctx, &spec.get::<_, Value<'js>>("fogColor")?, "fogColor")?;
            let fog_near = checked_f32(&ctx, &spec.get::<_, Value<'js>>("fogNear")?, "fogNear")?;
            let fog_far = checked_f32(&ctx, &spec.get::<_, Value<'js>>("fogFar")?, "fogFar")?;
            let ambient_audio = opt_js_string(&ctx, &spec, "ambientAudio")?;
            let spawn_obj: Object<'js> = spec.get("defaultSpawn")?;
            let default_spawn = SpawnPoint {
                pos: parse_vec3(
                    &ctx,
                    &spawn_obj.get::<_, Value<'js>>("pos")?,
                    "defaultSpawn.pos",
                )?,
                yaw: checked_f32(
                    &ctx,
                    &spawn_obj.get::<_, Value<'js>>("yaw")?,
                    "defaultSpawn.yaw",
                )?,
            };
            let shell_asset = opt_js_string(&ctx, &spec, "shellAsset")?;
            let aft_v: Value<'js> = spec.get("allowFastTravel")?;
            let allow_fast_travel = if aft_v.is_undefined() || aft_v.is_null() {
                false
            } else {
                aft_v.as_bool().ok_or_else(|| {
                    Exception::throw_type(&ctx, "expected boolean for allowFastTravel")
                })?
            };
            let h = world_builder::define_interior_cell(&InteriorCellSpec {
                cell_key,
                name,
                bounds_min,
                bounds_max,
                ambient_color,
                ambient_intensity,
                fog_color,
                fog_near,
                fog_far,
                ambient_audio,
                default_spawn,
                shell_asset,
                allow_fast_travel,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_world_handle(ctx, h)
        })?,
    )?;

    wb.set(
        "registerDoorPortal",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let portal_key: String = spec.get("portalKey")?;
            let src_cell = opt_js_string(&ctx, &spec, "srcCell")?;
            let src_pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("srcPos")?, "srcPos")?;
            let src_radius =
                checked_f32(&ctx, &spec.get::<_, Value<'js>>("srcRadius")?, "srcRadius")?;
            let src_ref_v: Value<'js> = spec.get("srcRef")?;
            let src_ref = if src_ref_v.is_undefined() || src_ref_v.is_null() {
                None
            } else {
                Some(checked_u32(&ctx, &src_ref_v, "srcRef")?)
            };
            let dst_cell = opt_js_string(&ctx, &spec, "dstCell")?;
            let dst_pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("dstPos")?, "dstPos")?;
            let dst_yaw = checked_f32(&ctx, &spec.get::<_, Value<'js>>("dstYaw")?, "dstYaw")?;
            let prompt_text: String = spec.get("promptText")?;
            let visual_asset = opt_js_string(&ctx, &spec, "visualAsset")?;
            let h = world_builder::register_door_portal(&DoorPortalSpec {
                portal_key,
                src_cell,
                src_pos,
                src_radius,
                src_ref,
                dst_cell,
                dst_pos,
                dst_yaw,
                prompt_text,
                visual_asset,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_world_handle(ctx, h)
        })?,
    )?;

    wb.set(
        "teleportToInterior",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, cell_key: String, pos_v: Opt<Value<'js>>, yaw_v: Opt<Value<'js>>| {
                let pos = match pos_v.0 {
                    Some(v) if !v.is_undefined() && !v.is_null() => {
                        Some(parse_vec3(&ctx, &v, "pos")?)
                    }
                    _ => None,
                };
                let yaw = match yaw_v.0 {
                    Some(v) if !v.is_undefined() && !v.is_null() => {
                        Some(checked_f32(&ctx, &v, "yaw")?)
                    }
                    _ => None,
                };
                world_builder::teleport_to_interior(&cell_key, pos, yaw)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    wb.set(
        "exitInterior",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| {
            world_builder::exit_interior().map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wb.set(
        "bakeNavmeshRegion",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let region_key: String = spec.get("regionKey")?;
            let cell = opt_js_string(&ctx, &spec, "cell")?;
            let bounds_min = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("boundsMin")?, "boundsMin")?;
            let bounds_max = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("boundsMax")?, "boundsMax")?;
            let mut surfaces = Vec::new();
            let surf_v: Value<'js> = spec.get("surfaces")?;
            if let Some(arr) = surf_v.as_array() {
                for i in 0..arr.len() {
                    let q: Object<'js> = arr.get(i)?;
                    surfaces.push(NavmeshQuad {
                        p0: parse_vec3(&ctx, &q.get::<_, Value<'js>>("p0")?, "p0")?,
                        p1: parse_vec3(&ctx, &q.get::<_, Value<'js>>("p1")?, "p1")?,
                        p2: parse_vec3(&ctx, &q.get::<_, Value<'js>>("p2")?, "p2")?,
                        p3: parse_vec3(&ctx, &q.get::<_, Value<'js>>("p3")?, "p3")?,
                    });
                }
            } else if !surf_v.is_undefined() && !surf_v.is_null() {
                return Err(Exception::throw_type(
                    &ctx,
                    "expected array, null, or undefined for surfaces",
                ));
            }
            let h = world_builder::bake_navmesh_region(&NavmeshRegionSpec {
                region_key,
                cell,
                bounds_min,
                bounds_max,
                surfaces,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_world_handle(ctx, h)
        })?,
    )?;

    wb.set(
        "clearNavmeshRegion",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_world_handle(&ctx, handle)?;
            world_builder::clear_navmesh_region(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wb.set(
        "setTerrainSculptLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String, spec: Object<'js>| {
            let brush_str: String = spec.get("brush")?;
            let brush = TerrainBrushKind::from_name(&brush_str).ok_or_else(|| {
                Exception::throw_range(&ctx, &format!("unknown terrain brush {brush_str:?}"))
            })?;
            let center = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("center")?, "center")?;
            let radius = checked_f32(&ctx, &spec.get::<_, Value<'js>>("radius")?, "radius")?;
            let delta_height = checked_f32(
                &ctx,
                &spec.get::<_, Value<'js>>("deltaHeight")?,
                "deltaHeight",
            )?;
            let falloff = checked_f32(&ctx, &spec.get::<_, Value<'js>>("falloff")?, "falloff")?;
            let sc_v: Value<'js> = spec.get("splatColor")?;
            let splat_color = if sc_v.is_undefined() || sc_v.is_null() {
                None
            } else {
                Some(parse_rgba(&ctx, &sc_v, "splatColor")?)
            };
            world_builder::set_terrain_sculpt_layer(
                &layer,
                TerrainSculptSpec {
                    brush,
                    center,
                    radius,
                    delta_height,
                    falloff,
                    splat_color,
                },
            )
            .map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wb.set(
        "clearTerrainSculptLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String| {
            world_builder::clear_terrain_sculpt_layer(&layer).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    let rfx = Object::new(ctx.clone())?;

    rfx.set(
        "registerPostShader",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let shader_key: String = spec.get("shaderKey")?;
            let wgsl_source: String = spec.get("wgslSource")?;
            let prio_v: Value<'js> = spec.get("priority")?;
            let priority = if prio_v.is_undefined() || prio_v.is_null() {
                0
            } else {
                checked_i32(&ctx, &prio_v, "priority")?
            };
            let params_v: Value<'js> = spec.get("params")?;
            let params = parse_f32_array(&ctx, &params_v, "params")?;
            let h = render_fx::register_post_shader(&PostShaderSpec {
                shader_key,
                wgsl_source,
                priority,
                params,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_render_fx_handle(ctx, h)
        })?,
    )?;

    rfx.set(
        "updatePostShaderUniforms",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>, params_v: Value<'js>, enabled: bool| {
                let h = extract_render_fx_handle(&ctx, handle)?;
                let params = parse_f32_array(&ctx, &params_v, "params")?;
                render_fx::update_post_shader_uniforms(h, &params, enabled)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    rfx.set(
        "removePostShader",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_render_fx_handle(&ctx, handle)?;
            render_fx::remove_post_shader(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    rfx.set(
        "createRenderCamera",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let camera_key: String = spec.get("cameraKey")?;
            let pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("pos")?, "pos")?;
            let rot = parse_quat(&ctx, &spec.get::<_, Value<'js>>("rot")?, "rot")?;
            let fov_deg = checked_f32(&ctx, &spec.get::<_, Value<'js>>("fovDeg")?, "fovDeg")?;
            let width = checked_u32(&ctx, &spec.get::<_, Value<'js>>("width")?, "width")?;
            let height = checked_u32(&ctx, &spec.get::<_, Value<'js>>("height")?, "height")?;
            let update_hz =
                checked_f32(&ctx, &spec.get::<_, Value<'js>>("updateHz")?, "updateHz")?;
            let h = render_fx::create_render_camera(&RenderCameraSpec {
                camera_key,
                pos,
                rot,
                fov_deg,
                width,
                height,
                update_hz,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_render_fx_handle(ctx, h)
        })?,
    )?;

    rfx.set(
        "updateRenderCamera",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             handle: Value<'js>,
             pos_v: Value<'js>,
             rot_v: Value<'js>,
             fov_v: Value<'js>,
             enabled: bool| {
                let h = extract_render_fx_handle(&ctx, handle)?;
                let pos = parse_vec3(&ctx, &pos_v, "pos")?;
                let rot = parse_quat(&ctx, &rot_v, "rot")?;
                let fov_deg = checked_f32(&ctx, &fov_v, "fovDeg")?;
                render_fx::update_render_camera(h, pos, rot, fov_deg, enabled)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    rfx.set(
        "bindRenderCameraToHud",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, cam_handle: Value<'js>, rect: Object<'js>| {
                let cam = extract_render_fx_handle(&ctx, cam_handle)?;
                let x = checked_f32(&ctx, &rect.get::<_, Value<'js>>("x")?, "x")?;
                let y = checked_f32(&ctx, &rect.get::<_, Value<'js>>("y")?, "y")?;
                let w = checked_f32(&ctx, &rect.get::<_, Value<'js>>("w")?, "w")?;
                let h = checked_f32(&ctx, &rect.get::<_, Value<'js>>("h")?, "h")?;
                let bc_v: Value<'js> = rect.get("borderColor")?;
                let border_color = if bc_v.is_undefined() || bc_v.is_null() {
                    None
                } else {
                    Some(parse_rgba(&ctx, &bc_v, "borderColor")?)
                };
                let bw_v: Value<'js> = rect.get("borderWidth")?;
                let border_width = if bw_v.is_undefined() || bw_v.is_null() {
                    2.0
                } else {
                    checked_f32(&ctx, &bw_v, "borderWidth")?
                };
                let zo_v: Value<'js> = rect.get("zOrder")?;
                let z_order = if zo_v.is_undefined() || zo_v.is_null() {
                    0
                } else {
                    checked_i32(&ctx, &zo_v, "zOrder")?
                };
                let label = opt_js_string(&ctx, &rect, "label")?;
                let hud_h = render_fx::bind_render_camera_to_hud(
                    cam,
                    &HudRttSpec {
                        x,
                        y,
                        w,
                        h,
                        border_color,
                        border_width,
                        z_order,
                        label,
                    },
                )
                .map_err(|e| host_err(&ctx, e))?;
                wrap_render_fx_handle(ctx, hud_h)
            },
        )?,
    )?;

    rfx.set(
        "bindRenderCameraToMesh",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             cam_handle: Value<'js>,
             mesh_handle: Value<'js>,
             part_opt: Opt<Value<'js>>| {
                let cam = extract_render_fx_handle(&ctx, cam_handle)?;
                let mesh = crate::api_v02::extract_handle(&ctx, mesh_handle)?;
                let part_name = match part_opt.0 {
                    None => None,
                    Some(v) if v.is_undefined() || v.is_null() => None,
                    Some(v) => {
                        let Some(s) = v.as_string() else {
                            return Err(Exception::throw_type(
                                &ctx,
                                "expected string, null, or undefined for partName",
                            ));
                        };
                        Some(s.to_string()?)
                    }
                };
                render_fx::bind_render_camera_to_mesh(cam, mesh, part_name.as_deref())
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    rfx.set(
        "destroyRenderCamera",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_render_fx_handle(&ctx, handle)?;
            render_fx::destroy_render_camera(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    rfx.set(
        "setMaterialOverrideLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, layer: String, spec: Object<'js>| {
                let target_obj: Object<'js> = spec.get("target")?;
                let kind: String = target_obj.get("kind")?;
                let target = match kind.as_str() {
                    "world-ref" => MaterialTarget::WorldRef(checked_u32(
                        &ctx,
                        &target_obj.get::<_, Value<'js>>("id")?,
                        "target.id",
                    )?),
                    "mesh-handle" => MaterialTarget::MeshHandle(crate::api_v02::extract_handle(
                        &ctx,
                        target_obj.get::<_, Value<'js>>("handle")?,
                    )?),
                    "form" => MaterialTarget::Form(checked_u32(
                        &ctx,
                        &target_obj.get::<_, Value<'js>>("id")?,
                        "target.id",
                    )?),
                    "global-wetness" => MaterialTarget::GlobalWetness,
                    _ => {
                        return Err(Exception::throw_range(
                            &ctx,
                            &format!("unknown material target kind {kind:?}"),
                        ))
                    }
                };
                let em_v: Value<'js> = spec.get("emissiveColor")?;
                let emissive_color = if em_v.is_undefined() || em_v.is_null() {
                    None
                } else {
                    Some(parse_rgba(&ctx, &em_v, "emissiveColor")?)
                };
                render_fx::set_material_override_layer(
                    &layer,
                    MaterialOverrideSpec {
                        target,
                        roughness_scale: opt_checked_f32(&ctx, &spec, "roughnessScale")?,
                        metallic_override: opt_checked_f32(&ctx, &spec, "metallicOverride")?,
                        wetness: opt_checked_f32(&ctx, &spec, "wetness")?,
                        snow_amount: opt_checked_f32(&ctx, &spec, "snowAmount")?,
                        emissive_color,
                        emissive_pulse_hz: opt_checked_f32(&ctx, &spec, "emissivePulseHz")?,
                        hologram_dissolve: opt_checked_f32(&ctx, &spec, "hologramDissolve")?,
                    },
                )
                .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    rfx.set(
        "clearMaterialOverrideLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String| {
            render_fx::clear_material_override_layer(&layer).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    let interop = Object::new(ctx.clone())?;

    interop.set(
        "exportFunction",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, fn_name: Value<'js>, schema_hint: Opt<Value<'js>>| {
                let Some(fn_str) = fn_name.as_string() else {
                    return Err(Exception::throw_type(&ctx, "expected string for fnName"));
                };
                let hint = match schema_hint.0 {
                    None => String::new(),
                    Some(v) if v.is_undefined() || v.is_null() => String::new(),
                    Some(v) => {
                        let Some(s) = v.as_string() else {
                            return Err(Exception::throw_type(
                                &ctx,
                                "expected string, null, or undefined for schemaHint",
                            ));
                        };
                        s.to_string()?
                    }
                };
                mod_interop::export_function(&fn_str.to_string()?, &hint)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    interop.set(
        "unexportFunction",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, fn_name: Value<'js>| {
            let Some(fn_str) = fn_name.as_string() else {
                return Err(Exception::throw_type(&ctx, "expected string for fnName"));
            };
            mod_interop::unexport_function(&fn_str.to_string()?).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    interop.set(
        "publishTopic",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, topic: Value<'js>, payload: Value<'js>| {
                let Some(topic_str) = topic.as_string() else {
                    return Err(Exception::throw_type(&ctx, "expected string for topic"));
                };
                let bytes = parse_interop_bytes(&ctx, &payload, "payload")?;
                let count = mod_interop::publish_topic(&topic_str.to_string()?, &bytes)
                    .map_err(|e| host_err(&ctx, e))?;
                Ok(f64::from(count))
            },
        )?,
    )?;

    interop.set(
        "subscribeTopic",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, publisher_mod_id: Value<'js>, topic: Value<'js>| {
                let Some(pub_str) = publisher_mod_id.as_string() else {
                    return Err(Exception::throw_type(
                        &ctx,
                        "expected string for publisherModId",
                    ));
                };
                let Some(topic_str) = topic.as_string() else {
                    return Err(Exception::throw_type(&ctx, "expected string for topic"));
                };
                mod_interop::subscribe_topic(&pub_str.to_string()?, &topic_str.to_string()?)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    interop.set(
        "unsubscribeTopic",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, publisher_mod_id: Value<'js>, topic: Value<'js>| {
                let Some(pub_str) = publisher_mod_id.as_string() else {
                    return Err(Exception::throw_type(
                        &ctx,
                        "expected string for publisherModId",
                    ));
                };
                let Some(topic_str) = topic.as_string() else {
                    return Err(Exception::throw_type(&ctx, "expected string for topic"));
                };
                mod_interop::unsubscribe_topic(&pub_str.to_string()?, &topic_str.to_string()?)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    interop.set(
        "callMod",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             target_mod_id: Value<'js>,
             fn_name: Value<'js>,
             payload: Value<'js>| {
                let Some(target_str) = target_mod_id.as_string() else {
                    return Err(Exception::throw_type(
                        &ctx,
                        "expected string for targetModId",
                    ));
                };
                let Some(fn_str) = fn_name.as_string() else {
                    return Err(Exception::throw_type(&ctx, "expected string for fnName"));
                };
                let bytes = parse_interop_bytes(&ctx, &payload, "payload")?;
                let resp =
                    mod_interop::call_mod(&target_str.to_string()?, &fn_str.to_string()?, &bytes)
                        .map_err(|e| host_err(&ctx, e))?;
                bytes_to_js(&ctx, &resp)
            },
        )?,
    )?;

    interop.set(
        "listModExports",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, target_mod_id: Opt<Value<'js>>| {
                let filter = match target_mod_id.0 {
                    None => None,
                    Some(v) if v.is_undefined() || v.is_null() => None,
                    Some(v) => {
                        let Some(s) = v.as_string() else {
                            return Err(Exception::throw_type(
                                &ctx,
                                "expected string, null, or undefined for targetModId",
                            ));
                        };
                        Some(s.to_string()?)
                    }
                };
                let list = mod_interop::list_mod_exports(filter.as_deref());
                let arr = Array::new(ctx.clone())?;
                for (i, item) in list.iter().enumerate() {
                    arr.set(i, exported_fn_obj(&ctx, item)?)?;
                }
                Ok(arr)
            },
        )?,
    )?;

    interop.set(
        "listLoadedMods",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| -> Result<Array<'js>> {
            let list = mod_interop::list_loaded_mods();
            let arr = Array::new(ctx.clone())?;
            for (i, item) in list.iter().enumerate() {
                arr.set(i, loaded_mod_obj(&ctx, item)?)?;
            }
            Ok(arr)
        })?,
    )?;

    interop.set(
        "onInteropCall",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handler: Value<'js>| {
            if !handler.is_function() && !handler.is_null() && !handler.is_undefined() {
                return Err(Exception::throw_type(
                    &ctx,
                    "onInteropCall expects a function, null, or undefined",
                ));
            }
            ctx.globals().set(JS_INTEROP_HANDLER_KEY, handler)?;
            Ok(())
        })?,
    )?;

    // --- Pillar 5: nvforever.animIk ---
    let aik = Object::new(ctx.clone())?;

    aik.set(
        "spawnSkinnedRig",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let asset_path: String = spec.get("assetPath")?;
            let pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("pos")?, "pos")?;
            let rot_v: Value<'js> = spec.get("rot")?;
            let rot = if rot_v.is_undefined() || rot_v.is_null() {
                Quat {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                }
            } else {
                parse_quat(&ctx, &rot_v, "rot")?
            };
            let scale_v: Value<'js> = spec.get("scale")?;
            let scale = if scale_v.is_undefined() || scale_v.is_null() {
                1.0
            } else {
                checked_f32(&ctx, &scale_v, "scale")?
            };
            let initial_clip = opt_js_string(&ctx, &spec, "initialClip")?;
            let looping_v: Value<'js> = spec.get("looping")?;
            let looping = if looping_v.is_undefined() || looping_v.is_null() {
                true
            } else if let Some(b) = looping_v.as_bool() {
                b
            } else {
                return Err(Exception::throw_type(&ctx, "expected boolean for looping"));
            };
            let speed_v: Value<'js> = spec.get("speed")?;
            let speed = if speed_v.is_undefined() || speed_v.is_null() {
                1.0
            } else {
                checked_f32(&ctx, &speed_v, "speed")?
            };
            let h = anim_ik::spawn_skinned_rig(&SkinnedRigSpec {
                asset_path,
                pos,
                rot,
                scale,
                initial_clip,
                looping,
                speed,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_anim_ik_handle(ctx, h)
        })?,
    )?;

    aik.set(
        "setRigTransform",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>, pos: Value<'js>, rot: Value<'js>, scale: Value<'js>| {
                let h = extract_anim_ik_handle(&ctx, handle)?;
                let pos = parse_vec3(&ctx, &pos, "pos")?;
                let rot = parse_quat(&ctx, &rot, "rot")?;
                let scale = checked_f32(&ctx, &scale, "scale")?;
                anim_ik::set_rig_transform(h, pos, rot, scale).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "playRigClip",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             handle: Value<'js>,
             clip_name: String,
             weight: Value<'js>,
             speed: Value<'js>,
             looping: Value<'js>,
             blend_secs: Value<'js>| {
                let h = extract_anim_ik_handle(&ctx, handle)?;
                let weight = checked_f32(&ctx, &weight, "weight")?;
                let speed = checked_f32(&ctx, &speed, "speed")?;
                let Some(looping) = looping.as_bool() else {
                    return Err(Exception::throw_type(&ctx, "expected boolean for looping"));
                };
                let blend_secs = checked_f32(&ctx, &blend_secs, "blendSecs")?;
                anim_ik::play_rig_clip(h, &clip_name, weight, speed, looping, blend_secs)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "stopRigClip",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>, clip_name: String, blend_out_secs: Value<'js>| {
                let h = extract_anim_ik_handle(&ctx, handle)?;
                let blend_out_secs = checked_f32(&ctx, &blend_out_secs, "blendOutSecs")?;
                anim_ik::stop_rig_clip(h, &clip_name, blend_out_secs)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "setRigJointOverride",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             handle: Value<'js>,
             joint_name: String,
             rot_euler_deg: Value<'js>,
             pos_offset: Value<'js>,
             weight: Value<'js>| {
                let h = extract_anim_ik_handle(&ctx, handle)?;
                let rot_euler_deg = parse_vec3(&ctx, &rot_euler_deg, "rotEulerDeg")?;
                let pos_offset = parse_vec3(&ctx, &pos_offset, "posOffset")?;
                let weight = checked_f32(&ctx, &weight, "weight")?;
                anim_ik::set_rig_joint_override(h, &joint_name, rot_euler_deg, pos_offset, weight)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "clearRigJointOverride",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>, joint_name: String| {
                let h = extract_anim_ik_handle(&ctx, handle)?;
                anim_ik::clear_rig_joint_override(h, &joint_name).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "destroySkinnedRig",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_anim_ik_handle(&ctx, handle)?;
            anim_ik::destroy_skinned_rig(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    aik.set(
        "setIkTarget",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String, spec: Object<'js>| {
            let subj_obj: Object<'js> = spec.get("subject")?;
            let kind: String = subj_obj.get("kind")?;
            let subject = match kind.as_str() {
                "actor" => IkSubject::Actor(checked_u32(
                    &ctx,
                    &subj_obj.get::<_, Value<'js>>("id")?,
                    "subject.id",
                )?),
                "rig" => IkSubject::Rig(extract_anim_ik_handle(
                    &ctx,
                    subj_obj.get::<_, Value<'js>>("handle")?,
                )?),
                _ => {
                    return Err(Exception::throw_range(
                        &ctx,
                        &format!("unknown ik subject kind {kind:?}"),
                    ))
                }
            };
            let solver_str: String = spec.get("solver")?;
            let solver = parse_ik_solver(&ctx, &solver_str)?;
            let limb_str: String = spec.get("limb")?;
            let limb = parse_ik_limb(&ctx, &limb_str)?;
            let chain_bones =
                parse_string_array(&ctx, &spec.get::<_, Value<'js>>("chainBones")?, "chainBones")?;
            let target_pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("targetPos")?, "targetPos")?;
            let pole_v: Value<'js> = spec.get("poleVec")?;
            let pole_vec = if pole_v.is_undefined() || pole_v.is_null() {
                None
            } else {
                Some(parse_vec3(&ctx, &pole_v, "poleVec")?)
            };
            let weight_v: Value<'js> = spec.get("weight")?;
            let weight = if weight_v.is_undefined() || weight_v.is_null() {
                1.0
            } else {
                checked_f32(&ctx, &weight_v, "weight")?
            };
            let iter_v: Value<'js> = spec.get("iterations")?;
            let iterations = if iter_v.is_undefined() || iter_v.is_null() {
                6
            } else {
                checked_u32(&ctx, &iter_v, "iterations")?
            };
            anim_ik::set_ik_target(
                &layer,
                &IkTargetSpec {
                    subject,
                    solver,
                    limb,
                    chain_bones,
                    target_pos,
                    pole_vec,
                    weight,
                    iterations,
                },
            )
            .map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    aik.set(
        "clearIkTarget",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String| {
            anim_ik::clear_ik_target(&layer).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    aik.set(
        "clearAllIkTargets",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| {
            anim_ik::clear_all_ik_targets().map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    aik.set(
        "setActiveRagdoll",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String, spec: Object<'js>| {
            let actor = checked_u32(&ctx, &spec.get::<_, Value<'js>>("actor")?, "actor")?;
            let group_str: String = spec.get("boneGroup")?;
            let bone_group = parse_ragdoll_bone_group(&ctx, &group_str)?;
            let blend_weight =
                checked_f32(&ctx, &spec.get::<_, Value<'js>>("blendWeight")?, "blendWeight")?;
            let stiffness = checked_f32(&ctx, &spec.get::<_, Value<'js>>("stiffness")?, "stiffness")?;
            let damping = checked_f32(&ctx, &spec.get::<_, Value<'js>>("damping")?, "damping")?;
            let max_angle_deg =
                checked_f32(&ctx, &spec.get::<_, Value<'js>>("maxAngleDeg")?, "maxAngleDeg")?;
            anim_ik::set_active_ragdoll(
                &layer,
                ActiveRagdollSpec {
                    actor,
                    bone_group,
                    blend_weight,
                    stiffness,
                    damping,
                    max_angle_deg,
                },
            )
            .map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    aik.set(
        "impulseActiveRagdoll",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             actor: Value<'js>,
             bone_group: String,
             impulse: Value<'js>,
             duration_secs: Value<'js>| {
                let actor = checked_u32(&ctx, &actor, "actor")?;
                let bone_group = parse_ragdoll_bone_group(&ctx, &bone_group)?;
                let impulse = parse_vec3(&ctx, &impulse, "impulse")?;
                let duration_secs = checked_f32(&ctx, &duration_secs, "durationSecs")?;
                anim_ik::impulse_active_ragdoll(actor, bone_group, impulse, duration_secs)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    aik.set(
        "clearActiveRagdoll",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String| {
            anim_ik::clear_active_ragdoll(&layer).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    let uim = Object::new(ctx.clone())?;

    uim.set(
        "createPanel",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let panel_key = req_string(&ctx, &spec, "panelKey")?;
            let title = opt_js_string(&ctx, &spec, "title")?.unwrap_or_default();
            let x = checked_f32(&ctx, &spec.get::<_, Value<'js>>("x")?, "x")?;
            let y = checked_f32(&ctx, &spec.get::<_, Value<'js>>("y")?, "y")?;
            let w = checked_f32(&ctx, &spec.get::<_, Value<'js>>("w")?, "w")?;
            let h = checked_f32(&ctx, &spec.get::<_, Value<'js>>("h")?, "h")?;
            let modal = opt_checked_bool(&ctx, &spec, "modal", true)?;
            let layout = match opt_js_string(&ctx, &spec, "layout")? {
                Some(s) => parse_ui_layout_mode(&ctx, &s)?,
                None => UiLayoutMode::FlexColumn,
            };
            let gc_v: Value<'js> = spec.get("gridColumns")?;
            let grid_columns = if gc_v.is_undefined() || gc_v.is_null() {
                2
            } else {
                checked_u32(&ctx, &gc_v, "gridColumns")?
            };
            let bg_v: Value<'js> = spec.get("bgColor")?;
            let bg_color = if bg_v.is_undefined() || bg_v.is_null() {
                Rgba { r: 0.06, g: 0.07, b: 0.09, a: 0.94 }
            } else {
                parse_rgba(&ctx, &bg_v, "bgColor")?
            };
            let bc_v: Value<'js> = spec.get("borderColor")?;
            let border_color = if bc_v.is_undefined() || bc_v.is_null() {
                Rgba { r: 0.95, g: 0.68, b: 0.22, a: 0.95 }
            } else {
                parse_rgba(&ctx, &bc_v, "borderColor")?
            };
            let ac_v: Value<'js> = spec.get("accentColor")?;
            let accent_color = if ac_v.is_undefined() || ac_v.is_null() {
                Rgba { r: 0.22, g: 0.85, b: 0.95, a: 1.0 }
            } else {
                parse_rgba(&ctx, &ac_v, "accentColor")?
            };
            let visible = opt_checked_bool(&ctx, &spec, "visible", true)?;
            let handle = ui_menus::create_panel(&UiPanelSpec {
                panel_key,
                title,
                x,
                y,
                w,
                h,
                modal,
                layout,
                grid_columns,
                bg_color,
                border_color,
                accent_color,
                visible,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_ui_menu_handle(ctx, handle)
        })?,
    )?;

    uim.set(
        "setPanelVisible",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, panel: Value<'js>, visible: Value<'js>| {
                let h = extract_ui_menu_handle(&ctx, panel)?;
                let visible = checked_bool(&ctx, &visible, "visible")?;
                ui_menus::set_panel_visible(h, visible).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    uim.set(
        "upsertWidget",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, panel: Value<'js>, w: Object<'js>| {
                let h = extract_ui_menu_handle(&ctx, panel)?;
                let widget_id = req_string(&ctx, &w, "widgetId")?;
                let kind_str = req_string(&ctx, &w, "kind")?;
                let pt_v: Value<'js> = w.get("parentTab")?;
                let parent_tab = if pt_v.is_undefined() || pt_v.is_null() {
                    None
                } else {
                    Some(checked_u32(&ctx, &pt_v, "parentTab")?)
                };
                let ord_v: Value<'js> = w.get("order")?;
                let order = if ord_v.is_undefined() || ord_v.is_null() {
                    0
                } else {
                    checked_i32(&ctx, &ord_v, "order")?
                };
                let gs_v: Value<'js> = w.get("gridSpan")?;
                let grid_span = if gs_v.is_undefined() || gs_v.is_null() {
                    1
                } else {
                    checked_u32(&ctx, &gs_v, "gridSpan")?
                };
                let kind = match kind_str.as_str() {
                    "label" => {
                        let text = req_string(&ctx, &w, "text")?;
                        let fs_v: Value<'js> = w.get("fontSize")?;
                        let font_size = if fs_v.is_undefined() || fs_v.is_null() {
                            15.0
                        } else {
                            checked_f32(&ctx, &fs_v, "fontSize")?
                        };
                        let c_v: Value<'js> = w.get("color")?;
                        let color = if c_v.is_undefined() || c_v.is_null() {
                            Rgba { r: 0.95, g: 0.95, b: 0.92, a: 1.0 }
                        } else {
                            parse_rgba(&ctx, &c_v, "color")?
                        };
                        let align = match opt_js_string(&ctx, &w, "align")? {
                            Some(a) => parse_text_align(&ctx, &a)?,
                            None => TextAlign::Left,
                        };
                        UiWidgetKind::Label(UiLabelSpec { text, font_size, color, align })
                    }
                    "tabs" => {
                        let labels = parse_string_array(&ctx, &w.get::<_, Value<'js>>("labels")?, "labels")?;
                        let ai_v: Value<'js> = w.get("activeIndex")?;
                        let active_index = if ai_v.is_undefined() || ai_v.is_null() {
                            0
                        } else {
                            checked_u32(&ctx, &ai_v, "activeIndex")?
                        };
                        UiWidgetKind::Tabs(UiTabsSpec { labels, active_index })
                    }
                    "button" => {
                        let label = req_string(&ctx, &w, "label")?;
                        let enabled = opt_checked_bool(&ctx, &w, "enabled", true)?;
                        let accent = opt_checked_bool(&ctx, &w, "accent", false)?;
                        UiWidgetKind::Button(UiButtonSpec { label, enabled, accent })
                    }
                    "slider" => {
                        let label = opt_js_string(&ctx, &w, "label")?.unwrap_or_default();
                        let min = checked_f32(&ctx, &w.get::<_, Value<'js>>("min")?, "min")?;
                        let max = checked_f32(&ctx, &w.get::<_, Value<'js>>("max")?, "max")?;
                        let step_v: Value<'js> = w.get("step")?;
                        let step = if step_v.is_undefined() || step_v.is_null() {
                            1.0
                        } else {
                            checked_f32(&ctx, &step_v, "step")?
                        };
                        let value = checked_f32(&ctx, &w.get::<_, Value<'js>>("value")?, "value")?;
                        UiWidgetKind::Slider(UiSliderSpec { label, min, max, step, value })
                    }
                    "toggle" => {
                        let label = opt_js_string(&ctx, &w, "label")?.unwrap_or_default();
                        let checked = checked_bool(&ctx, &w.get::<_, Value<'js>>("checked")?, "checked")?;
                        UiWidgetKind::Toggle(UiToggleSpec { label, checked })
                    }
                    "text-input" => {
                        let label = opt_js_string(&ctx, &w, "label")?.unwrap_or_default();
                        let placeholder = opt_js_string(&ctx, &w, "placeholder")?.unwrap_or_default();
                        let text = opt_js_string(&ctx, &w, "text")?.unwrap_or_default();
                        let ml_v: Value<'js> = w.get("maxLen")?;
                        let max_len = if ml_v.is_undefined() || ml_v.is_null() {
                            64
                        } else {
                            checked_u32(&ctx, &ml_v, "maxLen")?
                        };
                        UiWidgetKind::TextInput(UiTextInputSpec { label, placeholder, text, max_len })
                    }
                    "scroll-list" => {
                        let items_v: Value<'js> = w.get("items")?;
                        let mut items = Vec::new();
                        if !items_v.is_undefined() && !items_v.is_null() {
                            let Some(arr) = items_v.as_array() else {
                                return Err(Exception::throw_type(&ctx, "expected array for items"));
                            };
                            for i in 0..arr.len() {
                                let elem: Value<'js> = arr.get(i)?;
                                let Some(it) = elem.as_object() else {
                                    return Err(Exception::throw_type(
                                        &ctx,
                                        "expected object element in items",
                                    ));
                                };
                                items.push(UiListItem {
                                    id: req_string(&ctx, it, "id")?,
                                    label: req_string(&ctx, it, "label")?,
                                    sublabel: opt_js_string(&ctx, it, "sublabel")?,
                                    badge: opt_js_string(&ctx, it, "badge")?,
                                });
                            }
                        }
                        let selected_id = opt_js_string(&ctx, &w, "selectedId")?;
                        let mh_v: Value<'js> = w.get("maxHeightPx")?;
                        let max_height_px = if mh_v.is_undefined() || mh_v.is_null() {
                            180.0
                        } else {
                            checked_f32(&ctx, &mh_v, "maxHeightPx")?
                        };
                        UiWidgetKind::ScrollList(UiScrollListSpec {
                            items,
                            selected_id,
                            max_height_px,
                        })
                    }
                    "inventory-grid" => {
                        let cols = checked_u32(&ctx, &w.get::<_, Value<'js>>("cols")?, "cols")?;
                        let rows = checked_u32(&ctx, &w.get::<_, Value<'js>>("rows")?, "rows")?;
                        let slots = parse_ui_grid_slots(&ctx, &w.get::<_, Value<'js>>("slots")?, "slots")?;
                        UiWidgetKind::InventoryGrid(UiInventoryGridSpec { cols, rows, slots })
                    }
                    "preview-3d" | "preview3d" => {
                        let asset_path = req_string(&ctx, &w, "assetPath")?;
                        let wp_v: Value<'js> = w.get("widthPx")?;
                        let width_px = if wp_v.is_undefined() || wp_v.is_null() {
                            256
                        } else {
                            checked_u32(&ctx, &wp_v, "widthPx")?
                        };
                        let hp_v: Value<'js> = w.get("heightPx")?;
                        let height_px = if hp_v.is_undefined() || hp_v.is_null() {
                            256
                        } else {
                            checked_u32(&ctx, &hp_v, "heightPx")?
                        };
                        let yaw_v: Value<'js> = w.get("yawDeg")?;
                        let yaw_deg = if yaw_v.is_undefined() || yaw_v.is_null() {
                            25.0
                        } else {
                            checked_f32(&ctx, &yaw_v, "yawDeg")?
                        };
                        let pitch_v: Value<'js> = w.get("pitchDeg")?;
                        let pitch_deg = if pitch_v.is_undefined() || pitch_v.is_null() {
                            12.0
                        } else {
                            checked_f32(&ctx, &pitch_v, "pitchDeg")?
                        };
                        let zoom_v: Value<'js> = w.get("zoom")?;
                        let zoom = if zoom_v.is_undefined() || zoom_v.is_null() {
                            1.0
                        } else {
                            checked_f32(&ctx, &zoom_v, "zoom")?
                        };
                        let spin_v: Value<'js> = w.get("autoSpinDegPerSec")?;
                        let auto_spin_deg_per_sec = if spin_v.is_undefined() || spin_v.is_null() {
                            35.0
                        } else {
                            checked_f32(&ctx, &spin_v, "autoSpinDegPerSec")?
                        };
                        let bg_v: Value<'js> = w.get("bgColor")?;
                        let bg_color = if bg_v.is_undefined() || bg_v.is_null() {
                            Rgba { r: 0.04, g: 0.06, b: 0.09, a: 1.0 }
                        } else {
                            parse_rgba(&ctx, &bg_v, "bgColor")?
                        };
                        UiWidgetKind::Preview3d(UiPreview3dSpec {
                            asset_path,
                            width_px,
                            height_px,
                            yaw_deg,
                            pitch_deg,
                            zoom,
                            auto_spin_deg_per_sec,
                            bg_color,
                        })
                    }
                    other => {
                        return Err(Exception::throw_range(
                            &ctx,
                            &format!("unknown ui widget kind {other:?}"),
                        ))
                    }
                };
                ui_menus::upsert_widget(
                    h,
                    &UiWidgetSpec {
                        widget_id,
                        kind,
                        parent_tab,
                        order,
                        grid_span,
                    },
                )
                .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    uim.set(
        "removeWidget",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, panel: Value<'js>, widget_id: String| {
                let h = extract_ui_menu_handle(&ctx, panel)?;
                ui_menus::remove_widget(h, &widget_id).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    uim.set(
        "setWidgetValue",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, panel: Value<'js>, widget_id: String, val: Object<'js>| {
                let h = extract_ui_menu_handle(&ctx, panel)?;
                let kind = req_string(&ctx, &val, "kind")?;
                let wv = match kind.as_str() {
                    "text" => UiWidgetValue::Text(req_string(&ctx, &val, "value")?),
                    "slider" => {
                        UiWidgetValue::Slider(checked_f32(&ctx, &val.get::<_, Value<'js>>("value")?, "value")?)
                    }
                    "toggle" => {
                        UiWidgetValue::Toggle(checked_bool(&ctx, &val.get::<_, Value<'js>>("value")?, "value")?)
                    }
                    "active-tab" => {
                        UiWidgetValue::ActiveTab(checked_u32(&ctx, &val.get::<_, Value<'js>>("value")?, "value")?)
                    }
                    "list-selection" => {
                        UiWidgetValue::ListSelection(opt_js_string(&ctx, &val, "value")?)
                    }
                    "grid-slots" => UiWidgetValue::GridSlots(parse_ui_grid_slots(
                        &ctx,
                        &val.get::<_, Value<'js>>("slots")?,
                        "slots",
                    )?),
                    "preview-angles" => UiWidgetValue::PreviewAngles(UiPreviewAngles {
                        yaw_deg: checked_f32(&ctx, &val.get::<_, Value<'js>>("yawDeg")?, "yawDeg")?,
                        pitch_deg: checked_f32(&ctx, &val.get::<_, Value<'js>>("pitchDeg")?, "pitchDeg")?,
                        zoom: checked_f32(&ctx, &val.get::<_, Value<'js>>("zoom")?, "zoom")?,
                    }),
                    other => {
                        return Err(Exception::throw_range(
                            &ctx,
                            &format!("unknown ui widget value kind {other:?}"),
                        ))
                    }
                };
                ui_menus::set_widget_value(h, &widget_id, &wv).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    uim.set(
        "destroyPanel",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, panel: Value<'js>| {
            let h = extract_ui_menu_handle(&ctx, panel)?;
            ui_menus::destroy_panel(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    let wsim = Object::new(ctx.clone())?;
    wsim.set(
        "registerSimAgent",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, spec: Object<'js>| {
            let agent_key = req_string(&ctx, &spec, "agentKey")?;
            let kind = parse_sim_agent_kind(&ctx, &req_string(&ctx, &spec, "kind")?)?;
            let world_v: Value<'js> = spec.get("worldId")?;
            let world_id = if world_v.is_undefined() || world_v.is_null() {
                0
            } else {
                checked_u32(&ctx, &world_v, "worldId")?
            };
            let pos = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("pos")?, "pos")?;
            let route = parse_vec3_list(&ctx, &spec.get::<_, Value<'js>>("route")?, "route")?;
            let speed_v: Value<'js> = spec.get("speed")?;
            let speed = if speed_v.is_undefined() || speed_v.is_null() {
                0.0
            } else {
                checked_f32(&ctx, &speed_v, "speed")?
            };
            let sin_v: Value<'js> = spec.get("streamInRadius")?;
            let stream_in_radius = if sin_v.is_undefined() || sin_v.is_null() {
                2048.0
            } else {
                checked_f32(&ctx, &sin_v, "streamInRadius")?
            };
            let sout_v: Value<'js> = spec.get("streamOutRadius")?;
            let stream_out_radius = if sout_v.is_undefined() || sout_v.is_null() {
                stream_in_radius + 512.0
            } else {
                checked_f32(&ctx, &sout_v, "streamOutRadius")?
            };
            let tick_v: Value<'js> = spec.get("tickIntervalSecs")?;
            let tick_interval_secs = if tick_v.is_undefined() || tick_v.is_null() {
                1.0
            } else {
                checked_f32(&ctx, &tick_v, "tickIntervalSecs")?
            };
            let fac_v: Value<'js> = spec.get("factionId")?;
            let faction_id = if fac_v.is_undefined() || fac_v.is_null() {
                None
            } else {
                Some(checked_u32(&ctx, &fac_v, "factionId")?)
            };
            let act_v: Value<'js> = spec.get("actorForm")?;
            let actor_form = if act_v.is_undefined() || act_v.is_null() {
                None
            } else {
                Some(checked_u32(&ctx, &act_v, "actorForm")?)
            };
            let pl_v: Value<'js> = spec.get("payload")?;
            let payload = if pl_v.is_undefined() || pl_v.is_null() {
                Vec::new()
            } else {
                parse_interop_bytes(&ctx, &pl_v, "payload")?
            };
            let h = world_sim::register_sim_agent(&SimAgentSpec {
                agent_key,
                kind,
                world_id,
                pos,
                route,
                speed,
                stream_in_radius,
                stream_out_radius,
                tick_interval_secs,
                faction_id,
                actor_form,
                payload,
            })
            .map_err(|e| host_err(&ctx, e))?;
            wrap_world_sim_handle(ctx, h)
        })?,
    )?;

    wsim.set(
        "updateSimAgent",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>, patch: Object<'js>| {
                let h = extract_world_sim_handle(&ctx, handle)?;
                let pos_v: Value<'js> = patch.get("pos")?;
                let pos = if pos_v.is_undefined() || pos_v.is_null() {
                    None
                } else {
                    Some(parse_vec3(&ctx, &pos_v, "pos")?)
                };
                let route_v: Value<'js> = patch.get("route")?;
                let route = if route_v.is_undefined() || route_v.is_null() {
                    None
                } else {
                    Some(parse_vec3_list(&ctx, &route_v, "route")?)
                };
                let speed_v: Value<'js> = patch.get("speed")?;
                let speed = if speed_v.is_undefined() || speed_v.is_null() {
                    None
                } else {
                    Some(checked_f32(&ctx, &speed_v, "speed")?)
                };
                let pl_v: Value<'js> = patch.get("payload")?;
                let payload = if pl_v.is_undefined() || pl_v.is_null() {
                    None
                } else {
                    Some(parse_interop_bytes(&ctx, &pl_v, "payload")?)
                };
                world_sim::update_sim_agent(
                    h,
                    pos,
                    route.as_deref(),
                    speed,
                    payload.as_deref(),
                )
                .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    wsim.set(
        "getSimAgent",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, handle: Value<'js>| -> Result<Value<'js>> {
                let h = extract_world_sim_handle(&ctx, handle)?;
                match world_sim::get_sim_agent(h) {
                    Some(snap) => Ok(sim_agent_snapshot_obj(&ctx, &snap)?.into_value()),
                    None => Ok(Value::new_null(ctx)),
                }
            },
        )?,
    )?;

    wsim.set(
        "listSimAgents",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| -> Result<Array<'js>> {
            let arr = Array::new(ctx.clone())?;
            for (i, snap) in world_sim::list_sim_agents().iter().enumerate() {
                arr.set(i, sim_agent_snapshot_obj(&ctx, snap)?)?;
            }
            Ok(arr)
        })?,
    )?;

    wsim.set(
        "unregisterSimAgent",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, handle: Value<'js>| {
            let h = extract_world_sim_handle(&ctx, handle)?;
            world_sim::unregister_sim_agent(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wsim.set(
        "setReverbZone",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, layer: String, spec: Object<'js>| {
                let world_v: Value<'js> = spec.get("worldId")?;
                let world_id = if world_v.is_undefined() || world_v.is_null() {
                    0
                } else {
                    checked_u32(&ctx, &world_v, "worldId")?
                };
                let cell_v: Value<'js> = spec.get("cellId")?;
                let cell_id = if cell_v.is_undefined() || cell_v.is_null() {
                    None
                } else {
                    Some(checked_u32(&ctx, &cell_v, "cellId")?)
                };
                let center = parse_vec3(&ctx, &spec.get::<_, Value<'js>>("center")?, "center")?;
                let half_extents = parse_vec3(
                    &ctx,
                    &spec.get::<_, Value<'js>>("halfExtents")?,
                    "halfExtents",
                )?;
                let shape_v: Value<'js> = spec.get("shape")?;
                let shape = if shape_v.is_undefined() || shape_v.is_null() {
                    ReverbZoneShape::Box
                } else {
                    let s = shape_v
                        .as_string()
                        .ok_or_else(|| Exception::throw_type(&ctx, "expected string for shape"))?
                        .to_string()?;
                    parse_reverb_zone_shape(&ctx, &s)?
                };
                let preset = parse_reverb_preset(&ctx, &req_string(&ctx, &spec, "preset")?)?;
                let wet_v: Value<'js> = spec.get("wetScale")?;
                let wet_scale = if wet_v.is_undefined() || wet_v.is_null() {
                    1.0
                } else {
                    checked_f32(&ctx, &wet_v, "wetScale")?
                };
                let occ_v: Value<'js> = spec.get("occlusionBoost")?;
                let occlusion_boost = if occ_v.is_undefined() || occ_v.is_null() {
                    0.0
                } else {
                    checked_f32(&ctx, &occ_v, "occlusionBoost")?
                };
                let prio_v: Value<'js> = spec.get("priority")?;
                let priority = if prio_v.is_undefined() || prio_v.is_null() {
                    0
                } else {
                    checked_i32(&ctx, &prio_v, "priority")?
                };
                let fade_v: Value<'js> = spec.get("fadeDistance")?;
                let fade_distance = if fade_v.is_undefined() || fade_v.is_null() {
                    128.0
                } else {
                    checked_f32(&ctx, &fade_v, "fadeDistance")?
                };
                world_sim::set_reverb_zone(
                    &layer,
                    ReverbZoneSpec {
                        world_id,
                        cell_id,
                        center,
                        half_extents,
                        shape,
                        preset,
                        wet_scale,
                        occlusion_boost,
                        priority,
                        fade_distance,
                    },
                )
                .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;

    wsim.set(
        "clearReverbZone",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, layer: String| {
            world_sim::clear_reverb_zone(&layer).map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wsim.set(
        "clearAllReverbZones",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| {
            world_sim::clear_all_reverb_zones().map_err(|e| host_err(&ctx, e))
        })?,
    )?;

    wsim.set(
        "getActiveReverbZone",
        Function::new(ctx.clone(), |ctx: Ctx<'js>| -> Result<Value<'js>> {
            match world_sim::get_active_reverb_zone() {
                Some(info) => Ok(active_reverb_obj(&ctx, &info)?.into_value()),
                None => Ok(Value::new_null(ctx)),
            }
        })?,
    )?;

    nv.set("coopNet", coop)?;
    nv.set("worldBuilder", wb)?;
    nv.set("renderFx", rfx)?;
    nv.set("modInterop", interop)?;
    nv.set("animIk", aik)?;
    nv.set("uiMenus", uim)?;
    nv.set("worldSim", wsim)?;
    nv.set("eventsV03", ev)?;
    Ok(())
}
