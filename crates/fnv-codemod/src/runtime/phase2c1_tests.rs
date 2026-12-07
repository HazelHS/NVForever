//! Code-mod API 0.2 Phase 2C.1 3-way parity tests (`Rust == Luau == QuickJS`):
//! `quests-world`, `rpg-economy`, `status-effects`, `terminal-choice`,
//! `effect-tick`, `effect-end`, permission denials, `api == "0.1"` non-leak,
//! lifecycle retirement, and `.nvfsave` `codemod_world_v1` cap enforcement.

use super::{gameplay_tests::WorldFixture, tests::host, *};
use crate::phase2b::{EffectEndReason, EventV02};
use crate::phase2c1::{Phase2c1Action, Phase2c1Command, Phase2c1Host};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

const P2C1_WASM: &[u8] =
    include_bytes!("../../tests/fixtures/rust-sdk-v02-p2c1/p2c1_fixture.wasm");
const P2C1_LUAU: &str = include_str!("../../tests/fixtures/rust-sdk-v02-p2c1/p2c1.luau");
const P2C1_JS: &str = include_str!("../../tests/fixtures/rust-sdk-v02-p2c1/p2c1.js");
const ID: &str = "p2c1-parity";

#[derive(Default)]
struct RecordingPhase2c1Host {
    actions: Mutex<Vec<Phase2c1Action>>,
}

