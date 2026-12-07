//! API 0.3 host bindings: the `code-mod-host-v03` world, `coop-net` (`net.sync`),
//! and `events-v03` (`events`).
//!
//! All 0.1 and 0.2 interfaces are mapped onto the existing generated modules so a
//! 0.3 store reuses every 0.1 and 0.2 host implementation unchanged.

use super::ownership::ScopeError;
use super::{gameplay, types, v02, Data, ErrorCode};
use crate::modifiers::LayerName;
use crate::owned_handles::{self, HandleError, HandleToken, OwnedResource};
use crate::phase2b1::Rgba;
use crate::phase3a::{
    self, EventKindV03, EventV03, LobbyStatus, ModSyncStatus, PeerInfo, Phase3aCommand,
    ReplicatedEntityKind, ReplicatedEntitySpec, ReplicatedEntityState,
};
use crate::phase3b::{
    self, DoorPortalSpec, InteriorCellSpec, NavmeshQuad, NavmeshRegionSpec, Phase3bCommand,
    SpawnPoint, TerrainBrushKind, TerrainSculptSpec,
};
use crate::phase3c::{
    self, HudRttSpec, MaterialOverrideSpec, MaterialTarget, Phase3cCommand, PostShaderSpec,
    RenderCameraSpec, MATERIAL_LAYER_TARGET_PREFIX,
};
use crate::phase3d;

#[allow(
    ambiguous_associated_items,
    reason = "WIT terrain-brush-kind::lower matches wasmtime::component::Lower"
)]
mod wit_v03 {
    wasmtime::component::bindgen!({
        path: "../../schemas/codemod/wit-v03",
        world: "code-mod-host-v03",
        imports: {
            "nvforever:api/mod-interop": async,
        },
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
            "nvforever:api/modifier-types@0.2.0": crate::runtime::v02::nvforever::api0_2_0::modifier_types,
            "nvforever:api/mod-scope@0.2.0": crate::runtime::v02::nvforever::api0_2_0::mod_scope,
            "nvforever:api/weather-sky@0.2.0": crate::runtime::v02::nvforever::api0_2_0::weather_sky,
            "nvforever:api/vfx-render@0.2.0": crate::runtime::v02::nvforever::api0_2_0::vfx_render,
            "nvforever:api/audio-3d@0.2.0": crate::runtime::v02::nvforever::api0_2_0::audio_3d,
            "nvforever:api/physics-movement@0.2.0": crate::runtime::v02::nvforever::api0_2_0::physics_movement,
            "nvforever:api/input-camera@0.2.0": crate::runtime::v02::nvforever::api0_2_0::input_camera,
            "nvforever:api/animations@0.2.0": crate::runtime::v02::nvforever::api0_2_0::animations,
            "nvforever:api/spatial-query@0.2.0": crate::runtime::v02::nvforever::api0_2_0::spatial_query,
            "nvforever:api/events-v02@0.2.0": crate::runtime::v02::nvforever::api0_2_0::events_v02,
            "nvforever:api/hud-overlay@0.2.0": crate::runtime::v02::nvforever::api0_2_0::hud_overlay,
            "nvforever:api/combat-pipeline@0.2.0": crate::runtime::v02::nvforever::api0_2_0::combat_pipeline,
            "nvforever:api/content@0.2.0": crate::runtime::v02::nvforever::api0_2_0::content,
            "nvforever:api/ai-patrols@0.2.0": crate::runtime::v02::nvforever::api0_2_0::ai_patrols,
            "nvforever:api/dialogue-audio@0.2.0": crate::runtime::v02::nvforever::api0_2_0::dialogue_audio,
            "nvforever:api/quests-world@0.2.0": crate::runtime::v02::nvforever::api0_2_0::quests_world,
            "nvforever:api/rpg-economy@0.2.0": crate::runtime::v02::nvforever::api0_2_0::rpg_economy,
            "nvforever:api/status-effects@0.2.0": crate::runtime::v02::nvforever::api0_2_0::status_effects,
            "nvforever:api/vehicles@0.2.0": crate::runtime::v02::nvforever::api0_2_0::vehicles,
        },
    });
}
pub(super) use wit_v03::{CodeModHostV03, CodeModHostV03Pre};
pub(super) use wit_v03::nvforever::api0_3_0::{
    coop_net, events_v03, mod_interop, render_fx, world_builder,
};

fn invalid_arg(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::InvalidArg, message.into())
}

fn denied(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::Denied, message.into())
}

fn failed(message: impl Into<String>) -> types::Error {
    gameplay::error(ErrorCode::Failed, message.into())
}

