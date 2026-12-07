// SPDX-License-Identifier: MIT OR Apache-2.0
//! JavaScript API 0.2 modules (`nvforever.modScope`, `nvforever.weather`,
//! `nvforever.vfx`, `nvforever.audio`), installed only when
//! `codemod.api-version() == "0.2"`.
//!
//! Host errors throw an `Error` instance with `.code` set to the WIT kebab-case
//! error code (`"not-found"`, `"invalid-arg"`, `"wrong-stage"`, etc.) and
//! `.message` set to the host message. Invalid JS argument types throw `TypeError`.
use crate::api::{error_code_str, throw_coded_error};
use nvforever_codemod::types::{Error as HostError, Quat, Transform, Vec3};
use nvforever_codemod::v02::{
    ai_patrols, animations, audio_3d, combat_pipeline, content, dialogue_audio, events_v02,
    hud_overlay, input_camera, mod_scope, physics_movement, quests_world, rpg_economy,
    spatial_query, status_effects, vehicles, vfx_render, weather_sky,
    ActivatorTarget, AmmoDef, ArmorDef, AxisKind, BeamAnchor, BeamSpec, BlendMode,
    CameraLayerPatch, ConsumableDef, DamageDecision, DamageKind, DecalSpec, DialogueCheck,
    DialogueChoice, DialogueChoiceEvent, DialogueResponse, DialogueTarget, EncounterSpawnerSpec,
    EventKindV02, EventV02, FactionDef, FactionDisposition, FactionRelation, FalloffMode,
    FormLayerPatch, HandleKind, HudBarSpec, HudIconSpec, HudRectSpec, HudTextSpec, LayerSpec,
    LightKind, LightSpec, MeshInstanceSpec, MiscDef, MoveSpeed, MusicLayerSpec, NpcDef,
    NpcFactionRank, NpcItem, OwnedHandle, ParticleEmitterSpec, PerkDef, PostProcessPatch,
    PreDamageEvent, PrecipitationKind, PrecipitationSpec, ProjectileSpec, ProjectileVisual,
    RadialEntry, RadialMenuSpec, Rgb, Rgba, SoundSource, SpawnRefSpec, SwingMode, TextAlign,
    VfxAnchor, WeaponDef, WeatherLayerPatch, WorldObjectDef, WorldObjectKind,
};
use rquickjs::{
    class::Trace,
    function::{Opt, Rest},
    Array, Class, Ctx, Exception, Function, JsLifetime, Object, Result, Value,
};

/// Opaque handle class wrapper. Plain JS objects are rejected by handle-taking calls.
#[derive(Clone, Copy, Trace, JsLifetime)]
#[rquickjs::class(rename = "OwnedHandle")]
pub struct JsOwnedHandle {
    #[qjs(skip_trace)]
    inner: OwnedHandle,
}

fn host_err(ctx: &Ctx<'_>, e: HostError) -> rquickjs::Error {
    throw_coded_error(ctx, error_code_str(e.code), &e.message)
}

pub(crate) fn extract_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<OwnedHandle> {
    let cls = Class::<JsOwnedHandle>::from_value(&value)
        .map_err(|_| Exception::throw_type(ctx, "expected a modScope handle"))?;
    let inner = cls.borrow().inner;
    Ok(inner)
}

fn wrap_handle<'js>(ctx: Ctx<'js>, inner: OwnedHandle) -> Result<Class<'js, JsOwnedHandle>> {
    Class::instance(ctx, JsOwnedHandle { inner })
}

fn make_handle<'js>(
    ctx: Ctx<'js>,
    token: f64,
    kind: String,
) -> Result<Class<'js, JsOwnedHandle>> {
    if !token.is_finite()
        || token.fract() != 0.0
        || token < 1.0
        || token > 9_007_199_254_740_991.0
    {
        return Err(Exception::throw_range(
            &ctx,
            "handle tokens are positive safe integers",
        ));
    }
    let kind = HandleKind::from_name(&kind)
        .ok_or_else(|| Exception::throw_range(&ctx, "unknown handle kind"))?;
    wrap_handle(
        ctx,
        OwnedHandle {
            token: token as u64,
            kind,
        },
    )
}

fn val_f32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<f32> {
    v.as_number()
        .map(|n| n as f32)
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected number for {field}")))
}

fn opt_f32(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<f32>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    Ok(Some(val_f32(ctx, &v, key)?))
}

fn req_f32(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<f32> {
    opt_f32(ctx, obj, key)?
        .ok_or_else(|| Exception::throw_type(ctx, &format!("missing number {key}")))
}

fn opt_i32(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<i32>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {key}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < i32::MIN as f64 || n > i32::MAX as f64 {
        return Err(Exception::throw_range(
            ctx,
            &format!("{key} out of i32 range"),
        ));
    }
    Ok(Some(n as i32))
}

fn opt_u32(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<u32>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {key}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > u32::MAX as f64 {
        return Err(Exception::throw_range(
            ctx,
            &format!("{key} out of u32 range"),
        ));
    }
    Ok(Some(n as u32))
}

fn req_u32(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<u32> {
    opt_u32(ctx, obj, key)?
        .ok_or_else(|| Exception::throw_type(ctx, &format!("missing integer {key}")))
}

fn opt_bool(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<bool>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    v.as_bool()
        .map(Some)
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected boolean for {key}")))
}

fn opt_str(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<String>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let s = v
        .as_string()
        .ok_or_else(|| Exception::throw_type(ctx, &format!("expected string for {key}")))?;
    Ok(Some(s.to_string()?))
}

fn req_str(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<String> {
    opt_str(ctx, obj, key)?
        .ok_or_else(|| Exception::throw_type(ctx, &format!("missing string {key}")))
}

fn parse_rgb_val(ctx: &Ctx<'_>, v: Value<'_>, field: &str) -> Result<Rgb> {
    let Some(obj) = v.into_object() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected rgb object for {field}"),
        ));
    };
    Ok(Rgb {
        r: req_f32(ctx, &obj, "r")?,
        g: req_f32(ctx, &obj, "g")?,
        b: req_f32(ctx, &obj, "b")?,
    })
}

fn opt_rgb(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<Rgb>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    Ok(Some(parse_rgb_val(ctx, v, key)?))
}

fn parse_vec3_val(ctx: &Ctx<'_>, v: Value<'_>, field: &str) -> Result<Vec3> {
    let Some(obj) = v.into_object() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected vec3 object for {field}"),
        ));
    };
    Ok(Vec3 {
        x: req_f32(ctx, &obj, "x")?,
        y: req_f32(ctx, &obj, "y")?,
        z: req_f32(ctx, &obj, "z")?,
    })
}

fn opt_vec3(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<Vec3>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    Ok(Some(parse_vec3_val(ctx, v, key)?))
}

fn parse_quat_val(ctx: &Ctx<'_>, v: Value<'_>, field: &str) -> Result<Quat> {
    let Some(obj) = v.into_object() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected quat object for {field}"),
        ));
    };
    Ok(Quat {
        x: req_f32(ctx, &obj, "x")?,
        y: req_f32(ctx, &obj, "y")?,
        z: req_f32(ctx, &obj, "z")?,
        w: req_f32(ctx, &obj, "w")?,
    })
}

fn parse_transform(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<Transform> {
    let translation = parse_vec3_val(ctx, obj.get("translation")?, "translation")?;
    let rot_v: Value<'_> = obj.get("rotation")?;
    let rotation = if rot_v.is_undefined() || rot_v.is_null() {
        Quat {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        }
    } else {
        parse_quat_val(ctx, rot_v, "rotation")?
    };
    let scale = opt_f32(ctx, obj, "scale")?.unwrap_or(1.0);
    Ok(Transform {
        translation,
        rotation,
        scale,
    })
}

fn parse_layer_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<LayerSpec> {
    let name = req_str(ctx, obj, "name")?;
    let priority = opt_i32(ctx, obj, "priority")?.unwrap_or(0);
    let weight = opt_f32(ctx, obj, "weight")?.unwrap_or(1.0);
    let mode = match opt_str(ctx, obj, "mode")? {
        None => BlendMode::Override,
        Some(m) => BlendMode::from_name(&m)
            .ok_or_else(|| Exception::throw_range(ctx, &format!("unknown blend mode {m:?}")))?,
    };
    Ok(LayerSpec {
        name,
        priority,
        weight,
        mode,
    })
}

fn parse_precip(ctx: &Ctx<'_>, v: Value<'_>) -> Result<PrecipitationSpec> {
    let Some(obj) = v.into_object() else {
        return Err(Exception::throw_type(ctx, "expected precipitation object"));
    };
    let kind_name = req_str(ctx, &obj, "kind")?;
    let kind = PrecipitationKind::from_name(&kind_name).ok_or_else(|| {
        Exception::throw_range(ctx, &format!("unknown precipitation kind {kind_name:?}"))
    })?;
    Ok(PrecipitationSpec {
        kind,
        density: opt_f32(ctx, &obj, "density")?.unwrap_or(0.5),
        speed: opt_f32(ctx, &obj, "speed")?.unwrap_or(1.0),
        tint: opt_rgb(ctx, &obj, "tint")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
    })
}

fn parse_weather_patch(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<WeatherLayerPatch> {
    let precip_v: Value<'_> = obj.get("precipitation")?;
    let precipitation = if precip_v.is_undefined() || precip_v.is_null() {
        None
    } else {
        Some(parse_precip(ctx, precip_v)?)
    };
    Ok(WeatherLayerPatch {
        sky_zenith: opt_rgb(ctx, obj, "skyZenith")?,
        sky_horizon: opt_rgb(ctx, obj, "skyHorizon")?,
        sky_lower: opt_rgb(ctx, obj, "skyLower")?,
        sun_color: opt_rgb(ctx, obj, "sunColor")?,
        sun_direction: opt_vec3(ctx, obj, "sunDirection")?,
        ambient_color: opt_rgb(ctx, obj, "ambientColor")?,
        ambient_intensity: opt_f32(ctx, obj, "ambientIntensity")?,
        directional_color: opt_rgb(ctx, obj, "directionalColor")?,
        directional_intensity: opt_f32(ctx, obj, "directionalIntensity")?,
        rtgi_tint: opt_rgb(ctx, obj, "rtgiTint")?,
        rtgi_bounce_multiplier: opt_f32(ctx, obj, "rtgiBounceMultiplier")?,
        fog_start: opt_f32(ctx, obj, "fogStart")?,
        fog_end: opt_f32(ctx, obj, "fogEnd")?,
        fog_density: opt_f32(ctx, obj, "fogDensity")?,
        fog_color: opt_rgb(ctx, obj, "fogColor")?,
        cloud_speed: opt_f32(ctx, obj, "cloudSpeed")?,
        cloud_coverage: opt_f32(ctx, obj, "cloudCoverage")?,
        cloud_opacity: opt_f32(ctx, obj, "cloudOpacity")?,
        cloud_tint: opt_rgb(ctx, obj, "cloudTint")?,
        wind_vector: opt_vec3(ctx, obj, "windVector")?,
        wind_turbulence: opt_f32(ctx, obj, "windTurbulence")?,
        precipitation,
    })
}

fn parse_beam_anchor(ctx: &Ctx<'_>, v: Value<'_>, field: &str) -> Result<BeamAnchor> {
    let Some(obj) = v.into_object() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected beam anchor object for {field}"),
        ));
    };
    if let Some(bone) = opt_str(ctx, &obj, "bone")? {
        let actor = req_u32(ctx, &obj, "actor")?;
        return Ok(BeamAnchor::Bone((actor, bone)));
    }
    let world_v: Value<'_> = obj.get("world")?;
    if !world_v.is_undefined() && !world_v.is_null() {
        return Ok(BeamAnchor::World(parse_vec3_val(ctx, world_v, field)?));
    }
    Ok(BeamAnchor::World(Vec3 {
        x: req_f32(ctx, &obj, "x")?,
        y: req_f32(ctx, &obj, "y")?,
        z: req_f32(ctx, &obj, "z")?,
    }))
}

