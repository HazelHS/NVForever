# Code Mods API 0.3 authoring guide

Code Mods `0.3` (`api = "0.3"`) extends NVForever's sandboxed WebAssembly
Component Model platform (`0.1` + `0.2`) across eight pillars while keeping
`0.1` and `0.2` packages 100% binary- and behavior-compatible [design, #6723].
The canonical WIT contract lives in
[`schemas/codemod/wit-v03/world.wit`](../../schemas/codemod/wit-v03/world.wit)
(mirrored byte-for-byte in
[`crates/nvforever-codemod/wit-v03/world.wit`](../../crates/nvforever-codemod/wit-v03/world.wit));
the architecture specification is in
[`docs/design/code-mods-0.3.md`](../design/code-mods-0.3.md).

## Manifest (`codemod.toml`) & capabilities

Set `api = "0.3"` in `codemod.toml` and request only the capability tokens your
mod uses. Every `0.3` interface is strictly gated on `api = "0.3"` plus its
capability token:

| Capability token | WIT interface (`nvforever:api@0.3.0`) | Purpose |
| --- | --- | --- |
| `net.sync` | `coop-net` | Co-op messaging, host-authoritative KV state, replicated entities |
| `world.build` | `world-builder` | Zero-ESP interior cells, door portals, runtime navmesh, terrain sculpts |
| `render.shader` | `render-fx` | Sandboxed WGSL post-process shaders, RTT cameras, PBR material layers |
| `interop.export` | `mod-interop` | Export RPC functions and publish pub-sub topics |
| `interop.call` | `mod-interop` | Call other mods' exported functions and subscribe to topics |
| `anim.rig` | `anim-ik` | Skinned glTF 2.0 rigs, 2-bone/FABRIK IK, active ragdoll blends |
| `ui.menus` | `ui-menus` | Retained interactive Bevy UI panels, controls, grids, 3D previews |
| `world.sim` | `world-sim` | Off-screen A-Life simulation agents and spatial I3DL2 reverb zones |
| `events` *(0.1+)* | `events-v03` | Subscribe to `0.3` events (`on-event-v03`) |

API `0.3` manifests also support semantic-versioned `[dependencies]` (resolved
via Kahn topological sort with lexicographical `mod_id` tie-breaking):

```toml
id = "example-overlay"
name = "Example Overlay"
version = "0.1.0"
api = "0.3"
runtime = "luau"
scripts = ["main.luau"]
authors = ["Author Name"]
license = "MIT OR Apache-2.0"
description = "Minimal API 0.3 code mod"
function-prefix = "ExampleOverlay_"
permissions = ["events", "ui.menus"]

[dependencies]
core-lib = "^1.0"
optional-fx = { version = ">=0.2, <1.0", optional = true }
```

Validate dependency graphs offline with `fnvtool codemod check-graph`.

## Language bindings (`0.3` modules & callbacks)

| WIT interface (`0.3.0`) | Luau global (`runtime = "luau"`) | QuickJS (`globalThis.nvforever.*`) | Rust SDK (`nvforever_codemod::v03`) |
| --- | --- | --- | --- |
| `coop-net` | `coop_net` | `nvforever.coopNet` | `v03::coop_net` |
| `world-builder` | `world_builder` | `nvforever.worldBuilder` | `v03::world_builder` |
| `render-fx` | `render_fx` | `nvforever.renderFx` | `v03::render_fx` |
| `mod-interop` | `mod_interop` | `nvforever.modInterop` | `v03::mod_interop` |
| `anim-ik` | `anim_ik` | `nvforever.animIk` | `v03::anim_ik` |
| `ui-menus` | `ui_menus` | `nvforever.uiMenus` | `v03::ui_menus` |
| `world-sim` | `world_sim` | `nvforever.worldSim` | `v03::world_sim` |
| `events-v03` | `events_v03` | `nvforever.eventsV03` | `v03::events_v03` |

API `0.3` adds two guest exports:
- **Events (`events-v03`):** `on_event_v03(kind, data)` in Luau,
  `onEventV03(kind, data)` in QuickJS, and `CodeModV03::on_event_v03` in Rust.
- **Interop RPC (`mod-interop`):** `on_interop_call(caller_mod_id, fn_name, payload)`
  in Luau, `onInteropCall(callerModId, fnName, payload)` in QuickJS, and
  `CodeModV03::on_interop_call` in Rust.

## The eight API 0.3 pillars

### 1. Co-op & multiplayer mod sync (`coop-net`, `net.sync`)
- Inspect peers and deterministic SHA-256 package digests via
  `get-lobby-status()`.
- Send bounded binary payloads via `send-to-peer`, `send-to-host`, and
  `broadcast` (`<= 8192` B reliable, `<= 1200` B unreliable, per-mod rate limit
  `<= 64` msgs/s and `<= 65_536` B/s).
- Mutate host-authoritative replicated KV tables (`set-replicated-state`,
  `delete-replicated-state`, `get-replicated-state`, `list-replicated-keys`) and
  replicated entities (`register-replicated-entity`, `update-replicated-entity`,
  `remove-replicated-entity`, `get-replicated-entity`,
  `list-replicated-entities`). Non-host mutation attempts return `denied`.
- Subscribe via `events-v03` to `net-message`, `replicated-state-changed`,
  `replicated-entity-updated`, `peer-joined`, and `peer-left`.

### 2. World builder (`world-builder`, `world.build`)
- **Zero-ESP interior cells:** `define-interior-cell` (`<= 16`/mod) creates a
  synthetic interior cell with lighting, fog, optional `.glb`/`.gltf` shell,
  optional `.wav`/`.ogg` ambient audio, and safe exterior return on mod retire.
- **Door portals:** `register-door-portal` (`<= 64`/mod) adds interactive
  `[E]` portals emitting `events-v03::portal-traversed`; `teleport-to-interior`
  and `exit-interior` support scripted transitions.
- **Runtime navmesh baking:** `bake-navmesh-region` / `clear-navmesh-region`
  (`<= 16`/mod, `<= 4096` tris/region) combines explicit `navmesh-quad`
  surfaces with walkable `.glb` triangles.
- **Layered terrain sculpting:** `set-terrain-sculpt-layer` /
  `clear-terrain-sculpt-layer` (`<= 32` layers/mod; `raise`, `lower`,
  `flatten`, `smooth`) folds deterministically and auto-reverts on clear or
  mod retire.

### 3. Render FX (`render-fx`, `render.shader`)
- **Sandboxed WGSL post-process shaders:** `register-post-shader`
  (`<= 4`/mod, `<= 4` global, `wgsl-source <= 16 KiB`),
  `update-post-shader-uniforms`, and `remove-post-shader`.
  - Write `fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32>`.
  - The engine prelude exposes `ModPostUniforms` (`time`, `dt`, `resolution`,
    `params: array<vec4<f32>, 8>`), `ModPostCamera` (`forward`, `right`, `up`,
    `position`), `mod_depth(uv) -> f32` (scene depth over single-sample or MSAA
    `ViewPrepassTextures` with 1x1 fallback, normalizing sky pixels to `0.0`),
    and `mod_view_ray(uv) -> vec3<f32>` (normalized game Z-up view ray)
    [design, #6713].
  - Naga static validation rejects loops, recursion, `discard`, `override`,
    storage/workgroup/push-constant/atomic globals, and mod-declared
    `@group`/`@binding` or entry points.
- **Secondary RTT cameras:** `create-render-camera` (`64..=512` px, `1..=60` Hz,
  `<= 4`/mod, `<= 6` global), `update-render-camera`,
  `bind-render-camera-to-hud`, `bind-render-camera-to-mesh`, and
  `destroy-render-camera`.
- **Layered PBR material overrides:** `set-material-override-layer` /
  `clear-material-override-layer` (`<= 32` layers/mod) targeting `world-ref`,
  `mesh-handle`, `form`, or `global-wetness`, always folding from the unpatched
  baseline snapshot.

### 4. Mod-to-mod interop (`mod-interop`, `interop.export` & `interop.call`)
- Export functions with `export-function(fn-name, schema-hint)` (`<= 32`/mod)
  and remove with `unexport-function`.
- Discover mods and exports via `list-loaded-mods()` and `list-mod-exports(...)`.
- Invoke cross-language synchronous RPC (`Rust <-> Luau <-> QuickJS`) with
  `call-mod(target-mod-id, fn-name, payload)` (`<= 8192` B, max depth `8`,
  self/mutual cycles rejected, fuel carved from caller to callee).
- Publish/subscribe on topics with `publish-topic`, `subscribe-topic`, and
  `unsubscribe-topic`, delivered as `events-v03::interop-topic`.

### 5. Skinned glTF rigs, procedural IK & active ragdolls (`anim-ik`, `anim.rig`)
- Spawn and animate skinned `.glb`/`.gltf` rigs via `spawn-skinned-rig`
  (`<= 16`/mod, `<= 64` global), `set-rig-transform`, `play-rig-clip` (up to 4
  simultaneous blend layers), `stop-rig-clip`, `set-rig-joint-override`,
  `clear-rig-joint-override`, and `destroy-skinned-rig`.
- Drive analytical 2-bone or iterative FABRIK IK via `set-ik-target`,
  `clear-ik-target`, and `clear-all-ik-targets` on either an `actor(u32)` or a
  `rig(owned-handle)`.
- Blend physics spring-damper deflections via `set-active-ragdoll`,
  `impulse-active-ragdoll`, and `clear-active-ragdoll` across `upper-body`,
  `head`, `left-arm`, `right-arm`, `torso`, or `full-body`.

### 6. Interactive UI menus (`ui-menus`, `ui.menus`)
- Build retained Bevy UI panels with `create-panel` (`<= 8`/mod, `<= 16` global),
  `set-panel-visible`, `upsert-widget` (`<= 128` widgets/panel), `remove-widget`,
  `set-widget-value`, and `destroy-panel`.
- Widget kinds: `label`, `tabs`, `button`, `slider`, `toggle`, `text-input`,
  `scroll-list`, `inventory-grid` (drag-and-drop & gamepad move), and
  `preview-3d` (isolated `.glb`/`.gltf` turntable viewport, `<= 2`/panel,
  `<= 4` global).
- Modal panels automatically unlock the cursor and isolate gameplay movement,
  look, and controls until closed; interactions emit `events-v03::ui-menu`.

### 7. Live mod DevTools & hot-reload (`dev-tools`, `F9`)
- Start NVForever with `--codemod-dev` (or `NVF_CODEMOD_DEV=1`) to enable the
  zero-dependency recursive file watcher (`40 ms` poll, `50 ms` debounce,
  `max_depth = 4`, `max_entries = 256`), storage-preserving `<100 ms`
  topological hot-reload, and the sandboxed Luau/QuickJS REPL.
- Use `--codemod-dev-open` (`NVF_CODEMOD_DEV_OPEN=1`) and
  `NVF_CODEMOD_DEV_GIZMOS=all` for automated captures.
- Press **`F9`** in-game to open the 5-tab `Code Mod DevTools` panel
  (`Profiler`, `Registries`, `REPL`, `Gizmos`, `Logs`), built on
  `tool_panel.rs` (`bevy_egui`) with zero cost while closed and full
  coexistence with the **`F8`** Visual Preset Editor.
- Pressing `Escape` closes DevTools before opening the Pause menu.

### 8. Off-screen world simulation & spatial reverb (`world-sim`, `world.sim`)
- Step off-screen A-Life agents along waypoint routes with `register-sim-agent`
  (`<= 64`/mod, `<= 256` global), `update-sim-agent`, `get-sim-agent`,
  `list-sim-agents`, and `unregister-sim-agent`.
- Streaming hysteresis (`stream-out-radius >= stream-in-radius + 128.0`) emits
  `sim-agent-materialized`, `sim-agent-dematerialized`, and `sim-agent-tick`
  via `events-v03`.
- Layer box or sphere I3DL2 acoustic reverb and occlusion zones with
  `set-reverb-zone` (`<= 32`/mod, `<= 64` global; 13 presets),
  `clear-reverb-zone`, `clear-all-reverb-zones`, and `get-active-reverb-zone`.

## Live session & input ergonomics

- **In-game live enable/disable (`sync_live_session`):** toggling a code mod on
  or off in Settings while a game is running immediately tears down the prior
  session (releasing shaders, layers, HUD panels, audio, and handles while
  preserving saved storage) and starts the updated session without requiring a
  save reload [design, #6714].
- **Vehicle & override-camera movement axes (`snapshot_dynamic_input`):**
  dynamic-input `move-x` and `move-y` axes read raw `ControlInput` keyboard and
  left-stick movement directly, so seated vehicle and override-camera mods
  continue receiving player movement input even while on-foot `MoveIntent` is
  zeroed [design, #6715].

## Clean-room & packaging rules

- Ship only original code, shaders, and original/appropriately licensed assets
  (such as `.glb` models created from scratch — see
  [Blender `.glb` workflow](blender-glb-workflow.md)).
- Never redistribute vanilla game archives, plugins, meshes, textures, or audio
  (`.esm`, `.esp`, `.bsa`, `.nif`, `.dds`, `.wav`, `.ogg` extracted from a game
  install).
