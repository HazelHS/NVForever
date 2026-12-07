//! API 0.2 host bindings: the `code-mod-host-v02` world, `mod-scope`,
//! `weather-sky`, `vfx-render`, and `audio-3d`.
//!
//! The 0.1 interfaces are mapped onto the existing generated modules, so a
//! 0.2 store reuses every 0.1 host implementation unchanged.

use super::ownership::ScopeError;
use super::{gameplay, types, Data, ErrorCode};
use crate::modifiers::{BlendMode, Layer, LayerName, LayerRow, ModifierError};
use crate::owned_handles::{self, HandleError, HandleToken, OwnedResource};
use crate::phase2a::{self, Phase2aCommand};
use std::collections::BTreeSet;

wasmtime::component::bindgen!({
    path: "../../schemas/codemod/wit-v02",
    world: "code-mod-host-v02",
    exports: { default: async },
    with: {
        "nvforever:api/types@0.1.0": crate::runtime::nvforever::api::types,
        "nvforever:api/log@0.1.0": crate::runtime::nvforever::api::log,
        "nvforever:api/game-time@0.1.0": crate::runtime::nvforever::api::game_time,
        "nvforever:api/random@0.1.0": crate::runtime::nvforever::api::random,
        "nvforever:api/codemod@0.1.0": crate::runtime::nvforever::api::codemod,
        "nvforever:api/forms@0.1.0": crate::runtime::nvforever::api::forms,
        "nvforever:api/refs@0.1.0": crate::runtime::nvforever::api::refs,
        "nvforever:api/actors@0.1.0": crate::runtime::nvforever::api::actors,
        "nvforever:api/inventory@0.1.0": crate::runtime::nvforever::api::inventory,
        "nvforever:api/quests@0.1.0": crate::runtime::nvforever::api::quests,
        "nvforever:api/globals@0.1.0": crate::runtime::nvforever::api::globals,
        "nvforever:api/script@0.1.0": crate::runtime::nvforever::api::script,
        "nvforever:api/storage@0.1.0": crate::runtime::nvforever::api::storage,
        "nvforever:api/events@0.1.0": crate::runtime::nvforever::api::events,
        "nvforever:api/hooks@0.1.0": crate::runtime::nvforever::api::hooks,
        "nvforever:api/config@0.1.0": crate::runtime::nvforever::api::config,
        "nvforever:api/ui@0.1.0": crate::runtime::nvforever::api::ui,
        "nvforever:api/visual-bones@0.1.0": crate::runtime::nvforever::api::visual_bones,
        "nvforever:api/nif-data@0.1.0": crate::runtime::nvforever::api::nif_data,
        "nvforever:api/world-query@0.1.0": crate::runtime::nvforever::api::world_query,
    },
});

pub(super) use nvforever::api0_2_0::{
    audio_3d, mod_scope, modifier_types, vfx_render, weather_sky,
};

impl From<modifier_types::HandleKind> for owned_handles::HandleKind {
    fn from(kind: modifier_types::HandleKind) -> Self {
        use modifier_types::HandleKind as W;
        match kind {
            W::Light => Self::Light,
            W::Beam => Self::Beam,
            W::Rope => Self::Rope,
            W::ParticleEmitter => Self::ParticleEmitter,
            W::Decal => Self::Decal,
            W::MeshInstance => Self::MeshInstance,
            W::Sound => Self::Sound,
            W::InputBinding => Self::InputBinding,
            W::Tether => Self::Tether,
            W::RuntimeForm => Self::RuntimeForm,
            W::WorldReference => Self::WorldReference,
            W::LeveledListInjection => Self::LeveledListInjection,
            W::Animation => Self::Animation,
            W::AttachedProp => Self::AttachedProp,
            W::AiOrder => Self::AiOrder,
            W::EncounterSpawner => Self::EncounterSpawner,
            W::DialogueTree => Self::DialogueTree,
            W::Vehicle => Self::Vehicle,
        }
    }
}