fn parse_beam_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<BeamSpec> {
    let seg_u32 = opt_u32(ctx, obj, "segments")?.unwrap_or(1);
    Ok(BeamSpec {
        start: parse_beam_anchor(ctx, obj.get("start")?, "start")?,
        end: parse_beam_anchor(ctx, obj.get("end")?, "end")?,
        width: req_f32(ctx, obj, "width")?,
        color: opt_rgb(ctx, obj, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        alpha: opt_f32(ctx, obj, "alpha")?.unwrap_or(1.0),
        sag: opt_f32(ctx, obj, "sag")?.unwrap_or(0.0),
        segments: u16::try_from(seg_u32).unwrap_or(u16::MAX),
        emissive: opt_bool(ctx, obj, "emissive")?.unwrap_or(true),
    })
}

fn parse_vfx_anchor(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<VfxAnchor> {
    let anchor_v: Value<'_> = obj.get("anchor")?;
    let v = if anchor_v.is_undefined() || anchor_v.is_null() {
        obj.get("position")?
    } else {
        anchor_v
    };
    let Some(a) = v.into_object() else {
        return Err(Exception::throw_type(
            ctx,
            "expected anchor or position object",
        ));
    };
    if let Some(bone) = opt_str(ctx, &a, "bone")? {
        let actor = req_u32(ctx, &a, "actor")?;
        let local_offset = opt_vec3(ctx, &a, "localOffset")?.unwrap_or(Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        });
        return Ok(VfxAnchor::Bone((actor, bone, local_offset)));
    }
    let world_v: Value<'_> = a.get("world")?;
    if !world_v.is_undefined() && !world_v.is_null() {
        return Ok(VfxAnchor::World(parse_vec3_val(ctx, world_v, "anchor.world")?));
    }
    Ok(VfxAnchor::World(Vec3 {
        x: req_f32(ctx, &a, "x")?,
        y: req_f32(ctx, &a, "y")?,
        z: req_f32(ctx, &a, "z")?,
    }))
}

fn parse_light_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<LightSpec> {
    let kind = match opt_str(ctx, obj, "kind")? {
        None => LightKind::Point,
        Some(k) => LightKind::from_name(&k)
            .ok_or_else(|| Exception::throw_range(ctx, &format!("unknown light kind {k:?}")))?,
    };
    Ok(LightSpec {
        kind,
        anchor: parse_vfx_anchor(ctx, obj)?,
        direction: opt_vec3(ctx, obj, "direction")?,
        color: opt_rgb(ctx, obj, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        intensity: req_f32(ctx, obj, "intensity")?,
        radius: req_f32(ctx, obj, "radius")?,
        inner_angle: opt_f32(ctx, obj, "innerAngle")?.unwrap_or(0.0),
        outer_angle: opt_f32(ctx, obj, "outerAngle")?.unwrap_or(0.6),
        casts_shadows: opt_bool(ctx, obj, "castsShadows")?.unwrap_or(false),
        flicker_amplitude: opt_f32(ctx, obj, "flickerAmplitude")?.unwrap_or(0.0),
        flicker_hz: opt_f32(ctx, obj, "flickerHz")?.unwrap_or(0.0),
    })
}

fn parse_particle_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<ParticleEmitterSpec> {
    Ok(ParticleEmitterSpec {
        anchor: parse_vfx_anchor(ctx, obj)?,
        velocity: opt_vec3(ctx, obj, "velocity")?.unwrap_or(Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }),
        spread_angle: opt_f32(ctx, obj, "spreadAngle")?.unwrap_or(0.35),
        rate: opt_f32(ctx, obj, "rate")?.unwrap_or(10.0),
        lifetime: req_f32(ctx, obj, "lifetime")?,
        size_start: opt_f32(ctx, obj, "sizeStart")?.unwrap_or(4.0),
        size_end: opt_f32(ctx, obj, "sizeEnd")?.unwrap_or(1.0),
        color_start: opt_rgb(ctx, obj, "colorStart")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        color_end: opt_rgb(ctx, obj, "colorEnd")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        alpha: opt_f32(ctx, obj, "alpha")?.unwrap_or(1.0),
        gravity: opt_f32(ctx, obj, "gravity")?.unwrap_or(0.0),
        texture: opt_str(ctx, obj, "texture")?,
        burst_count: opt_u32(ctx, obj, "burstCount")?.unwrap_or(0),
        additive: opt_bool(ctx, obj, "additive")?.unwrap_or(false),
        emit_radius: opt_f32(ctx, obj, "emitRadius")?.unwrap_or(0.0),
    })
}

fn parse_decal_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<DecalSpec> {
    Ok(DecalSpec {
        position: parse_vec3_val(ctx, obj.get("position")?, "position")?,
        normal: parse_vec3_val(ctx, obj.get("normal")?, "normal")?,
        size: req_f32(ctx, obj, "size")?,
        rotation: opt_f32(ctx, obj, "rotation")?.unwrap_or(0.0),
        color: opt_rgb(ctx, obj, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        alpha: opt_f32(ctx, obj, "alpha")?.unwrap_or(1.0),
        texture: req_str(ctx, obj, "texture")?,
        lifetime_secs: opt_f32(ctx, obj, "lifetimeSecs")?.unwrap_or(10.0),
    })
}

fn parse_post_patch(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<PostProcessPatch> {
    Ok(PostProcessPatch {
        vignette_intensity: opt_f32(ctx, obj, "vignetteIntensity")?,
        chromatic_aberration: opt_f32(ctx, obj, "chromaticAberration")?,
        radial_blur_intensity: opt_f32(ctx, obj, "radialBlurIntensity")?,
        grade_tint: opt_rgb(ctx, obj, "gradeTint")?,
        saturation: opt_f32(ctx, obj, "saturation")?,
        contrast: opt_f32(ctx, obj, "contrast")?,
        night_vision_intensity: opt_f32(ctx, obj, "nightVisionIntensity")?,
    })
}

fn parse_mesh_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<MeshInstanceSpec> {
    let tf: Object<'_> = obj.get("transform")?;
    Ok(MeshInstanceSpec {
        asset: req_str(ctx, obj, "asset")?,
        transform: parse_transform(ctx, &tf)?,
        tint: opt_rgb(ctx, obj, "tint")?,
        visible: opt_bool(ctx, obj, "visible")?.unwrap_or(true),
    })
}

fn parse_sound_source(ctx: &Ctx<'_>, v: Value<'_>) -> Result<SoundSource> {
    if let Some(s) = v.as_string() {
        return Ok(SoundSource::Asset(s.to_string()?));
    }
    if let Some(n) = v.as_number() {
        if n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64 {
            return Ok(SoundSource::Form(n as u32));
        }
        return Err(Exception::throw_range(ctx, "sound form-id out of range"));
    }
    if let Some(obj) = v.into_object() {
        if let Some(asset) = opt_str(ctx, &obj, "asset")? {
            return Ok(SoundSource::Asset(asset));
        }
        if let Some(form) = opt_u32(ctx, &obj, "form")? {
            return Ok(SoundSource::Form(form));
        }
    }
    Err(Exception::throw_type(
        ctx,
        "expected sound source string, form id, or { asset | form } object",
    ))
}

fn parse_music_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<MusicLayerSpec> {
    Ok(MusicLayerSpec {
        name: req_str(ctx, obj, "name")?,
        source: parse_sound_source(ctx, obj.get("source")?)?,
        priority: opt_i32(ctx, obj, "priority")?.unwrap_or(0),
        fade_secs: opt_f32(ctx, obj, "fadeSecs")?.unwrap_or(1.5),
        loop_audio: opt_bool(ctx, obj, "loopAudio")?.unwrap_or(true),
        volume: opt_f32(ctx, obj, "volume")?.unwrap_or(1.0),
    })
}

pub fn install<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    install_mod_scope(ctx, nv)?;
    install_weather(ctx, nv)?;
    install_vfx(ctx, nv)?;
    install_audio(ctx, nv)?;
    install_physics(ctx, nv)?;
    install_input(ctx, nv)?;
    install_camera(ctx, nv)?;
    install_anim(ctx, nv)?;
    install_spatial(ctx, nv)?;
    install_events_v02(ctx, nv)?;
    install_hud_overlay(ctx, nv)?;
    install_combat_pipeline(ctx, nv)?;
    install_content(ctx, nv)?;
    install_ai_patrols(ctx, nv)?;
    install_dialogue_audio(ctx, nv)?;
    install_quests_world(ctx, nv)?;
    install_rpg_economy(ctx, nv)?;
    install_status_effects(ctx, nv)?;
    install_vehicles(ctx, nv)?;
    ctx.globals().set("nvf", nv.clone())?;
    Ok(())
}

fn install_mod_scope<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "clearLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            mod_scope::clear_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "releaseHandle",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, value: Value<'_>| -> Result<()> {
            let handle = extract_handle(&ctx, value)?;
            mod_scope::release_handle(handle).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set("handle", Function::new(ctx.clone(), make_handle)?)?;
    lib.set(
        "token",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, value: Value<'_>| -> Result<f64> {
            let token = extract_handle(&ctx, value)?.token;
            if token > 9_007_199_254_740_991 {
                return Err(Exception::throw_range(
                    &ctx,
                    "handle token exceeds JS safe integer range",
                ));
            }
            Ok(token as f64)
        })?,
    )?;
    lib.set(
        "kind",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, value: Value<'_>| -> Result<&'static str> {
                Ok(extract_handle(&ctx, value)?.kind.name())
            },
        )?,
    )?;
    nv.set("modScope", lib)?;
    Ok(())
}

fn js_get_weather_state<'js>(ctx: Ctx<'js>) -> Result<Object<'js>> {
    let state = weather_sky::get_weather_state().map_err(|e| host_err(&ctx, e))?;
    let out = Object::new(ctx.clone())?;
    if let Some(id) = state.current_weather_id {
        out.set("currentWeatherId", id)?;
    }
    if let Some(id) = state.outgoing_weather_id {
        out.set("outgoingWeatherId", id)?;
    }
    out.set("transition", state.transition)?;
    let wind = Object::new(ctx.clone())?;
    wind.set("x", state.effective_wind.x)?;
    wind.set("y", state.effective_wind.y)?;
    wind.set("z", state.effective_wind.z)?;
    out.set("effectiveWind", wind)?;
    out.set("effectiveFogStart", state.effective_fog_start)?;
    out.set("effectiveFogEnd", state.effective_fog_end)?;
    out.set("effectiveFogDensity", state.effective_fog_density)?;
    out.set("effectiveCloudCoverage", state.effective_cloud_coverage)?;
    out.set(
        "effectivePrecipitation",
        state.effective_precipitation.name(),
    )?;
    out.set("isInterior", state.is_interior)?;
    out.set("isUnderwater", state.is_underwater)?;
    Ok(out)
}

