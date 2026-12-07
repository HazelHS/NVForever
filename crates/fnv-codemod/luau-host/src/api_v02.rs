// SPDX-License-Identifier: MIT OR Apache-2.0
//! Luau API 0.2 modules (`mod_scope`, `weather`, `vfx`, `audio`), installed only
//! when `codemod.api-version() == "0.2"`.
//!
//! Host errors return `nil, { code = "...", message = "..." }` with the WIT
//! error-code spelling. Wrong Luau argument types raise a Luau error.
use mlua::{AnyUserData, Error, Lua, LuaString, MultiValue, Result, Table, UserData, Value};
use nvforever_codemod::types::{Error as HostError, ErrorCode, Quat, Transform, Vec3};
use nvforever_codemod::v02::{
    audio_3d, mod_scope, vfx_render, weather_sky, BeamAnchor, BeamSpec, BlendMode, DecalSpec,
    HandleKind, LayerSpec, LightKind, LightSpec, MeshInstanceSpec, MusicLayerSpec, OwnedHandle,
    ParticleEmitterSpec, PostProcessPatch, PrecipitationKind, PrecipitationSpec, Rgb, SoundSource,
    VfxAnchor, WeatherLayerPatch,
};

/// Opaque handle userdata. Scripts can only pass it back to host APIs.
#[derive(Clone, Copy)]
struct Handle(OwnedHandle);

impl UserData for Handle {}

fn code(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::NotFound => "not-found",
        ErrorCode::WrongType => "wrong-type",
        ErrorCode::NotLoaded => "not-loaded",
        ErrorCode::InvalidArg => "invalid-arg",
        ErrorCode::Denied => "denied",
        ErrorCode::WrongStage => "wrong-stage",
        ErrorCode::Failed => "failed",
    }
}

fn error_table(lua: &Lua, error: HostError) -> Result<Table> {
    let table = lua.create_table()?;
    table.set("code", code(error.code))?;
    table.set("message", error.message)?;
    Ok(table)
}

fn text(value: &LuaString) -> Result<String> {
    let bytes = value.as_bytes();
    let s = std::str::from_utf8(bytes.as_ref()).map_err(Error::external)?;
    Ok(s.to_owned())
}

fn handle(value: &Value) -> Result<OwnedHandle> {
    match value {
        Value::UserData(ud) => ud
            .borrow::<Handle>()
            .map(|h| h.0)
            .map_err(|_| Error::runtime("expected a mod_scope handle")),
        _ => Err(Error::runtime("expected a mod_scope handle")),
    }
}

fn wrap_handle(lua: &Lua, h: OwnedHandle) -> Result<MultiValue> {
    let ud: AnyUserData = lua.create_userdata(Handle(h))?;
    Ok(MultiValue::from_iter([Value::UserData(ud)]))
}

fn multi_err(lua: &Lua, error: HostError) -> Result<MultiValue> {
    Ok(MultiValue::from_iter([
        Value::Nil,
        Value::Table(error_table(lua, error)?),
    ]))
}

fn multi_ok_unit() -> Result<MultiValue> {
    Ok(MultiValue::from_iter([Value::Boolean(true)]))
}

fn num(v: &Value, field: &str) -> Result<f32> {
    match v {
        Value::Number(n) => Ok(*n as f32),
        Value::Integer(n) => Ok(*n as f32),
        _ => Err(Error::runtime(format!("expected number for {field}"))),
    }
}

fn opt_f32(t: &Table, key: &str) -> Result<Option<f32>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        v => Ok(Some(num(&v, key)?)),
    }
}

fn req_f32(t: &Table, key: &str) -> Result<f32> {
    let v = t.get::<Value>(key)?;
    num(&v, key)
}

fn opt_u32(t: &Table, key: &str) -> Result<Option<u32>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Integer(n) if n >= 0 => u32::try_from(n)
            .map(Some)
            .map_err(|_| Error::runtime(format!("{key} out of u32 range"))),
        Value::Number(n) if n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => {
            Ok(Some(n as u32))
        }
        _ => Err(Error::runtime(format!("expected non-negative integer for {key}"))),
    }
}