fn scope_error(err: ScopeError) -> types::Error {
    match err {
        ScopeError::Retired => gameplay::error(ErrorCode::WrongStage, err.to_string()),
        ScopeError::Layer(_) => invalid_arg(err.to_string()),
        ScopeError::Handle(HandleError::NotFound) => {
            gameplay::error(ErrorCode::NotFound, err.to_string())
        }
        ScopeError::Handle(
            HandleError::InvalidDependency
            | HandleError::Cycle
            | HandleError::TooManyDependencies,
        ) => invalid_arg(err.to_string()),
        ScopeError::Handle(
            HandleError::OwnerQuota | HandleError::GlobalQuota | HandleError::Exhausted,
        ) => failed(err.to_string()),
    }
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

fn from_wit_quat(q: v02::vehicles::Quat) -> [f32; 4] {
    [q.x, q.y, q.z, q.w]
}

fn to_wit_quat(q: [f32; 4]) -> v02::vehicles::Quat {
    v02::vehicles::Quat {
        x: q[0],
        y: q[1],
        z: q[2],
        w: q[3],
    }
}

fn from_wit_entity_kind(k: coop_net::ReplicatedEntityKind) -> ReplicatedEntityKind {
    match k {
        coop_net::ReplicatedEntityKind::Weather => ReplicatedEntityKind::Weather,
        coop_net::ReplicatedEntityKind::Quest => ReplicatedEntityKind::Quest,
        coop_net::ReplicatedEntityKind::Vehicle => ReplicatedEntityKind::Vehicle,
        coop_net::ReplicatedEntityKind::Prop => ReplicatedEntityKind::Prop,
        coop_net::ReplicatedEntityKind::Custom => ReplicatedEntityKind::Custom,
    }
}

fn to_wit_entity_kind(k: ReplicatedEntityKind) -> coop_net::ReplicatedEntityKind {
    match k {
        ReplicatedEntityKind::Weather => coop_net::ReplicatedEntityKind::Weather,
        ReplicatedEntityKind::Quest => coop_net::ReplicatedEntityKind::Quest,
        ReplicatedEntityKind::Vehicle => coop_net::ReplicatedEntityKind::Vehicle,
        ReplicatedEntityKind::Prop => coop_net::ReplicatedEntityKind::Prop,
        ReplicatedEntityKind::Custom => coop_net::ReplicatedEntityKind::Custom,
    }
}

fn to_wit_peer_info(p: &PeerInfo) -> coop_net::PeerInfo {
    coop_net::PeerInfo {
        peer_id: p.peer_id,
        name: p.name.clone(),
        is_host: p.is_host,
        ping_ms: p.ping_ms,
    }
}

fn to_wit_mod_sync_status(s: ModSyncStatus) -> coop_net::ModSyncStatus {
    match s {
        ModSyncStatus::Matching => coop_net::ModSyncStatus::Matching,
        ModSyncStatus::Missing => coop_net::ModSyncStatus::Missing,
        ModSyncStatus::VersionMismatch => coop_net::ModSyncStatus::VersionMismatch,
    }
}

fn to_wit_lobby_status(s: LobbyStatus) -> coop_net::LobbyStatus {
    coop_net::LobbyStatus {
        connected: s.connected,
        is_host: s.is_host,
        local_peer_id: s.local_peer_id,
        peers: s.peers.iter().map(to_wit_peer_info).collect(),
        mod_sync: s
            .mod_sync
            .into_iter()
            .map(|e| coop_net::ModSyncEntry {
                peer_id: e.peer_id,
                mod_id: e.mod_id,
                version: e.version,
                sha256: e.sha256,
                status: to_wit_mod_sync_status(e.status),
            })
            .collect(),
    }
}

fn to_wit_entity_state(s: &ReplicatedEntityState) -> coop_net::ReplicatedEntityState {
    coop_net::ReplicatedEntityState {
        entity_key: s.entity_key.clone(),
        owner_mod: s.owner_mod.clone(),
        kind: to_wit_entity_kind(s.kind),
        pos: to_wit_vec3(s.pos),
        rot: to_wit_quat(s.rot),
        vel: to_wit_vec3(s.vel),
        meta: s.meta.clone(),
        seq: s.seq,
    }
}

pub(super) fn to_wit_event_v03(event: &EventV03) -> events_v03::EventV03 {
    match event {
        EventV03::NetMessage {
            sender_peer,
            channel,
            payload,
            reliable,
            ..
        } => events_v03::EventV03::NetMessage(events_v03::NetMessageInfo {
            sender_peer: *sender_peer,
            channel: channel.clone(),
            payload: payload.clone(),
            reliable: *reliable,
        }),
        EventV03::ReplicatedStateChanged {
            table_key,
            entry_key,
            value,
            ..
        } => events_v03::EventV03::ReplicatedStateChanged(events_v03::ReplicatedStateChangedInfo {
            table_key: table_key.clone(),
            entry_key: entry_key.clone(),
            value: value.clone(),
        }),
        EventV03::ReplicatedEntityUpdated {
            entity_key,
            removed,
            state,
            ..
        } => {
            events_v03::EventV03::ReplicatedEntityUpdated(events_v03::ReplicatedEntityUpdatedInfo {
                entity_key: entity_key.clone(),
                removed: *removed,
                state: state.as_ref().map(to_wit_entity_state),
            })
        }
        EventV03::PeerJoined { peer } => {
            events_v03::EventV03::PeerJoined(events_v03::PeerJoinedInfo {
                peer: to_wit_peer_info(peer),
            })
        }
        EventV03::PeerLeft { peer_id } => {
            events_v03::EventV03::PeerLeft(events_v03::PeerLeftInfo { peer_id: *peer_id })
        }
        EventV03::PortalTraversed {
            portal_handle,
            actor,
            dst_cell,
            ..
        } => events_v03::EventV03::PortalTraversed(events_v03::PortalTraversedInfo {
            portal_handle: *portal_handle,
            actor: *actor,
            dst_cell: dst_cell.clone(),
        }),
        EventV03::InteropTopic {
            publisher_mod_id,
            topic,
            payload,
            ..
        } => events_v03::EventV03::InteropTopic(events_v03::InteropTopicEvent {
            publisher_mod_id: publisher_mod_id.clone(),
            topic: topic.clone(),
            payload: payload.clone(),
        }),
    }
}

impl Data {
    fn v03_stage(
        &self,
        interface: &str,
        permission: &str,
        is_mutation: bool,
    ) -> Result<(), types::Error> {
        if self.api < crate::ApiVersion::V03 {
            return Err(denied(format!(
                "{interface} requires api = \"0.3\" (manifest declares api = \"{}\")",
                self.api.as_str()
            )));
        }
        if self.visual_state.is_some() {
            return Err(gameplay::error(
                ErrorCode::WrongStage,
                format!("{interface} is only available on the gameplay tier"),
            ));
        }
        self.permit(permission)?;
        if is_mutation {
            if self.in_hook {
                return Err(gameplay::error(
                    ErrorCode::WrongStage,
                    format!("{interface} mutation cannot run inside a hook"),
                ));
            }
            if self.in_shutdown {
                return Err(gameplay::error(
                    ErrorCode::WrongStage,
                    format!("{interface} mutation cannot run during shutdown"),
                ));
            }
        }
        Ok(())
    }

    fn require_authoritative_host(&self, op: &str) -> Result<(), types::Error> {
        let is_host = self
            .scope
            .state()
            .phase3a()
            .is_none_or(|h| h.is_authoritative_host());
        if !is_host {
            return Err(denied(format!(
                "{op} is host-authoritative and cannot be called by a co-op client"
            )));
        }
        Ok(())
    }

    fn check_replicated_entity_handle(
        &self,
        handle: coop_net::OwnedHandle,
    ) -> Result<HandleToken, types::Error> {
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| gameplay::error(ErrorCode::NotFound, "invalid handle token"))?;
        let owner = self.scope.owner.clone();
        let state = self.scope.state();
        if state
            .handles()
            .get(&owner, token, owned_handles::HandleKind::ReplicatedEntity)
            .is_err()
        {
            return Err(gameplay::error(
                ErrorCode::NotFound,
                "unknown or foreign replicated-entity handle",
            ));
        }
        Ok(token)
    }
}