impl RecordingPhase2c1Host {
    fn snapshot(&self) -> Vec<Phase2c1Action> {
        self.actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Phase2c1Host for RecordingPhase2c1Host {
    fn apply_actions(&self, actions: &[Phase2c1Action]) {
        self.actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(actions.iter().cloned());
    }
}

#[derive(Clone, Copy, Debug)]
enum Guest {
    Rust,
    Luau,
    Js,
}

fn p2c1_package(dir: &Path, id: &str, guest: Guest, permissions: &str) -> Package {
    let runtime = match guest {
        Guest::Rust => {
            fs::write(dir.join("mod.wasm"), P2C1_WASM).unwrap();
            "component = \"mod.wasm\"".to_owned()
        }
        Guest::Luau => {
            fs::write(dir.join("main.luau"), P2C1_LUAU).unwrap();
            "runtime = \"luau\"\nscripts = [\"main.luau\"]".to_owned()
        }
        Guest::Js => {
            fs::write(dir.join("main.js"), P2C1_JS).unwrap();
            "runtime = \"js\"\nscripts = [\"main.js\"]".to_owned()
        }
    };
    fs::write(
        dir.join("codemod.toml"),
        format!(
            r#"id = "{id}"
name = "Phase 2C.1 parity"
version = "1.0.0"
api = "0.2"
{runtime}
authors = ["Test"]
license = "MIT"
description = "Phase 2C.1 3-way parity fixture"
permissions = [{permissions}]
function-prefix = "P2c1_"
"#
        ),
    )
    .unwrap();
    Package::open(dir).unwrap()
}

fn normalize_commands(actions: &[Phase2c1Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| match a {
            Phase2c1Action::Command(cmd) => Some(match cmd {
                Phase2c1Command::RegisterQuest { spec, .. } => {
                    format!("quest:{}:{}:{}", spec.quest_key, spec.title, spec.active)
                }
                Phase2c1Command::SetQuestStage {
                    quest_key,
                    stage,
                    log_entry,
                    ..
                } => format!(
                    "stage:{quest_key}:{stage}:{}",
                    log_entry.as_deref().unwrap_or("")
                ),
                Phase2c1Command::SetQuestObjective {
                    quest_key,
                    obj_id,
                    text,
                    state,
                    ..
                } => format!("obj:{quest_key}:{obj_id}:{text}:{state:?}"),
                Phase2c1Command::RegisterMapMarker { spec, .. } => {
                    format!(
                        "marker:{}:{:08x}:{}:{}",
                        spec.marker_key, spec.worldspace, spec.name, spec.discovered
                    )
                }
                Phase2c1Command::DefineRecipe { spec, .. } => {
                    format!(
                        "recipe:{}:{:?}:{:08x}x{}",
                        spec.recipe_key, spec.station, spec.output.item, spec.output.count
                    )
                }
                Phase2c1Command::RegisterVendor { spec, .. } => {
                    format!("vendor:{:08x}:caps={}:n={}", spec.npc, spec.caps, spec.stock.len())
                }
                Phase2c1Command::OpenBarter { npc, .. } => format!("barter:{npc:08x}"),
                Phase2c1Command::DefineNote { spec, .. } => {
                    format!(
                        "note:{}:{}:{}",
                        spec.note_key,
                        spec.title,
                        spec.audio_asset.as_deref().unwrap_or("")
                    )
                }
                Phase2c1Command::OpenTerminal { spec, .. } => {
                    format!("term_open:{}:{}:{}", spec.page_id, spec.title, spec.entries.len())
                }
                Phase2c1Command::CloseTerminal { .. } => "term_close".to_string(),
                Phase2c1Command::DefineEffect { spec, .. } => {
                    format!(
                        "effect_def:{}:{:?}:mods={}",
                        spec.effect_key,
                        spec.category,
                        spec.modifiers.len()
                    )
                }
                Phase2c1Command::ApplyEffect {
                    actor,
                    effect_key,
                    duration_secs,
                    magnitude,
                    ..
                } => format!("effect_apply:{actor:08x}:{effect_key}:{duration_secs:.0}:{magnitude:.1}"),
                Phase2c1Command::ClearEffect {
                    actor, effect_key, ..
                } => format!("effect_clear:{actor:08x}:{effect_key}"),
            }),
            Phase2c1Action::Scope(_) => None,
        })
        .collect()
}

fn run_guest(guest: Guest) -> (Vec<String>, bool, bool) {
    let dir = tempfile::tempdir().unwrap();
    let pkg = p2c1_package(dir.path(), ID, guest, r#""events", "content.define""#);
    let fixture = WorldFixture::new();
    let mut h = host();
    let rec = Arc::new(RecordingPhase2c1Host::default());
    h.set_phase2c1_host(Arc::clone(&rec) as Arc<dyn Phase2c1Host>)
        .unwrap();
    let mut g = fixture.game();
    h.load_package_in_game(&pkg, dir.path(), None, &mut g)
        .unwrap();

    h.dispatch_event_v02(
        Some(&mut g),
        EventV02::TerminalChoice {
            owner_mod_id: Some(ID.to_string()),
            terminal: 1,
            page_id: "root".to_string(),
            choice_id: "accept".to_string(),
        },
    );
    h.dispatch_event_v02(
        Some(&mut g),
        EventV02::EffectTick {
            owner_mod_id: Some(ID.to_string()),
            actor: 0x14,
            effect_key: "e_overdrive".to_string(),
            magnitude: 1.0,
            remaining_secs: 55.0,
        },
    );
    h.dispatch_event_v02(
        Some(&mut g),
        EventV02::EffectEnd {
            owner_mod_id: Some(ID.to_string()),
            actor: 0x14,
            effect_key: "e_overdrive".to_string(),
            reason: EffectEndReason::Expired,
        },
    );

    let still_loaded = h.mods.iter().any(|m| m.id == ID);

    let _ = h.unload_in_game(ID, &mut g);
    let actions = rec.snapshot();
    let retired = actions
        .iter()
        .any(|a| matches!(a, Phase2c1Action::Scope(ScopeEvent::OwnerRetired { .. })));

    (normalize_commands(&actions), still_loaded, retired)
}

#[test]
fn phase2c1_three_way_rust_luau_js_parity_and_retirement() {
    let (rust_cmds, rust_ok, rust_ret) = run_guest(Guest::Rust);
    let (luau_cmds, luau_ok, luau_ret) = run_guest(Guest::Luau);
    let (js_cmds, js_ok, js_ret) = run_guest(Guest::Js);

    assert!(!rust_cmds.is_empty());
    assert_eq!(rust_cmds, luau_cmds, "Rust vs Luau Phase 2C.1 command trace mismatch");
    assert_eq!(rust_cmds, js_cmds, "Rust vs QuickJS Phase 2C.1 command trace mismatch");
    assert!(rust_ok && luau_ok && js_ok, "all 3 guests must survive v02 event dispatch without trapping");
    assert!(rust_ret && luau_ret && js_ret, "all 3 guests must emit OwnerRetired on unload");
}

#[test]
fn phase2c1_api_01_does_not_leak_new_globals_and_denies_without_permission() {
    // 1. api = "0.1" Luau and JS must NOT expose quests_world / rpg_economy / status_effects.
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.luau"),
        r#"
function on_init()
    assert(quests_world == nil, "quests_world leaked into 0.1")
    assert(rpg_economy == nil, "rpg_economy leaked into 0.1")
    assert(status_effects == nil, "status_effects leaked into 0.1")
end
"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("codemod.toml"),
        r#"id = "v01-luau-noleak"
name = "0.1 noleak"
version = "1.0.0"
api = "0.1"
runtime = "luau"
scripts = ["main.luau"]
authors = ["Test"]
license = "MIT"
description = "0.1 non-leak check"
permissions = []
function-prefix = "Nl_"
"#,
    )
    .unwrap();
    let pkg_luau = Package::open(dir.path()).unwrap();
    let fixture = WorldFixture::new();
    let mut h = host();
    let mut g = fixture.game();
    h.load_package_in_game(&pkg_luau, dir.path(), None, &mut g)
        .unwrap();

    // 2. api = "0.2" without `content.define` must fail permission checks cleanly.
    let dir2 = tempfile::tempdir().unwrap();
    fs::write(
        dir2.path().join("main.luau"),
        r#"
function on_init()
    local h, err = quests_world.register_quest({ quest_key = "q", title = "Q" })
    assert(h == nil and err ~= nil and err.code == "denied", "expected denied")
    local h2, err2 = status_effects.define_effect({ effect_key = "e", name = "E", category = "buff", modifiers = {} })
    assert(h2 == nil and err2 ~= nil and err2.code == "denied", "expected denied")
end
"#,
    )
    .unwrap();
    fs::write(
        dir2.path().join("codemod.toml"),
        r#"id = "v02-perm-deny"
name = "0.2 perm deny"
version = "1.0.0"
api = "0.2"
runtime = "luau"
scripts = ["main.luau"]
authors = ["Test"]
license = "MIT"
description = "permission check"
permissions = []
function-prefix = "Nl_"
"#,
    )
    .unwrap();
    let pkg_deny = Package::open(dir2.path()).unwrap();
    h.load_package_in_game(&pkg_deny, dir2.path(), None, &mut g)
        .unwrap();
}

#[test]
fn codemod_world_v1_rejects_oversized_or_bad_version_payloads() {
    let bad_ver = r#"{"format":"nvf.save.body/1","game":{},"engine":{"format":"nvf.engine/1"},"codemod_world_v1":{"version":99}}"#;
    let res: Result<fnv_save::SaveBody<serde_json::Value>, _> = serde_json::from_str(bad_ver);
    assert!(res.is_err(), "unsupported codemod_world_v1 version must fail");

    let bad_eff = r#"{"format":"nvf.save.body/1","game":{},"engine":{"format":"nvf.engine/1"},"codemod_world_v1":{"version":1,"active_effects":[{"mod_id":"m","effect_key":"e","actor_ref":0,"magnitude":1.0,"remaining_secs":10.0}]}}"#;
    let res2: Result<fnv_save::SaveBody<serde_json::Value>, _> = serde_json::from_str(bad_eff);
    assert!(res2.is_err(), "zero actor_ref in codemod_world_v1 must fail");
}

#[test]
fn js_v01_non_leak_and_v02_permission_and_input_validation() {
    // 1. QuickJS api = "0.1" must NOT see Phase 2C.1 namespaces.
    let dir1 = tempfile::tempdir().unwrap();
    fs::write(
        dir1.path().join("main.js"),
        r#"
function onInit() {
    if (typeof nvforever.questsWorld !== "undefined") throw new Error("questsWorld leaked into 0.1");
    if (typeof nvforever.rpgEconomy !== "undefined") throw new Error("rpgEconomy leaked into 0.1");
    if (typeof nvforever.statusEffects !== "undefined") throw new Error("statusEffects leaked into 0.1");
}
"#,
    )
    .unwrap();
    fs::write(
        dir1.path().join("codemod.toml"),
        r#"id = "v01-js-noleak"
name = "0.1 js noleak"
version = "1.0.0"
api = "0.1"
runtime = "js"
scripts = ["main.js"]
authors = ["Test"]
license = "MIT"
description = "0.1 js non-leak"
permissions = []
function-prefix = "Jn_"
"#,
    )
    .unwrap();
    let pkg1 = Package::open(dir1.path()).unwrap();
    let fixture = WorldFixture::new();
    let mut h = host();
    let p2c1 = Arc::new(RecordingPhase2c1Host::default());
    h.set_phase2c1_host(p2c1.clone()).unwrap();
    let mut g = fixture.game();
    h.load_package_in_game(&pkg1, dir1.path(), None, &mut g)
        .unwrap();

    // 2. QuickJS api = "0.2" without permissions denies all three Phase 2C.1 namespaces.
    let dir2 = tempfile::tempdir().unwrap();
    fs::write(
        dir2.path().join("main.js"),
        r#"
function onInit() {
    let denied = 0;
    try { nvforever.questsWorld.registerQuest({ questKey: "q", title: "Q" }); } catch (e) { denied++; }
    try { nvforever.rpgEconomy.defineNote({ noteKey: "n", title: "N", text: "T" }); } catch (e) { denied++; }
    try { nvforever.statusEffects.defineEffect({ effectKey: "e", name: "E", category: "buff", modifiers: [] }); } catch (e) { denied++; }
    if (denied !== 3) throw new Error("expected 3 permission denials, got " + denied);
}
"#,
    )
    .unwrap();
    fs::write(
        dir2.path().join("codemod.toml"),
        r#"id = "v02-js-deny"
name = "0.2 js deny"
version = "1.0.0"
api = "0.2"
runtime = "js"
scripts = ["main.js"]
authors = ["Test"]
license = "MIT"
description = "0.2 js perm deny"
permissions = []
function-prefix = "Jd_"
"#,
    )
    .unwrap();
    let pkg2 = Package::open(dir2.path()).unwrap();
    h.load_package_in_game(&pkg2, dir2.path(), None, &mut g)
        .unwrap();

    // 3. QuickJS api = "0.2" with permissions rejects out-of-range priority/iconKind/target
    //    and accepts snake_case required_skill.
    let dir3 = tempfile::tempdir().unwrap();
    fs::write(
        dir3.path().join("main.js"),
        r#"
function onInit() {
    const qh = nvforever.questsWorld.registerQuest({ questKey: "q_ok", title: "OK" });
    let rejected = 0;
    try { nvforever.questsWorld.registerQuest({ questKey: "q_bad", title: "Bad", priority: 300 }); } catch (e) { rejected++; }
    try { nvforever.questsWorld.registerMapMarker({ markerKey: "m_bad", worldspace: 0xDA726, position: [0,0,0], name: "Bad", iconKind: 99 }); } catch (e) { rejected++; }
    try { nvforever.questsWorld.setQuestObjective("q_ok", 1, "Bad", -1.5, "active"); } catch (e) { rejected++; }
    if (rejected !== 3) throw new Error("expected 3 input rejections, got " + rejected);

    nvforever.rpgEconomy.defineRecipe({
        recipe_key: "r_snake",
        name: "Snake Skill Recipe",
        station: "workbench",
        ingredients: [{ item: 0x00015169, count: 1 }],
        output: { item: 0x00015169, count: 1 },
        required_skill: { av: 37, level: 25 },
    });
}
"#,
    )
    .unwrap();
    fs::write(
        dir3.path().join("codemod.toml"),
        r#"id = "v02-js-val"
name = "0.2 js validation"
version = "1.0.0"
api = "0.2"
runtime = "js"
scripts = ["main.js"]
authors = ["Test"]
license = "MIT"
description = "0.2 js validation"
permissions = ["content.define"]
function-prefix = "Jv_"
"#,
    )
    .unwrap();
    let pkg3 = Package::open(dir3.path()).unwrap();
    h.load_package_in_game(&pkg3, dir3.path(), None, &mut g)
        .unwrap();
    let acts = p2c1.actions.lock().unwrap();
    assert!(
        acts.iter().any(|a| matches!(
            a,
            Phase2c1Action::Command(Phase2c1Command::DefineRecipe { spec, .. })
                if spec.recipe_key == "r_snake" && spec.required_skill == Some((37, 25))
        )),
        "expected snake_case required_skill to reach host"
    );
}
