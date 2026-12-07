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
    audio_3d, mod_scope, vfx_render, weather_sky, BeamAnchor, BeamSpec, BlendMode, DecalSpec,
    HandleKind, LayerSpec, LightKind, LightSpec, MeshInstanceSpec, MusicLayerSpec, OwnedHandle,
    ParticleEmitterSpec, PostProcessPatch, PrecipitationKind, PrecipitationSpec, Rgb, SoundSource,
    VfxAnchor, WeatherLayerPatch,
};
use rquickjs::{
    class::Trace,
    function::{Opt, Rest},
    Class, Ctx, Exception, Function, JsLifetime, Object, Result, Value,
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