impl coop_net::Host for Data {
    fn get_lobby_status(&mut self) -> coop_net::LobbyStatus {
        if self.v03_stage("coop-net", "net.sync", false).is_err() {
            return to_wit_lobby_status(LobbyStatus::default());
        }
        let status = self
            .scope
            .state()
            .phase3a()
            .map(|h| h.lobby_status())
            .unwrap_or_default();
        to_wit_lobby_status(status)
    }

    fn send_to_peer(
        &mut self,
        peer_id: u32,
        channel: String,
        payload: Vec<u8>,
        reliable: bool,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        if peer_id > u32::from(u8::MAX) {
            return Err(invalid_arg(format!(
                "peer-id {peer_id} exceeds maximum valid peer id {}",
                u8::MAX
            )));
        }
        phase3a::validate_net_key("channel", &channel).map_err(invalid_arg)?;
        phase3a::validate_channel_payload(&payload, reliable).map_err(invalid_arg)?;
        let cost = channel.len().saturating_add(payload.len());
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::SendToPeer {
                peer_id,
                channel,
                payload,
                reliable,
            },
        );
        Ok(())
    }

    fn send_to_host(
        &mut self,
        channel: String,
        payload: Vec<u8>,
        reliable: bool,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        phase3a::validate_net_key("channel", &channel).map_err(invalid_arg)?;
        phase3a::validate_channel_payload(&payload, reliable).map_err(invalid_arg)?;
        let cost = channel.len().saturating_add(payload.len());
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::SendToHost {
                channel,
                payload,
                reliable,
            },
        );
        Ok(())
    }

    fn broadcast(
        &mut self,
        channel: String,
        payload: Vec<u8>,
        reliable: bool,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        phase3a::validate_net_key("channel", &channel).map_err(invalid_arg)?;
        phase3a::validate_channel_payload(&payload, reliable).map_err(invalid_arg)?;
        let cost = channel.len().saturating_add(payload.len());
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::Broadcast {
                channel,
                payload,
                reliable,
            },
        );
        Ok(())
    }

    fn set_replicated_state(
        &mut self,
        table_key: String,
        entry_key: String,
        value: Vec<u8>,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        self.require_authoritative_host("set-replicated-state")?;
        phase3a::validate_net_key("table-key", &table_key).map_err(invalid_arg)?;
        phase3a::validate_net_key("entry-key", &entry_key).map_err(invalid_arg)?;
        phase3a::validate_replicated_value(&value).map_err(invalid_arg)?;
        let cost = table_key
            .len()
            .saturating_add(entry_key.len())
            .saturating_add(value.len());
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.can_insert_replicated_state(&owner, &self.id, &table_key, &entry_key) {
            return Err(failed(format!(
                "replicated state entry quota ({}) exceeded",
                phase3a::MAX_REPLICATED_ENTRIES_PER_MOD
            )));
        }
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::SetReplicatedState {
                table_key,
                entry_key,
                value,
            },
        );
        Ok(())
    }

    fn delete_replicated_state(
        &mut self,
        table_key: String,
        entry_key: String,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        self.require_authoritative_host("delete-replicated-state")?;
        phase3a::validate_net_key("table-key", &table_key).map_err(invalid_arg)?;
        phase3a::validate_net_key("entry-key", &entry_key).map_err(invalid_arg)?;
        let cost = table_key.len().saturating_add(entry_key.len());
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::DeleteReplicatedState {
                table_key,
                entry_key,
            },
        );
        Ok(())
    }

    fn get_replicated_state(&mut self, table_key: String, entry_key: String) -> Option<Vec<u8>> {
        if self.v03_stage("coop-net", "net.sync", false).is_err() {
            return None;
        }
        if phase3a::validate_net_key("table-key", &table_key).is_err()
            || phase3a::validate_net_key("entry-key", &entry_key).is_err()
        {
            return None;
        }
        self.scope
            .state()
            .phase3a()
            .and_then(|h| h.get_replicated_state(&self.id, &table_key, &entry_key))
    }

    fn list_replicated_keys(&mut self, table_key: String) -> Vec<String> {
        if self.v03_stage("coop-net", "net.sync", false).is_err() {
            return Vec::new();
        }
        if phase3a::validate_net_key("table-key", &table_key).is_err() {
            return Vec::new();
        }
        self.scope
            .state()
            .phase3a()
            .map(|h| h.list_replicated_keys(&self.id, &table_key))
            .unwrap_or_default()
    }

    fn register_replicated_entity(
        &mut self,
        spec: coop_net::ReplicatedEntitySpec,
    ) -> Result<coop_net::OwnedHandle, types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        self.require_authoritative_host("register-replicated-entity")?;
        let domain = ReplicatedEntitySpec {
            entity_key: spec.entity_key,
            kind: from_wit_entity_kind(spec.kind),
            pos: from_wit_vec3(spec.pos),
            rot: from_wit_quat(spec.rot),
            vel: from_wit_vec3(spec.vel),
            meta: spec.meta,
        };
        let validated = phase3a::validate_replicated_entity_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        let current = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::ReplicatedEntity);
        if current >= phase3a::MAX_REPLICATED_ENTITIES_PER_MOD {
            return Err(failed(format!(
                "replicated entity quota ({}) exceeded",
                phase3a::MAX_REPLICATED_ENTITIES_PER_MOD
            )));
        }
        if state.has_effective_entity_key(&owner, &self.id, &validated.entity_key) {
            return Err(invalid_arg(format!(
                "replicated entity key {:?} is already registered",
                validated.entity_key
            )));
        }
        let cost = 40usize
            .saturating_add(validated.entity_key.len())
            .saturating_add(validated.meta.len());
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::ReplicatedEntity, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::RegisterReplicatedEntity {
                token,
                spec: validated,
            },
        );
        Ok(coop_net::OwnedHandle {
            token: token.get(),
            kind: coop_net::NetHandleKind::ReplicatedEntity,
        })
    }

    fn update_replicated_entity(
        &mut self,
        handle: coop_net::OwnedHandle,
        pos: types::Vec3,
        rot: v02::vehicles::Quat,
        vel: types::Vec3,
        meta: Option<Vec<u8>>,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        self.require_authoritative_host("update-replicated-entity")?;
        let token = self.check_replicated_entity_handle(handle)?;
        let (pos, rot, vel) = phase3a::validate_replicated_entity_update(
            from_wit_vec3(pos),
            from_wit_quat(rot),
            from_wit_vec3(vel),
            meta.as_deref(),
        )
        .map_err(invalid_arg)?;
        let cost = 40 + meta.as_ref().map_or(0, Vec::len);
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, cost) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state.record_phase3a_command(
            &owner,
            Phase3aCommand::UpdateReplicatedEntity {
                token,
                pos,
                rot,
                vel,
                meta,
            },
        );
        Ok(())
    }

    fn remove_replicated_entity(
        &mut self,
        handle: coop_net::OwnedHandle,
    ) -> Result<(), types::Error> {
        self.v03_stage("coop-net", "net.sync", true)?;
        self.require_authoritative_host("remove-replicated-entity")?;
        let token = self.check_replicated_entity_handle(handle)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.check_net_rate(&self.id, 16) {
            return Err(failed("co-op mod channel rate limit exceeded"));
        }
        state
            .release_handle(&owner, token, owned_handles::HandleKind::ReplicatedEntity)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3a_command(&owner, Phase3aCommand::RemoveReplicatedEntity { token });
        Ok(())
    }

    fn get_replicated_entity(
        &mut self,
        entity_key: String,
    ) -> Option<coop_net::ReplicatedEntityState> {
        if self.v03_stage("coop-net", "net.sync", false).is_err() {
            return None;
        }
        if phase3a::validate_net_key("entity-key", &entity_key).is_err() {
            return None;
        }
        self.scope
            .state()
            .phase3a()
            .and_then(|h| h.get_replicated_entity(&self.id, &entity_key))
            .map(|s| to_wit_entity_state(&s))
    }

    fn list_replicated_entities(&mut self) -> Vec<coop_net::ReplicatedEntityState> {
        if self.v03_stage("coop-net", "net.sync", false).is_err() {
            return Vec::new();
        }
        self.scope
            .state()
            .phase3a()
            .map(|h| {
                h.list_replicated_entities(&self.id)
                    .iter()
                    .map(to_wit_entity_state)
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn from_wit_rgba(c: v02::hud_overlay::Rgba) -> Rgba {
    Rgba {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn from_wit_brush_kind(b: world_builder::TerrainBrushKind) -> TerrainBrushKind {
    match b {
        world_builder::TerrainBrushKind::Raise => TerrainBrushKind::Raise,
        world_builder::TerrainBrushKind::Lower => TerrainBrushKind::Lower,
        world_builder::TerrainBrushKind::Flatten => TerrainBrushKind::Flatten,
        world_builder::TerrainBrushKind::Smooth => TerrainBrushKind::Smooth,
    }
}

impl world_builder::Host for Data {
    fn define_interior_cell(
        &mut self,
        spec: world_builder::InteriorCellSpec,
    ) -> Result<world_builder::OwnedHandle, types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let domain = InteriorCellSpec {
            cell_key: spec.cell_key,
            name: spec.name,
            bounds_min: from_wit_vec3(spec.bounds_min),
            bounds_max: from_wit_vec3(spec.bounds_max),
            ambient_color: from_wit_rgba(spec.ambient_color),
            ambient_intensity: spec.ambient_intensity,
            fog_color: from_wit_rgba(spec.fog_color),
            fog_near: spec.fog_near,
            fog_far: spec.fog_far,
            ambient_audio: spec.ambient_audio,
            default_spawn: SpawnPoint {
                pos: from_wit_vec3(spec.default_spawn.pos),
                yaw: spec.default_spawn.yaw,
            },
            shell_asset: spec.shell_asset,
            allow_fast_travel: spec.allow_fast_travel,
        };
        let validated = phase3b::validate_interior_cell_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        if state.has_effective_interior_cell(&owner, &self.id, &validated.cell_key) {
            return Err(invalid_arg(format!(
                "interior cell {:?} is already defined",
                validated.cell_key
            )));
        }
        let current = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::InteriorCell);
        if current >= phase3b::MAX_INTERIOR_CELLS_PER_MOD {
            return Err(failed(format!(
                "interior cell quota exceeded (max {} per mod)",
                phase3b::MAX_INTERIOR_CELLS_PER_MOD
            )));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::InteriorCell, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::DefineInteriorCell {
                token,
                spec: validated,
            },
        );
        Ok(world_builder::OwnedHandle {
            token: token.get(),
            kind: world_builder::WorldHandleKind::InteriorCell,
        })
    }

    fn register_door_portal(
        &mut self,
        spec: world_builder::DoorPortalSpec,
    ) -> Result<world_builder::OwnedHandle, types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let domain = DoorPortalSpec {
            portal_key: spec.portal_key,
            src_cell: spec.src_cell,
            src_pos: from_wit_vec3(spec.src_pos),
            src_radius: spec.src_radius,
            src_ref: spec.src_ref,
            dst_cell: spec.dst_cell,
            dst_pos: from_wit_vec3(spec.dst_pos),
            dst_yaw: spec.dst_yaw,
            prompt_text: spec.prompt_text,
            visual_asset: spec.visual_asset,
        };
        let validated = phase3b::validate_door_portal_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        if state.has_effective_door_portal(&owner, &self.id, &validated.portal_key) {
            return Err(invalid_arg(format!(
                "door portal {:?} is already registered",
                validated.portal_key
            )));
        }
        if let Some(ref src) = validated.src_cell {
            if !state.has_effective_interior_cell(&owner, &self.id, src) {
                return Err(gameplay::error(
                    ErrorCode::NotFound,
                    format!("unknown src-cell {src:?}"),
                ));
            }
        }
        if let Some(ref dst) = validated.dst_cell {
            if !state.has_effective_interior_cell(&owner, &self.id, dst) {
                return Err(gameplay::error(
                    ErrorCode::NotFound,
                    format!("unknown dst-cell {dst:?}"),
                ));
            }
        }
        let current = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::DoorPortal);
        if current >= phase3b::MAX_DOOR_PORTALS_PER_MOD {
            return Err(failed(format!(
                "door portal quota exceeded (max {} per mod)",
                phase3b::MAX_DOOR_PORTALS_PER_MOD
            )));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::DoorPortal, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::RegisterDoorPortal {
                token,
                spec: validated,
            },
        );
        Ok(world_builder::OwnedHandle {
            token: token.get(),
            kind: world_builder::WorldHandleKind::DoorPortal,
        })
    }

    fn teleport_to_interior(
        &mut self,
        cell_key: String,
        pos: Option<types::Vec3>,
        yaw: Option<f32>,
    ) -> Result<(), types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        phase3b::validate_world_key("cell-key", &cell_key).map_err(invalid_arg)?;
        let pos = match pos {
            Some(v) => {
                let p = from_wit_vec3(v);
                crate::phase2a::validate_vec3(p, "pos").map_err(invalid_arg)?;
                Some(p)
            }
            None => None,
        };
        if let Some(y) = yaw {
            if !y.is_finite() {
                return Err(invalid_arg("yaw must be finite"));
            }
        }
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.has_effective_interior_cell(&owner, &self.id, &cell_key) {
            return Err(gameplay::error(
                ErrorCode::NotFound,
                format!("unknown interior cell {cell_key:?}"),
            ));
        }
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::TeleportToInterior { cell_key, pos, yaw },
        );
        Ok(())
    }

    fn exit_interior(&mut self) -> Result<(), types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.record_phase3b_command(&owner, Phase3bCommand::ExitInterior);
        Ok(())
    }

    fn bake_navmesh_region(
        &mut self,
        spec: world_builder::NavmeshRegionSpec,
    ) -> Result<world_builder::OwnedHandle, types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let domain = NavmeshRegionSpec {
            region_key: spec.region_key,
            cell: spec.cell,
            bounds_min: from_wit_vec3(spec.bounds_min),
            bounds_max: from_wit_vec3(spec.bounds_max),
            surfaces: spec
                .surfaces
                .into_iter()
                .map(|q| NavmeshQuad {
                    p0: from_wit_vec3(q.p0),
                    p1: from_wit_vec3(q.p1),
                    p2: from_wit_vec3(q.p2),
                    p3: from_wit_vec3(q.p3),
                })
                .collect(),
        };
        let validated = phase3b::validate_navmesh_region_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        if state.has_effective_navmesh_region(&owner, &self.id, &validated.region_key) {
            return Err(invalid_arg(format!(
                "navmesh region {:?} is already baked",
                validated.region_key
            )));
        }
        if let Some(ref cell) = validated.cell {
            if !state.has_effective_interior_cell(&owner, &self.id, cell) {
                return Err(gameplay::error(
                    ErrorCode::NotFound,
                    format!("unknown interior cell {cell:?}"),
                ));
            }
        }
        let current = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::NavmeshRegion);
        if current >= phase3b::MAX_NAVMESH_REGIONS_PER_MOD {
            return Err(failed(format!(
                "navmesh region quota exceeded (max {} per mod)",
                phase3b::MAX_NAVMESH_REGIONS_PER_MOD
            )));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::NavmeshRegion, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::BakeNavmeshRegion {
                token,
                spec: validated,
            },
        );
        Ok(world_builder::OwnedHandle {
            token: token.get(),
            kind: world_builder::WorldHandleKind::NavmeshRegion,
        })
    }

    fn clear_navmesh_region(
        &mut self,
        handle: world_builder::OwnedHandle,
    ) -> Result<(), types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        if handle.kind != world_builder::WorldHandleKind::NavmeshRegion {
            return Err(invalid_arg(
                "handle is not a world-builder navmesh-region handle",
            ));
        }
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| invalid_arg("handle token cannot be 0"))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state
            .release_handle(&owner, token, owned_handles::HandleKind::NavmeshRegion)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3b_command(&owner, Phase3bCommand::ClearNavmeshRegion { token });
        Ok(())
    }

    fn set_terrain_sculpt_layer(
        &mut self,
        layer: String,
        spec: world_builder::TerrainSculptSpec,
    ) -> Result<(), types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let layer_name = LayerName::new(&layer).map_err(|e| invalid_arg(e.to_string()))?;
        let domain = TerrainSculptSpec {
            brush: from_wit_brush_kind(spec.brush),
            center: from_wit_vec3(spec.center),
            radius: spec.radius,
            delta_height: spec.delta_height,
            falloff: spec.falloff,
            splat_color: spec.splat_color.map(from_wit_rgba),
        };
        let validated = phase3b::validate_terrain_sculpt_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        if !state.can_insert_sculpt_layer(&owner, &self.id, layer_name.as_str()) {
            return Err(failed(format!(
                "terrain sculpt layer quota exceeded (max {} per mod)",
                phase3b::MAX_TERRAIN_SCULPT_LAYERS_PER_MOD
            )));
        }
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::SetTerrainSculptLayer {
                layer: layer_name,
                spec: validated,
            },
        );
        Ok(())
    }

    fn clear_terrain_sculpt_layer(&mut self, layer: String) -> Result<(), types::Error> {
        self.v03_stage("world-builder", "world.build", true)?;
        let layer_name = LayerName::new(&layer).map_err(|e| invalid_arg(e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.record_phase3b_command(
            &owner,
            Phase3bCommand::ClearTerrainSculptLayer { layer: layer_name },
        );
        Ok(())
    }
}

impl render_fx::Host for Data {
    fn register_post_shader(
        &mut self,
        spec: render_fx::PostShaderSpec,
    ) -> Result<render_fx::OwnedHandle, types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        let domain = PostShaderSpec {
            shader_key: spec.shader_key,
            wgsl_source: spec.wgsl_source,
            priority: spec.priority,
            params: spec.params,
        };
        let validated = phase3c::validate_post_shader_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        if state.has_effective_post_shader(&owner, &self.id, &validated.shader_key) {
            return Err(invalid_arg(format!(
                "post-shader {:?} is already registered",
                validated.shader_key
            )));
        }
        let owner_count = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::PostShader);
        if owner_count >= phase3c::MAX_POST_SHADERS_PER_MOD {
            return Err(failed(format!(
                "post-shader quota exceeded (max {} per mod)",
                phase3c::MAX_POST_SHADERS_PER_MOD
            )));
        }
        let global_count = state
            .handles()
            .kind_len(owned_handles::HandleKind::PostShader);
        if global_count >= phase3c::MAX_GLOBAL_POST_SHADERS {
            return Err(failed(format!(
                "global post-shader quota exceeded (max {})",
                phase3c::MAX_GLOBAL_POST_SHADERS
            )));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::PostShader, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::RegisterPostShader {
                token,
                spec: validated,
            },
        );
        Ok(render_fx::OwnedHandle {
            token: token.get(),
            kind: render_fx::RenderFxHandleKind::PostShader,
        })
    }

    fn update_post_shader_uniforms(
        &mut self,
        handle: render_fx::OwnedHandle,
        params: Vec<f32>,
        enabled: bool,
    ) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if handle.kind != render_fx::RenderFxHandleKind::PostShader {
            return Err(invalid_arg("handle is not a render-fx post-shader handle"));
        }
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| invalid_arg("handle token cannot be 0"))?;
        let validated = phase3c::validate_params(&params).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .handles()
            .get(&owner, token, owned_handles::HandleKind::PostShader)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::UpdatePostShaderUniforms {
                token,
                params: validated,
                enabled,
            },
        );
        Ok(())
    }

    fn remove_post_shader(&mut self, handle: render_fx::OwnedHandle) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if handle.kind != render_fx::RenderFxHandleKind::PostShader {
            return Err(invalid_arg("handle is not a render-fx post-shader handle"));
        }
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| invalid_arg("handle token cannot be 0"))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .release_handle(&owner, token, owned_handles::HandleKind::PostShader)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3c_command(&owner, Phase3cCommand::RemovePostShader { token });
        Ok(())
    }

    fn create_render_camera(
        &mut self,
        spec: render_fx::RenderCameraSpec,
    ) -> Result<render_fx::OwnedHandle, types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        let domain = RenderCameraSpec {
            camera_key: spec.camera_key,
            pos: from_wit_vec3(spec.pos),
            rot: from_wit_quat(spec.rot),
            fov_deg: spec.fov_deg,
            width: spec.width,
            height: spec.height,
            update_hz: spec.update_hz,
        };
        let validated = phase3c::validate_render_camera_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        if state.has_effective_render_camera(&owner, &self.id, &validated.camera_key) {
            return Err(invalid_arg(format!(
                "render-camera {:?} is already registered",
                validated.camera_key
            )));
        }
        let owner_count = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::RenderCamera);
        if owner_count >= phase3c::MAX_RENDER_CAMERAS_PER_MOD {
            return Err(failed(format!(
                "render-camera quota exceeded (max {} per mod)",
                phase3c::MAX_RENDER_CAMERAS_PER_MOD
            )));
        }
        let global_count = state
            .handles()
            .kind_len(owned_handles::HandleKind::RenderCamera);
        if global_count >= phase3c::MAX_GLOBAL_RENDER_CAMERAS {
            return Err(failed(format!(
                "global render-camera quota exceeded (max {})",
                phase3c::MAX_GLOBAL_RENDER_CAMERAS
            )));
        }
        let token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::RenderCamera, 0),
                std::collections::BTreeSet::new(),
            )
            .map_err(scope_error)?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::CreateRenderCamera {
                token,
                spec: validated,
            },
        );
        Ok(render_fx::OwnedHandle {
            token: token.get(),
            kind: render_fx::RenderFxHandleKind::RenderCamera,
        })
    }

    fn update_render_camera(
        &mut self,
        handle: render_fx::OwnedHandle,
        pos: types::Vec3,
        rot: v02::vehicles::Quat,
        fov_deg: f32,
        enabled: bool,
    ) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if handle.kind != render_fx::RenderFxHandleKind::RenderCamera {
            return Err(invalid_arg("handle is not a render-fx render-camera handle"));
        }
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| invalid_arg("handle token cannot be 0"))?;
        let pos = from_wit_vec3(pos);
        crate::phase2a::validate_vec3(pos, "pos").map_err(invalid_arg)?;
        let rot = phase3c::validate_quat("rot", from_wit_quat(rot)).map_err(invalid_arg)?;
        if !fov_deg.is_finite()
            || !(phase3c::MIN_RTT_FOV_DEG..=phase3c::MAX_RTT_FOV_DEG).contains(&fov_deg)
        {
            return Err(invalid_arg(format!(
                "fov-deg must be in {}..={}",
                phase3c::MIN_RTT_FOV_DEG,
                phase3c::MAX_RTT_FOV_DEG
            )));
        }
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .handles()
            .get(&owner, token, owned_handles::HandleKind::RenderCamera)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::UpdateRenderCamera {
                token,
                pos,
                rot,
                fov_deg,
                enabled,
            },
        );
        Ok(())
    }

    fn bind_render_camera_to_hud(
        &mut self,
        cam_handle: render_fx::OwnedHandle,
        rect: render_fx::HudRttSpec,
    ) -> Result<render_fx::OwnedHandle, types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if cam_handle.kind != render_fx::RenderFxHandleKind::RenderCamera {
            return Err(invalid_arg(
                "cam-handle is not a render-fx render-camera handle",
            ));
        }
        let cam_token = HandleToken::new(cam_handle.token)
            .ok_or_else(|| invalid_arg("cam-handle token cannot be 0"))?;
        let domain = HudRttSpec {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            border_color: rect.border_color.map(from_wit_rgba),
            border_width: rect.border_width,
            z_order: rect.z_order,
            label: rect.label,
        };
        let validated = phase3c::validate_hud_rtt_spec(&domain).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .handles()
            .get(&owner, cam_token, owned_handles::HandleKind::RenderCamera)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        let current = state
            .handles()
            .owner_kind_len(&owner, owned_handles::HandleKind::HudRtt);
        if current >= phase3c::MAX_HUD_RTTS_PER_MOD {
            return Err(failed(format!(
                "hud-rtt quota exceeded (max {} per mod)",
                phase3c::MAX_HUD_RTTS_PER_MOD
            )));
        }
        let mut deps = std::collections::BTreeSet::new();
        deps.insert(cam_token);
        let hud_token = state
            .insert_handle(
                &owner,
                OwnedResource::new(owned_handles::HandleKind::HudRtt, 0),
                deps,
            )
            .map_err(scope_error)?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::BindRenderCameraToHud {
                hud_token,
                cam_token,
                rect: validated,
            },
        );
        Ok(render_fx::OwnedHandle {
            token: hud_token.get(),
            kind: render_fx::RenderFxHandleKind::HudRtt,
        })
    }

    fn bind_render_camera_to_mesh(
        &mut self,
        cam_handle: render_fx::OwnedHandle,
        mesh_handle: v02::modifier_types::OwnedHandle,
        part_name: Option<String>,
    ) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if cam_handle.kind != render_fx::RenderFxHandleKind::RenderCamera {
            return Err(invalid_arg(
                "cam-handle is not a render-fx render-camera handle",
            ));
        }
        if mesh_handle.kind != v02::modifier_types::HandleKind::MeshInstance {
            return Err(invalid_arg("mesh-handle must have kind mesh-instance"));
        }
        let cam_token = HandleToken::new(cam_handle.token)
            .ok_or_else(|| invalid_arg("cam-handle token cannot be 0"))?;
        let mesh_token = HandleToken::new(mesh_handle.token)
            .ok_or_else(|| invalid_arg("mesh-handle token cannot be 0"))?;
        let part_name = phase3c::validate_part_name(&part_name).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .handles()
            .get(&owner, cam_token, owned_handles::HandleKind::RenderCamera)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state
            .handles()
            .get(&owner, mesh_token, owned_handles::HandleKind::MeshInstance)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::BindRenderCameraToMesh {
                cam_token,
                mesh_token,
                part_name,
            },
        );
        Ok(())
    }

    fn destroy_render_camera(
        &mut self,
        handle: render_fx::OwnedHandle,
    ) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        if handle.kind != render_fx::RenderFxHandleKind::RenderCamera {
            return Err(invalid_arg("handle is not a render-fx render-camera handle"));
        }
        let token = HandleToken::new(handle.token)
            .ok_or_else(|| invalid_arg("handle token cannot be 0"))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        state
            .release_handle(&owner, token, owned_handles::HandleKind::RenderCamera)
            .map_err(|e| scope_error(ScopeError::Handle(e)))?;
        state.record_phase3c_command(&owner, Phase3cCommand::DestroyRenderCamera { token });
        Ok(())
    }

    fn set_material_override_layer(
        &mut self,
        layer: String,
        spec: render_fx::MaterialOverrideSpec,
    ) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        let layer_name = LayerName::new(&layer).map_err(|e| invalid_arg(e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        state.drain_finished_phase2a_handles();
        let target = match spec.target {
            render_fx::MaterialTarget::WorldRef(id) => MaterialTarget::WorldRef(id),
            render_fx::MaterialTarget::MeshHandle(h) => {
                if h.kind != v02::modifier_types::HandleKind::MeshInstance {
                    return Err(invalid_arg(
                        "material target mesh-handle must have kind mesh-instance",
                    ));
                }
                let token = HandleToken::new(h.token)
                    .ok_or_else(|| invalid_arg("mesh-handle token cannot be 0"))?;
                state
                    .handles()
                    .get(&owner, token, owned_handles::HandleKind::MeshInstance)
                    .map_err(|e| scope_error(ScopeError::Handle(e)))?;
                MaterialTarget::MeshHandle(token)
            }
            render_fx::MaterialTarget::Form(id) => MaterialTarget::Form(id),
            render_fx::MaterialTarget::GlobalWetness => MaterialTarget::GlobalWetness,
        };
        let domain = MaterialOverrideSpec {
            target,
            roughness_scale: spec.roughness_scale,
            metallic_override: spec.metallic_override,
            wetness: spec.wetness,
            snow_amount: spec.snow_amount,
            emissive_color: spec.emissive_color.map(from_wit_rgba),
            emissive_pulse_hz: spec.emissive_pulse_hz,
            hologram_dissolve: spec.hologram_dissolve,
        };
        let validated = phase3c::validate_material_override_spec(&domain).map_err(invalid_arg)?;
        if !state.can_insert_material_layer(&owner, &self.id, layer_name.as_str()) {
            return Err(failed(format!(
                "material override layer quota exceeded (max {} per mod)",
                phase3c::MAX_MATERIAL_LAYERS_PER_MOD
            )));
        }
        let scope_target = format!("{MATERIAL_LAYER_TARGET_PREFIX}.{}", layer_name.as_str());
        state
            .upsert_layers(
                &owner,
                0,
                vec![crate::modifiers::LayerRow {
                    target: scope_target,
                    name: layer_name.clone(),
                    layer: crate::modifiers::Layer {
                        priority: 0,
                        weight: 1.0,
                        mode: crate::modifiers::BlendMode::Override,
                        value: 1.0,
                    },
                }],
            )
            .map_err(scope_error)?;
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::SetMaterialOverrideLayer {
                layer: layer_name,
                spec: validated,
            },
        );
        Ok(())
    }

    fn clear_material_override_layer(&mut self, layer: String) -> Result<(), types::Error> {
        self.v03_stage("render-fx", "render.shader", true)?;
        let layer_name = LayerName::new(&layer).map_err(|e| invalid_arg(e.to_string()))?;
        let owner = self.scope.owner.clone();
        let mut state = self.scope.state();
        let _ = state.clear_layer_prefix(&owner, MATERIAL_LAYER_TARGET_PREFIX, &layer_name);
        state.record_phase3c_command(
            &owner,
            Phase3cCommand::ClearMaterialOverrideLayer { layer: layer_name },
        );
        Ok(())
    }
}