fn req_u32(t: &Table, key: &str) -> Result<u32> {
    opt_u32(t, key)?.ok_or_else(|| Error::runtime(format!("missing integer {key}")))
}

fn opt_i32(t: &Table, key: &str) -> Result<Option<i32>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Integer(n) => Ok(Some(n)),
        Value::Number(n)
            if n.is_finite()
                && n.fract() == 0.0
                && n >= i32::MIN as f64
                && n <= i32::MAX as f64 =>
        {
            Ok(Some(n as i32))
        }
        _ => Err(Error::runtime(format!("expected integer for {key}"))),
    }
}

fn opt_bool(t: &Table, key: &str) -> Result<Option<bool>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Boolean(b) => Ok(Some(b)),
        _ => Err(Error::runtime(format!("expected boolean for {key}"))),
    }
}

fn opt_str(t: &Table, key: &str) -> Result<Option<String>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::String(s) => Ok(Some(text(&s)?)),
        _ => Err(Error::runtime(format!("expected string for {key}"))),
    }
}

fn req_str(t: &Table, key: &str) -> Result<String> {
    opt_str(t, key)?.ok_or_else(|| Error::runtime(format!("missing string {key}")))
}

fn parse_rgb_value(v: &Value, field: &str) -> Result<Rgb> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected rgb table for {field}")));
    };
    let r = match t.get::<Value>("r")? {
        Value::Nil => num(&t.get::<Value>(1)?, field)?,
        val => num(&val, field)?,
    };
    let g = match t.get::<Value>("g")? {
        Value::Nil => num(&t.get::<Value>(2)?, field)?,
        val => num(&val, field)?,
    };
    let b = match t.get::<Value>("b")? {
        Value::Nil => num(&t.get::<Value>(3)?, field)?,
        val => num(&val, field)?,
    };
    Ok(Rgb { r, g, b })
}

fn opt_rgb(t: &Table, key: &str) -> Result<Option<Rgb>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        v => Ok(Some(parse_rgb_value(&v, key)?)),
    }
}

fn parse_vec3_value(v: &Value, field: &str) -> Result<Vec3> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected vec3 table for {field}")));
    };
    let x = match t.get::<Value>("x")? {
        Value::Nil => num(&t.get::<Value>(1)?, field)?,
        val => num(&val, field)?,
    };
    let y = match t.get::<Value>("y")? {
        Value::Nil => num(&t.get::<Value>(2)?, field)?,
        val => num(&val, field)?,
    };
    let z = match t.get::<Value>("z")? {
        Value::Nil => num(&t.get::<Value>(3)?, field)?,
        val => num(&val, field)?,
    };
    Ok(Vec3 { x, y, z })
}

fn opt_vec3(t: &Table, key: &str) -> Result<Option<Vec3>> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(None),
        v => Ok(Some(parse_vec3_value(&v, key)?)),
    }
}

fn parse_quat_value(v: &Value, field: &str) -> Result<Quat> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected quat table for {field}")));
    };
    Ok(Quat {
        x: req_f32(t, "x")?,
        y: req_f32(t, "y")?,
        z: req_f32(t, "z")?,
        w: req_f32(t, "w")?,
    })
}

fn parse_transform(t: &Table) -> Result<Transform> {
    let translation = parse_vec3_value(&t.get::<Value>("translation")?, "translation")?;
    let rotation = match t.get::<Value>("rotation")? {
        Value::Nil => Quat {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        v => parse_quat_value(&v, "rotation")?,
    };
    let scale = opt_f32(t, "scale")?.unwrap_or(1.0);
    Ok(Transform {
        translation,
        rotation,
        scale,
    })
}

fn parse_layer_spec(t: &Table) -> Result<LayerSpec> {
    let name = req_str(t, "name")?;
    let priority = opt_i32(t, "priority")?.unwrap_or(0);
    let weight = opt_f32(t, "weight")?.unwrap_or(1.0);
    let mode = match opt_str(t, "mode")? {
        None => BlendMode::Override,
        Some(m) => BlendMode::from_name(&m)
            .ok_or_else(|| Error::runtime(format!("unknown blend mode {m:?}")))?,
    };
    Ok(LayerSpec {
        name,
        priority,
        weight,
        mode,
    })
}

fn parse_precip(v: &Value) -> Result<PrecipitationSpec> {
    let Value::Table(t) = v else {
        return Err(Error::runtime("expected precipitation table"));
    };
    let kind_name = req_str(t, "kind")?;
    let kind = PrecipitationKind::from_name(&kind_name)
        .ok_or_else(|| Error::runtime(format!("unknown precipitation kind {kind_name:?}")))?;
    let density = opt_f32(t, "density")?.unwrap_or(0.5);
    let speed = opt_f32(t, "speed")?.unwrap_or(1.0);
    let tint = opt_rgb(t, "tint")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0));
    Ok(PrecipitationSpec {
        kind,
        density,
        speed,
        tint,
    })
}

