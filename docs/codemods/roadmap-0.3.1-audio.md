# NVForever Code Mods 0.3.1 — Audio Control, Live Acoustics & Raycast-Batch Extension Plan

> **Fork design specification (additive minor extension atop Code Mods `0.3` on [`jojokengly/NVForever:main`](https://github.com/jojokengly/NVForever), informed by community audio-tier feedback).**
> Companions: [Code Mods Overview](./README.md) | [Code Mods 0.4 Roadmap](./roadmap-0.4.md)

---

## 1. Purpose & Baseline Reconciliation

Community contributors want Code Mods to inspect, override, and dynamically modulate NVForever's acoustic pipeline — room reverb, sound occlusion/muffling, per-category echo sends, low-pass filtering, and custom acoustic/reverb mods — without moving real-time audio DSP into Wasm.

### Where `fork/main` Already Stands Today (`0.1`–`0.3`)
Unlike upstream `0.1` (which currently has no audio WIT interfaces), **`jojokengly/NVForever:main` already ships**:
- **`0.2` `audio-3d` (capability `audio.play`):** `play-sound-2d`, `play-sound-3d`, `attach-sound-to-ref`, `update-sound`, `stop-sound`, `set-music-layer`, `clear-music-layer` (`MAX_CODEMOD_SOUNDS = 64`, `OwnedHandle` cleanup, package-confined `AnchoredDir` `.wav`/`.ogg` + `form-id` playback in `engine/nvf-play/src/codemod_p2a.rs`).
- **`0.2` `dialogue-audio`:** custom voiced dialogue lines (`crates/fnv-codemod/src/phase2c.rs`).
- **`0.3` Pillar 2 `world-builder`:** looping interior `ambient-audio` (`engine/nvforever/src/codemod_world_builder.rs`).
- **`0.3` Pillar 8 `world-sim`:** spatial box/sphere reverb & occlusion zones (`set-reverb-zone`, `clear-reverb-zone`, `clear-all-reverb-zones`, `get-active-reverb-zone`) with `fade-distance`, priority tie-breaking, `wet-scale`, and `occlusion-boost` wired into `RoomReverb` + `SoundCover` (`engine/nvf-play/src/codemod_p3h.rs`, `engine/nvforever/src/codemod_world_sim.rs`).
- **Rust Audio Engine (`rodio 0.22` + `AudioOut` / `MixBus`):** 48 kHz stereo mixer with 3 ms look-ahead `Limiter`, 5 ms `DeclickSource`, `#6029` 3-ray physics sound occlusion (`occlusion::sound_filter()`, 150 ms eased 1 kHz muffle via `Pan`), and 30 DirectSound I3DL2 reverb presets (`reverb::PRESETS` + Schroeder/Freeverb `Reverb` in `engine/nvf-play/src/reverb.rs`).

### Core Architectural Principle (Non-Negotiable)
- **DSP stays 100% in Rust on the audio thread.** Decoders (`Panned`, `PcmSound`, `Reverb`, `MixBus`) never call Wasm and never block on main-thread locks.
- **Decisions run on the main thread in `PostUpdate` (`AudioDecideSet`), strictly before `AudioOutSystems`.** This preserves `#6029`'s first-sample guarantee (*a sound behind a wall or modified by a mod is already muffled/wet from sample 0*) while keeping zero dropouts.
- **Extend `0.2`/`0.3` interfaces cleanly — zero duplicate interfaces.** Never introduce a second `audio-play` interface colliding with `audio-3d` on `audio.play`.

---

## 2. What We WILL Implement in Code Mods `0.3.1` (and Why)

### Phase 3.1A — Engine Audio Pipeline Unification (`engine/nvf-play`)
*Standalone engine cleanup: must produce bit-for-bit identical audio when `--no-codemods` or no audio mods are loaded.*

1. **Unified Sound Decision Point (`decide(info: &SoundInfo, ctx: &DecideCtx) -> SoundParams`):**
   - **Why:** Currently `sfx.rs` (`one_shot_ready`, `start_looping`), `voice.rs` (`reverb::for_voice`), `ambient.rs`, `radio.rs`, `occlusion.rs`, and `codemod_p2a.rs` each compute reverb/level/muffle separately. Routing all of them through one `decide()` function eliminates drift, ensures mod-played `audio-3d` sounds receive consistent reverb/occlusion, and gives Code Mods a single clean hook boundary.
   - **Session-unique `SoundId(u64)`:** Monotonic per-session ID assigned to every started sound (never reused in a session), plus per-frame `started` / `stopped` queues.
   - **`SoundInfo` snapshot:** `id`, `form: Option<FormId>`, `path: String`, `category: String` (string rather than closed enum so adding categories never breaks older guest bindings: `"shot"`, `"explosion"`, `"voice"`, `"footstep"`, `"impact"`, `"ambient"`, `"radio"`, `"music"`, `"ui"`, `"other"`), `source: Option<RefId>`, `position: Option<Vec3>`, `looping: bool`, `reverb_control: u8`, `min_distance`, `max_distance`, `distance_gain`.

2. **Extended Lock-Free `SoundControls` (Upgrading `sfx::Pan`):**
   - **Why:** `Pan(Arc<[AtomicU32; 3]>)` currently exposes only `left`, `right`, and `muffle` (fixed 150 ms ease at 1 kHz), while `send`, `gain_db`, and custom low-pass cutoff are fixed at spawn. Live acoustic modulation (helmet/underwater/tinnitus muffling, dynamic combat reverb tails, smooth fade-outs) requires lock-free per-sound controls read by `Panned` / `PcmSound`.
   - **Fields:** `left`, `right`, `muffle` (`0..1`), `send` (`0..1`), `gain_db` (`-60..+20 dB`), optional secondary `lowpass_hz` (`100..20,000 Hz`, bypassed bit-for-bit when unset), and `ease_ms` (`0..2,000 ms`).
   - **Audio-thread safety invariants:**
     - Pack `(target, ease_ms)` atomically (e.g., single `AtomicU64` or fixed-rate smoother / sequence guard) so the audio thread never observes a torn pair.
     - Recompute the secondary one-pole low-pass coefficient `1 - exp(-2*pi*fc/sample_rate)` **only when `lowpass_hz` changes (or once per block)** — never per sample.

3. **Owned, Strictly Clamped I3DL2 `Preset` in `RoomSend`:**
   - **Why:** `RoomSend` currently only holds `&'static Preset` from the 30 built-in presets, preventing mods from authoring custom room acoustics (canyons, metal bunkers, power-armor helmets, cavernous vaults).
   - **Safety clamps (mandatory before `Reverb::new`):** Hold `Arc<Preset>` (owned or static) and clamp all 12 I3DL2 fields (`room`, `room_hf`, `room_rolloff`, `decay_time` >= `0.1..=20.0 s`, `decay_hf_ratio` `0.1..=2.0`, `reflections`, `reflections_delay` `0.0..=0.3 s`, `reverb`, `reverb_delay` `0.0..=0.1 s`, `diffusion` `0..=100`, `density` `0..=100`, `hf_reference` `20..=20,000 Hz`, finite non-NaN) so a buggy or hostile mod can never trigger huge delay-buffer heap allocations, NaN comb explosions, or `MixBus` limiter lockups.

4. **Dedicated `AudioDecideSet` in `PostUpdate`:**
   - Scheduled strictly **after** `sfx::late_start` + `occlusion::occlude` and strictly **before** `audio_out::AudioOutSystems`.
   - Applies declarative host-side mod rules -> delivers batched `on-sounds-start` -> delivers `on-audio-tick` & `on-sound-stop` -> commits validated `SoundControls` updates before sample 0 reaches `AudioOut`.

---

### Phase 3.1B — Extending Existing `0.2`/`0.3` WIT Interfaces (Zero Duplication)

1. **Extend `0.2` `audio-3d` (under existing `audio.play` capability):**
   - `is-playing: func(id: sound-id) -> bool`
   - `stop-sound-fade: func(id: sound-id, fade-ms: u32)` (clamped `0..=5000 ms`)
   - Explicit `sound-source` variant distinguishing package-confined assets from read-only game VFS/BSA lookups:
     ```wit
     variant sound-source {
       form(form-id),
       asset(string),     // existing AnchoredDir mod-package .wav/.ogg (<= 16 MB cap)
       vfs-path(string),  // new: normalized read-only game Data/BSA audio path (never host FS)
     }
     ```
   - Optional `category: option<string>` and `initial-decision: option<audio-decision>` on play calls, routed through unified `SoundControls` / `decide()`.
   - Per-mod rate/concurrency caps (`<= 32` new sounds/frame, existing `MAX_CODEMOD_SOUNDS` / configurable cap up to `128`).
   - **Why:** Reuses the existing `audio.play` permission and `audio-3d` interface already known to `0.2`/`0.3` Rust, Luau, and QuickJS mods.

2. **Extend `0.3` Pillar 8 `world-sim` Acoustics (and optional `audio.environment` capability alias):**
   - Extend reverb zones to accept **either** an existing named `reverb-preset-kind` (13 built-ins) **or** a custom validated 12-field `reverb-preset` record (`room`, `room-hf`, `room-rolloff`, `decay-time`, `decay-hf-ratio`, `reflections`, `reflections-delay`, `reverb`, `reverb-delay`, `diffusion`, `density`, `hf-reference`).
   - Add **`set-listener-override(preset: option<reverb-preset>, fade-ms: u32)`** — for player-attached acoustic states (Power Armor helmet, chems, concussion/tinnitus) independent of spatial zones; auto-cleared on mod unload.
   - Add **`preset-at(pos: vec3) -> option<reverb-preset>`** — lets mods inspect the effective preset at any world point.
   - **Why:** Extends Pillar 8 cleanly without breaking existing `0.3` `world-sim` callers; keeps zone lookup native in Rust (zero Wasm call per sound start).

3. **Add `raycast-batch` to `spatial-query` / `world-query`:**
   ```wit
   enum ray-filter { sound, sight, static-only }
   record ray { from: vec3, to: vec3 }
   raycast-batch: func(rays: list<ray>, filter: ray-filter) -> list<option<raycast-hit>>; // max 64 rays/call
   ```
   - **`ray-filter::sound`** maps directly to `occlusion::sound_filter()` (blocks static, doors/animated-static, props, terrain, ground, glass; passes through actors, clutter, projectiles, trees, debris, water, triggers, invisible walls) so mods never depend on raw physics collision-layer bitmasks.
   - **Why (THE KEY UNLOCKER):** With `raycast-batch` + `world-sim` custom reverb presets + `audio-live`, **any Code Mod can measure room geometry, wall distances, ceiling height, early reflections, and around-corner bounces completely in Wasm** without waiting on `crates/fnv-acoustics` or any baked-reverb engine rewrite!

---

### Phase 3.1C — Live Sound Control, Declarative Rules & Batched Hooks (New Capability: `audio.control`)

1. **Declarative Host-Side Acoustic Rules (Primary Zero-Wasm-Call Path):**
   - `set-category-rule(category: string, rule: category-audio-rule)` (e.g., send multiplier, muffle scale, level dB trim, optional low-pass cap, optional dry override).
   - Evaluated **100% natively in Rust** inside `decide()` — **zero Wasm boundary crossings per sound**, ideal for overhaul mods that just want custom category reverb/echo/occlusion curves across firefights.

2. **Batched `on-sounds-start` Decision Hook (Opt-In for Dynamic Per-Sound Logic):**
   ```wit
   record sound-start-item {
     info: sound-info,
     built-in: audio-decision,
   }
   record audio-decision {
     send: option<f32>,
     preset: option<reverb-preset>,
     no-reverb: bool,
     level-db: option<f32>,
     lift: option<f32>,
     muffle: option<f32>,
     lowpass-hz: option<f32>,
   }
   register-sound-hook: func(categories: list<string>); // init only; empty = all
   // guest export (batched ONCE per frame!)
   export on-sounds-start: func(items: list<sound-start-item>) -> list<audio-decision>;
   ```
   - **Why batched instead of per-sound:** A single host->Wasm call is ~1.4 µs in native Rust Wasm, but **10×–30× slower** in `luau_host.wasm` and `js_host.wasm` (due to embedded VM dispatch + string/struct marshaling). In a 50-sound firefight with 2 audio mods, unbatched `on-sound-start` triggers 100 calls/frame and trips the 1 ms real-time budget, permanently disabling the mod. Batching into **one `on-sounds-start` call per frame per mod** eliminates per-sound boundary overhead while keeping identical load-order chain semantics and safe fallback on trap/overrun.

3. **Live Modulation (`audio-live` under `audio.control`):**
   - `active-sounds() -> list<sound-info>` (capped at 1,024, ordered by `sound-id`).
   - `listener() -> listener-info` (`position`, `forward`, `up`, `cell`, `interior`).
   - `set-muffle(id, k, ease-ms)`, `set-send(id, send, ease-ms)`, `set-gain(id, db, ease-ms)`, `set-lowpass(id, hz, ease-ms)`, `clear(id)`.
   - Exports: `on-audio-tick(dt: f32)` and batched `on-sounds-stop(ids: list<sound-id>)`.
   - **Ownership & safety:** Per-control ownership (later mod in load order wins with one conflict log naming both); host clamps every parameter and logs once per mod on clamp; all overrides automatically released on sound stop, `clear(id)`, mod unload, trap, or epoch overrun.
   - **Execution runtime:** Reuses the mod's existing real-time/visual Wasmtime `Store` (no 4th `Store`), executed in `AudioDecideSet` under its own **1 ms per-mod cooperative epoch budget**.

4. **Full 3-Language Parity & Tooling:**
   - Rust SDK (`nvf-codemod-sdk`), `luau_host.wasm` + `nvforever.d.luau`, `js_host.wasm` + `nvforever.d.ts`, `docs/codemods/api-0.3.md` (0.3.1 section), `tools/codemods/mcp_server.py` + `llms.txt`, and 1 reference showcase Code Mod (e.g., *Dynamic Raycast Acoustics & Helmet Muffling* proving `raycast-batch` + custom `reverb-preset` + `set-listener-override` + batched `on-sounds-start` live!).

---

## 3. What We Will Explicitly NOT Implement Right Now (and Why)

| Deferred / Rejected Item | Why We Are NOT Implementing It in `0.3.1` | Future Path (If Ever Needed) |
|---|---|---|
| **`crates/fnv-acoustics` & `baked_reverb` (`room-at`, `rooms-of`, `set-room-preset`, `path-around`)** | Neither crate exists on `origin/main`, `fork/main`, or any open upstream PR — they belong to an unreleased local acoustics prototype. Coupling Code Mods `0.3.1` to an unmerged engine subsystem would stall audio modding indefinitely. Meanwhile, `raycast-batch` + `world-sim` custom reverb zones + `audio-live` already let Code Mods measure rooms and compute around-corner diffraction in Wasm today. | If `crates/fnv-acoustics` / `baked_reverb` later merges upstream as a built-in engine feature, add `room-at` / `rooms-of` / `set-room-preset` / `path-around` as a tiny additive WIT extension behind `audio.environment`. |
| **A parallel `audio-play` WIT interface reusing `audio.play`** | `audio.play` already gates `0.2` `audio-3d` on `fork/main`. Creating a second overlapping playback interface would fragment docs, Luau/JS bindings, and modders' mental model. | Extend `audio-3d` directly with `is-playing`, `stop-sound-fade`, `vfs-path`, and `category`/`decision`. |
| **Unbatched per-sound synchronous `on-sound-start(s, built-in)`** | Calling Wasm once per sound blows the 1 ms real-time frame budget during combat under `luau_host.wasm` / `js_host.wasm` (50+ sounds/frame × marshaling overhead), causing false session-disable trips. | Replaced by zero-overhead declarative host rules + once-per-frame batched `on-sounds-start(list<...>)`. |
| **A 4th dedicated Wasmtime `Store` ("Audio Tier Store")** | Adds extra linear-memory footprint per mod and splits state between visual and audio logic needlessly (even `code-mods-audio.md` §3 notes sharing the visual instance once unified). | Reuse the real-time/visual Wasmtime instance with a dedicated `AudioDecideSet` phase and separate 1 ms epoch budget. |
| **Moving built-in reverb / occlusion / echo sliders into a first-party Wasm mod** | Breaks `--no-codemods` vanilla behavior, breaks `settings_layout::NEEDS` parent/child grey-outs (which mod `config.toml` cannot express), and adds pointless Wasm overhead to vanilla sound playback. | Built-in acoustics stay 100% native Rust; Code Mods layer on top of or override the built-in `audio-decision`. |
| **Per-sample Wasm DSP / audio-thread callbacks** | 48 kHz audio callbacks cannot wait on main-thread Wasm `Store`s or pay ~1.4 µs/sample host-call overhead without immediate audible dropouts. | All DSP (`Reverb`, muffle, secondary low-pass, `MixBus` limiter) stays strictly in Rust on the audio thread. |
| **Animation text-key sound hook (`register-anim-key-hook` / `on-anim-key` for `SoundPath`)** | `engine/nvforever/src/anim_sounds.rs` does not yet unify JohnnyGuitar `PATH_SOUND_BASE` (`nvse_jg9.rs`) and raw text-key dispatch. Bundling an `anim_sounds` refactor into `0.3.1` risks scope creep and delays the core acoustic API. | Clean additive `0.3.2` / `0.4` follow-up once `anim_sounds.rs` exposes a unified key-sound dispatch seam. |
| **Zero-ESP Pip-Boy Radio Stations & Adaptive Multi-Stem Music (`audio.radio`)** | Distinct gameplay/UI feature (Pip-Boy `DATA -> Radio` registration, world transmitters, DJ hooks, phase-locked music stems) with its own UI and save-state requirements. | Already cleanly scoped as **[`roadmap-0.4.md`](./roadmap-0.4.md) Pillar 1 (`radio-audio`)**. |

---

## 4. Verification & Acceptance Criteria (When Built)

1. **Zero Vanilla Regression (`--no-codemods`):** With no audio code mods active, `decide()`, `SoundControls`, and `AudioDecideSet` produce identical output and zero extra CPU/allocation overhead (secondary low-pass bit-for-bit bypassed when unset).
2. **Audio-Thread & Clamp Safety Unit Suite:** Fuzz/boundary tests for all 12 I3DL2 `reverb-preset` fields (`NaN`, `inf`, negative/huge `decay_time`/`reverb_delay`), `SoundControls` clamping + atomic non-tearing reads, and clean release on mod unload/trap/overrun.
3. **50-Sound Combat Burst Budget Test:** Verify batched `on-sounds-start` + `raycast-batch(64, sound)` stay cleanly under the 1 ms epoch budget in Rust, Luau, and QuickJS hosts with zero audio dropouts.
4. **Live Vulkan Desktop Playtest & Single End-of-Phase `.wasm` Host Rebuild:** Build Rust crates/engine first, rebuild `luau_host.wasm` + `js_host.wasm` once at end of phase, and verify the reference *Dynamic Raycast Acoustics & Helmet Muffling* mod live in-engine + cold reload (`0` errors).