fn from_wit_event_kind_v03(kind: events_v03::EventKindV03) -> EventKindV03 {
    match kind {
        events_v03::EventKindV03::NetMessage => EventKindV03::NetMessage,
        events_v03::EventKindV03::ReplicatedStateChanged => EventKindV03::ReplicatedStateChanged,
        events_v03::EventKindV03::ReplicatedEntityUpdated => EventKindV03::ReplicatedEntityUpdated,
        events_v03::EventKindV03::PeerJoined => EventKindV03::PeerJoined,
        events_v03::EventKindV03::PeerLeft => EventKindV03::PeerLeft,
        events_v03::EventKindV03::PortalTraversed => EventKindV03::PortalTraversed,
        events_v03::EventKindV03::InteropTopic => EventKindV03::InteropTopic,
    }
}

impl mod_interop::Host for Data {
    async fn export_function(
        &mut self,
        fn_name: String,
        schema_hint: String,
    ) -> Result<(), types::Error> {
        self.v03_stage("mod-interop", "interop.export", true)?;
        phase3d::validate_interop_key("fn-name", &fn_name).map_err(invalid_arg)?;
        phase3d::validate_schema_hint(&schema_hint).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope
            .state()
            .interop_export_function(&owner, fn_name, schema_hint)
            .map_err(failed)
    }