fn parse_weather_patch(t: &Table) -> Result<WeatherLayerPatch> {
    let precipitation = match t.get::<Value>("precipitation")? {
        Value::Nil => None,
        v => Some(parse_precip(&v)?),
    };
    Ok(WeatherLayerPatch {
        sky_zenith: opt_rgb(t, "sky_zenith")?,
        sky_horizon: opt_rgb(t, "sky_horizon")?,
        sky_lower: opt_rgb(t, "sky_lower")?,
        sun_color: opt_rgb(t, "sun_color")?,
        sun_direction: opt_vec3(t, "sun_direction")?,
        ambient_color: opt_rgb(t, "ambient_color")?,
        ambient_intensity: opt_f32(t, "ambient_intensity")?,
        directional_color: opt_rgb(t, "directional_color")?,
        directional_intensity: opt_f32(t, "directional_intensity")?,
        rtgi_tint: opt_rgb(t, "rtgi_tint")?,
        rtgi_bounce_multiplier: opt_f32(t, "rtgi_bounce_multiplier")?,
        fog_start: opt_f32(t, "fog_start")?,
        fog_end: opt_f32(t, "fog_end")?,
        fog_density: opt_f32(t, "fog_density")?,
        fog_color: opt_rgb(t, "fog_color")?,
        cloud_speed: opt_f32(t, "cloud_speed")?,
        cloud_coverage: opt_f32(t, "cloud_coverage")?,
        cloud_opacity: opt_f32(t, "cloud_opacity")?,
        cloud_tint: opt_rgb(t, "cloud_tint")?,
        wind_vector: opt_vec3(t, "wind_vector")?,
        wind_turbulence: opt_f32(t, "wind_turbulence")?,
        precipitation,
    })
}

fn parse_beam_anchor(v: &Value, field: &str) -> Result<BeamAnchor> {
    let Value::Table(t) = v else {
        return Err(Error::runtime(format!("expected beam anchor table for {field}")));
    };
    if let Some(bone) = opt_str(t, "bone")? {
        let actor = req_u32(t, "actor")?;
        return Ok(BeamAnchor::Bone((actor, bone)));
    }
    if let Value::Table(world) = t.get::<Value>("world")? {
        return Ok(BeamAnchor::World(parse_vec3_value(
            &Value::Table(world),
            field,
        )?));
    }
    Ok(BeamAnchor::World(parse_vec3_value(v, field)?))
}

fn parse_beam_spec(t: &Table) -> Result<BeamSpec> {
    let start = parse_beam_anchor(&t.get::<Value>("start")?, "start")?;
    let end = parse_beam_anchor(&t.get::<Value>("end")?, "end")?;
    let width = req_f32(t, "width")?;
    let color = opt_rgb(t, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0));
    let alpha = opt_f32(t, "alpha")?.unwrap_or(1.0);
    let sag = opt_f32(t, "sag")?.unwrap_or(0.0);
    let seg_u32 = opt_u32(t, "segments")?.unwrap_or(1);
    let segments = u16::try_from(seg_u32).unwrap_or(u16::MAX);
    let emissive = opt_bool(t, "emissive")?.unwrap_or(true);
    Ok(BeamSpec {
        start,
        end,
        width,
        color,
        alpha,
        sag,
        segments,
        emissive,
    })
}

