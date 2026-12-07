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
    animations, audio_3d, combat_pipeline, events_v02, hud_overlay, input_camera, mod_scope,
    physics_movement, spatial_query, vfx_render, weather_sky, AxisKind, BeamAnchor, BeamSpec,
    BlendMode, CameraLayerPatch, DamageDecision, DamageKind, DecalSpec, EventKindV02, EventV02,
    FalloffMode, HandleKind, HudBarSpec, HudIconSpec, HudRectSpec, HudTextSpec, LayerSpec,
    LightKind, LightSpec, MeshInstanceSpec, MusicLayerSpec, OwnedHandle, ParticleEmitterSpec,
    PostProcessPatch, PreDamageEvent, PrecipitationKind, PrecipitationSpec, ProjectileSpec,
    ProjectileVisual, RadialEntry, RadialMenuSpec, Rgb, Rgba, SoundSource, SwingMode, TextAlign,
    VfxAnchor, WeatherLayerPatch,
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

fn extract_handle(ctx: &Ctx<'_>, value: Value<'_>) -> Result<OwnedHandle> {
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
