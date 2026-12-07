# Code Mods 0.2 (`nvforever:api@0.2.0`)

Status: Phase 2.0 foundation design [design]. Builds on [code-mods.md](code-mods.md) (`0.1`)
without breaking any `0.1` ABI, manifest, Wasm binary, or Lua script.

---

## 1. Compatibility Window and Dual ABI [design]

`0.1` and `0.2` run side by side inside the same `fnv-codemod::Host`:

- **Frozen `0.1` WIT & compiled `.wasm` contract.** `schemas/codemod/wit/world.wit`
  (`nvforever:api@0.1.0`) and `crates/nvforever-codemod/wit/world.wit` remain byte-identical
  so compiled `0.1` `.wasm` mods continue working unchanged.
- **Additive `0.2` package root.** `schemas/codemod/wit-v02/world.wit` declares
  `package nvforever:api@0.2.0;` and includes `nvforever:api/code-mod-host@0.1.0` and
  `nvforever:api/code-mod-gameplay-visual@0.1.0` from a byte-checked copy under
  `wit-v02/deps/api-0.1.0/world.wit`. Reused `0.1` records, resources, events, and hooks
  keep their exact `0.1` identity via `wit_bindgen` / `wasmtime::component::bindgen!`
  `with` mappings.
- **Manifest-selected contract.** `Manifest.api` stays `String` for source compatibility;
  `Manifest::api_version()` parses exact `"0.1"` (`ApiVersion::V01`) or `"0.2"`
  (`ApiVersion::V02`) for `runtime = "wasm"`, `runtime = "luau"`, `runtime = "js"`, and
  `runtime = "script-host"`. Package `version` is independent of `api`.
  `codemod.api-version()` returns the manifest's spelling (`"0.1"` or `"0.2"`).
- **Separate linkers and no cross-version fallback.** `Host` maintains two Wasmtime
  linkers on the shared `Engine`, producing `Prepared::V01` or `Prepared::V02`. Preflight
  validates imports, versions, permissions, and export signatures before instantiating or
  replacing an active guest. The legacy void `storage.remove` shim exists strictly on the
  `V01` Wasm branch. A failed `0.2` load never falls back to `0.1` (or vice versa).
- **Unified Luau and QuickJS bundled components (Phase 2.1).** Script packages dispatch by
  runtime/extension to two checked-in `wasm32-wasip2` hosts cached in independent `OnceLock`
  cells: `assets/luau_host.wasm` (`.luau`/`.lua`) and `assets/js_host.wasm` (`.js`/`.mjs`).
  Both serve `api = "0.1"` and `api = "0.2"`, strictly gating `0.2` bindings on
  `codemod.api-version()` with host defense-in-depth in `mod_scope::Host`. Mixing Luau and
  JavaScript files in one package is rejected at manifest validation time.

---

## 2. Capabilities (`crates/fnv-codemod/src/capabilities.rs`) [design]

`CAPABILITIES` is the single version-aware registry used by manifest parsing, preflight
import checks, and per-store guards.

- **Inherited `0.1` tokens (11):** `game.read`, `game.write`, `events`,
  `script.functions`, `hooks`, `save`, `config`, `ui`, `visual.bones`,
  `visual.nif-data`, `visual.world`.
- **Additive `0.2` tokens (10):**

  | Token | Approval label | Planned slice / interface |
  | --- | --- | --- |
  | `weather.write` | Change weather and sky | Phase 2A `weather-sky` |
  | `vfx.draw` | Draw lights and effects | Phase 2A `vfx-render` |
  | `audio.play` | Play sounds and music | Phase 2A `audio-3d` |
  | `physics.write` | Change movement and physics | Phase 2B `physics-movement` |
  | `input.bind` | Add controls and camera changes | Phase 2B `input-camera` |
  | `anim.play` | Play animations | Phase 2B `animations` |
  | `content.define` | Add items, actors and world objects | Phase 2C `content` |
  | `ai.control` | Direct actors and companions | Phase 2C `ai-patrols` |
  | `dialogue.write` | Add dialogue | Phase 2C `dialogue-audio` |
  | `vehicles.control` | Spawn and drive vehicles | Phase 2D `vehicles` |

- **Manifest gating.** `0.2`-only tokens are rejected when `api = "0.1"`. `0.2` manifests
  may request any combination of the 21 tokens.
- **Ungated scope surface.** `nvforever:api/modifier-types@0.2.0` (types only) and
  `nvforever:api/mod-scope@0.2.0` (`clear-layer`, `release-handle`) require no permission
  token because every call can affect only layers or handles already owned by the caller's
  store. Both reject execution inside a hook (`ErrorCode::WrongStage`).
- **Catalog rollout.** Local folders, ZIP packages, and `fnvtool codemod check/package`
  support `0.2` immediately. Launcher catalog publication (`crates/nvf-launcher` and
  `schemas/codemod/codemods-index.schema.json`) updates together once live `0.2` slices
  are ready for distribution.