fn parse_vfx_anchor(t: &Table) -> Result<VfxAnchor> {
    let v = match t.get::<Value>("anchor")? {
        Value::Nil => t.get::<Value>("position")?,
        anchor_v => anchor_v,
    };
    let Value::Table(a) = &v else {
        return Err(Error::runtime("expected anchor or position table"));
    };
    if let Some(bone) = opt_str(a, "bone")? {
        let actor = req_u32(a, "actor")?;
        let local_offset = opt_vec3(a, "local_offset")?.unwrap_or(Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        });
        return Ok(VfxAnchor::Bone((actor, bone, local_offset)));
    }
    if let Value::Table(world) = a.get::<Value>("world")? {
        return Ok(VfxAnchor::World(parse_vec3_value(
            &Value::Table(world),
            "anchor.world",
        )?));
    }
    Ok(VfxAnchor::World(parse_vec3_value(&v, "anchor")?))
}

fn parse_light_spec(t: &Table) -> Result<LightSpec> {
    let kind = match opt_str(t, "kind")? {
        None => LightKind::Point,
        Some(k) => LightKind::from_name(&k)
            .ok_or_else(|| Error::runtime(format!("unknown light kind {k:?}")))?,
    };
    Ok(LightSpec {
        kind,
        anchor: parse_vfx_anchor(t)?,
        direction: opt_vec3(t, "direction")?,
        color: opt_rgb(t, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        intensity: req_f32(t, "intensity")?,
        radius: req_f32(t, "radius")?,
        inner_angle: opt_f32(t, "inner_angle")?.unwrap_or(0.0),
        outer_angle: opt_f32(t, "outer_angle")?.unwrap_or(0.6),
        casts_shadows: opt_bool(t, "casts_shadows")?.unwrap_or(false),
        flicker_amplitude: opt_f32(t, "flicker_amplitude")?.unwrap_or(0.0),
        flicker_hz: opt_f32(t, "flicker_hz")?.unwrap_or(0.0),
    })
}

fn parse_particle_spec(t: &Table) -> Result<ParticleEmitterSpec> {
    Ok(ParticleEmitterSpec {
        anchor: parse_vfx_anchor(t)?,
        velocity: opt_vec3(t, "velocity")?.unwrap_or(Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }),
        spread_angle: opt_f32(t, "spread_angle")?.unwrap_or(0.35),
        rate: opt_f32(t, "rate")?.unwrap_or(10.0),
        lifetime: req_f32(t, "lifetime")?,
        size_start: opt_f32(t, "size_start")?.unwrap_or(4.0),
        size_end: opt_f32(t, "size_end")?.unwrap_or(1.0),
        color_start: opt_rgb(t, "color_start")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        color_end: opt_rgb(t, "color_end")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        alpha: opt_f32(t, "alpha")?.unwrap_or(1.0),
        gravity: opt_f32(t, "gravity")?.unwrap_or(0.0),
        texture: opt_str(t, "texture")?,
        burst_count: opt_u32(t, "burst_count")?.unwrap_or(0),
        additive: opt_bool(t, "additive")?.unwrap_or(false),
        emit_radius: opt_f32(t, "emit_radius")?.unwrap_or(0.0),
    })
}

fn parse_decal_spec(t: &Table) -> Result<DecalSpec> {
    Ok(DecalSpec {
        position: parse_vec3_value(&t.get::<Value>("position")?, "position")?,
        normal: parse_vec3_value(&t.get::<Value>("normal")?, "normal")?,
        size: req_f32(t, "size")?,
        rotation: opt_f32(t, "rotation")?.unwrap_or(0.0),
        color: opt_rgb(t, "color")?.unwrap_or(Rgb::new(1.0, 1.0, 1.0)),
        alpha: opt_f32(t, "alpha")?.unwrap_or(1.0),
        texture: req_str(t, "texture")?,
        lifetime_secs: opt_f32(t, "lifetime_secs")?.unwrap_or(10.0),
    })
}