impl From<owned_handles::HandleKind> for modifier_types::HandleKind {
    fn from(kind: owned_handles::HandleKind) -> Self {
        use owned_handles::HandleKind as H;
        match kind {
            H::Light => Self::Light,
            H::Beam => Self::Beam,
            H::Rope => Self::Rope,
            H::ParticleEmitter => Self::ParticleEmitter,
            H::Decal => Self::Decal,
            H::MeshInstance => Self::MeshInstance,
            H::Sound => Self::Sound,
            H::InputBinding => Self::InputBinding,
            H::Tether => Self::Tether,
            H::RuntimeForm => Self::RuntimeForm,
            H::WorldReference => Self::WorldReference,
            H::LeveledListInjection => Self::LeveledListInjection,
            H::Animation => Self::Animation,
            H::AttachedProp => Self::AttachedProp,
            H::AiOrder => Self::AiOrder,
            H::EncounterSpawner => Self::EncounterSpawner,
            H::DialogueTree => Self::DialogueTree,
            H::Vehicle => Self::Vehicle,
        }
    }
}

impl From<modifier_types::BlendMode> for BlendMode {
    fn from(mode: modifier_types::BlendMode) -> Self {
        match mode {
            modifier_types::BlendMode::Add => Self::Add,
            modifier_types::BlendMode::Multiply => Self::Multiply,
            modifier_types::BlendMode::Override => Self::Override,
        }
    }
}

fn from_wit_rgb(c: weather_sky::Rgb) -> phase2a::Rgb {
    phase2a::Rgb::new(c.r, c.g, c.b)
}