---

## 3. Layered Modifier Registry (`crates/fnv-codemod/src/modifiers.rs`) [design]

Every `0.2` gameplay, weather, camera, post-process, physics, audio, or animation
override is stored as an owner-scoped named layer rather than a raw overwrite.

- **Ownership identity.** `OwnerScope { session: SessionEpoch, mod_id, generation:
  InstanceGeneration, tier: TierKind }` uniquely identifies a mod instance and store.
  Gameplay and visual stores of the same mod are distinct owners; hot reload increments
  `generation` while preserving the mod's stable resolved `load_ordinal`.
- **Layer names.** `LayerName` accepts 1 to 64 ASCII bytes matching `[A-Za-z0-9_.:-]`.
- **Deterministic fold.** For a target with layers, the host recomputes from the freshly
  sampled game base `x` in ascending `(priority, load_ordinal, mod_id, layer_name)` order.
  Empty targets take a fast path that leaves vanilla code untouched.
- **Blend formulas.** Given accumulator `x`, finite weight `w ∈ [0.0, 1.0]`, and finite
  layer value `v`:
  - `BlendMode::Add`: `x + w * v`
  - `BlendMode::Multiply`: `x * (1.0 + w * (v - 1.0))`
  - `BlendMode::Override`: `x + w * (v - x)`
- **Validation, quotas, and rollback.** Non-finite inputs, out-of-range weights, duplicate
  `(target, name)` rows within one batch, or quota breaches (`per_owner = 256`,
  `global = 4096`, `per_target = 32`, `batch = 64` defaults) reject the entire batch
  before mutating either index. Non-finite intermediate fold results return
  `ModifierError::NonFinite` so callers retain the previous valid value.
- **Removal.** `remove_named(owner, name)` removes that owner's layers across all targets;
  `remove_owner(owner)` removes every layer held by that generation. Both return the
  affected target keys for recomputation.

---

## 4. Owned Handles, Call Transactions, and Retirement [design]

Implemented in `crates/fnv-codemod/src/owned_handles.rs` and
`crates/fnv-codemod/src/runtime/ownership.rs`.

- **Opaque monotonic tokens.** `OwnedHandleRegistry` mints strictly monotonic nonzero
  `HandleToken` (`NonZeroU64`) values with checked exhaustion (`u64::MAX` never wraps or
  reuses). Guests never see raw engine or Bevy entity IDs.
- **Eighteen handle kinds and cleanup domains.** `HandleKind` covers `light`, `beam`,
  `rope`, `particle-emitter`, `decal`, `mesh-instance` (`Render`); `sound` (`Audio`);
  `input-binding` (`Input`); `tether` (`Physics`); `runtime-form`, `world-reference`,
  `leveled-list-injection` (`Content`); `animation`, `attached-prop` (`Animation`);
  `ai-order`, `encounter-spawner` (`Ai`); `dialogue-tree` (`Dialogue`); and `vehicle`
  (`Vehicle`).
- **Scope-local DAG.** Dependency edges (`depends_on`) must reference live handles owned
  by the same `OwnerScope`, are bounded per handle (`16` default), and reject cycles.
  Default quotas are `per_owner = 1024` and `global = 16_384`.
- **Uniform lookup and release.** Every `get` and `release` verifies `owner` (including
  session, generation, and tier) and `kind`. Stale, foreign, zero, or kind-mismatched
  handles all return `ErrorCode::NotFound`. `release` cascades to all dependent handles
  owned by the same scope, tearing down dependents before prerequisites with descending
  token tie-breaks.
- **Call transactions.** Each guest `init`, gameplay callback, or visual tick opens a
  transaction on `ScopeState`. Mutations are visible to subsequent calls within the same
  turn, publish `ScopeEvent`s to the installed `ScopeAdapter` on clean return, and roll
  back completely on trap, error, or unwind.
- **Host-owned retirement.** `retire_owner` rolls back any open transaction, marks the
  `OwnerScope` retired (idempotent; subsequent producer calls return `ScopeError::Retired`),
  removes all layers and handles in reverse-dependency order, and emits
  `ScopeEvent::OwnerRetired`. Every lifecycle exit routes through this path:
  - `Host::unload` / `Host::unload_in_game` (`RetireReason::Unload`),
  - hot reload (`RetireReason::Reload`),
  - gameplay trap (`RetireReason::GameplayTrap` — retires both gameplay and visual scopes),
  - visual fault / epoch timeout (`RetireReason::VisualFault` — visual scope only),
  - memory-driven visual eviction (`RetireReason::VisualEviction` — visual scope only),
  - `Host::shutdown` / `shutdown_in_game` (`RetireReason::Shutdown`),
  - failed initialization (`RetireReason::InitFailed`),
  - save restore (`RetireReason::Restore` — stages full validation before mutating any
    store, then advances `SessionEpoch` and rebinds running stores to fresh owners),
  - `TierScope` drop backstop (`RetireReason::Dropped`) when a host is dropped directly.