    async fn unexport_function(&mut self, fn_name: String) -> Result<(), types::Error> {
        self.v03_stage("mod-interop", "interop.export", true)?;
        phase3d::validate_interop_key("fn-name", &fn_name).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope
            .state()
            .interop_unexport_function(&owner, &fn_name)
            .map_err(|msg| gameplay::error(ErrorCode::NotFound, msg))
    }

    async fn publish_topic(
        &mut self,
        topic: String,
        payload: Vec<u8>,
    ) -> Result<u32, types::Error> {
        self.v03_stage("mod-interop", "interop.export", true)?;
        phase3d::validate_interop_key("topic", &topic).map_err(invalid_arg)?;
        phase3d::validate_interop_payload("publish-topic", &payload).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope
            .state()
            .interop_publish_topic(&owner, topic, payload)
            .map_err(failed)
    }

    async fn subscribe_topic(
        &mut self,
        publisher_mod_id: String,
        topic: String,
    ) -> Result<(), types::Error> {
        self.v03_stage("mod-interop", "interop.call", true)?;
        crate::validate_id(&publisher_mod_id)
            .map_err(|e| invalid_arg(e.to_string()))?;
        phase3d::validate_interop_key("topic", &topic).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope
            .state()
            .interop_subscribe_topic(&owner, publisher_mod_id, topic)
            .map_err(failed)
    }