fn parse_post_patch(t: &Table) -> Result<PostProcessPatch> {
    Ok(PostProcessPatch {
        vignette_intensity: opt_f32(t, "vignette_intensity")?,
        chromatic_aberration: opt_f32(t, "chromatic_aberration")?,
        radial_blur_intensity: opt_f32(t, "radial_blur_intensity")?,
        grade_tint: opt_rgb(t, "grade_tint")?,
        saturation: opt_f32(t, "saturation")?,
        contrast: opt_f32(t, "contrast")?,
        night_vision_intensity: opt_f32(t, "night_vision_intensity")?,
    })
}

fn parse_mesh_spec(t: &Table) -> Result<MeshInstanceSpec> {
    let transform_table = t.get::<Table>("transform")?;
    Ok(MeshInstanceSpec {
        asset: req_str(t, "asset")?,
        transform: parse_transform(&transform_table)?,
        tint: opt_rgb(t, "tint")?,
        visible: opt_bool(t, "visible")?.unwrap_or(true),
    })
}

fn parse_sound_source(v: &Value) -> Result<SoundSource> {
    match v {
        Value::String(s) => Ok(SoundSource::Asset(text(s)?)),
        Value::Integer(n) if *n >= 0 => {
            let id = u32::try_from(*n).map_err(|_| Error::runtime("sound form-id out of range"))?;
            Ok(SoundSource::Form(id))
        }
        Value::Number(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 && *n <= u32::MAX as f64 => {
            Ok(SoundSource::Form(*n as u32))
        }
        Value::Table(t) => {
            if let Some(asset) = opt_str(t, "asset")? {
                Ok(SoundSource::Asset(asset))
            } else if let Some(form) = opt_u32(t, "form")? {
                Ok(SoundSource::Form(form))
            } else {
                Err(Error::runtime("sound source table needs 'asset' or 'form'"))
            }
        }
        _ => Err(Error::runtime(
            "expected sound source string, form id, or { asset | form } table",
        )),
    }
}

fn parse_music_spec(t: &Table) -> Result<MusicLayerSpec> {
    Ok(MusicLayerSpec {
        name: req_str(t, "name")?,
        source: parse_sound_source(&t.get::<Value>("source")?)?,
        priority: opt_i32(t, "priority")?.unwrap_or(0),
        fade_secs: opt_f32(t, "fade_secs")?.unwrap_or(1.5),
        loop_audio: opt_bool(t, "loop_audio")?.unwrap_or(true),
        volume: opt_f32(t, "volume")?.unwrap_or(1.0),
    })
}

pub fn install(lua: &Lua) -> Result<()> {
    install_mod_scope(lua)?;
    install_weather(lua)?;
    install_vfx(lua)?;
    install_audio(lua)?;
    Ok(())
}

fn install_mod_scope(lua: &Lua) -> Result<()> {
    let lib = lua.create_table()?;
    lib.set(
        "clear_layer",
        lua.create_function(|lua, name: LuaString| match mod_scope::clear_layer(&text(&name)?) {
            Ok(changed) => Ok(MultiValue::from_iter([Value::Boolean(changed)])),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lib.set(
        "release_handle",
        lua.create_function(|lua, value: Value| match mod_scope::release_handle(handle(&value)?) {
            Ok(()) => multi_ok_unit(),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lib.set(
        "handle",
        lua.create_function(|lua, (token, kind): (f64, LuaString)| {
            if !token.is_finite()
                || token.fract() != 0.0
                || token < 1.0
                || token > 9_007_199_254_740_991.0
            {
                return Err(Error::runtime("handle tokens are positive integers"));
            }
            let token = token as u64;
            let kind = HandleKind::from_name(&text(&kind)?)
                .ok_or_else(|| Error::runtime("unknown handle kind"))?;
            let ud: AnyUserData = lua.create_userdata(Handle(OwnedHandle { token, kind }))?;
            Ok(ud)
        })?,
    )?;
    lib.set(
        "token",
        lua.create_function(|_, value: Value| {
            let token = handle(&value)?.token;
            if token > 9_007_199_254_740_991 {
                return Err(Error::runtime(
                    "handle token exceeds the Luau exact integer range",
                ));
            }
            Ok(token as f64)
        })?,
    )?;
    lib.set(
        "kind",
        lua.create_function(|_, value: Value| Ok(handle(&value)?.kind.name()))?,
    )?;
    lua.globals().set("mod_scope", lib)?;
    Ok(())
}

fn install_weather(lua: &Lua) -> Result<()> {
    let lib = lua.create_table()?;
    lib.set(
        "set_layer",
        lua.create_function(|lua, (spec_tbl, patch_tbl): (Table, Table)| {
            let spec = parse_layer_spec(&spec_tbl)?;
            let patch = parse_weather_patch(&patch_tbl)?;
            match weather_sky::set_weather_layer(&spec, patch) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "clear_layer",
        lua.create_function(|lua, name: LuaString| {
            match weather_sky::clear_weather_layer(&text(&name)?) {
                Ok(changed) => Ok(MultiValue::from_iter([Value::Boolean(changed)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "get_state",
        lua.create_function(|lua, ()| match weather_sky::get_weather_state() {
            Ok(state) => {
                let out = lua.create_table()?;
                if let Some(id) = state.current_weather_id {
                    out.set("current_weather_id", id)?;
                }
                if let Some(id) = state.outgoing_weather_id {
                    out.set("outgoing_weather_id", id)?;
                }
                out.set("transition", state.transition)?;
                let wind = lua.create_table()?;
                wind.set("x", state.effective_wind.x)?;
                wind.set("y", state.effective_wind.y)?;
                wind.set("z", state.effective_wind.z)?;
                out.set("effective_wind", wind)?;
                out.set("effective_fog_start", state.effective_fog_start)?;
                out.set("effective_fog_end", state.effective_fog_end)?;
                out.set("effective_fog_density", state.effective_fog_density)?;
                out.set("effective_cloud_coverage", state.effective_cloud_coverage)?;
                out.set(
                    "effective_precipitation",
                    state.effective_precipitation.name(),
                )?;
                out.set("is_interior", state.is_interior)?;
                out.set("is_underwater", state.is_underwater)?;
                Ok(MultiValue::from_iter([Value::Table(out)]))
            }
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lib.set(
        "trigger_lightning",
        lua.create_function(|lua, (pos_v, intensity, color_v): (Value, f32, Value)| {
            let pos = parse_vec3_value(&pos_v, "pos")?;
            let color = parse_rgb_value(&color_v, "color")?;
            match weather_sky::trigger_lightning(pos, intensity, color) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lua.globals().set("weather", lib)?;
    Ok(())
}

fn install_vfx(lua: &Lua) -> Result<()> {
    let lib = lua.create_table()?;
    lib.set(
        "draw_beam",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_beam_spec(&spec_tbl)?;
            match vfx_render::draw_beam(&spec) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "set_rope",
        lua.create_function(|lua, (existing, spec_tbl): (Value, Table)| {
            let existing = match existing {
                Value::Nil => None,
                v => Some(handle(&v)?),
            };
            let spec = parse_beam_spec(&spec_tbl)?;
            match vfx_render::set_rope(existing, &spec) {
                Ok(h) => wrap_handle(lua, h),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "spawn_dynamic_light",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_light_spec(&spec_tbl)?;
            match vfx_render::spawn_dynamic_light(&spec) {
                Ok(h) => wrap_handle(lua, h),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "update_light",
        lua.create_function(|lua, (h_val, spec_tbl): (Value, Table)| {
            let h = handle(&h_val)?;
            let spec = parse_light_spec(&spec_tbl)?;
            match vfx_render::update_light(h, &spec) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "spawn_particle_emitter",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_particle_spec(&spec_tbl)?;
            match vfx_render::spawn_particle_emitter(&spec) {
                Ok(h) => wrap_handle(lua, h),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "update_particle_emitter",
        lua.create_function(|lua, (h_val, spec_tbl): (Value, Table)| {
            let h = handle(&h_val)?;
            let spec = parse_particle_spec(&spec_tbl)?;
            match vfx_render::update_particle_emitter(h, &spec) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "burst_particles",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_particle_spec(&spec_tbl)?;
            match vfx_render::burst_particles(&spec) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "spawn_decal",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_decal_spec(&spec_tbl)?;
            match vfx_render::spawn_decal(&spec) {
                Ok(h) => wrap_handle(lua, h),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "set_post_process_layer",
        lua.create_function(|lua, (spec_tbl, patch_tbl): (Table, Table)| {
            let spec = parse_layer_spec(&spec_tbl)?;
            let patch = parse_post_patch(&patch_tbl)?;
            match vfx_render::set_post_process_layer(&spec, patch) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "clear_post_process_layer",
        lua.create_function(|lua, name: LuaString| {
            match vfx_render::clear_post_process_layer(&text(&name)?) {
                Ok(changed) => Ok(MultiValue::from_iter([Value::Boolean(changed)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "spawn_mesh_instance",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_mesh_spec(&spec_tbl)?;
            match vfx_render::spawn_mesh_instance(&spec) {
                Ok(h) => wrap_handle(lua, h),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "update_mesh_instance",
        lua.create_function(|lua, (h_val, tf_tbl, visible): (Value, Table, bool)| {
            let h = handle(&h_val)?;
            let tf = parse_transform(&tf_tbl)?;
            match vfx_render::update_mesh_instance(h, tf, visible) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lua.globals().set("vfx", lib)?;
    Ok(())
}

fn install_audio(lua: &Lua) -> Result<()> {
    let lib = lua.create_table()?;
    lib.set(
        "play_sound_2d",
        lua.create_function(
            |lua, (source_v, volume, pitch): (Value, Option<f32>, Option<f32>)| {
                let source = parse_sound_source(&source_v)?;
                match audio_3d::play_sound_2d(&source, volume.unwrap_or(1.0), pitch.unwrap_or(1.0))
                {
                    Ok(h) => wrap_handle(lua, h),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;
    lib.set(
        "play_sound_3d",
        lua.create_function(
            |lua,
             (source_v, pos_v, volume, pitch, min_dist, max_dist): (
                Value,
                Value,
                f32,
                f32,
                f32,
                f32,
            )| {
                let source = parse_sound_source(&source_v)?;
                let pos = parse_vec3_value(&pos_v, "pos")?;
                match audio_3d::play_sound_3d(&source, pos, volume, pitch, min_dist, max_dist) {
                    Ok(h) => wrap_handle(lua, h),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;
    lib.set(
        "attach_sound_to_ref",
        lua.create_function(
            |lua,
             (source_v, target, volume, pitch, min_dist, max_dist, loop_audio): (
                Value,
                u32,
                f32,
                f32,
                f32,
                f32,
                bool,
            )| {
                let source = parse_sound_source(&source_v)?;
                match audio_3d::attach_sound_to_ref(
                    &source, target, volume, pitch, min_dist, max_dist, loop_audio,
                ) {
                    Ok(h) => wrap_handle(lua, h),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;
    lib.set(
        "update_sound",
        lua.create_function(
            |lua, (h_val, volume, pitch, pos_v): (Value, f32, f32, Option<Value>)| {
                let h = handle(&h_val)?;
                let pos = match pos_v {
                    None | Some(Value::Nil) => None,
                    Some(v) => Some(parse_vec3_value(&v, "pos")?),
                };
                match audio_3d::update_sound(h, volume, pitch, pos) {
                    Ok(()) => multi_ok_unit(),
                    Err(error) => multi_err(lua, error),
                }
            },
        )?,
    )?;
    lib.set(
        "set_music_layer",
        lua.create_function(|lua, spec_tbl: Table| {
            let spec = parse_music_spec(&spec_tbl)?;
            match audio_3d::set_music_layer(&spec) {
                Ok(()) => multi_ok_unit(),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "clear_music_layer",
        lua.create_function(|lua, name: LuaString| {
            match audio_3d::clear_music_layer(&text(&name)?) {
                Ok(changed) => Ok(MultiValue::from_iter([Value::Boolean(changed)])),
                Err(error) => multi_err(lua, error),
            }
        })?,
    )?;
    lib.set(
        "stop_sound",
        lua.create_function(|lua, h_val: Value| match audio_3d::stop_sound(handle(&h_val)?) {
            Ok(()) => multi_ok_unit(),
            Err(error) => multi_err(lua, error),
        })?,
    )?;
    lua.globals().set("audio", lib)?;
    Ok(())
}