fn js_set_rope<'js>(
    ctx: Ctx<'js>,
    handle_v: Value<'js>,
    spec_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let existing = if handle_v.is_null() || handle_v.is_undefined() {
        None
    } else {
        Some(extract_handle(&ctx, handle_v)?)
    };
    let spec = parse_beam_spec(&ctx, &spec_obj)?;
    let h = vfx_render::set_rope(existing, &spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_spawn_dynamic_light<'js>(
    ctx: Ctx<'js>,
    spec_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = parse_light_spec(&ctx, &spec_obj)?;
    let h = vfx_render::spawn_dynamic_light(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_spawn_particle_emitter<'js>(
    ctx: Ctx<'js>,
    spec_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = parse_particle_spec(&ctx, &spec_obj)?;
    let h = vfx_render::spawn_particle_emitter(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_spawn_decal<'js>(
    ctx: Ctx<'js>,
    spec_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = parse_decal_spec(&ctx, &spec_obj)?;
    let h = vfx_render::spawn_decal(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_spawn_mesh_instance<'js>(
    ctx: Ctx<'js>,
    spec_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = parse_mesh_spec(&ctx, &spec_obj)?;
    let h = vfx_render::spawn_mesh_instance(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_play_sound_2d<'js>(
    ctx: Ctx<'js>,
    source_v: Value<'js>,
    volume: Opt<f32>,
    pitch: Opt<f32>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let source = parse_sound_source(&ctx, source_v)?;
    let h = audio_3d::play_sound_2d(
        &source,
        volume.0.unwrap_or(1.0),
        pitch.0.unwrap_or(1.0),
    )
    .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_play_sound_3d<'js>(
    ctx: Ctx<'js>,
    source_v: Value<'js>,
    pos_v: Value<'js>,
    volume: f32,
    pitch: f32,
    min_dist: f32,
    max_dist: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let source = parse_sound_source(&ctx, source_v)?;
    let pos = parse_vec3_val(&ctx, pos_v, "pos")?;
    let h = audio_3d::play_sound_3d(&source, pos, volume, pitch, min_dist, max_dist)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_attach_sound_to_ref<'js>(
    ctx: Ctx<'js>,
    args: Rest<Value<'js>>,
) -> Result<Class<'js, JsOwnedHandle>> {
    if args.0.len() < 7 {
        return Err(Exception::throw_type(
            &ctx,
            "attachSoundToRef expects (source, target, volume, pitch, minDist, maxDist, loopAudio)",
        ));
    }
    let mut iter = args.0.into_iter();
    let source = parse_sound_source(&ctx, iter.next().unwrap())?;
    let target_v = iter.next().unwrap();
    let target = target_v
        .as_number()
        .filter(|n| n.is_finite() && *n >= 0.0 && n.fract() == 0.0 && *n <= u32::MAX as f64)
        .map(|n| n as u32)
        .ok_or_else(|| Exception::throw_type(&ctx, "expected non-negative integer for target"))?;
    let volume = val_f32(&ctx, &iter.next().unwrap(), "volume")?;
    let pitch = val_f32(&ctx, &iter.next().unwrap(), "pitch")?;
    let min_dist = val_f32(&ctx, &iter.next().unwrap(), "minDist")?;
    let max_dist = val_f32(&ctx, &iter.next().unwrap(), "maxDist")?;
    let loop_audio = iter
        .next()
        .unwrap()
        .as_bool()
        .ok_or_else(|| Exception::throw_type(&ctx, "expected boolean for loopAudio"))?;
    let h = audio_3d::attach_sound_to_ref(
        &source, target, volume, pitch, min_dist, max_dist, loop_audio,
    )
    .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_weather<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "setLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, patch_obj: Object<'_>| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                let patch = parse_weather_patch(&ctx, &patch_obj)?;
                weather_sky::set_weather_layer(&spec, patch).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            weather_sky::clear_weather_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set("getState", Function::new(ctx.clone(), js_get_weather_state)?)?;
    lib.set(
        "triggerLightning",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, pos_v: Value<'_>, intensity: f32, color_v: Value<'_>| -> Result<()> {
                let pos = parse_vec3_val(&ctx, pos_v, "pos")?;
                let color = parse_rgb_val(&ctx, color_v, "color")?;
                weather_sky::trigger_lightning(pos, intensity, color)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("weather", lib)?;
    Ok(())
}

fn install_vfx<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "drawBeam",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>| -> Result<()> {
                let spec = parse_beam_spec(&ctx, &spec_obj)?;
                vfx_render::draw_beam(&spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("setRope", Function::new(ctx.clone(), js_set_rope)?)?;
    lib.set(
        "spawnDynamicLight",
        Function::new(ctx.clone(), js_spawn_dynamic_light)?,
    )?;
    lib.set(
        "updateLight",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, handle_v: Value<'_>, spec_obj: Object<'_>| -> Result<()> {
                let h = extract_handle(&ctx, handle_v)?;
                let spec = parse_light_spec(&ctx, &spec_obj)?;
                vfx_render::update_light(h, &spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "spawnParticleEmitter",
        Function::new(ctx.clone(), js_spawn_particle_emitter)?,
    )?;
    lib.set(
        "updateParticleEmitter",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, handle_v: Value<'_>, spec_obj: Object<'_>| -> Result<()> {
                let h = extract_handle(&ctx, handle_v)?;
                let spec = parse_particle_spec(&ctx, &spec_obj)?;
                vfx_render::update_particle_emitter(h, &spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "burstParticles",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>| -> Result<()> {
                let spec = parse_particle_spec(&ctx, &spec_obj)?;
                vfx_render::burst_particles(&spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("spawnDecal", Function::new(ctx.clone(), js_spawn_decal)?)?;
    lib.set(
        "setPostProcessLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, patch_obj: Object<'_>| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                let patch = parse_post_patch(&ctx, &patch_obj)?;
                vfx_render::set_post_process_layer(&spec, patch).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearPostProcessLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            vfx_render::clear_post_process_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "spawnMeshInstance",
        Function::new(ctx.clone(), js_spawn_mesh_instance)?,
    )?;
    lib.set(
        "updateMeshInstance",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, handle_v: Value<'_>, tf_obj: Object<'_>, visible: bool| -> Result<()> {
                let h = extract_handle(&ctx, handle_v)?;
                let tf = parse_transform(&ctx, &tf_obj)?;
                vfx_render::update_mesh_instance(h, tf, visible).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("vfx", lib)?;
    Ok(())
}

fn install_audio<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("playSound2d", Function::new(ctx.clone(), js_play_sound_2d)?)?;
    lib.set("playSound3d", Function::new(ctx.clone(), js_play_sound_3d)?)?;
    lib.set(
        "attachSoundToRef",
        Function::new(ctx.clone(), js_attach_sound_to_ref)?,
    )?;
    lib.set(
        "updateSound",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>,
             handle_v: Value<'_>,
             volume: f32,
             pitch: f32,
             pos_v: Opt<Value<'_>>|
             -> Result<()> {
                let h = extract_handle(&ctx, handle_v)?;
                let pos = match pos_v.0 {
                    None => None,
                    Some(v) if v.is_undefined() || v.is_null() => None,
                    Some(v) => Some(parse_vec3_val(&ctx, v, "pos")?),
                };
                audio_3d::update_sound(h, volume, pitch, pos).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setMusicLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>| -> Result<()> {
                let spec = parse_music_spec(&ctx, &spec_obj)?;
                audio_3d::set_music_layer(&spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearMusicLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            audio_3d::clear_music_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "stopSound",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, handle_v: Value<'_>| -> Result<()> {
            let h = extract_handle(&ctx, handle_v)?;
            audio_3d::stop_sound(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("audio", lib)?;
    Ok(())
}

fn parse_vec3_value(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec3> {
    parse_vec3_val(ctx, v.clone(), field)
}

fn vec3_obj<'js>(ctx: &Ctx<'js>, v: Vec3) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", v.x)?;
    o.set("y", v.y)?;
    o.set("z", v.z)?;
    Ok(o)
}

fn opt_vec3_any(ctx: &Ctx<'_>, obj: &Object<'_>, camel: &str, snake: &str) -> Result<Option<Vec3>> {
    if let Some(v) = opt_vec3(ctx, obj, camel)? {
        return Ok(Some(v));
    }
    opt_vec3(ctx, obj, snake)
}

fn opt_f32_any(ctx: &Ctx<'_>, obj: &Object<'_>, camel: &str, snake: &str) -> Result<Option<f32>> {
    if let Some(v) = opt_f32(ctx, obj, camel)? {
        return Ok(Some(v));
    }
    opt_f32(ctx, obj, snake)
}

fn opt_bool_any(ctx: &Ctx<'_>, obj: &Object<'_>, camel: &str, snake: &str) -> Result<Option<bool>> {
    if let Some(v) = opt_bool(ctx, obj, camel)? {
        return Ok(Some(v));
    }
    opt_bool(ctx, obj, snake)
}

fn parse_camera_patch(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<CameraLayerPatch> {
    Ok(CameraLayerPatch {
        local_offset: opt_vec3_any(ctx, obj, "localOffset", "local_offset")?,
        world_target: opt_vec3_any(ctx, obj, "worldTarget", "world_target")?,
        override_pos: opt_vec3_any(ctx, obj, "overridePos", "override_pos")?,
        look_at: opt_vec3_any(ctx, obj, "lookAt", "look_at")?,
        lock_player_movement: opt_bool_any(ctx, obj, "lockPlayerMovement", "lock_player_movement")?,
        fov_offset: opt_f32_any(ctx, obj, "fovOffset", "fov_offset")?,
        fov_multiplier: opt_f32_any(ctx, obj, "fovMultiplier", "fov_multiplier")?,
        roll_deg: opt_f32_any(ctx, obj, "rollDeg", "roll_deg")?,
        trauma_shake: opt_f32_any(ctx, obj, "traumaShake", "trauma_shake")?,
        orbit_distance: opt_f32_any(ctx, obj, "orbitDistance", "orbit_distance")?,
        pitch_min_deg: opt_f32_any(ctx, obj, "pitchMinDeg", "pitch_min_deg")?,
        pitch_max_deg: opt_f32_any(ctx, obj, "pitchMaxDeg", "pitch_max_deg")?,
    })
}

fn val_u32(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<u32> {
    let Some(n) = v.as_number() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected integer for {field}"),
        ));
    };
    if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > u32::MAX as f64 {
        return Err(Exception::throw_range(
            ctx,
            &format!("{field} out of u32 range"),
        ));
    }
    Ok(n as u32)
}

fn js_attach_tether<'js>(
    ctx: Ctx<'js>,
    args: Rest<Value<'js>>,
) -> Result<Class<'js, JsOwnedHandle>> {
    if args.len() < 5 {
        return Err(Exception::throw_type(
            &ctx,
            "attachTether expects (refId, anchorPos, restLength, stiffness, damping, mode?)",
        ));
    }
    let r = val_u32(&ctx, &args[0], "refId")?;
    let anchor = parse_vec3_value(&ctx, &args[1], "anchorPos")?;
    let rest_length = val_f32(&ctx, &args[2], "restLength")?;
    let stiffness = val_f32(&ctx, &args[3], "stiffness")?;
    let damping = val_f32(&ctx, &args[4], "damping")?;
    let mode = if let Some(v) = args.get(5) {
        if v.is_undefined() || v.is_null() {
            SwingMode::Pendulum
        } else {
            let s = v
                .as_string()
                .ok_or_else(|| Exception::throw_type(&ctx, "expected string for mode"))?
                .to_string()?;
            SwingMode::from_name(&s)
                .ok_or_else(|| Exception::throw_range(&ctx, &format!("unknown swing mode {s:?}")))?
        }
    } else {
        SwingMode::Pendulum
    };
    let h = physics_movement::attach_tether(r, anchor, rest_length, stiffness, damping, mode)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_apply_radial_impulse<'js>(ctx: Ctx<'js>, args: Rest<Value<'js>>) -> Result<u32> {
    if args.len() < 3 {
        return Err(Exception::throw_type(
            &ctx,
            "applyRadialImpulse expects (origin, radius, force, falloff?, upwardLift?, affectActors?)",
        ));
    }
    let origin = parse_vec3_value(&ctx, &args[0], "origin")?;
    let radius = val_f32(&ctx, &args[1], "radius")?;
    let force = val_f32(&ctx, &args[2], "force")?;
    let falloff = if let Some(v) = args.get(3) {
        if v.is_undefined() || v.is_null() {
            FalloffMode::Linear
        } else {
            let s = v
                .as_string()
                .ok_or_else(|| Exception::throw_type(&ctx, "expected string for falloff"))?
                .to_string()?;
            FalloffMode::from_name(&s).ok_or_else(|| {
                Exception::throw_range(&ctx, &format!("unknown falloff mode {s:?}"))
            })?
        }
    } else {
        FalloffMode::Linear
    };
    let upward_lift = if let Some(v) = args.get(4) {
        if v.is_undefined() || v.is_null() {
            0.0
        } else {
            val_f32(&ctx, v, "upwardLift")?
        }
    } else {
        0.0
    };
    let affect_actors = if let Some(v) = args.get(5) {
        if v.is_undefined() || v.is_null() {
            false
        } else {
            v.as_bool()
                .ok_or_else(|| Exception::throw_type(&ctx, "expected boolean for affectActors"))?
        }
    } else {
        false
    };
    physics_movement::apply_radial_impulse(
        origin,
        radius,
        force,
        falloff,
        upward_lift,
        affect_actors,
    )
    .map_err(|e| host_err(&ctx, e))
}

fn js_grab_ref<'js>(
    ctx: Ctx<'js>,
    r: u32,
    hold_v: Value<'js>,
    stiffness: f32,
    damping: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let hold = parse_vec3_value(&ctx, &hold_v, "holdPoint")?;
    let h = physics_movement::grab_ref(r, hold, stiffness, damping).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_get_velocity<'js>(ctx: Ctx<'js>, r: u32) -> Result<Object<'js>> {
    let v = physics_movement::get_velocity(r).map_err(|e| host_err(&ctx, e))?;
    vec3_obj(&ctx, v)
}

fn js_sweep_capsule<'js>(
    ctx: Ctx<'js>,
    from_v: Value<'js>,
    to_v: Value<'js>,
    radius: f32,
    height: f32,
) -> Result<Option<Object<'js>>> {
    let from = parse_vec3_value(&ctx, &from_v, "from")?;
    let to = parse_vec3_value(&ctx, &to_v, "to")?;
    let hit =
        physics_movement::sweep_capsule(from, to, radius, height).map_err(|e| host_err(&ctx, e))?;
    match hit {
        None => Ok(None),
        Some(h) => {
            let out = Object::new(ctx.clone())?;
            out.set("point", vec3_obj(&ctx, h.point)?)?;
            out.set("normal", vec3_obj(&ctx, h.normal)?)?;
            out.set("distance", h.distance)?;
            if let Some(id) = h.hit_ref {
                out.set("hitRef", id)?;
            }
            if let Some(mat) = h.material {
                out.set("material", mat)?;
            }
            Ok(Some(out))
        }
    }
}

fn js_find_ledge<'js>(
    ctx: Ctx<'js>,
    origin_v: Value<'js>,
    fwd_v: Value<'js>,
    max_height: f32,
    max_reach: f32,
) -> Result<Option<Object<'js>>> {
    let origin = parse_vec3_value(&ctx, &origin_v, "origin")?;
    let forward = parse_vec3_value(&ctx, &fwd_v, "forward")?;
    let hit = physics_movement::find_ledge(origin, forward, max_height, max_reach)
        .map_err(|e| host_err(&ctx, e))?;
    match hit {
        None => Ok(None),
        Some(h) => {
            let out = Object::new(ctx.clone())?;
            out.set("targetPoint", vec3_obj(&ctx, h.target_point)?)?;
            out.set("surfaceNormal", vec3_obj(&ctx, h.surface_normal)?)?;
            out.set("ledgeHeight", h.ledge_height)?;
            Ok(Some(out))
        }
    }
}

fn js_ground_info<'js>(ctx: Ctx<'js>, r: u32) -> Result<Object<'js>> {
    let info = physics_movement::ground_info(r).map_err(|e| host_err(&ctx, e))?;
    let out = Object::new(ctx.clone())?;
    out.set("grounded", info.grounded)?;
    out.set("slopeAngleDeg", info.slope_angle_deg)?;
    out.set("groundDistance", info.ground_distance)?;
    if let Some(mat) = info.surface_material {
        out.set("surfaceMaterial", mat)?;
    }
    if let Some(wn) = info.wall_contact_normal {
        out.set("wallContactNormal", vec3_obj(&ctx, wn)?)?;
    }
    Ok(out)
}

fn install_physics<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("getVelocity", Function::new(ctx.clone(), js_get_velocity)?)?;
    lib.set(
        "setVelocity",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, r: u32, vel_v: Value<'_>| -> Result<()> {
                let vel = parse_vec3_value(&ctx, &vel_v, "vel")?;
                physics_movement::set_velocity(r, vel).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "addImpulse",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, r: u32, imp_v: Value<'_>| -> Result<()> {
                let imp = parse_vec3_value(&ctx, &imp_v, "impulse")?;
                physics_movement::add_impulse(r, imp).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setGravityScale",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, r: u32, scale: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_gravity_scale(&spec, r, scale).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setAirControl",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, scale: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_air_control(&spec, scale).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setSpeedMultiplier",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, r: u32, scale: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_speed_multiplier(&spec, r, scale)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setFrictionScale",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, r: u32, scale: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_friction_scale(&spec, r, scale).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setAirDrag",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, r: u32, drag: f32, glide_lift: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_air_drag(&spec, r, drag, glide_lift)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setTimeScale",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, world_scale: f32, player_scale: f32| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                physics_movement::set_time_scale(&spec, world_scale, player_scale)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("sweepCapsule", Function::new(ctx.clone(), js_sweep_capsule)?)?;
    lib.set("findLedge", Function::new(ctx.clone(), js_find_ledge)?)?;
    lib.set("groundInfo", Function::new(ctx.clone(), js_ground_info)?)?;
    lib.set("attachTether", Function::new(ctx.clone(), js_attach_tether)?)?;
    lib.set(
        "updateTether",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h_val: Value<'_>, anchor_v: Value<'_>, rest_length: f32| -> Result<()> {
                let h = extract_handle(&ctx, h_val)?;
                let anchor = parse_vec3_value(&ctx, &anchor_v, "anchorPos")?;
                physics_movement::update_tether(h, anchor, rest_length)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "detachTether",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, h_val: Value<'_>| -> Result<()> {
            let h = extract_handle(&ctx, h_val)?;
            physics_movement::detach_tether(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "applyRadialImpulse",
        Function::new(ctx.clone(), js_apply_radial_impulse)?,
    )?;
    lib.set(
        "setRagdoll",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, r: u32, enabled: bool| -> Result<()> {
            physics_movement::set_ragdoll(r, enabled).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set("grabRef", Function::new(ctx.clone(), js_grab_ref)?)?;
    lib.set(
        "updateGrab",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h_val: Value<'_>, hold_v: Value<'_>| -> Result<()> {
                let h = extract_handle(&ctx, h_val)?;
                let hold = parse_vec3_value(&ctx, &hold_v, "holdPoint")?;
                physics_movement::update_grab(h, hold).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "releaseGrab",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h_val: Value<'_>, throw_v: Opt<Value<'_>>| -> Result<()> {
                let h = extract_handle(&ctx, h_val)?;
                let throw = match throw_v.0 {
                    Some(v) if !v.is_undefined() && !v.is_null() => {
                        Some(parse_vec3_value(&ctx, &v, "throwImpulse")?)
                    }
                    _ => None,
                };
                physics_movement::release_grab(h, throw).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("physics", lib)?;
    Ok(())
}

fn js_register_action<'js>(
    ctx: Ctx<'js>,
    name: String,
    default_bind: String,
) -> Result<Class<'js, JsOwnedHandle>> {
    let h = input_camera::register_action(&name, &default_bind).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_input<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "registerAction",
        Function::new(ctx.clone(), js_register_action)?,
    )?;
    lib.set(
        "isPressed",
        Function::new(ctx.clone(), |name: String| input_camera::is_pressed(&name))?,
    )?;
    lib.set(
        "justPressed",
        Function::new(ctx.clone(), |name: String| input_camera::just_pressed(&name))?,
    )?;
    lib.set(
        "justReleased",
        Function::new(ctx.clone(), |name: String| {
            input_camera::just_released(&name)
        })?,
    )?;
    lib.set(
        "axis",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, kind_s: String| -> Result<f32> {
            let kind = AxisKind::from_name(&kind_s).ok_or_else(|| {
                Exception::throw_range(&ctx, &format!("unknown axis kind {kind_s:?}"))
            })?;
            Ok(input_camera::axis(kind))
        })?,
    )?;
    lib.set(
        "consumeControl",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<()> {
            input_camera::consume_control(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("input", lib)?;
    Ok(())
}

fn install_camera<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "setLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, spec_obj: Object<'_>, patch_obj: Object<'_>| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                let patch = parse_camera_patch(&ctx, &patch_obj)?;
                input_camera::set_camera_layer(&spec, patch).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            input_camera::clear_camera_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("camera", lib)?;
    Ok(())
}

fn js_play_anim<'js>(
    ctx: Ctx<'js>,
    args: Rest<Value<'js>>,
) -> Result<Class<'js, JsOwnedHandle>> {
    if args.len() < 2 {
        return Err(Exception::throw_type(
            &ctx,
            "anim.play expects (refId, assetOrKf, layer?, blendIn?, speed?, loop?)",
        ));
    }
    let r = val_u32(&ctx, &args[0], "refId")?;
    let asset = args[1]
        .as_string()
        .ok_or_else(|| Exception::throw_type(&ctx, "expected string for assetOrKf"))?
        .to_string()?;
    let layer = if let Some(v) = args.get(2) {
        if v.is_undefined() || v.is_null() {
            0u8
        } else {
            let n = val_u32(&ctx, v, "layer")?;
            u8::try_from(n).map_err(|_| Exception::throw_range(&ctx, "layer out of u8 range"))?
        }
    } else {
        0u8
    };
    let blend_in = if let Some(v) = args.get(3) {
        if v.is_undefined() || v.is_null() {
            0.15
        } else {
            val_f32(&ctx, v, "blendIn")?
        }
    } else {
        0.15
    };
    let speed = if let Some(v) = args.get(4) {
        if v.is_undefined() || v.is_null() {
            1.0
        } else {
            val_f32(&ctx, v, "speed")?
        }
    } else {
        1.0
    };
    let loop_anim = if let Some(v) = args.get(5) {
        if v.is_undefined() || v.is_null() {
            false
        } else {
            v.as_bool()
                .ok_or_else(|| Exception::throw_type(&ctx, "expected boolean for loop"))?
        }
    } else {
        false
    };
    let h = animations::play_anim(r, &asset, layer, blend_in, speed, loop_anim)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_attach_prop_to_bone<'js>(
    ctx: Ctx<'js>,
    r: u32,
    bone_name: String,
    mesh_asset: String,
    tf_obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let tf = parse_transform(&ctx, &tf_obj)?;
    let h = animations::attach_prop_to_bone(r, &bone_name, &mesh_asset, tf)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_anim<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("play", Function::new(ctx.clone(), js_play_anim)?)?;
    lib.set(
        "stop",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h_val: Value<'_>, blend_out: Opt<f32>| -> Result<()> {
                let h = extract_handle(&ctx, h_val)?;
                animations::stop_anim(h, blend_out.0.unwrap_or(0.15))
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "attachPropToBone",
        Function::new(ctx.clone(), js_attach_prop_to_bone)?,
    )?;
    nv.set("anim", lib)?;
    Ok(())
}

fn js_actors_in_radius<'js>(
    ctx: Ctx<'js>,
    pos_v: Value<'js>,
    radius: f32,
    max_count: Opt<u32>,
) -> Result<Array<'js>> {
    let pos = parse_vec3_value(&ctx, &pos_v, "pos")?;
    let ids = spatial_query::actors_in_radius(pos, radius, max_count.0.unwrap_or(64))
        .map_err(|e| host_err(&ctx, e))?;
    let arr = Array::new(ctx.clone())?;
    for (i, id) in ids.into_iter().enumerate() {
        arr.set(i, id)?;
    }
    Ok(arr)
}

fn js_refs_in_radius<'js>(
    ctx: Ctx<'js>,
    pos_v: Value<'js>,
    radius: f32,
    types_v: Opt<Value<'js>>,
    max_count: Opt<u32>,
) -> Result<Array<'js>> {
    let pos = parse_vec3_value(&ctx, &pos_v, "pos")?;
    let mut form_types = Vec::new();
    if let Some(v) = types_v.0 {
        if !v.is_undefined() && !v.is_null() {
            let arr = v.into_array().ok_or_else(|| {
                Exception::throw_type(&ctx, "expected array of form type strings")
            })?;
            for item in arr.iter::<String>() {
                form_types.push(item?);
            }
        }
    }
    let ids = spatial_query::refs_in_radius(pos, radius, &form_types, max_count.0.unwrap_or(64))
        .map_err(|e| host_err(&ctx, e))?;
    let arr = Array::new(ctx.clone())?;
    for (i, id) in ids.into_iter().enumerate() {
        arr.set(i, id)?;
    }
    Ok(arr)
}

fn js_find_navmesh_path<'js>(
    ctx: Ctx<'js>,
    from_v: Value<'js>,
    to_v: Value<'js>,
) -> Result<Array<'js>> {
    let from = parse_vec3_value(&ctx, &from_v, "from")?;
    let to = parse_vec3_value(&ctx, &to_v, "to")?;
    let pts = spatial_query::find_navmesh_path(from, to).map_err(|e| host_err(&ctx, e))?;
    let arr = Array::new(ctx.clone())?;
    for (i, pt) in pts.into_iter().enumerate() {
        arr.set(i, vec3_obj(&ctx, pt)?)?;
    }
    Ok(arr)
}

fn js_raycast<'js>(
    ctx: Ctx<'js>,
    from_v: Value<'js>,
    to_v: Value<'js>,
) -> Result<Option<Object<'js>>> {
    let from = parse_vec3_value(&ctx, &from_v, "from")?;
    let to = parse_vec3_value(&ctx, &to_v, "to")?;
    let hit = spatial_query::raycast(from, to).map_err(|e| host_err(&ctx, e))?;
    match hit {
        None => Ok(None),
        Some(h) => {
            let out = Object::new(ctx.clone())?;
            out.set("point", vec3_obj(&ctx, h.point)?)?;
            out.set("normal", vec3_obj(&ctx, h.normal)?)?;
            out.set("distance", h.distance)?;
            if let Some(id) = h.hit_ref {
                out.set("hitRef", id)?;
            }
            if let Some(mat) = h.material {
                out.set("material", mat)?;
            }
            Ok(Some(out))
        }
    }
}

fn install_spatial<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("actorsInRadius", Function::new(ctx.clone(), js_actors_in_radius)?)?;
    lib.set("refsInRadius", Function::new(ctx.clone(), js_refs_in_radius)?)?;
    lib.set("findNavmeshPath", Function::new(ctx.clone(), js_find_navmesh_path)?)?;
    lib.set(
        "sampleTerrainHeight",
        Function::new(ctx.clone(), |x: f32, y: f32| {
            spatial_query::sample_terrain_height(x, y)
        })?,
    )?;
    lib.set(
        "getBiome",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, pos_v: Value<'_>| -> Result<Option<String>> {
                let pos = parse_vec3_value(&ctx, &pos_v, "pos")?;
                Ok(spatial_query::get_biome(pos))
            },
        )?,
    )?;
    lib.set("raycast", Function::new(ctx.clone(), js_raycast)?)?;
    nv.set("spatial", lib)?;
    Ok(())
}