fn from_wit_vec3(v: types::Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

fn to_wit_vec3(v: [f32; 3]) -> types::Vec3 {
    types::Vec3 {
        x: v[0],
        y: v[1],
        z: v[2],
    }
}

fn from_wit_precip_kind(kind: weather_sky::PrecipitationKind) -> phase2a::PrecipitationKind {
    use weather_sky::PrecipitationKind as W;
    match kind {
        W::None => phase2a::PrecipitationKind::None,
        W::Rain => phase2a::PrecipitationKind::Rain,
        W::Snow => phase2a::PrecipitationKind::Snow,
        W::Ash => phase2a::PrecipitationKind::Ash,
        W::Sandstorm => phase2a::PrecipitationKind::Sandstorm,
        W::RadStorm => phase2a::PrecipitationKind::RadStorm,
    }
}

fn to_wit_precip_kind(kind: phase2a::PrecipitationKind) -> weather_sky::PrecipitationKind {
    use phase2a::PrecipitationKind as P;
    match kind {
        P::None => weather_sky::PrecipitationKind::None,
        P::Rain => weather_sky::PrecipitationKind::Rain,
        P::Snow => weather_sky::PrecipitationKind::Snow,
        P::Ash => weather_sky::PrecipitationKind::Ash,
        P::Sandstorm => weather_sky::PrecipitationKind::Sandstorm,
        P::RadStorm => weather_sky::PrecipitationKind::RadStorm,
    }
}

fn from_wit_layer_spec(spec: modifier_types::LayerSpec) -> Result<phase2a::LayerMeta, types::Error> {
    let name = LayerName::new(&spec.name)
        .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
    if !spec.weight.is_finite() || !(0.0..=1.0).contains(&spec.weight) {
        return Err(gameplay::error(
            ErrorCode::InvalidArg,
            ModifierError::InvalidWeight.to_string(),
        ));
    }
    Ok(phase2a::LayerMeta {
        name,
        priority: spec.priority,
        weight: spec.weight,
        mode: BlendMode::from(spec.mode),
    })
}

fn from_wit_weather_patch(patch: weather_sky::WeatherLayerPatch) -> phase2a::WeatherLayerPatch {
    phase2a::WeatherLayerPatch {
        sky_zenith: patch.sky_zenith.map(from_wit_rgb),
        sky_horizon: patch.sky_horizon.map(from_wit_rgb),
        sky_lower: patch.sky_lower.map(from_wit_rgb),
        sun_color: patch.sun_color.map(from_wit_rgb),
        sun_direction: patch.sun_direction.map(from_wit_vec3),
        ambient_color: patch.ambient_color.map(from_wit_rgb),
        ambient_intensity: patch.ambient_intensity,
        directional_color: patch.directional_color.map(from_wit_rgb),
        directional_intensity: patch.directional_intensity,
        rtgi_tint: patch.rtgi_tint.map(from_wit_rgb),
        rtgi_bounce_multiplier: patch.rtgi_bounce_multiplier,
        fog_start: patch.fog_start,
        fog_end: patch.fog_end,
        fog_density: patch.fog_density,
        fog_color: patch.fog_color.map(from_wit_rgb),
        cloud_speed: patch.cloud_speed,
        cloud_coverage: patch.cloud_coverage,
        cloud_opacity: patch.cloud_opacity,
        cloud_tint: patch.cloud_tint.map(from_wit_rgb),
        wind_vector: patch.wind_vector.map(from_wit_vec3),
        wind_turbulence: patch.wind_turbulence,
        precipitation: patch.precipitation.map(|p| phase2a::PrecipitationSpec {
            kind: from_wit_precip_kind(p.kind),
            density: p.density,
            speed: p.speed,
            tint: from_wit_rgb(p.tint),
        }),
    }
}

fn from_wit_beam_anchor(anchor: vfx_render::BeamAnchor) -> phase2a::BeamAnchor {
    match anchor {
        vfx_render::BeamAnchor::World(p) => phase2a::BeamAnchor::World(from_wit_vec3(p)),
        vfx_render::BeamAnchor::Bone((actor, bone)) => phase2a::BeamAnchor::Bone { actor, bone },
    }
}

fn from_wit_beam_spec(spec: vfx_render::BeamSpec) -> phase2a::BeamSpec {
    phase2a::BeamSpec {
        start: from_wit_beam_anchor(spec.start),
        end: from_wit_beam_anchor(spec.end),
        width: spec.width,
        color: from_wit_rgb(spec.color),
        alpha: spec.alpha,
        sag: spec.sag,
        segments: spec.segments,
        emissive: spec.emissive,
    }
}

fn from_wit_vfx_anchor(anchor: vfx_render::VfxAnchor) -> phase2a::VfxAnchor {
    match anchor {
        vfx_render::VfxAnchor::World(p) => phase2a::VfxAnchor::World(from_wit_vec3(p)),
        vfx_render::VfxAnchor::Bone((actor, bone, local_offset)) => phase2a::VfxAnchor::Bone {
            actor,
            bone,
            local_offset: from_wit_vec3(local_offset),
        },
    }
}

fn from_wit_light_spec(spec: vfx_render::LightSpec) -> phase2a::LightSpec {
    phase2a::LightSpec {
        kind: match spec.kind {
            vfx_render::LightKind::Point => phase2a::LightKind::Point,
            vfx_render::LightKind::Spot => phase2a::LightKind::Spot,
        },
        anchor: from_wit_vfx_anchor(spec.anchor),
        direction: spec.direction.map(from_wit_vec3),
        color: from_wit_rgb(spec.color),
        intensity: spec.intensity,
        radius: spec.radius,
        inner_angle: spec.inner_angle,
        outer_angle: spec.outer_angle,
        casts_shadows: spec.casts_shadows,
        flicker_amplitude: spec.flicker_amplitude,
        flicker_hz: spec.flicker_hz,
    }
}

fn from_wit_particle_spec(spec: vfx_render::ParticleEmitterSpec) -> phase2a::ParticleEmitterSpec {
    phase2a::ParticleEmitterSpec {
        anchor: from_wit_vfx_anchor(spec.anchor),
        velocity: from_wit_vec3(spec.velocity),
        spread_angle: spec.spread_angle,
        rate: spec.rate,
        lifetime: spec.lifetime,
        size_start: spec.size_start,
        size_end: spec.size_end,
        color_start: from_wit_rgb(spec.color_start),
        color_end: from_wit_rgb(spec.color_end),
        alpha: spec.alpha,
        gravity: spec.gravity,
        texture: spec.texture,
        burst_count: spec.burst_count,
        additive: spec.additive,
        emit_radius: spec.emit_radius,
    }
}

fn from_wit_decal_spec(spec: vfx_render::DecalSpec) -> phase2a::DecalSpec {
    phase2a::DecalSpec {
        position: from_wit_vec3(spec.position),
        normal: from_wit_vec3(spec.normal),
        size: spec.size,
        rotation: spec.rotation,
        color: from_wit_rgb(spec.color),
        alpha: spec.alpha,
        texture: spec.texture,
        lifetime_secs: spec.lifetime_secs,
    }
}

fn from_wit_post_patch(patch: vfx_render::PostProcessPatch) -> phase2a::PostProcessPatch {
    phase2a::PostProcessPatch {
        vignette_intensity: patch.vignette_intensity,
        chromatic_aberration: patch.chromatic_aberration,
        radial_blur_intensity: patch.radial_blur_intensity,
        grade_tint: patch.grade_tint.map(from_wit_rgb),
        saturation: patch.saturation,
        contrast: patch.contrast,
        night_vision_intensity: patch.night_vision_intensity,
    }
}

fn from_wit_transform(t: types::Transform) -> phase2a::MeshTransform {
    phase2a::MeshTransform {
        translation: from_wit_vec3(t.translation),
        rotation: [t.rotation.x, t.rotation.y, t.rotation.z, t.rotation.w],
        scale: t.scale,
    }
}

fn from_wit_mesh_spec(spec: vfx_render::MeshInstanceSpec) -> phase2a::MeshInstanceSpec {
    phase2a::MeshInstanceSpec {
        asset: spec.asset,
        transform: from_wit_transform(spec.transform),
        tint: spec.tint.map(from_wit_rgb),
        visible: spec.visible,
    }
}

fn from_wit_sound_source(source: audio_3d::SoundSource) -> phase2a::SoundSource {
    match source {
        audio_3d::SoundSource::Asset(path) => phase2a::SoundSource::Asset(path),
        audio_3d::SoundSource::Form(id) => phase2a::SoundSource::Form(id),
    }
}

fn scope_err(error: ScopeError) -> types::Error {
    match error {
        ScopeError::Retired => gameplay::error(ErrorCode::WrongStage, error.to_string()),
        ScopeError::Layer(
            ModifierError::InvalidName
            | ModifierError::InvalidWeight
            | ModifierError::NonFinite
            | ModifierError::DuplicateRow
            | ModifierError::BatchTooLarge,
        ) => gameplay::error(ErrorCode::InvalidArg, error.to_string()),
        ScopeError::Layer(
            ModifierError::OwnerQuota | ModifierError::GlobalQuota | ModifierError::TargetQuota,
        ) => gameplay::error(ErrorCode::Failed, error.to_string()),
        ScopeError::Handle(HandleError::NotFound) => {
            gameplay::error(ErrorCode::NotFound, error.to_string())
        }
        ScopeError::Handle(
            HandleError::InvalidDependency
            | HandleError::Cycle
            | HandleError::TooManyDependencies,
        ) => gameplay::error(ErrorCode::InvalidArg, error.to_string()),
        ScopeError::Handle(
            HandleError::OwnerQuota | HandleError::GlobalQuota | HandleError::Exhausted,
        ) => gameplay::error(ErrorCode::Failed, error.to_string()),
    }
}

fn invalid_arg(message: String) -> types::Error {
    gameplay::error(ErrorCode::InvalidArg, message)
}

impl modifier_types::Host for Data {}

impl Data {
    fn scope_stage(&self) -> Result<(), types::Error> {
        if self.api < crate::ApiVersion::V02 {
            return Err(gameplay::error(
                ErrorCode::Denied,
                "mod-scope requires api = \"0.2\"",
            ));
        }
        if self.in_hook {
            return Err(gameplay::error(
                ErrorCode::WrongStage,
                "mod-scope imports cannot run in a hook",
            ));
        }
        Ok(())
    }

    fn v02_stage(
        &self,
        interface: &str,
        permission: &str,
        allocating: bool,
    ) -> Result<(), types::Error> {
        if self.api < crate::ApiVersion::V02 {
            return Err(gameplay::error(
                ErrorCode::Denied,
                format!("{interface} requires api = \"0.2\""),
            ));
        }
        self.check_permission(permission)?;
        if self.in_hook {
            return Err(gameplay::error(
                ErrorCode::WrongStage,
                format!("{interface} imports cannot run in a hook"),
            ));
        }
        if allocating && self.in_shutdown {
            return Err(gameplay::error(
                ErrorCode::WrongStage,
                format!("{interface} cannot allocate handles or upsert layers during on-shutdown"),
            ));
        }
        Ok(())
    }

    fn load_ordinal(&self) -> u32 {
        u32::try_from(self.mod_index).unwrap_or(u32::MAX)
    }

    fn mint_handle(
        &self,
        kind: owned_handles::HandleKind,
    ) -> Result<(HandleToken, modifier_types::OwnedHandle), types::Error> {
        let mut state = self.scope.state();
        let token = state
            .insert_handle(
                &self.scope.owner,
                OwnedResource::new(kind, 0),
                BTreeSet::new(),
            )
            .map_err(scope_err)?;
        Ok((
            token,
            modifier_types::OwnedHandle {
                token: token.get(),
                kind: kind.into(),
            },
        ))
    }

    fn check_handle(
        &self,
        handle: modifier_types::OwnedHandle,
        expected: owned_handles::HandleKind,
    ) -> Result<HandleToken, types::Error> {
        let actual = owned_handles::HandleKind::from(handle.kind);
        let not_found = || {
            gameplay::error(
                ErrorCode::NotFound,
                format!("{actual} handle {} is not owned by this mod", handle.token),
            )
        };
        if actual != expected {
            return Err(not_found());
        }
        let token = HandleToken::new(handle.token).ok_or_else(not_found)?;
        let state = self.scope.state();
        state
            .handles()
            .get(&self.scope.owner, token, expected)
            .map_err(|_| not_found())?;
        Ok(token)
    }

    fn upsert_layer_sentinel(
        &self,
        target: &str,
        meta: &phase2a::LayerMeta,
    ) -> Result<(), types::Error> {
        let ordinal = self.load_ordinal();
        let row = LayerRow {
            target: target.to_owned(),
            name: meta.name.clone(),
            layer: Layer {
                priority: meta.priority,
                weight: meta.weight,
                mode: meta.mode,
                value: 1.0,
            },
        };
        let mut state = self.scope.state();
        state
            .upsert_layers(&self.scope.owner, ordinal, vec![row])
            .map_err(scope_err)
    }
}

impl mod_scope::Host for Data {
    fn clear_layer(&mut self, name: String) -> Result<bool, types::Error> {
        self.scope_stage()?;
        let name = LayerName::new(&name)
            .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
        let scope = &self.scope;
        Ok(scope.state().clear_layer(&scope.owner, &name))
    }

    fn release_handle(&mut self, handle: modifier_types::OwnedHandle) -> Result<(), types::Error> {
        self.scope_stage()?;
        let kind = owned_handles::HandleKind::from(handle.kind);
        let not_found = || {
            gameplay::error(
                ErrorCode::NotFound,
                format!("{kind} handle {} is not owned by this mod", handle.token),
            )
        };
        let token = HandleToken::new(handle.token).ok_or_else(not_found)?;
        let scope = &self.scope;
        scope
            .state()
            .release_handle(&scope.owner, token, kind)
            .map_err(|_| not_found())
    }
}

impl weather_sky::Host for Data {
    fn set_weather_layer(
        &mut self,
        spec: modifier_types::LayerSpec,
        patch: weather_sky::WeatherLayerPatch,
    ) -> Result<(), types::Error> {
        self.v02_stage("weather-sky", "weather.write", true)?;
        let meta = from_wit_layer_spec(spec)?;
        let patch = from_wit_weather_patch(patch);
        phase2a::validate_weather_patch(&patch).map_err(invalid_arg)?;
        self.upsert_layer_sentinel(phase2a::TARGET_WEATHER_LAYER, &meta)?;
        let owner = self.scope.owner.clone();
        let load_ordinal = self.load_ordinal();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SetWeatherLayer {
                owner: owner.clone(),
                load_ordinal,
                spec: meta,
                patch: Box::new(patch),
            },
        );
        Ok(())
    }

    fn clear_weather_layer(&mut self, name: String) -> Result<bool, types::Error> {
        self.v02_stage("weather-sky", "weather.write", false)?;
        let name = LayerName::new(&name)
            .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        let removed = state.clear_layer_target(&owner, phase2a::TARGET_WEATHER_LAYER, &name);
        if removed {
            state.record_command(
                &owner,
                Phase2aCommand::ClearWeatherLayer {
                    owner: owner.clone(),
                    name,
                },
            );
        }
        Ok(removed)
    }

    fn get_weather_state(&mut self) -> Result<weather_sky::WeatherState, types::Error> {
        self.v02_stage("weather-sky", "weather.write", false)?;
        let snap = self.scope.state().weather_state();
        Ok(weather_sky::WeatherState {
            current_weather_id: snap.current_weather_id,
            outgoing_weather_id: snap.outgoing_weather_id,
            transition: snap.transition,
            effective_wind: to_wit_vec3(snap.effective_wind),
            effective_fog_start: snap.effective_fog_start,
            effective_fog_end: snap.effective_fog_end,
            effective_fog_density: snap.effective_fog_density,
            effective_cloud_coverage: snap.effective_cloud_coverage,
            effective_precipitation: to_wit_precip_kind(snap.effective_precipitation),
            is_interior: snap.is_interior,
            is_underwater: snap.is_underwater,
        })
    }

    fn trigger_lightning(
        &mut self,
        pos: types::Vec3,
        intensity: f32,
        color: weather_sky::Rgb,
    ) -> Result<(), types::Error> {
        self.v02_stage("weather-sky", "weather.write", true)?;
        let pos = from_wit_vec3(pos);
        let color = from_wit_rgb(color);
        phase2a::validate_vec3(pos, "pos").map_err(invalid_arg)?;
        phase2a::validate_non_negative(intensity, "intensity").map_err(invalid_arg)?;
        phase2a::validate_rgb(color, "color").map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::TriggerLightning {
                owner: owner.clone(),
                pos,
                intensity,
                color,
            },
        );
        Ok(())
    }
}

