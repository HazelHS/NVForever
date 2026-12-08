# NVForever Code Mods 0.4 — Frontier Systems Roadmap (Post-0.3 Horizon)

> **Fork design roadmap (post-Code Mods `0.3` horizon on [`jojokengly/NVForever:main`](https://github.com/jojokengly/NVForever)).**
> Companions: [Code Mods Overview](./README.md) | [Code Mods 0.3.1 Audio Extension Plan](./roadmap-0.3.1-audio.md)

## Vision Across Releases
- **Code Mods `0.1` (Shipped):** Deterministic Wasmtime sandboxing, save persistence, UI/XML hooks, and visual bone overrides.
- **Code Mods `0.2` (Frozen & Active — `2.0 -> 2D.1`):** Unified **Luau + QuickJS + Rust** Zero-ESP single-player mod, DLC, and unified vehicle platform (weather, VFX, Blender `.glb` static meshes, physics/web-swinging/Bullet-Time/Gravity Gun, modern HUD overlays & combat pipeline, Zero-ESP forms/layered patching/quests/dialogue/merchants, wheeled/bike/boat/VTOL vehicles).
- **Code Mods `0.3` (8 Pillars):** Co-op mod sync (`nvf-coop`), Zero-ESP interiors/navmesh/worldbuilding, custom WGSL shaders & RTT cameras, mod-to-mod interop, skinned/animated `.glb` rigs & procedural IK, full interactive UI menus, `<100 ms` hot-reload & F9 DevTools, and off-screen A-Life simulation.
- **Code Mods `0.4` (5 Frontier Pillars):** The final iconic Fallout & total-conversion engine capabilities — Zero-ESP radio stations, VATS weakpoints on vehicles/bosses + cutscene sequencing, destructible environments, runtime procedural textures/meshes, and opt-in sandboxed external bridges.

---

## Pillar 1 — Zero-ESP Pip-Boy Radio Stations & Adaptive Multi-Stem Music (`radio-audio`)
- **Capability:** `audio.radio`
- **Primitives:**
  - `register-radio-station(spec)`: registers a custom Zero-ESP station directly in Pip-Boy `DATA -> Radio` AND tunes in-world radios to it, with transmitter world position + signal radius/static falloff, song playlist (`.ogg`/`.wav` assets), and reactive DJ commentary hooks (`on-track-finished`, `on-quest-news`)!
  - **Adaptive Multi-Stem Music Layers (`set-music-stems`):** Phase-locked looping stems (e.g., `ambient`, `tension`, `combat`, `boss`) whose mix weights crossfade seamlessly at runtime based on gameplay state without restarting playback!
- **Unlocks:** Authentic Zero-ESP Mojave/Capital Wasteland radio stations with reactive DJ broadcasts and Doom/Witcher-style dynamic combat music.

## Pillar 2 — Custom VATS Weakpoints & Declarative Cutscene Sequencer (`cinematics-vats`)
- **Capability:** `combat.vats` / `camera.cinematic`
- **Primitives:**
  - **`register-vats-part(target-ref-or-vehicle, part-spec)` + `on-vats-hit(target, part-id, damage)`:** Register custom VATS-targetable hit zones bound to bones or `.glb` sub-parts (e.g., buggy tires, Vertibird engines, custom Blender mech cores, boss armor plates) with custom hit-chance modifiers and part-destruction callbacks!
  - **Multi-Track Cutscene Sequencer (`play-cutscene(timeline)`):** Declarative keyframed camera splines, actor walk/animation cues, voiced subtitle lines, weather/post-process keyframes, letterbox bars, and clean player skip (`Esc`) with guaranteed state restore on skip or unload!
- **Unlocks:** Shooting out vehicle tires & Vertibird engines in VATS, custom multi-part boss fights, and polished skippable Hollywood-grade cutscenes.

## Pillar 3 — Destructible Cover, Breakables & Breaching (`world-destruct`)
- **Capability:** `world.destruct`
- **Primitives:**
  - `register-destructible(ref-or-handle, spec)`: associates HP thresholds, fracture stages (intact -> cracked -> breached/ruined `.glb`/`.nif` swap), and bounded Rapier physics debris chunks (auto-despawning with strict per-frame debris quotas) with placed props, barricades, lights, glass, and dungeon doors!
  - `fracture-prop(ref-or-handle, impact-point, impulse)`: triggers deterministic shattering + decal/particle/audio burst and updates runtime navmesh/collision cleanly.
- **Unlocks:** Red Faction / Battlefield-style destructible cover & barricades, shoot-out lights & shattering glass, and breaching charges in Zero-ESP dungeons.

## Pillar 4 — Runtime Dynamic Textures & Procedural Meshes (`procedural-gfx`)
- **Capability:** `vfx.procedural`
- **Primitives:**
  - **`create-dynamic-texture(width, height)` + 2D canvas draw ops** (clear, rect, line, circle, blit sprite, crisp bitmap/TTF text) bound onto any `.glb` surface, decal, or HUD widget with bounded per-frame GPU upload budgets!
  - **`create-procedural-mesh(verts, normals, uvs, indices)` / `update-procedural-mesh`:** Generate and update custom runtime triangle meshes directly from Luau/JS/Rust (strict vertex/index quotas, auto-retired on unload!).
- **Unlocks:** Player-painted vehicle liveries & faction emblems, live working in-world computer/scoreboard screens, dynamic spline bridges/roads/rails, custom minimap/radar textures, and voxel/freeform structural building.

## Pillar 5 — Opt-In Sandboxed Localhost / External Bridge (`external-bridge`)
- **Capability:** `net.localhost` / `net.http` (**STRICTLY OFF BY DEFAULT** — requires explicit per-mod user approval in Settings -> Code Mods displaying exact host/port allowlist; zero ambient network access ever!).
- **Primitives:**
  - Bounded async HTTP/WebSocket client restricted strictly to manifest-declared `allow_hosts` (e.g., `127.0.0.1:11434` for local LLM/TTS, or explicit user-approved webhook/stream endpoints) with strict timeouts, payload caps, and non-blocking callback delivery into the gameplay/visual tick.
  - Optional read-only local UDP/WebSocket telemetry broadcast for sim-rigs, force-feedback steering wheels, bass shakers, and Stream Deck dashboards.
- **Unlocks:** Mantella/SkyrimNet-style local AI + live TTS conversing companions, Twitch/YouTube Chaos Mod chat integration, and physical sim-rig telemetry — without compromising NVForever's default zero-network security model.