fn install_events_v02<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "subscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, kind_s: String| -> Result<()> {
            let kind = EventKindV02::from_name(&kind_s).ok_or_else(|| {
                Exception::throw_range(&ctx, &format!("unknown eventsV02 kind {kind_s:?}"))
            })?;
            events_v02::subscribe(kind).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "unsubscribe",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, kind_s: String| -> Result<()> {
            let kind = EventKindV02::from_name(&kind_s).ok_or_else(|| {
                Exception::throw_range(&ctx, &format!("unknown eventsV02 kind {kind_s:?}"))
            })?;
            events_v02::unsubscribe(kind).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("eventsV02", lib)?;
    Ok(())
}

pub fn event_v02_args<'js>(ctx: &Ctx<'js>, event: EventV02) -> Result<Vec<Value<'js>>> {
    let data = Object::new(ctx.clone())?;
    let kind_name = match event {
        EventV02::WeaponFire(i) => {
            data.set("shooter", i.shooter)?;
            data.set("weapon", i.weapon)?;
            data.set("projectile", i.projectile)?;
            data.set("mods", i.mods)?;
            if let Some(o) = i.origin {
                data.set("origin", vec3_obj(ctx, o)?)?;
            }
            if let Some(d) = i.dir {
                data.set("dir", vec3_obj(ctx, d)?)?;
            }
            "weapon-fire"
        }
        EventV02::ProjectileHit(i) => {
            data.set("shooter", i.shooter)?;
            data.set("weapon", i.weapon)?;
            if let Some(p) = i.projectile {
                data.set("projectile", p)?;
            }
            if let Some(a) = i.hit_actor {
                data.set("hitActor", a)?;
            }
            if let Some(o) = i.hit_object {
                data.set("hitObject", o)?;
            }
            data.set("point", vec3_obj(ctx, i.point)?)?;
            data.set("normal", vec3_obj(ctx, i.normal)?)?;
            if let Some(m) = i.material {
                data.set("material", m)?;
            }
            data.set("meleeRay", i.melee_ray)?;
            "projectile-hit"
        }
        EventV02::Jump(i) => {
            data.set("actor", i.actor)?;
            data.set("feet", vec3_obj(ctx, i.feet)?)?;
            "jump"
        }
        EventV02::Reload(i) => {
            data.set("actor", i.actor)?;
            data.set("weapon", i.weapon)?;
            data.set("isJam", i.is_jam)?;
            "reload"
        }
        EventV02::Footstep(i) => {
            data.set("actor", i.actor)?;
            data.set("feet", vec3_obj(ctx, i.feet)?)?;
            data.set("left", i.left)?;
            if let Some(m) = i.surface_material {
                data.set("surfaceMaterial", m)?;
            }
            data.set("running", i.running)?;
            "footstep"
        }
        EventV02::Craft(i) => {
            data.set("recipe", i.recipe)?;
            let outs = Array::new(ctx.clone())?;
            for (idx, o) in i.outputs.into_iter().enumerate() {
                let row = Object::new(ctx.clone())?;
                row.set("item", o.item)?;
                row.set("count", o.count)?;
                outs.set(idx, row)?;
            }
            data.set("outputs", outs)?;
            data.set("times", i.times)?;
            "craft"
        }
        EventV02::Lockpick(i) => {
            data.set("target", i.target)?;
            if let Some(o) = i.owner {
                data.set("owner", o)?;
            }
            data.set("forced", i.forced)?;
            data.set("success", i.success)?;
            data.set("pinBroke", i.pin_broke)?;
            "lockpick"
        }
        EventV02::Hack(i) => {
            data.set("target", i.target)?;
            data.set("granted", i.granted)?;
            data.set("lockedOut", i.locked_out)?;
            data.set("guesses", i.guesses)?;
            "hack"
        }
        EventV02::CrosshairTarget(i) => {
            if let Some(p) = i.previous {
                data.set("previous", p)?;
            }
            if let Some(c) = i.current {
                data.set("current", c)?;
            }
            "crosshair-target"
        }
        EventV02::WeatherTick(i) => {
            data.set("worldspace", i.worldspace)?;
            data.set("weather", i.weather)?;
            if let Some(o) = i.outgoing_weather {
                data.set("outgoingWeather", o)?;
            }
            data.set("fade", i.fade)?;
            data.set("gameHour", i.game_hour)?;
            data.set("quantizedStep", i.quantized_step as f64)?;
            "weather-tick"
        }
        EventV02::MovementTick(i) => {
            data.set("actor", i.actor)?;
            data.set("dt", i.dt)?;
            data.set("feet", vec3_obj(ctx, i.feet)?)?;
            data.set("velocity", vec3_obj(ctx, i.velocity)?)?;
            data.set("grounded", i.grounded)?;
            data.set("swimming", i.swimming)?;
            data.set("sliding", i.sliding)?;
            if let Some(wn) = i.wall_normal {
                data.set("wallNormal", vec3_obj(ctx, wn)?)?;
            }
            "movement-tick"
        }
        EventV02::InputAction(i) => {
            data.set("name", i.name)?;
            data.set("pressed", i.pressed)?;
            "input-action"
        }
        EventV02::RadialSelect(i) => {
            data.set("handle", i.handle as f64)?;
            data.set("entryId", i.entry_id)?;
            "radial-select"
        }
        EventV02::CustomActivate(i) => {
            data.set("target", i.target)?;
            data.set("actor", i.actor)?;
            "custom-activate"
        }
        EventV02::TerminalChoice(i) => {
            data.set("terminal", i.terminal as f64)?;
            data.set("pageId", i.page_id)?;
            data.set("choiceId", i.choice_id)?;
            "terminal-choice"
        }
        EventV02::EffectTick(i) => {
            data.set("actor", i.actor)?;
            data.set("effectKey", i.effect_key)?;
            data.set("magnitude", i.magnitude)?;
            data.set("remainingSecs", i.remaining_secs)?;
            "effect-tick"
        }
        EventV02::EffectEnd(i) => {
            data.set("actor", i.actor)?;
            data.set("effectKey", i.effect_key)?;
            let reason = match i.reason {
                events_v02::EffectEndReason::Expired => "expired",
                events_v02::EffectEndReason::Cleared => "cleared",
                events_v02::EffectEndReason::Retired => "retired",
            };
            data.set("reason", reason)?;
            "effect-end"
        }
        EventV02::VehicleImpact(i) => {
            data.set("handleToken", i.handle_token as f64)?;
            if let Some(hr) = i.hit_ref {
                data.set("hitRef", hr)?;
            }
            data.set("impulse", i.impulse)?;
            data.set("point", vec3_obj(ctx, i.point)?)?;
            data.set("normal", vec3_obj(ctx, i.normal)?)?;
            "vehicle-impact"
        }
        EventV02::VehicleAiArrived(i) => {
            data.set("handleToken", i.handle_token as f64)?;
            data.set("waypointIndex", i.waypoint_index)?;
            data.set("completed", i.completed)?;
            "vehicle-ai-arrived"
        }
        EventV02::VehicleJointBroken(i) => {
            data.set("handleToken", i.handle_token as f64)?;
            data.set("vehicleAToken", i.vehicle_a_token as f64)?;
            data.set("reason", i.reason)?;
            "vehicle-joint-broken"
        }
    };
    Ok(vec![
        rquickjs::String::from_str(ctx.clone(), kind_name)?.into_value(),
        data.into_value(),
    ])
}