impl vfx_render::Host for Data {
    fn draw_beam(&mut self, spec: vfx_render::BeamSpec) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_beam_spec(spec);
        phase2a::validate_beam_spec(&spec).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::DrawBeam {
                owner: owner.clone(),
                spec,
            },
        );
        Ok(())
    }

    fn set_rope(
        &mut self,
        handle: Option<modifier_types::OwnedHandle>,
        spec: vfx_render::BeamSpec,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_beam_spec(spec);
        phase2a::validate_beam_spec(&spec).map_err(invalid_arg)?;
        let (token, out_handle) = match handle {
            Some(existing) => {
                let token = self.check_handle(existing, owned_handles::HandleKind::Rope)?;
                (token, existing)
            }
            None => self.mint_handle(owned_handles::HandleKind::Rope)?,
        };
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SetRope {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(out_handle)
    }

    fn spawn_dynamic_light(
        &mut self,
        spec: vfx_render::LightSpec,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_light_spec(spec);
        phase2a::validate_light_spec(&spec).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::Light)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SpawnLight {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(out_handle)
    }

    fn update_light(
        &mut self,
        handle: modifier_types::OwnedHandle,
        spec: vfx_render::LightSpec,
    ) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_light_spec(spec);
        phase2a::validate_light_spec(&spec).map_err(invalid_arg)?;
        let token = self.check_handle(handle, owned_handles::HandleKind::Light)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::UpdateLight {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(())
    }

    fn spawn_particle_emitter(
        &mut self,
        spec: vfx_render::ParticleEmitterSpec,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_particle_spec(spec);
        phase2a::validate_particle_spec(&spec, false).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::ParticleEmitter)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SpawnParticleEmitter {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(out_handle)
    }

    fn update_particle_emitter(
        &mut self,
        handle: modifier_types::OwnedHandle,
        spec: vfx_render::ParticleEmitterSpec,
    ) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_particle_spec(spec);
        phase2a::validate_particle_spec(&spec, false).map_err(invalid_arg)?;
        let token = self.check_handle(handle, owned_handles::HandleKind::ParticleEmitter)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::UpdateParticleEmitter {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(())
    }

    fn burst_particles(
        &mut self,
        spec: vfx_render::ParticleEmitterSpec,
    ) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_particle_spec(spec);
        phase2a::validate_particle_spec(&spec, true).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::BurstParticles {
                owner: owner.clone(),
                spec,
            },
        );
        Ok(())
    }

    fn spawn_decal(
        &mut self,
        spec: vfx_render::DecalSpec,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_decal_spec(spec);
        phase2a::validate_decal_spec(&spec).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::Decal)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SpawnDecal {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(out_handle)
    }

    fn set_post_process_layer(
        &mut self,
        spec: modifier_types::LayerSpec,
        patch: vfx_render::PostProcessPatch,
    ) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let meta = from_wit_layer_spec(spec)?;
        let patch = from_wit_post_patch(patch);
        phase2a::validate_post_process_patch(&patch).map_err(invalid_arg)?;
        self.upsert_layer_sentinel(phase2a::TARGET_POST_PROCESS_LAYER, &meta)?;
        let owner = self.scope.owner.clone();
        let load_ordinal = self.load_ordinal();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SetPostProcessLayer {
                owner: owner.clone(),
                load_ordinal,
                spec: meta,
                patch,
            },
        );
        Ok(())
    }

    fn clear_post_process_layer(&mut self, name: String) -> Result<bool, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", false)?;
        let name = LayerName::new(&name)
            .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        let removed = state.clear_layer_target(&owner, phase2a::TARGET_POST_PROCESS_LAYER, &name);
        if removed {
            state.record_command(
                &owner,
                Phase2aCommand::ClearPostProcessLayer {
                    owner: owner.clone(),
                    name,
                },
            );
        }
        Ok(removed)
    }

    fn spawn_mesh_instance(
        &mut self,
        spec: vfx_render::MeshInstanceSpec,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let spec = from_wit_mesh_spec(spec);
        phase2a::validate_mesh_instance_spec(&spec).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::MeshInstance)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SpawnMeshInstance {
                owner: owner.clone(),
                token,
                spec,
            },
        );
        Ok(out_handle)
    }

    fn update_mesh_instance(
        &mut self,
        handle: modifier_types::OwnedHandle,
        transform: types::Transform,
        visible: bool,
    ) -> Result<(), types::Error> {
        self.v02_stage("vfx-render", "vfx.draw", true)?;
        let transform = from_wit_transform(transform);
        phase2a::validate_transform(transform).map_err(invalid_arg)?;
        let token = self.check_handle(handle, owned_handles::HandleKind::MeshInstance)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::UpdateMeshInstance {
                owner: owner.clone(),
                token,
                transform,
                visible,
            },
        );
        Ok(())
    }
}

