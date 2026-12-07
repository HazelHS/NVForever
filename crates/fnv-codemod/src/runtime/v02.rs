//! API 0.2 host bindings: the `code-mod-host-v02` world and `mod-scope`.
//!
//! The 0.1 interfaces are mapped onto the existing generated modules, so a
//! 0.2 store reuses every 0.1 host implementation unchanged.

use super::{gameplay, types, Data, ErrorCode};
use crate::modifiers::LayerName;
use crate::owned_handles::{self, HandleToken};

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

pub(super) use nvforever::api0_2_0::{mod_scope, modifier_types};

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