fn parse_rgba_val(ctx: &Ctx<'_>, v: Value<'_>, field: &str) -> Result<Rgba> {
    if let Some(arr) = v.as_array() {
        let r = val_f32(ctx, &arr.get::<Value<'_>>(0)?, "r")?;
        let g = val_f32(ctx, &arr.get::<Value<'_>>(1)?, "g")?;
        let b = val_f32(ctx, &arr.get::<Value<'_>>(2)?, "b")?;
        let a = if arr.len() >= 4 {
            val_f32(ctx, &arr.get::<Value<'_>>(3)?, "a")?
        } else {
            1.0
        };
        return Ok(Rgba { r, g, b, a });
    }
    if let Some(obj) = v.as_object() {
        let r = req_f32(ctx, obj, "r")?;
        let g = req_f32(ctx, obj, "g")?;
        let b = req_f32(ctx, obj, "b")?;
        let a = opt_f32(ctx, obj, "a")?.unwrap_or(1.0);
        return Ok(Rgba { r, g, b, a });
    }
    Err(Exception::throw_type(
        ctx,
        &format!("{field} must be an rgba object or [r,g,b,a] array"),
    ))
}

fn opt_rgba(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<Rgba>> {
    let v: Value<'_> = obj.get(key)?;
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    Ok(Some(parse_rgba_val(ctx, v, key)?))
}

fn parse_text_align(ctx: &Ctx<'_>, s: Option<String>) -> Result<TextAlign> {
    match s.as_deref().unwrap_or("left") {
        "left" => Ok(TextAlign::Left),
        "center" => Ok(TextAlign::Center),
        "right" => Ok(TextAlign::Right),
        other => Err(Exception::throw_range(
            ctx,
            &format!("unknown text align {other:?}"),
        )),
    }
}

fn parse_hud_rect_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<HudRectSpec> {
    Ok(HudRectSpec {
        x: req_f32(ctx, obj, "x")?,
        y: req_f32(ctx, obj, "y")?,
        w: req_f32(ctx, obj, "w")?,
        h: req_f32(ctx, obj, "h")?,
        fill: opt_rgba(ctx, obj, "fill")?.unwrap_or(Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.6,
        }),
        border_width: opt_f32(ctx, obj, "borderWidth")?
            .or(opt_f32(ctx, obj, "border_width")?)
            .unwrap_or(0.0),
        border_color: opt_rgba(ctx, obj, "borderColor")?
            .or(opt_rgba(ctx, obj, "border_color")?)
            .unwrap_or(Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.0,
            }),
        z_order: opt_i32(ctx, obj, "zOrder")?
            .or(opt_i32(ctx, obj, "z_order")?)
            .unwrap_or(0),
        ttl_secs: opt_f32(ctx, obj, "ttlSecs")?.or(opt_f32(ctx, obj, "ttl_secs")?),
    })
}

fn parse_hud_bar_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<HudBarSpec> {
    Ok(HudBarSpec {
        x: req_f32(ctx, obj, "x")?,
        y: req_f32(ctx, obj, "y")?,
        w: req_f32(ctx, obj, "w")?,
        h: req_f32(ctx, obj, "h")?,
        value: req_f32(ctx, obj, "value")?,
        fill: opt_rgba(ctx, obj, "fill")?.unwrap_or(Rgba {
            r: 0.2,
            g: 0.85,
            b: 0.35,
            a: 1.0,
        }),
        bg: opt_rgba(ctx, obj, "bg")?.unwrap_or(Rgba {
            r: 0.05,
            g: 0.05,
            b: 0.05,
            a: 0.75,
        }),
        border_color: opt_rgba(ctx, obj, "borderColor")?
            .or(opt_rgba(ctx, obj, "border_color")?)
            .unwrap_or(Rgba {
                r: 1.0,
                g: 0.8,
                b: 0.3,
                a: 0.9,
            }),
        label: opt_str(ctx, obj, "label")?,
        z_order: opt_i32(ctx, obj, "zOrder")?
            .or(opt_i32(ctx, obj, "z_order")?)
            .unwrap_or(0),
        ttl_secs: opt_f32(ctx, obj, "ttlSecs")?.or(opt_f32(ctx, obj, "ttl_secs")?),
    })
}

fn parse_hud_text_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<HudTextSpec> {
    Ok(HudTextSpec {
        x: req_f32(ctx, obj, "x")?,
        y: req_f32(ctx, obj, "y")?,
        text: req_str(ctx, obj, "text")?,
        font_size: opt_f32(ctx, obj, "fontSize")?
            .or(opt_f32(ctx, obj, "font_size")?)
            .unwrap_or(18.0),
        color: opt_rgba(ctx, obj, "color")?.unwrap_or(Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }),
        align: parse_text_align(ctx, opt_str(ctx, obj, "align")?)?,
        shadow: opt_bool(ctx, obj, "shadow")?.unwrap_or(true),
        z_order: opt_i32(ctx, obj, "zOrder")?
            .or(opt_i32(ctx, obj, "z_order")?)
            .unwrap_or(0),
        ttl_secs: opt_f32(ctx, obj, "ttlSecs")?.or(opt_f32(ctx, obj, "ttl_secs")?),
    })
}

fn parse_hud_icon_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<HudIconSpec> {
    Ok(HudIconSpec {
        asset: req_str(ctx, obj, "asset")?,
        x: req_f32(ctx, obj, "x")?,
        y: req_f32(ctx, obj, "y")?,
        w: req_f32(ctx, obj, "w")?,
        h: req_f32(ctx, obj, "h")?,
        tint: opt_rgba(ctx, obj, "tint")?.unwrap_or(Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }),
        z_order: opt_i32(ctx, obj, "zOrder")?
            .or(opt_i32(ctx, obj, "z_order")?)
            .unwrap_or(0),
        ttl_secs: opt_f32(ctx, obj, "ttlSecs")?.or(opt_f32(ctx, obj, "ttl_secs")?),
    })
}

fn parse_radial_menu_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<RadialMenuSpec> {
    let arr: Array<'_> = obj.get("entries")?;
    let mut entries = Vec::with_capacity(arr.len());
    for i in 0..arr.len() {
        let eo: Object<'_> = arr.get(i)?;
        entries.push(RadialEntry {
            id: req_str(ctx, &eo, "id")?,
            label: req_str(ctx, &eo, "label")?,
            icon: opt_str(ctx, &eo, "icon")?,
            color: opt_rgba(ctx, &eo, "color")?.unwrap_or(Rgba {
                r: 0.15,
                g: 0.2,
                b: 0.28,
                a: 0.85,
            }),
        });
    }
    Ok(RadialMenuSpec {
        center_x: opt_f32(ctx, obj, "centerX")?
            .or(opt_f32(ctx, obj, "center_x")?)
            .unwrap_or(0.5),
        center_y: opt_f32(ctx, obj, "centerY")?
            .or(opt_f32(ctx, obj, "center_y")?)
            .unwrap_or(0.5),
        inner_radius: opt_f32(ctx, obj, "innerRadius")?
            .or(opt_f32(ctx, obj, "inner_radius")?)
            .unwrap_or(0.06),
        outer_radius: opt_f32(ctx, obj, "outerRadius")?
            .or(opt_f32(ctx, obj, "outer_radius")?)
            .unwrap_or(0.22),
        entries,
        z_order: opt_i32(ctx, obj, "zOrder")?
            .or(opt_i32(ctx, obj, "z_order")?)
            .unwrap_or(10),
    })
}

fn parse_projectile_spec(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<ProjectileSpec> {
    let v: Value<'_> = obj.get("visual")?;
    let visual = if let Some(s) = v.as_string() {
        ProjectileVisual::Asset(s.to_string()?)
    } else if let Some(n) = v.as_number() {
        if !n.is_finite() || n < 1.0 || n > u32::MAX as f64 {
            return Err(Exception::throw_range(ctx, "invalid projectile form id"));
        }
        ProjectileVisual::Form(n as u32)
    } else if let Some(vo) = v.as_object() {
        if let Some(asset) = opt_str(ctx, vo, "asset")? {
            ProjectileVisual::Asset(asset)
        } else if let Some(form) = opt_u32(ctx, vo, "form")? {
            ProjectileVisual::Form(form)
        } else {
            return Err(Exception::throw_type(
                ctx,
                "visual object must specify asset or form",
            ));
        }
    } else {
        return Err(Exception::throw_type(
            ctx,
            "visual must be a form id, asset string, or object",
        ));
    };
    Ok(ProjectileSpec {
        visual,
        origin: parse_vec3_val(ctx, obj.get("origin")?, "origin")?,
        direction: parse_vec3_val(ctx, obj.get("direction")?, "direction")?,
        speed: opt_f32(ctx, obj, "speed")?.unwrap_or(1200.0),
        gravity_scale: opt_f32(ctx, obj, "gravityScale")?
            .or(opt_f32(ctx, obj, "gravity_scale")?)
            .unwrap_or(0.0),
        homing_target: opt_u32(ctx, obj, "homingTarget")?
            .or(opt_u32(ctx, obj, "homing_target")?),
        homing_turn_rate: opt_f32(ctx, obj, "homingTurnRate")?
            .or(opt_f32(ctx, obj, "homing_turn_rate")?)
            .unwrap_or(0.0),
        max_bounces: opt_u32(ctx, obj, "maxBounces")?
            .or(opt_u32(ctx, obj, "max_bounces")?)
            .unwrap_or(0)
            .min(u8::MAX as u32) as u8,
        damage: opt_f32(ctx, obj, "damage")?.unwrap_or(25.0),
        shooter: opt_u32(ctx, obj, "shooter")?,
        impact_radius: opt_f32(ctx, obj, "impactRadius")?
            .or(opt_f32(ctx, obj, "impact_radius")?)
            .unwrap_or(0.0),
        impact_color: opt_rgba(ctx, obj, "impactColor")?
            .or(opt_rgba(ctx, obj, "impact_color")?)
            .unwrap_or(Rgba {
                r: 1.0,
                g: 0.65,
                b: 0.15,
                a: 1.0,
            }),
        lifetime_secs: opt_f32(ctx, obj, "lifetimeSecs")?
            .or(opt_f32(ctx, obj, "lifetime_secs")?)
            .unwrap_or(5.0),
    })
}

fn js_world_to_screen<'js>(ctx: Ctx<'js>, pos: Value<'js>) -> Result<Value<'js>> {
    let p = parse_vec3_val(&ctx, pos, "pos")?;
    match hud_overlay::world_to_screen(p) {
        Some(sp) => {
            let obj = Object::new(ctx.clone())?;
            obj.set("x", sp.x)?;
            obj.set("y", sp.y)?;
            obj.set("depth", sp.depth)?;
            obj.set("onScreen", sp.on_screen)?;
            Ok(obj.into_value())
        }
        None => Ok(Value::new_null(ctx)),
    }
}

fn js_on_pre_damage<'js>(ctx: Ctx<'js>, cb: Value<'js>) -> Result<()> {
    if !cb.is_function() {
        return Err(Exception::throw_type(&ctx, "onPreDamage expects a function"));
    }
    combat_pipeline::subscribe_pre_damage().map_err(|e| host_err(&ctx, e))?;
    ctx.globals().set("onPreDamage", cb)?;
    Ok(())
}

fn js_draw_rect<'js>(ctx: Ctx<'js>, spec: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_hud_rect_spec(&ctx, &spec)?;
    let h = hud_overlay::draw_rect(s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_draw_bar<'js>(ctx: Ctx<'js>, spec: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_hud_bar_spec(&ctx, &spec)?;
    let h = hud_overlay::draw_bar(&s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_draw_text<'js>(ctx: Ctx<'js>, spec: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_hud_text_spec(&ctx, &spec)?;
    let h = hud_overlay::draw_text(&s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_draw_icon<'js>(ctx: Ctx<'js>, spec: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_hud_icon_spec(&ctx, &spec)?;
    let h = hud_overlay::draw_icon(&s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_draw_radial_menu<'js>(
    ctx: Ctx<'js>,
    spec: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_radial_menu_spec(&ctx, &spec)?;
    let h = hud_overlay::draw_radial_menu(&s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_spawn_projectile<'js>(
    ctx: Ctx<'js>,
    spec: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let s = parse_projectile_spec(&ctx, &spec)?;
    let h = combat_pipeline::spawn_projectile(&s).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_hud_overlay<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "worldToScreen",
        Function::new(ctx.clone(), js_world_to_screen)?,
    )?;
    lib.set("drawRect", Function::new(ctx.clone(), js_draw_rect)?)?;
    lib.set(
        "updateRect",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h: Value<'_>, spec: Object<'_>| -> Result<()> {
                let handle = extract_handle(&ctx, h)?;
                let s = parse_hud_rect_spec(&ctx, &spec)?;
                hud_overlay::update_rect(handle, s).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("drawBar", Function::new(ctx.clone(), js_draw_bar)?)?;
    lib.set(
        "updateBar",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h: Value<'_>, spec: Object<'_>| -> Result<()> {
                let handle = extract_handle(&ctx, h)?;
                let s = parse_hud_bar_spec(&ctx, &spec)?;
                hud_overlay::update_bar(handle, &s).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("drawText", Function::new(ctx.clone(), js_draw_text)?)?;
    lib.set(
        "updateText",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, h: Value<'_>, spec: Object<'_>| -> Result<()> {
                let handle = extract_handle(&ctx, h)?;
                let s = parse_hud_text_spec(&ctx, &spec)?;
                hud_overlay::update_text(handle, &s).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set("drawIcon", Function::new(ctx.clone(), js_draw_icon)?)?;
    lib.set(
        "drawRadialMenu",
        Function::new(ctx.clone(), js_draw_radial_menu)?,
    )?;
    nv.set("hudOverlay", lib)?;
    Ok(())
}

fn install_combat_pipeline<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "subscribePreDamage",
        Function::new(ctx.clone(), |ctx: Ctx<'_>| -> Result<()> {
            combat_pipeline::subscribe_pre_damage().map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "unsubscribePreDamage",
        Function::new(ctx.clone(), |ctx: Ctx<'_>| -> Result<()> {
            combat_pipeline::unsubscribe_pre_damage().map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set("onPreDamage", Function::new(ctx.clone(), js_on_pre_damage)?)?;
    lib.set(
        "spawnProjectile",
        Function::new(ctx.clone(), js_spawn_projectile)?,
    )?;
    nv.set("combat", lib)?;
    Ok(())
}

pub fn invoke_pre_damage<'js>(ctx: &Ctx<'js>, event: PreDamageEvent) -> Result<DamageDecision> {
    let pass = DamageDecision {
        scale: 1.0,
        flat_delta: 0.0,
        cancel: false,
        reflect_to_attacker: 0.0,
    };
    let cb: Value<'js> = ctx.globals().get("onPreDamage")?;
    let Some(func) = cb.as_function() else {
        return Ok(pass);
    };
    let ev = Object::new(ctx.clone())?;
    if let Some(a) = event.attacker {
        ev.set("attacker", a)?;
    }
    ev.set("target", event.target)?;
    ev.set("baseDamage", event.base_damage)?;
    if let Some(w) = event.weapon {
        ev.set("weapon", w)?;
    }
    let kind_s = match event.damage_kind {
        DamageKind::Ballistic => "ballistic",
        DamageKind::Melee => "melee",
        DamageKind::Explosion => "explosion",
        DamageKind::Projectile => "projectile",
        DamageKind::Fall => "fall",
        DamageKind::Trap => "trap",
        DamageKind::Other => "other",
    };
    ev.set("damageKind", kind_s)?;
    ev.set("isCritical", event.is_critical)?;
    ev.set("isHeadshot", event.is_headshot)?;
    if let Some(p) = event.hit_pos {
        ev.set("hitPos", vec3_obj(ctx, p)?)?;
    }
    let res: Value<'js> = func.call((ev,))?;
    let Some(obj) = res.as_object() else {
        return Ok(pass);
    };
    Ok(DamageDecision {
        scale: opt_f32(ctx, obj, "scale")?.unwrap_or(1.0),
        flat_delta: opt_f32(ctx, obj, "flatDelta")?
            .or(opt_f32(ctx, obj, "flat_delta")?)
            .unwrap_or(0.0),
        cancel: opt_bool(ctx, obj, "cancel")?.unwrap_or(false),
        reflect_to_attacker: opt_f32(ctx, obj, "reflectToAttacker")?
            .or(opt_f32(ctx, obj, "reflect_to_attacker")?)
            .unwrap_or(0.0),
    })
}

// ---------------------------------------------------------------------------
// Phase 2C: `content`, `aiPatrols`, and `dialogueAudio`
// ---------------------------------------------------------------------------

fn parse_vec3(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<Vec3> {
    let Some(obj) = v.as_object() else {
        return Err(Exception::throw_type(
            ctx,
            &format!("expected vec3 object or array for {field}"),
        ));
    };
    if let Some(arr) = v.as_array() {
        let x = val_f32(ctx, &arr.get::<Value<'_>>(0)?, field)?;
        let y = val_f32(ctx, &arr.get::<Value<'_>>(1)?, field)?;
        let z = val_f32(ctx, &arr.get::<Value<'_>>(2)?, field)?;
        return Ok(Vec3 { x, y, z });
    }
    Ok(Vec3 {
        x: req_f32(ctx, obj, "x")?,
        y: req_f32(ctx, obj, "y")?,
        z: req_f32(ctx, obj, "z")?,
    })
}

fn opt_u16_js(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<u16>> {
    let Some(v) = opt_u32(ctx, obj, key)? else {
        return Ok(None);
    };
    u16::try_from(v)
        .map(Some)
        .map_err(|_| Exception::throw_range(ctx, &format!("{key} out of u16 range")))
}

fn opt_u8_js(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<u8>> {
    let Some(v) = opt_u32(ctx, obj, key)? else {
        return Ok(None);
    };
    u8::try_from(v)
        .map(Some)
        .map_err(|_| Exception::throw_range(ctx, &format!("{key} out of u8 range")))
}

fn opt_i8_js(ctx: &Ctx<'_>, obj: &Object<'_>, key: &str) -> Result<Option<i8>> {
    let Some(v) = opt_i32(ctx, obj, key)? else {
        return Ok(None);
    };
    i8::try_from(v)
        .map(Some)
        .map_err(|_| Exception::throw_range(ctx, &format!("{key} out of i8 range")))
}

fn wrap_runtime_form_js<'js>(
    ctx: Ctx<'js>,
    res: nvforever_codemod::v02::RuntimeFormResult,
) -> Result<Object<'js>> {
    let out = Object::new(ctx.clone())?;
    out.set("handle", wrap_handle(ctx, res.handle)?)?;
    out.set("formId", res.form_id as f64)?;
    out.set("form_id", res.form_id as f64)?;
    Ok(out)
}

fn wrap_spawned_ref_js<'js>(
    ctx: Ctx<'js>,
    res: nvforever_codemod::v02::SpawnedRefResult,
) -> Result<Object<'js>> {
    let out = Object::new(ctx.clone())?;
    out.set("handle", wrap_handle(ctx, res.handle)?)?;
    out.set("refId", res.ref_id as f64)?;
    out.set("ref_id", res.ref_id as f64)?;
    Ok(out)
}

fn parse_move_speed_js(ctx: &Ctx<'_>, s: Option<String>) -> Result<MoveSpeed> {
    match s.as_deref().unwrap_or("walk") {
        "walk" => Ok(MoveSpeed::Walk),
        "jog" => Ok(MoveSpeed::Jog),
        "run" => Ok(MoveSpeed::Run),
        other => Err(Exception::throw_range(
            ctx,
            &format!("unknown move speed {other:?}"),
        )),
    }
}

fn parse_dialogue_check_js(ctx: &Ctx<'_>, v: Value<'_>) -> Result<Option<DialogueCheck>> {
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let Some(obj) = v.as_object() else {
        return Err(Exception::throw_type(ctx, "dialogue check must be an object"));
    };
    let kind = req_str(ctx, obj, "kind")?;
    match kind.as_str() {
        "skill" => {
            let av = opt_u16_js(ctx, obj, "av")?
                .ok_or_else(|| Exception::throw_type(ctx, "skill check requires av"))?;
            let threshold = opt_u32(ctx, obj, "threshold")?
                .ok_or_else(|| Exception::throw_type(ctx, "skill check requires threshold"))?;
            Ok(Some(DialogueCheck::Skill((av, threshold))))
        }
        "special" => {
            let av = opt_u16_js(ctx, obj, "av")?
                .ok_or_else(|| Exception::throw_type(ctx, "special check requires av"))?;
            let threshold = opt_u32(ctx, obj, "threshold")?
                .ok_or_else(|| Exception::throw_type(ctx, "special check requires threshold"))?;
            Ok(Some(DialogueCheck::Special((av, threshold))))
        }
        "caps" => {
            let amount = opt_u32(ctx, obj, "amount")?
                .or(opt_u32(ctx, obj, "threshold")?)
                .ok_or_else(|| Exception::throw_type(ctx, "caps check requires amount"))?;
            Ok(Some(DialogueCheck::Caps(amount)))
        }
        other => Err(Exception::throw_range(
            ctx,
            &format!("unknown dialogue check kind {other:?}"),
        )),
    }
}

fn parse_dialogue_choices_js(ctx: &Ctx<'_>, arr: &Array<'_>) -> Result<Vec<DialogueChoice>> {
    let mut out = Vec::new();
    for item in arr.iter::<Object<'_>>() {
        let obj = item?;
        let check_val: Value<'_> = obj.get("check")?;
        out.push(DialogueChoice {
            id: req_str(ctx, &obj, "id")?,
            text: req_str(ctx, &obj, "text")?,
            check: parse_dialogue_check_js(ctx, check_val)?,
            goodbye: opt_bool(ctx, &obj, "goodbye")?.unwrap_or(false),
        });
    }
    Ok(out)
}

fn js_define_weapon<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = WeaponDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        model: opt_str(&ctx, &obj, "model")?,
        damage: opt_f32(&ctx, &obj, "damage")?,
        fire_rate: opt_f32(&ctx, &obj, "fireRate")?.or(opt_f32(&ctx, &obj, "fire_rate")?),
        spread: opt_f32(&ctx, &obj, "spread")?,
        clip_size: opt_u16_js(&ctx, &obj, "clipSize")?.or(opt_u16_js(&ctx, &obj, "clip_size")?),
        ammo: opt_u32(&ctx, &obj, "ammo")?,
        value: opt_u32(&ctx, &obj, "value")?,
        weight: opt_f32(&ctx, &obj, "weight")?,
    };
    let res = content::define_weapon(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_ammo<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = AmmoDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        short_name: opt_str(&ctx, &obj, "shortName")?.or(opt_str(&ctx, &obj, "short_name")?),
        value: opt_u32(&ctx, &obj, "value")?,
        weight: opt_f32(&ctx, &obj, "weight")?,
        speed: opt_f32(&ctx, &obj, "speed")?,
    };
    let res = content::define_ammo(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_armor<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = ArmorDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        model: opt_str(&ctx, &obj, "model")?,
        dt: opt_f32(&ctx, &obj, "dt")?,
        dr: opt_f32(&ctx, &obj, "dr")?,
        value: opt_u32(&ctx, &obj, "value")?,
        weight: opt_f32(&ctx, &obj, "weight")?,
    };
    let res = content::define_armor(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_consumable<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = ConsumableDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        model: opt_str(&ctx, &obj, "model")?,
        heal_hp: opt_f32(&ctx, &obj, "healHp")?.or(opt_f32(&ctx, &obj, "heal_hp")?),
        value: opt_u32(&ctx, &obj, "value")?,
        weight: opt_f32(&ctx, &obj, "weight")?,
    };
    let res = content::define_consumable(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_misc<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = MiscDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        model: opt_str(&ctx, &obj, "model")?,
        value: opt_u32(&ctx, &obj, "value")?,
        weight: opt_f32(&ctx, &obj, "weight")?,
    };
    let res = content::define_misc(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_perk<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let spec = PerkDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        description: opt_str(&ctx, &obj, "description")?.unwrap_or_default(),
        min_level: opt_u8_js(&ctx, &obj, "minLevel")?
            .or(opt_u8_js(&ctx, &obj, "min_level")?)
            .unwrap_or(1),
        ranks: opt_u8_js(&ctx, &obj, "ranks")?.unwrap_or(1),
        playable: opt_bool(&ctx, &obj, "playable")?.unwrap_or(true),
    };
    let res = content::define_perk(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_faction<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let mut relations = Vec::new();
    if let Ok(arr) = obj.get::<_, Array<'js>>("relations") {
        for item in arr.iter::<Object<'js>>() {
            let r = item?;
            let disp = match opt_str(&ctx, &r, "disposition")?.as_deref().unwrap_or("neutral") {
                "neutral" => FactionDisposition::Neutral,
                "ally" => FactionDisposition::Ally,
                "friend" => FactionDisposition::Friend,
                "enemy" => FactionDisposition::Enemy,
                other => {
                    return Err(Exception::throw_range(
                        &ctx,
                        &format!("unknown disposition {other:?}"),
                    ))
                }
            };
            relations.push(FactionRelation {
                other: opt_u32(&ctx, &r, "other")?.unwrap_or(0),
                disposition: disp,
            });
        }
    }
    let spec = FactionDef {
        key: req_str(&ctx, &obj, "key")?,
        name: req_str(&ctx, &obj, "name")?,
        hidden: opt_bool(&ctx, &obj, "hidden")?.unwrap_or(false),
        relations,
    };
    let res = content::define_faction(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_npc<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let mut factions = Vec::new();
    if let Ok(arr) = obj.get::<_, Array<'js>>("factions") {
        for item in arr.iter::<Object<'js>>() {
            let f = item?;
            factions.push(NpcFactionRank {
                faction: opt_u32(&ctx, &f, "faction")?.unwrap_or(0),
                rank: opt_i8_js(&ctx, &f, "rank")?.unwrap_or(0),
            });
        }
    }
    let mut inventory = Vec::new();
    if let Ok(arr) = obj.get::<_, Array<'js>>("inventory") {
        for item in arr.iter::<Object<'js>>() {
            let i = item?;
            inventory.push(NpcItem {
                item: opt_u32(&ctx, &i, "item")?.unwrap_or(0),
                count: opt_u32(&ctx, &i, "count")?.unwrap_or(1),
                equip: opt_bool(&ctx, &i, "equip")?.unwrap_or(false),
            });
        }
    }
    let spec = NpcDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        name: req_str(&ctx, &obj, "name")?,
        race: opt_u32(&ctx, &obj, "race")?,
        female: opt_bool(&ctx, &obj, "female")?.unwrap_or(false),
        level: opt_u16_js(&ctx, &obj, "level")?.unwrap_or(1),
        health: opt_f32(&ctx, &obj, "health")?,
        factions,
        inventory,
    };
    let res = content::define_npc(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_define_world_object<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let kind = match opt_str(&ctx, &obj, "kind")?.as_deref().unwrap_or("static") {
        "static" => WorldObjectKind::Static,
        "activator" => WorldObjectKind::Activator,
        "container" => WorldObjectKind::Container,
        "light" => WorldObjectKind::Light,
        other => {
            return Err(Exception::throw_range(
                &ctx,
                &format!("unknown world object kind {other:?}"),
            ))
        }
    };
    let spec = WorldObjectDef {
        key: req_str(&ctx, &obj, "key")?,
        clone_from: opt_u32(&ctx, &obj, "cloneFrom")?.or(opt_u32(&ctx, &obj, "clone_from")?),
        kind,
        name: req_str(&ctx, &obj, "name")?,
        model: opt_str(&ctx, &obj, "model")?,
        light_radius: opt_f32(&ctx, &obj, "lightRadius")?
            .or(opt_f32(&ctx, &obj, "light_radius")?),
        light_color: opt_u32(&ctx, &obj, "lightColor")?
            .or(opt_u32(&ctx, &obj, "light_color")?),
    };
    let res = content::define_world_object(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_runtime_form_js(ctx, res)
}

fn js_spawn_world_ref<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Object<'js>> {
    let pos_v: Value<'js> = obj.get("position")?;
    let rot_v: Value<'js> = obj.get("rotation")?;
    let spec = SpawnRefSpec {
        base: opt_u32(&ctx, &obj, "base")?
            .ok_or_else(|| Exception::throw_type(&ctx, "spawnWorldRef requires base"))?,
        cell: opt_u32(&ctx, &obj, "cell")?,
        position: parse_vec3(&ctx, &pos_v, "position")?,
        rotation: if rot_v.is_undefined() || rot_v.is_null() {
            Vec3 { x: 0.0, y: 0.0, z: 0.0 }
        } else {
            parse_vec3(&ctx, &rot_v, "rotation")?
        },
        scale: opt_f32(&ctx, &obj, "scale")?.unwrap_or(1.0),
    };
    let res = content::spawn_world_ref(spec).map_err(|e| host_err(&ctx, e))?;
    wrap_spawned_ref_js(ctx, res)
}

fn js_inject_leveled_item<'js>(
    ctx: Ctx<'js>,
    list_id: u32,
    item: u32,
    level: u16,
    count: u16,
) -> Result<Class<'js, JsOwnedHandle>> {
    let h = content::inject_leveled_item(list_id, item, level, count)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_inject_leveled_actor<'js>(
    ctx: Ctx<'js>,
    list_id: u32,
    actor_base: u32,
    level: u16,
    count: u16,
) -> Result<Class<'js, JsOwnedHandle>> {
    let h = content::inject_leveled_actor(list_id, actor_base, level, count)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_content<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("defineWeapon", Function::new(ctx.clone(), js_define_weapon)?)?;
    lib.set("defineAmmo", Function::new(ctx.clone(), js_define_ammo)?)?;
    lib.set("defineArmor", Function::new(ctx.clone(), js_define_armor)?)?;
    lib.set("defineConsumable", Function::new(ctx.clone(), js_define_consumable)?)?;
    lib.set("defineMisc", Function::new(ctx.clone(), js_define_misc)?)?;
    lib.set("definePerk", Function::new(ctx.clone(), js_define_perk)?)?;
    lib.set("defineFaction", Function::new(ctx.clone(), js_define_faction)?)?;
    lib.set("defineNpc", Function::new(ctx.clone(), js_define_npc)?)?;
    lib.set("defineWorldObject", Function::new(ctx.clone(), js_define_world_object)?)?;
    lib.set(
        "resolveRuntimeForm",
        Function::new(ctx.clone(), |key: String| {
            content::resolve_runtime_form(&key).map(|id| id as f64)
        })?,
    )?;
    lib.set("spawnWorldRef", Function::new(ctx.clone(), js_spawn_world_ref)?)?;
    lib.set("injectLeveledItem", Function::new(ctx.clone(), js_inject_leveled_item)?)?;
    lib.set("injectLeveledActor", Function::new(ctx.clone(), js_inject_leveled_actor)?)?;
    lib.set(
        "patchFormLayer",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, form: u32, spec_obj: Object<'_>, patch_obj: Object<'_>| -> Result<()> {
                let spec = parse_layer_spec(&ctx, &spec_obj)?;
                let patch = FormLayerPatch {
                    name: opt_str(&ctx, &patch_obj, "name")?,
                    damage: opt_f32(&ctx, &patch_obj, "damage")?,
                    fire_rate: opt_f32(&ctx, &patch_obj, "fireRate")?
                        .or(opt_f32(&ctx, &patch_obj, "fire_rate")?),
                    spread: opt_f32(&ctx, &patch_obj, "spread")?,
                    dt: opt_f32(&ctx, &patch_obj, "dt")?,
                    dr: opt_f32(&ctx, &patch_obj, "dr")?,
                    value: opt_u32(&ctx, &patch_obj, "value")?,
                    weight: opt_f32(&ctx, &patch_obj, "weight")?,
                    npc_health: opt_f32(&ctx, &patch_obj, "npcHealth")?
                        .or(opt_f32(&ctx, &patch_obj, "npc_health")?),
                    npc_level: opt_u16_js(&ctx, &patch_obj, "npcLevel")?
                        .or(opt_u16_js(&ctx, &patch_obj, "npc_level")?),
                    npc_outfit: opt_u32(&ctx, &patch_obj, "npcOutfit")?
                        .or(opt_u32(&ctx, &patch_obj, "npc_outfit")?),
                    model: opt_str(&ctx, &patch_obj, "model")?,
                };
                content::patch_form_layer(form, &spec, &patch).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearFormLayer",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, name: String| -> Result<bool> {
            content::clear_form_layer(&name).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("content", lib)?;
    Ok(())
}

fn js_order_follow<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    target: u32,
    distance: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let h = ai_patrols::order_follow(actor, target, distance).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_order_patrol<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    arr: Array<'js>,
    loop_route: bool,
    speed: Option<String>,
    wait_secs: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let mut waypoints = Vec::new();
    for v in arr.iter::<Value<'js>>() {
        waypoints.push(parse_vec3(&ctx, &v?, "waypoint")?);
    }
    let spd = parse_move_speed_js(&ctx, speed)?;
    let h = ai_patrols::order_patrol(actor, &waypoints, loop_route, spd, wait_secs)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_order_guard<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    pos: Value<'js>,
    radius: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let p = parse_vec3(&ctx, &pos, "pos")?;
    let h = ai_patrols::order_guard(actor, p, radius).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_order_move_to<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    pos: Value<'js>,
    speed: Option<String>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let p = parse_vec3(&ctx, &pos, "pos")?;
    let spd = parse_move_speed_js(&ctx, speed)?;
    let h = ai_patrols::order_move_to(actor, p, spd).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_order_sandbox<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    pos: Value<'js>,
    radius: f32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let p = parse_vec3(&ctx, &pos, "pos")?;
    let h = ai_patrols::order_sandbox(actor, p, radius).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_order_attack<'js>(
    ctx: Ctx<'js>,
    actor: u32,
    target: u32,
) -> Result<Class<'js, JsOwnedHandle>> {
    let h = ai_patrols::order_attack(actor, target).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_register_encounter_spawner<'js>(
    ctx: Ctx<'js>,
    obj: Object<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let arr: Array<'js> = obj.get("actorBases").or_else(|_| obj.get("actor_bases"))?;
    let mut actor_bases = Vec::new();
    for v in arr.iter::<u32>() {
        actor_bases.push(v?);
    }
    let center_v: Value<'js> = obj.get("center")?;
    let spec = EncounterSpawnerSpec {
        name: req_str(&ctx, &obj, "name")?,
        center: parse_vec3(&ctx, &center_v, "center")?,
        radius: req_f32(&ctx, &obj, "radius")?,
        actor_bases,
        max_alive: opt_u16_js(&ctx, &obj, "maxAlive")?
            .or(opt_u16_js(&ctx, &obj, "max_alive")?)
            .unwrap_or(1),
        respawn_secs: opt_f32(&ctx, &obj, "respawnSecs")?
            .or(opt_f32(&ctx, &obj, "respawn_secs")?)
            .unwrap_or(60.0),
    };
    let h = ai_patrols::register_encounter_spawner(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_ai_patrols<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("orderFollow", Function::new(ctx.clone(), js_order_follow)?)?;
    lib.set("orderPatrol", Function::new(ctx.clone(), js_order_patrol)?)?;
    lib.set("orderGuard", Function::new(ctx.clone(), js_order_guard)?)?;
    lib.set("orderMoveTo", Function::new(ctx.clone(), js_order_move_to)?)?;
    lib.set("orderSandbox", Function::new(ctx.clone(), js_order_sandbox)?)?;
    lib.set("orderAttack", Function::new(ctx.clone(), js_order_attack)?)?;
    lib.set(
        "clearOrders",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, actor: u32| -> Result<bool> {
            ai_patrols::clear_orders(actor).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "setCompanion",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, actor: u32, enabled: bool| -> Result<()> {
            ai_patrols::set_companion(actor, enabled).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "setAggression",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, spec_obj: Object<'_>, actor: u32, value: u8| -> Result<()> {
            let spec = parse_layer_spec(&ctx, &spec_obj)?;
            ai_patrols::set_aggression(&spec, actor, value).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "setConfidence",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, spec_obj: Object<'_>, actor: u32, value: u8| -> Result<()> {
            let spec = parse_layer_spec(&ctx, &spec_obj)?;
            ai_patrols::set_confidence(&spec, actor, value).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "registerEncounterSpawner",
        Function::new(ctx.clone(), js_register_encounter_spawner)?,
    )?;
    nv.set("aiPatrols", lib.clone())?;
    nv.set("ai", lib)?;
    Ok(())
}

fn js_register_dialogue_root<'js>(
    ctx: Ctx<'js>,
    target_obj: Object<'js>,
    node_id: String,
    greeting: String,
    choices_arr: Array<'js>,
) -> Result<Class<'js, JsOwnedHandle>> {
    let target = if let Some(r) = opt_u32(&ctx, &target_obj, "actorRef")?
        .or(opt_u32(&ctx, &target_obj, "actor_ref")?)
    {
        DialogueTarget::ActorRef(r)
    } else if let Some(b) = opt_u32(&ctx, &target_obj, "actorBase")?
        .or(opt_u32(&ctx, &target_obj, "actor_base")?)
    {
        DialogueTarget::ActorBase(b)
    } else {
        return Err(Exception::throw_type(
            &ctx,
            "dialogue target requires actorRef or actorBase",
        ));
    };
    let choices = parse_dialogue_choices_js(&ctx, &choices_arr)?;
    let h = dialogue_audio::register_dialogue_root(target, &node_id, &greeting, &choices)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_register_activator_prompt<'js>(
    ctx: Ctx<'js>,
    target_obj: Object<'js>,
    prompt_text: String,
    verb: String,
) -> Result<Class<'js, JsOwnedHandle>> {
    let target = if let Some(r) = opt_u32(&ctx, &target_obj, "worldRef")?
        .or(opt_u32(&ctx, &target_obj, "world_ref")?)
    {
        ActivatorTarget::WorldRef(r)
    } else if let Some(b) = opt_u32(&ctx, &target_obj, "baseForm")?
        .or(opt_u32(&ctx, &target_obj, "base_form")?)
    {
        ActivatorTarget::BaseForm(b)
    } else {
        return Err(Exception::throw_type(
            &ctx,
            "activator target requires worldRef or baseForm",
        ));
    };
    let h = dialogue_audio::register_activator_prompt(target, &prompt_text, &verb)
        .map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_dialogue_audio<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set(
        "registerDialogueRoot",
        Function::new(ctx.clone(), js_register_dialogue_root)?,
    )?;
    lib.set(
        "openDialogue",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, npc: u32, node_id: String| -> Result<()> {
            dialogue_audio::open_dialogue(npc, &node_id).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set(
        "registerActivatorPrompt",
        Function::new(ctx.clone(), js_register_activator_prompt)?,
    )?;
    lib.set(
        "sayLine",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, actor: u32, text: String, audio_asset: Opt<Option<String>>, duration_secs: Opt<f32>| -> Result<()> {
                let audio = audio_asset.0.flatten();
                let dur = duration_secs.0.unwrap_or(3.0);
                dialogue_audio::say_line(actor, &text, audio.as_deref(), dur)
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("dialogueAudio", lib.clone())?;
    nv.set("dialogue", lib)?;
    Ok(())
}

pub fn invoke_dialogue_choice<'js>(
    ctx: &Ctx<'js>,
    event: DialogueChoiceEvent,
) -> Result<DialogueResponse> {
    let close = DialogueResponse {
        next_node_id: String::new(),
        text: String::new(),
        choices: Vec::new(),
        close: true,
        audio_asset: None,
        duration_secs: 0.0,
    };
    let cb: Value<'js> = ctx.globals().get("onDialogueChoice")?;
    let Some(func) = cb.as_function() else {
        return Ok(close);
    };
    let ev = Object::new(ctx.clone())?;
    ev.set("npc", event.npc as f64)?;
    ev.set("nodeId", event.node_id)?;
    ev.set("choiceId", event.choice_id)?;
    ev.set("checkPassed", event.check_passed)?;
    let res: Value<'js> = func.call((ev,))?;
    let Some(obj) = res.as_object() else {
        return Ok(close);
    };
    let choices = match obj.get::<_, Value<'js>>("choices")? {
        v if v.is_array() => {
            let arr = v.into_array().expect("checked array");
            parse_dialogue_choices_js(ctx, &arr)?
        }
        _ => Vec::new(),
    };
    Ok(DialogueResponse {
        next_node_id: opt_str(ctx, obj, "nextNodeId")?
            .or(opt_str(ctx, obj, "next_node_id")?)
            .unwrap_or_default(),
        text: opt_str(ctx, obj, "text")?.unwrap_or_default(),
        choices,
        close: opt_bool(ctx, obj, "close")?.unwrap_or(false),
        audio_asset: opt_str(ctx, obj, "audioAsset")?.or(opt_str(ctx, obj, "audio_asset")?),
        duration_secs: opt_f32(ctx, obj, "durationSecs")?
            .or(opt_f32(ctx, obj, "duration_secs")?)
            .unwrap_or(0.0),
    })
}

// ============================================================================
// Phase 2C.1: `questsWorld`, `rpgEconomy`, and `statusEffects`
// ============================================================================

fn js_err(ctx: &Ctx<'_>, msg: &str) -> rquickjs::Error {
    Exception::throw_type(ctx, msg)
}

fn js_register_quest<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = quests_world::QuestSpec {
        quest_key: opt_str(&ctx, &obj, "questKey")?
            .or(opt_str(&ctx, &obj, "quest_key")?)
            .ok_or_else(|| js_err(&ctx, "questKey is required"))?,
        title: req_str(&ctx, &obj, "title")?,
        description: opt_str(&ctx, &obj, "description")?.unwrap_or_default(),
        priority: u8::try_from(opt_u32(&ctx, &obj, "priority")?.unwrap_or(50))
            .map_err(|_| js_err(&ctx, "priority must be in 0..=255"))?,
        active: opt_bool(&ctx, &obj, "active")?.unwrap_or(false),
    };
    let h = quests_world::register_quest(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_set_quest_objective<'js>(
    ctx: Ctx<'js>,
    quest_key: String,
    obj_id: u32,
    text: String,
    target_val: Value<'js>,
    state_str: String,
) -> Result<()> {
    let target = if target_val.is_null() || target_val.is_undefined() {
        quests_world::ObjectiveTarget::None
    } else if let Some(n) = target_val.as_number() {
        if !n.is_finite() || n < 0.0 || n > u32::MAX as f64 || n.fract() != 0.0 {
            return Err(js_err(&ctx, "ref target must be a finite integer in 0..=4294967295"));
        }
        quests_world::ObjectiveTarget::RefTarget(n as u32)
    } else if let Some(obj) = target_val.as_object() {
        if let Some(r) = opt_u32(&ctx, obj, "ref")? {
            quests_world::ObjectiveTarget::RefTarget(r)
        } else {
            let ws = req_u32(&ctx, obj, "worldspace")?;
            let pos = parse_vec3(&ctx, &obj.get::<_, Value<'js>>("position")?, "position")?;
            quests_world::ObjectiveTarget::WorldPos((ws, pos))
        }
    } else {
        return Err(js_err(&ctx, "target must be null, refId, or {worldspace, position}"));
    };
    let state = match state_str.as_str() {
        "active" => quests_world::ObjectiveState::Active,
        "completed" => quests_world::ObjectiveState::Completed,
        "failed" => quests_world::ObjectiveState::Failed,
        other => return Err(js_err(&ctx, &format!("unknown objective state {other:?}"))),
    };
    quests_world::set_quest_objective(&quest_key, obj_id, &text, target, state)
        .map_err(|e| host_err(&ctx, e))
}

fn js_register_map_marker<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = quests_world::MapMarkerSpec {
        marker_key: opt_str(&ctx, &obj, "markerKey")?
            .or(opt_str(&ctx, &obj, "marker_key")?)
            .ok_or_else(|| js_err(&ctx, "markerKey is required"))?,
        worldspace: req_u32(&ctx, &obj, "worldspace")?,
        position: parse_vec3(&ctx, &obj.get::<_, Value<'js>>("position")?, "position")?,
        name: req_str(&ctx, &obj, "name")?,
        icon_kind: u8::try_from(
            opt_u32(&ctx, &obj, "iconKind")?
                .or(opt_u32(&ctx, &obj, "icon_kind")?)
                .unwrap_or(4),
        )
        .map_err(|_| js_err(&ctx, "iconKind must be in 0..=255"))?,
        discovered: opt_bool(&ctx, &obj, "discovered")?.unwrap_or(false),
        fast_travel_enabled: opt_bool(&ctx, &obj, "fastTravelEnabled")?
            .or(opt_bool(&ctx, &obj, "fast_travel_enabled")?)
            .unwrap_or(true),
    };
    let h = quests_world::register_map_marker(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_quests_world<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("registerQuest", Function::new(ctx.clone(), js_register_quest)?)?;
    lib.set(
        "setQuestStage",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, quest_key: String, stage: u32, log_entry: Opt<Option<String>>| -> Result<()> {
                let st = u16::try_from(stage).map_err(|_| js_err(&ctx, "stage out of u16 range"))?;
                let log = log_entry.0.flatten();
                quests_world::set_quest_stage(&quest_key, st, log.as_deref())
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setQuestObjective",
        Function::new(ctx.clone(), js_set_quest_objective)?,
    )?;
    lib.set(
        "registerMapMarker",
        Function::new(ctx.clone(), js_register_map_marker)?,
    )?;
    nv.set("questsWorld", lib)?;
    Ok(())
}

fn js_define_recipe<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let station = match opt_str(&ctx, &obj, "station")?.as_deref().unwrap_or("workbench") {
        "workbench" => rpg_economy::CraftingStation::Workbench,
        "campfire" => rpg_economy::CraftingStation::Campfire,
        "reloading-bench" | "reloading_bench" => rpg_economy::CraftingStation::ReloadingBench,
        other => return Err(js_err(&ctx, &format!("unknown crafting station {other:?}"))),
    };
    let mut ingredients = Vec::new();
    let ing_val: Value<'js> = obj.get("ingredients")?;
    if let Some(arr) = ing_val.into_array() {
        for i in 0..arr.len() {
            let row: Object<'js> = arr.get(i)?;
            ingredients.push(rpg_economy::RecipeItem {
                item: req_u32(&ctx, &row, "item")?,
                count: opt_u32(&ctx, &row, "count")?.unwrap_or(1),
            });
        }
    }
    let out_obj: Object<'js> = obj.get("output")?;
    let output = rpg_economy::RecipeItem {
        item: req_u32(&ctx, &out_obj, "item")?,
        count: opt_u32(&ctx, &out_obj, "count")?.unwrap_or(1),
    };
    let req_skill_val: Value<'js> = {
        let v: Value<'js> = obj.get("requiredSkill")?;
        if v.is_undefined() || v.is_null() {
            obj.get("required_skill")?
        } else {
            v
        }
    };
    let required_skill = if let Some(so) = req_skill_val.as_object() {
        let av = u16::try_from(req_u32(&ctx, so, "av")?)
            .map_err(|_| js_err(&ctx, "requiredSkill.av out of u16 range"))?;
        Some((av, req_u32(&ctx, so, "level")?))
    } else {
        None
    };
    let spec = rpg_economy::RecipeSpec {
        recipe_key: opt_str(&ctx, &obj, "recipeKey")?
            .or(opt_str(&ctx, &obj, "recipe_key")?)
            .ok_or_else(|| js_err(&ctx, "recipeKey is required"))?,
        name: req_str(&ctx, &obj, "name")?,
        station,
        ingredients,
        output,
        required_skill,
        required_perk: opt_u32(&ctx, &obj, "requiredPerk")?
            .or(opt_u32(&ctx, &obj, "required_perk")?),
    };
    let h = rpg_economy::define_recipe(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_register_vendor<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let mut stock = Vec::new();
    let st_val: Value<'js> = obj.get("stock")?;
    if let Some(arr) = st_val.into_array() {
        for i in 0..arr.len() {
            let row: Object<'js> = arr.get(i)?;
            stock.push(rpg_economy::VendorItem {
                item: req_u32(&ctx, &row, "item")?,
                count: opt_u32(&ctx, &row, "count")?.unwrap_or(1),
            });
        }
    }
    let spec = rpg_economy::VendorSpec {
        npc: req_u32(&ctx, &obj, "npc")?,
        stock,
        caps: opt_u32(&ctx, &obj, "caps")?.unwrap_or(500),
        restock_hours: opt_f32(&ctx, &obj, "restockHours")?
            .or(opt_f32(&ctx, &obj, "restock_hours")?)
            .unwrap_or(72.0),
    };
    let h = rpg_economy::register_vendor(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_define_note<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let spec = rpg_economy::NoteSpec {
        note_key: opt_str(&ctx, &obj, "noteKey")?
            .or(opt_str(&ctx, &obj, "note_key")?)
            .ok_or_else(|| js_err(&ctx, "noteKey is required"))?,
        title: req_str(&ctx, &obj, "title")?,
        text: opt_str(&ctx, &obj, "text")?.unwrap_or_default(),
        audio_asset: opt_str(&ctx, &obj, "audioAsset")?.or(opt_str(&ctx, &obj, "audio_asset")?),
    };
    let h = rpg_economy::define_note(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn js_open_terminal<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let mut entries = Vec::new();
    let e_val: Value<'js> = obj.get("entries")?;
    if let Some(arr) = e_val.into_array() {
        for i in 0..arr.len() {
            let row: Object<'js> = arr.get(i)?;
            entries.push(rpg_economy::TerminalEntry {
                id: req_str(&ctx, &row, "id")?,
                label: req_str(&ctx, &row, "label")?,
                locked_label: opt_str(&ctx, &row, "lockedLabel")?
                    .or(opt_str(&ctx, &row, "locked_label")?),
                enabled: opt_bool(&ctx, &row, "enabled")?.unwrap_or(true),
            });
        }
    }
    let spec = rpg_economy::TerminalSpec {
        page_id: opt_str(&ctx, &obj, "pageId")?
            .or(opt_str(&ctx, &obj, "page_id")?)
            .ok_or_else(|| js_err(&ctx, "pageId is required"))?,
        title: req_str(&ctx, &obj, "title")?,
        header: opt_str(&ctx, &obj, "header")?.unwrap_or_default(),
        body: opt_str(&ctx, &obj, "body")?.unwrap_or_default(),
        entries,
    };
    let h = rpg_economy::open_terminal(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_rpg_economy<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("defineRecipe", Function::new(ctx.clone(), js_define_recipe)?)?;
    lib.set("registerVendor", Function::new(ctx.clone(), js_register_vendor)?)?;
    lib.set(
        "openBarter",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, npc: u32| -> Result<()> {
            rpg_economy::open_barter(npc).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    lib.set("defineNote", Function::new(ctx.clone(), js_define_note)?)?;
    lib.set("openTerminal", Function::new(ctx.clone(), js_open_terminal)?)?;
    lib.set(
        "closeTerminal",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, handle: Value<'_>| -> Result<()> {
            let h = extract_handle(&ctx, handle)?;
            rpg_economy::close_terminal(h).map_err(|e| host_err(&ctx, e))
        })?,
    )?;
    nv.set("rpgEconomy", lib)?;
    Ok(())
}

fn js_define_effect<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<Class<'js, JsOwnedHandle>> {
    let category = match opt_str(&ctx, &obj, "category")?.as_deref().unwrap_or("buff") {
        "buff" => status_effects::EffectCategory::Buff,
        "debuff" => status_effects::EffectCategory::Debuff,
        "chem" => status_effects::EffectCategory::Chem,
        "disease" => status_effects::EffectCategory::Disease,
        other => return Err(js_err(&ctx, &format!("unknown effect category {other:?}"))),
    };
    let mut modifiers = Vec::new();
    let m_val: Value<'js> = obj.get("modifiers")?;
    if let Some(arr) = m_val.into_array() {
        for i in 0..arr.len() {
            let row: Object<'js> = arr.get(i)?;
            let av = u16::try_from(req_u32(&ctx, &row, "av")?)
                .map_err(|_| js_err(&ctx, "modifier.av out of u16 range"))?;
            let delta = opt_f32(&ctx, &row, "delta")?.unwrap_or(0.0);
            modifiers.push(status_effects::EffectAvMod { av, delta });
        }
    }
    let spec = status_effects::StatusEffectSpec {
        effect_key: opt_str(&ctx, &obj, "effectKey")?
            .or(opt_str(&ctx, &obj, "effect_key")?)
            .ok_or_else(|| js_err(&ctx, "effectKey is required"))?,
        name: req_str(&ctx, &obj, "name")?,
        category,
        icon: opt_str(&ctx, &obj, "icon")?,
        tint: opt_u32(&ctx, &obj, "tint")?,
        modifiers,
        tick_interval_secs: opt_f32(&ctx, &obj, "tickIntervalSecs")?
            .or(opt_f32(&ctx, &obj, "tick_interval_secs")?),
    };
    let h = status_effects::define_effect(&spec).map_err(|e| host_err(&ctx, e))?;
    wrap_handle(ctx, h)
}

fn install_status_effects<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("defineEffect", Function::new(ctx.clone(), js_define_effect)?)?;
    lib.set(
        "applyEffect",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, actor: u32, effect_key: String, duration_secs: f32, magnitude: Opt<f32>| -> Result<()> {
                status_effects::apply_effect(actor, &effect_key, duration_secs, magnitude.0.unwrap_or(1.0))
                    .map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearEffect",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, actor: u32, effect_key: String| -> Result<bool> {
                status_effects::clear_effect(actor, &effect_key).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("statusEffects", lib)?;
    Ok(())
}

fn parse_quat_js(ctx: &Ctx<'_>, v: &Value<'_>, field: &str) -> Result<vehicles::Quat> {
    if v.is_null() || v.is_undefined() {
        return Ok(vehicles::Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 });
    }
    if let Some(arr) = v.as_array() {
        if arr.len() != 4 {
            return Err(js_err(
                ctx,
                &format!("{field} array must have exactly 4 elements"),
            ));
        }
        return Ok(vehicles::Quat {
            x: val_f32(ctx, &arr.get::<Value<'_>>(0)?, "x")?,
            y: val_f32(ctx, &arr.get::<Value<'_>>(1)?, "y")?,
            z: val_f32(ctx, &arr.get::<Value<'_>>(2)?, "z")?,
            w: val_f32(ctx, &arr.get::<Value<'_>>(3)?, "w")?,
        });
    }
    if let Some(obj) = v.as_object() {
        return Ok(vehicles::Quat {
            x: opt_f32(ctx, obj, "x")?.unwrap_or(0.0),
            y: opt_f32(ctx, obj, "y")?.unwrap_or(0.0),
            z: opt_f32(ctx, obj, "z")?.unwrap_or(0.0),
            w: opt_f32(ctx, obj, "w")?.unwrap_or(1.0),
        });
    }
    Err(js_err(ctx, &format!("{field} must be a quaternion object or array")))
}

fn quat_to_js<'js>(ctx: &Ctx<'js>, q: vehicles::Quat) -> Result<Object<'js>> {
    let o = Object::new(ctx.clone())?;
    o.set("x", q.x)?;
    o.set("y", q.y)?;
    o.set("z", q.z)?;
    o.set("w", q.w)?;
    Ok(o)
}

fn js_define_vehicle<'js>(ctx: Ctx<'js>, obj: Object<'js>) -> Result<()> {
    let dk_str = opt_str(&ctx, &obj, "driveKind")?
        .or(opt_str(&ctx, &obj, "drive_kind")?)
        .unwrap_or_else(|| "wheeled".into());
    let drive_kind = match dk_str.as_str() {
        "wheeled" => vehicles::DriveKind::Wheeled,
        "bike" => vehicles::DriveKind::Bike,
        "hover-boat" | "hover_boat" => vehicles::DriveKind::HoverBoat,
        "vtol-aircraft" | "vtol_aircraft" => vehicles::DriveKind::VtolAircraft,
        other => return Err(js_err(&ctx, &format!("unknown driveKind {other:?}"))),
    };
    let mut wheels = Vec::new();
    if let Ok(wv) = obj.get::<_, Value<'js>>("wheels") {
        if let Some(arr) = wv.as_array() {
            for item in arr.iter::<Object<'js>>() {
                let w = item?;
                wheels.push(vehicles::WheelSpec {
                    mount: parse_vec3(&ctx, &w.get::<_, Value<'js>>("mount")?, "wheel.mount")?,
                    radius: opt_f32(&ctx, &w, "radius")?.unwrap_or(20.0),
                    travel: opt_f32(&ctx, &w, "travel")?.unwrap_or(20.0),
                    stiffness: opt_f32(&ctx, &w, "stiffness")?.unwrap_or(20_000.0),
                    damping: opt_f32(&ctx, &w, "damping")?.unwrap_or(3_000.0),
                    steerable: opt_bool(&ctx, &w, "steerable")?.unwrap_or(false),
                    driven: opt_bool(&ctx, &w, "driven")?.unwrap_or(false),
                    max_steer_rad: opt_f32(&ctx, &w, "maxSteerRad")?
                        .or(opt_f32(&ctx, &w, "max_steer_rad")?)
                        .unwrap_or(0.55),
                    grip: opt_f32(&ctx, &w, "grip")?.unwrap_or(1.5),
                });
            }
        }
    }
    let mut seats = Vec::new();
    if let Ok(sv) = obj.get::<_, Value<'js>>("seats") {
        if let Some(arr) = sv.as_array() {
            for item in arr.iter::<Object<'js>>() {
                let s = item?;
                let role = match opt_str(&ctx, &s, "role")?.as_deref().unwrap_or("driver") {
                    "driver" => vehicles::SeatRole::Driver,
                    "passenger" => vehicles::SeatRole::Passenger,
                    "gunner" => vehicles::SeatRole::Gunner,
                    other => return Err(js_err(&ctx, &format!("unknown seat role {other:?}"))),
                };
                let lp_val = s.get::<_, Value<'js>>("localPos")
                    .ok()
                    .filter(|v| !v.is_undefined())
                    .unwrap_or_else(|| s.get::<_, Value<'js>>("local_pos").unwrap_or_else(|_| Value::new_undefined(ctx.clone())));
                let eo_val = s.get::<_, Value<'js>>("exitOffset")
                    .ok()
                    .filter(|v| !v.is_undefined())
                    .unwrap_or_else(|| s.get::<_, Value<'js>>("exit_offset").unwrap_or_else(|_| Value::new_undefined(ctx.clone())));
                seats.push(vehicles::SeatSpec {
                    role,
                    local_pos: parse_vec3(&ctx, &lp_val, "seat.localPos")?,
                    exit_offset: parse_vec3(&ctx, &eo_val, "seat.exitOffset")?,
                });
            }
        }
    }
    let tuning = match obj.get::<_, Value<'js>>("tuning").ok().and_then(|v| v.into_object()) {
        Some(tt) => Some(vehicles::VehicleTuning {
            engine_force: opt_f32(&ctx, &tt, "engineForce")?.or(opt_f32(&ctx, &tt, "engine_force")?).unwrap_or(14_000.0),
            brake_force: opt_f32(&ctx, &tt, "brakeForce")?.or(opt_f32(&ctx, &tt, "brake_force")?).unwrap_or(22_000.0),
            max_speed_units: opt_f32(&ctx, &tt, "maxSpeedUnits")?.or(opt_f32(&ctx, &tt, "max_speed_units")?).unwrap_or(1400.0),
            anti_roll: opt_f32(&ctx, &tt, "antiRoll")?.or(opt_f32(&ctx, &tt, "anti_roll")?).unwrap_or(4_000.0),
            bike_lean_max_rad: opt_f32(&ctx, &tt, "bikeLeanMaxRad")?.or(opt_f32(&ctx, &tt, "bike_lean_max_rad")?).unwrap_or(0.45),
            hover_height: opt_f32(&ctx, &tt, "hoverHeight")?.or(opt_f32(&ctx, &tt, "hover_height")?).unwrap_or(28.0),
            buoyancy_strength: opt_f32(&ctx, &tt, "buoyancyStrength")?.or(opt_f32(&ctx, &tt, "buoyancy_strength")?).unwrap_or(1.8),
            vtol_lift_force: opt_f32(&ctx, &tt, "vtolLiftForce")?.or(opt_f32(&ctx, &tt, "vtol_lift_force")?).unwrap_or(22_000.0),
            vtol_torque: opt_f32(&ctx, &tt, "vtolTorque")?.or(opt_f32(&ctx, &tt, "vtol_torque")?).unwrap_or(5_000.0),
            linear_drag: opt_f32(&ctx, &tt, "linearDrag")?.or(opt_f32(&ctx, &tt, "linear_drag")?).unwrap_or(0.18),
            angular_drag: opt_f32(&ctx, &tt, "angularDrag")?.or(opt_f32(&ctx, &tt, "angular_drag")?).unwrap_or(1.6),
        }),
        None => None,
    };
    let he_val = obj.get::<_, Value<'js>>("halfExtents")
        .ok()
        .filter(|v| !v.is_undefined())
        .unwrap_or_else(|| obj.get::<_, Value<'js>>("half_extents").unwrap_or_else(|_| Value::new_undefined(ctx.clone())));
    let com_val = obj.get::<_, Value<'js>>("comOffset")
        .ok()
        .filter(|v| !v.is_undefined())
        .unwrap_or_else(|| obj.get::<_, Value<'js>>("com_offset").unwrap_or_else(|_| Value::new_undefined(ctx.clone())));
    let com_offset = if com_val.is_null() || com_val.is_undefined() {
        Vec3 { x: 0.0, y: 0.0, z: 0.0 }
    } else {
        parse_vec3(&ctx, &com_val, "comOffset")?
    };
    let spec = vehicles::VehicleSpec {
        vehicle_key: opt_str(&ctx, &obj, "vehicleKey")?
            .or(opt_str(&ctx, &obj, "vehicle_key")?)
            .ok_or_else(|| js_err(&ctx, "vehicleKey is required"))?,
        name: req_str(&ctx, &obj, "name")?,
        asset: req_str(&ctx, &obj, "asset")?,
        drive_kind,
        mass: opt_f32(&ctx, &obj, "mass")?.unwrap_or(900.0),
        half_extents: parse_vec3(&ctx, &he_val, "halfExtents")?,
        com_offset,
        wheels,
        seats,
        trunk_capacity: opt_f32(&ctx, &obj, "trunkCapacity")?.or(opt_f32(&ctx, &obj, "trunk_capacity")?),
        tuning,
    };
    vehicles::define_vehicle(&spec).map_err(|e| host_err(&ctx, e))
}

fn install_vehicles<'js>(ctx: &Ctx<'js>, nv: &Object<'js>) -> Result<()> {
    let lib = Object::new(ctx.clone())?;
    lib.set("defineVehicle", Function::new(ctx.clone(), js_define_vehicle)?)?;
    lib.set(
        "spawnVehicle",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, key: String, pos: Value<'js>, rot: Opt<Value<'js>>| -> Result<Class<'js, JsOwnedHandle>> {
                let p = parse_vec3(&ctx, &pos, "pos")?;
                let r = match rot.0 {
                    Some(rv) => parse_quat_js(&ctx, &rv, "rot")?,
                    None => vehicles::Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
                };
                let h = vehicles::spawn_vehicle(&key, p, r).map_err(|e| host_err(&ctx, e))?;
                wrap_handle(ctx, h)
            },
        )?,
    )?;
    lib.set(
        "setControls",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, obj: Object<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let c = vehicles::VehicleControls {
                    throttle: opt_f32(&ctx, &obj, "throttle")?.unwrap_or(0.0),
                    steer: opt_f32(&ctx, &obj, "steer")?.unwrap_or(0.0),
                    brake: opt_f32(&ctx, &obj, "brake")?.unwrap_or(0.0),
                    handbrake: opt_bool(&ctx, &obj, "handbrake")?.unwrap_or(false),
                    pitch: opt_f32(&ctx, &obj, "pitch")?.unwrap_or(0.0),
                    roll: opt_f32(&ctx, &obj, "roll")?.unwrap_or(0.0),
                    lift: opt_f32(&ctx, &obj, "lift")?.unwrap_or(0.0),
                };
                vehicles::set_controls(h, c).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "applyForce",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, force: Value<'js>, lp: Opt<Value<'js>>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let f = parse_vec3(&ctx, &force, "force")?;
                let p = match lp.0 {
                    Some(v) if !v.is_null() && !v.is_undefined() => parse_vec3(&ctx, &v, "localPoint")?,
                    _ => Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                };
                vehicles::apply_force(h, f, p).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "applyTorque",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, torque: Value<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let t = parse_vec3(&ctx, &torque, "torque")?;
                vehicles::apply_torque(h, t).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setPartTransform",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             hval: Value<'js>,
             part: String,
             pos: Opt<Value<'js>>,
             rot: Opt<Value<'js>>,
             scale: Opt<Value<'js>>|
             -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let p = match pos.0 {
                    Some(v) if !v.is_null() && !v.is_undefined() => parse_vec3(&ctx, &v, "localPos")?,
                    _ => Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                };
                let r = match rot.0 {
                    Some(v) => parse_quat_js(&ctx, &v, "localRot")?,
                    None => vehicles::Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
                };
                let s = match scale.0 {
                    Some(v) if !v.is_null() && !v.is_undefined() => parse_vec3(&ctx, &v, "localScale")?,
                    _ => Vec3 { x: 1.0, y: 1.0, z: 1.0 },
                };
                vehicles::set_part_transform(h, &part, p, r, s).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "mountActor",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, seat_index: u32, actor: u32| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                vehicles::mount_actor(h, seat_index, actor).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "dismountActor",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, actor: u32| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                vehicles::dismount_actor(h, actor).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "openVehicleTrunk",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                vehicles::open_vehicle_trunk(h).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "getVehicleState",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>| -> Result<Object<'js>> {
                let h = extract_handle(&ctx, hval)?;
                let st = vehicles::get_vehicle_state(h).map_err(|e| host_err(&ctx, e))?;
                let out = Object::new(ctx.clone())?;
                out.set("pos", vec3_obj(&ctx, st.pos)?)?;
                out.set("rot", quat_to_js(&ctx, st.rot)?)?;
                out.set("linearVel", vec3_obj(&ctx, st.linear_vel)?)?;
                out.set("angularVel", vec3_obj(&ctx, st.angular_vel)?)?;
                out.set("speedKmh", st.speed_kmh)?;
                out.set("rpm", st.rpm)?;
                out.set("altitude", st.altitude)?;
                out.set("submerged", st.submerged)?;
                let arr = rquickjs::Array::new(ctx.clone())?;
                for (i, w) in st.wheels.into_iter().enumerate() {
                    let wo = Object::new(ctx.clone())?;
                    wo.set("grounded", w.grounded)?;
                    wo.set("slip", w.slip)?;
                    wo.set("travel", w.travel)?;
                    wo.set("contactPos", vec3_obj(&ctx, w.contact_pos)?)?;
                    wo.set("spinRad", w.spin_rad)?;
                    arr.set(i, wo)?;
                }
                out.set("wheels", arr)?;
                Ok(out)
            },
        )?,
    )?;
    lib.set(
        "aiDriveTo",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, obj: Object<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let mut waypoints = Vec::new();
                let wp_val = obj.get::<_, Value<'js>>("waypoints")?;
                let Some(arr) = wp_val.as_array() else {
                    return Err(js_err(&ctx, "waypoints must be an array of vec3"));
                };
                for item in arr.iter::<Value<'js>>() {
                    waypoints.push(parse_vec3(&ctx, &item?, "waypoint")?);
                }
                let spec = vehicles::AiDriveSpec {
                    waypoints,
                    max_speed: opt_f32_any(&ctx, &obj, "maxSpeed", "max_speed")?.unwrap_or(40.0),
                    loop_route: opt_bool(&ctx, &obj, "loopRoute")?
                        .or(opt_bool(&ctx, &obj, "loop_route")?)
                        .unwrap_or(false),
                    arrival_radius: opt_f32_any(&ctx, &obj, "arrivalRadius", "arrival_radius")?
                        .unwrap_or(96.0),
                    cruise_altitude: opt_f32_any(&ctx, &obj, "cruiseAltitude", "cruise_altitude")?,
                };
                vehicles::ai_drive_to(h, &spec).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "clearAiDrive",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                vehicles::clear_ai_drive(h).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "attachVehicleJoint",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, obj: Object<'js>| -> Result<Class<'js, JsOwnedHandle>> {
                let kind_str = opt_str(&ctx, &obj, "kind")?.unwrap_or_else(|| "hitch".into());
                let kind = match kind_str.as_str() {
                    "hitch" => vehicles::VehicleJointKind::Hitch,
                    "tow-chain" | "tow_chain" | "towChain" => vehicles::VehicleJointKind::TowChain,
                    "winch" => vehicles::VehicleJointKind::Winch,
                    other => return Err(js_err(&ctx, &format!("unknown vehicle joint kind {other:?}"))),
                };
                let va_val = obj
                    .get::<_, Value<'js>>("vehicleA")
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .unwrap_or_else(|| {
                        obj.get::<_, Value<'js>>("vehicle_a")
                            .unwrap_or_else(|_| Value::new_undefined(ctx.clone()))
                    });
                let vehicle_a = extract_handle(&ctx, va_val)?;
                let vb_val = obj
                    .get::<_, Value<'js>>("vehicleB")
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .or_else(|| {
                        obj.get::<_, Value<'js>>("vehicle_b")
                            .ok()
                            .filter(|v| !v.is_undefined() && !v.is_null())
                    });
                let wr_opt =
                    opt_u32(&ctx, &obj, "worldRef")?.or(opt_u32(&ctx, &obj, "world_ref")?);
                if vb_val.is_some() && wr_opt.is_some() {
                    return Err(js_err(
                        &ctx,
                        "attachVehicleJoint cannot specify both vehicleB and worldRef",
                    ));
                }
                let target = if let Some(vb) = vb_val {
                    vehicles::VehicleJointTarget::Vehicle(extract_handle(&ctx, vb)?)
                } else if let Some(wr) = wr_opt {
                    vehicles::VehicleJointTarget::WorldRef(wr)
                } else {
                    return Err(js_err(
                        &ctx,
                        "attachVehicleJoint requires either vehicleB or worldRef",
                    ));
                };
                let aa_val = obj
                    .get::<_, Value<'js>>("anchorA")
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .or_else(|| {
                        obj.get::<_, Value<'js>>("anchor_a")
                            .ok()
                            .filter(|v| !v.is_undefined() && !v.is_null())
                    });
                let anchor_a = match aa_val {
                    Some(v) => parse_vec3(&ctx, &v, "anchorA")?,
                    None => Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                };
                let ab_val = obj
                    .get::<_, Value<'js>>("anchorB")
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .or_else(|| {
                        obj.get::<_, Value<'js>>("anchor_b")
                            .ok()
                            .filter(|v| !v.is_undefined() && !v.is_null())
                    });
                let anchor_b = match ab_val {
                    Some(v) => parse_vec3(&ctx, &v, "anchorB")?,
                    None => Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                };
                let default_rest = if matches!(kind, vehicles::VehicleJointKind::Hitch) {
                    0.0
                } else {
                    128.0
                };
                let default_winch_speed = if matches!(kind, vehicles::VehicleJointKind::Winch) {
                    64.0
                } else {
                    0.0
                };
                let spec = vehicles::VehicleJointSpec {
                    kind,
                    vehicle_a,
                    target,
                    anchor_a,
                    anchor_b,
                    rest_length: opt_f32_any(&ctx, &obj, "restLength", "rest_length")?
                        .unwrap_or(default_rest),
                    break_force: opt_f32_any(&ctx, &obj, "breakForce", "break_force")?
                        .unwrap_or(0.0),
                    winch_speed: opt_f32_any(&ctx, &obj, "winchSpeed", "winch_speed")?
                        .unwrap_or(default_winch_speed),
                };
                let h = vehicles::attach_vehicle_joint(spec).map_err(|e| host_err(&ctx, e))?;
                wrap_handle(ctx, h)
            },
        )?,
    )?;
    lib.set(
        "detachVehicleJoint",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                vehicles::detach_vehicle_joint(h).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    lib.set(
        "setWinchLength",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, hval: Value<'js>, rest_len: Value<'js>| -> Result<()> {
                let h = extract_handle(&ctx, hval)?;
                let len = val_f32(&ctx, &rest_len, "restLength")?;
                vehicles::set_winch_length(h, len).map_err(|e| host_err(&ctx, e))
            },
        )?,
    )?;
    nv.set("vehicles", lib)?;
    Ok(())
}