impl audio_3d::Host for Data {
    fn play_sound_2d(
        &mut self,
        source: audio_3d::SoundSource,
        volume: f32,
        pitch: f32,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("audio-3d", "audio.play", true)?;
        let source = from_wit_sound_source(source);
        phase2a::validate_sound_source(&source).map_err(invalid_arg)?;
        phase2a::validate_volume_pitch(volume, pitch).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::Sound)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::PlaySound2d {
                owner: owner.clone(),
                token,
                source,
                volume,
                pitch,
            },
        );
        Ok(out_handle)
    }

    fn play_sound_3d(
        &mut self,
        source: audio_3d::SoundSource,
        pos: types::Vec3,
        volume: f32,
        pitch: f32,
        min_dist: f32,
        max_dist: f32,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("audio-3d", "audio.play", true)?;
        let source = from_wit_sound_source(source);
        let pos = from_wit_vec3(pos);
        phase2a::validate_sound_source(&source).map_err(invalid_arg)?;
        phase2a::validate_vec3(pos, "pos").map_err(invalid_arg)?;
        phase2a::validate_volume_pitch(volume, pitch).map_err(invalid_arg)?;
        phase2a::validate_distances(min_dist, max_dist).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::Sound)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::PlaySound3d {
                owner: owner.clone(),
                token,
                source,
                pos,
                volume,
                pitch,
                min_dist,
                max_dist,
            },
        );
        Ok(out_handle)
    }

    fn attach_sound_to_ref(
        &mut self,
        source: audio_3d::SoundSource,
        target: u32,
        volume: f32,
        pitch: f32,
        min_dist: f32,
        max_dist: f32,
        loop_audio: bool,
    ) -> Result<modifier_types::OwnedHandle, types::Error> {
        self.v02_stage("audio-3d", "audio.play", true)?;
        let source = from_wit_sound_source(source);
        phase2a::validate_sound_source(&source).map_err(invalid_arg)?;
        if target == 0 {
            return Err(invalid_arg("target ref-id must be non-zero".into()));
        }
        phase2a::validate_volume_pitch(volume, pitch).map_err(invalid_arg)?;
        phase2a::validate_distances(min_dist, max_dist).map_err(invalid_arg)?;
        let (token, out_handle) = self.mint_handle(owned_handles::HandleKind::Sound)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::AttachSoundToRef {
                owner: owner.clone(),
                token,
                source,
                target,
                volume,
                pitch,
                min_dist,
                max_dist,
                loop_audio,
            },
        );
        Ok(out_handle)
    }

    fn update_sound(
        &mut self,
        handle: modifier_types::OwnedHandle,
        volume: f32,
        pitch: f32,
        pos: Option<types::Vec3>,
    ) -> Result<(), types::Error> {
        self.v02_stage("audio-3d", "audio.play", true)?;
        phase2a::validate_volume_pitch(volume, pitch).map_err(invalid_arg)?;
        let pos = pos.map(from_wit_vec3);
        if let Some(p) = pos {
            phase2a::validate_vec3(p, "pos").map_err(invalid_arg)?;
        }
        let token = self.check_handle(handle, owned_handles::HandleKind::Sound)?;
        let owner = self.scope.owner.clone();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::UpdateSound {
                owner: owner.clone(),
                token,
                volume,
                pitch,
                pos,
            },
        );
        Ok(())
    }

    fn set_music_layer(&mut self, spec: audio_3d::MusicLayerSpec) -> Result<(), types::Error> {
        self.v02_stage("audio-3d", "audio.play", true)?;
        let name = LayerName::new(&spec.name)
            .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
        let music_spec = phase2a::MusicLayerSpec {
            name: name.clone(),
            source: from_wit_sound_source(spec.source),
            priority: spec.priority,
            fade_secs: spec.fade_secs,
            loop_audio: spec.loop_audio,
            volume: spec.volume,
        };
        phase2a::validate_music_layer_spec(&music_spec).map_err(invalid_arg)?;
        let meta = phase2a::LayerMeta {
            name,
            priority: music_spec.priority,
            weight: 1.0,
            mode: BlendMode::Override,
        };
        self.upsert_layer_sentinel(phase2a::TARGET_MUSIC_LAYER, &meta)?;
        let owner = self.scope.owner.clone();
        let load_ordinal = self.load_ordinal();
        self.scope.state().record_command(
            &owner,
            Phase2aCommand::SetMusicLayer {
                owner: owner.clone(),
                load_ordinal,
                spec: music_spec,
            },
        );
        Ok(())
    }

    fn clear_music_layer(&mut self, name: String) -> Result<bool, types::Error> {
        self.v02_stage("audio-3d", "audio.play", false)?;
        let name = LayerName::new(&name)
            .map_err(|e| gameplay::error(ErrorCode::InvalidArg, e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        let removed = state.clear_layer_target(&owner, phase2a::TARGET_MUSIC_LAYER, &name);
        if removed {
            state.record_command(
                &owner,
                Phase2aCommand::ClearMusicLayer {
                    owner: owner.clone(),
                    name,
                },
            );
        }
        Ok(removed)
    }

    fn stop_sound(&mut self, handle: modifier_types::OwnedHandle) -> Result<(), types::Error> {
        self.v02_stage("audio-3d", "audio.play", false)?;
        let kind = owned_handles::HandleKind::from(handle.kind);
        let not_found = || {
            gameplay::error(
                ErrorCode::NotFound,
                format!("{kind} handle {} is not owned by this mod", handle.token),
            )
        };
        if kind != owned_handles::HandleKind::Sound {
            return Err(not_found());
        }
        let token = HandleToken::new(handle.token).ok_or_else(not_found)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state
            .release_handle(&owner, token, owned_handles::HandleKind::Sound)
            .map_err(|_| not_found())?;
        state.record_command(
            &owner,
            Phase2aCommand::StopSound {
                owner: owner.clone(),
                token,
            },
        );
        Ok(())
    }
}