---

## 5. Three-Way Parity: Rust SDK, Luau, and QuickJS [design]

Every `0.2` capability ships across all three front ends over the same host path and is
verified by identical domain traces (`Rust` ≡ `Luau` ≡ `QuickJS`).

- **Rust SDK (`crates/nvforever-codemod`).** Root exports (`API_VERSION = "0.1"`,
  `CodeMod`, `export_codemod!`, `wit/`, hook codecs) remain untouched. `nvforever_codemod::v02`
  binds `wit-v02` (`rust-sdk-v02`), exposes `v02::API_VERSION = "0.2"`, `CodeModV02`,
  `export_codemod_v02!`, `BlendMode`, `HandleKind`, `LayerSpec`, `OwnedHandle`,
  `clear_layer`, and `release_handle`.
- **Luau Script Host (`crates/fnv-codemod/luau-host/` -> `assets/luau_host.wasm`).**
  Standalone workspace crate built on `mlua 0.12.3` (vendored Luau) and
  `wit-bindgen = 0.64.0` targeting `wasm32-wasip2` with `wasi-sdk 34.0` and standard Wasm
  exception handling (`try_table`, enabled on the Wasmtime engine via
  `config.wasm_exceptions(true)`).
  - Runs with `lua.sandbox(true)`, deterministic `math.random` routed through host
    `random`, and wall-clock/OS/I/O globals removed.
  - Exposes all `0.1` globals/modules and callbacks (`on_init`, `on_event`, `on_call`,
    `on_hook`, `on_config_changed`), plus `mod_scope.{clear_layer, release_handle, handle,
    token, kind}` strictly when `codemod.api-version() == "0.2"`.
  - Handles are opaque `mlua::UserData` values; host errors return
    `nil, { code = "<wit-kebab-code>", message = "..." }`.
  - Ships `crates/fnv-codemod/assets/nvforever.d.luau` for `luau-lsp` typechecking.
- **QuickJS Script Host (`crates/fnv-codemod/js-host/` -> `assets/js_host.wasm`).**
  Standalone workspace crate built on `rquickjs 0.15.0` (bundled QuickJS) and
  `wit-bindgen = 0.64.0` targeting `wasm32-wasip2` with `wasi-sdk 34.0`.
  - Runs with bounded heap/stack limits cooperating with Wasmtime `StoreLimits` + fuel,
    deterministic `Math.random()` routed through host `random.next_f32()`, and no OS/FS/net
    APIs. Supports both classic `.js` scripts and ES `.mjs` modules.
  - Exposes frozen `globalThis.nvforever` (`log`, `random`, `storage`, `config`, `script`,
    `events`, `hooks`, `ui`, `globals`, `quests`, `actors`, `inventory`, `forms`) and
    lifecycle callbacks (`onInit`, `onEvent`, `onCall`, `onHook`, `onConfigChanged`), plus
    `nvforever.modScope.{clearLayer, releaseHandle, handle, token, kind}` strictly when
    `codemod.api-version() == "0.2"`.
  - Handles are opaque Rust `OwnedHandle` class wrappers (plain objects are rejected);
    `modScope` host errors throw an `Error` with `.code` (WIT kebab-case) and `.message`.
  - Ships `crates/fnv-codemod/assets/nvforever.d.ts` for TypeScript/IDE autocomplete.

---

## 6. `runtime_forms_v1` Save Envelope (Reserved for Phase 2C) [design]

Phase 2.0 keeps `.nvfsave` binary and JSON codecs unchanged (`crates/fnv-save`). Phase 2C
(`content.define`) will introduce an optional, bounded `runtime_forms_v1` section in the
save body:

- **Namespace keying.** Entries are keyed by `(mod_id, local_key)` with
  `{ kind, logical_id, definition_revision, optional_fallback }` plus scoped reference
  mappings needed to resolve saved world/inventory references back to runtime FormIDs.
- **Separation of identity and definition.** Durable logical identity is persisted
  separately from live definitions and transient overlays. Engine-local runtime FormIDs
  stay disjoint from `FormId::FIRST_DYNAMIC` (`0xFF00_0000`) and clone ranges, are
  restored deterministically before world/inventory/resident deserialization, and are
  never recycled while unresolved references exist.
- **Uninstalled or unapproved mods.** Records whose owning package is absent or
  unapproved resolve to inert tombstones rather than failing the load or colliding with
  another mod's forms.
- **Zero-overhead omission.** Saves with no runtime-defined forms omit `runtime_forms_v1`
  entirely. Transient layers, host `HandleToken`s, and live Bevy/engine handles are never
  serialized.