    async fn unsubscribe_topic(
        &mut self,
        publisher_mod_id: String,
        topic: String,
    ) -> Result<(), types::Error> {
        self.v03_stage("mod-interop", "interop.call", true)?;
        crate::validate_id(&publisher_mod_id)
            .map_err(|e| invalid_arg(e.to_string()))?;
        phase3d::validate_interop_key("topic", &topic).map_err(invalid_arg)?;
        let owner = self.scope.owner.clone();
        self.scope
            .state()
            .interop_unsubscribe_topic(&owner, &publisher_mod_id, &topic)
            .map_err(|msg| gameplay::error(ErrorCode::NotFound, msg))
    }

    async fn call_mod(
        &mut self,
        target_mod_id: String,
        fn_name: String,
        payload: Vec<u8>,
    ) -> Result<Vec<u8>, types::Error> {
        // Fuel-carved override is installed via `linker_v03` `func_wrap_async`;
        // this fallback keeps the trait impl complete and safe.
        self.v03_stage("mod-interop", "interop.call", true)?;
        crate::validate_id(&target_mod_id).map_err(|e| invalid_arg(e.to_string()))?;
        phase3d::validate_interop_key("fn-name", &fn_name).map_err(invalid_arg)?;
        phase3d::validate_interop_payload("call-mod", &payload).map_err(invalid_arg)?;
        let cost = target_mod_id
            .len()
            .saturating_add(fn_name.len())
            .saturating_add(payload.len());
        if !self.scope.state().interop_mut().check_call_rate(&self.id, cost) {
            return Err(failed("interop call-mod rate limit exceeded"));
        }
        let caller_id = self.id.clone();
        let (result, _) = self
            .bridge
            .request(move |host, game| {
                host.invoke_interop_call(
                    caller_id,
                    target_mod_id,
                    fn_name,
                    payload,
                    super::CALL_FUEL,
                    game,
                )
            })
            .await;
        result
    }

    async fn list_mod_exports(
        &mut self,
        target_mod_id: Option<String>,
    ) -> Vec<mod_interop::ExportedFnInfo> {
        if self.v03_stage("mod-interop", "interop.call", false).is_err() {
            return Vec::new();
        }
        self.scope
            .state()
            .interop_list_exports(target_mod_id.as_deref())
            .into_iter()
            .map(|e| mod_interop::ExportedFnInfo {
                mod_id: e.mod_id,
                fn_name: e.fn_name,
                schema_hint: e.schema_hint,
            })
            .collect()
    }

    async fn list_loaded_mods(&mut self) -> Vec<mod_interop::LoadedModInfo> {
        if self.v03_stage("mod-interop", "interop.call", false).is_err() {
            return Vec::new();
        }
        let versions = self.loaded.read().unwrap();
        let apis = self.loaded_api.read().unwrap();
        versions
            .iter()
            .map(|(mod_id, version)| mod_interop::LoadedModInfo {
                mod_id: mod_id.clone(),
                version: version.clone(),
                api: apis
                    .get(mod_id)
                    .map_or("0.1", |a| a.as_str())
                    .to_owned(),
            })
            .collect()
    }
}

/// Fuel-carved `mod-interop.call-mod` linker wrapper so nested cross-mod calls
/// cannot amplify total turn fuel beyond the caller's remaining budget.
pub(super) async fn call_mod_with_fuel(
    store: &mut wasmtime::StoreContextMut<'_, Data>,
    target_mod_id: String,
    fn_name: String,
    payload: Vec<u8>,
) -> Result<Vec<u8>, types::Error> {
    store
        .data()
        .v03_stage("mod-interop", "interop.call", true)?;
    crate::validate_id(&target_mod_id).map_err(|e| invalid_arg(e.to_string()))?;
    phase3d::validate_interop_key("fn-name", &fn_name).map_err(invalid_arg)?;
    phase3d::validate_interop_payload("call-mod", &payload).map_err(invalid_arg)?;
    let caller_id = store.data().id.clone();
    let cost = target_mod_id
        .len()
        .saturating_add(fn_name.len())
        .saturating_add(payload.len());
    if !store
        .data()
        .scope
        .state()
        .interop_mut()
        .check_call_rate(&caller_id, cost)
    {
        return Err(failed("interop call-mod rate limit exceeded"));
    }
    let caller_remaining = store.get_fuel().unwrap_or(0);
    if caller_remaining < phase3d::MIN_INTEROP_CALL_FUEL {
        return Err(failed("insufficient caller fuel for interop call"));
    }
    let callee_budget = caller_remaining.min(super::CALL_FUEL);
    let bridge = store.data().bridge.clone();
    let (result, callee_used) = bridge
        .request(move |host, game| {
            host.invoke_interop_call(
                caller_id,
                target_mod_id,
                fn_name,
                payload,
                callee_budget,
                game,
            )
        })
        .await;
    let remaining_after = caller_remaining.saturating_sub(callee_used);
    let _ = store.set_fuel(remaining_after);
    result
}

impl events_v03::Host for Data {
    fn subscribe_v03(&mut self, kind: events_v03::EventKindV03) {
        if self.v03_stage("events-v03", "events", true).is_err() {
            return;
        }
        self.extensions.events_v03_mask |= from_wit_event_kind_v03(kind).bit();
    }

    fn unsubscribe_v03(&mut self, kind: events_v03::EventKindV03) {
        if self.v03_stage("events-v03", "events", true).is_err() {
            return;
        }
        self.extensions.events_v03_mask &= !from_wit_event_kind_v03(kind).bit();
    }
}
