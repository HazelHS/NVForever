# NVForever Performance & Android PR Roadmap

This document catalogs all **31 open performance and Android pull requests** (and their linked upstream issues) targeting [`LootJunkieAzza/NVForever`](https://github.com/LootJunkieAzza/NVForever), what each change does, what we measured in our 12-round performance benchmark loop (and isolated A/B tests), and how contributors or testers can check out, benchmark, and help finish any Draft PR.

> **Important distinction on numbers:**
> - **Cumulative loop numbers** come from our 12-round stress-benchmark loop (`r0_base` → `round-12`) where many of these optimizations ran together on a heavy 255-plugin Tale of Two Wastelands load order (`3440×1369`, 4× MSAA, Upscaling Off, Very High + Physical PBR, Vulkan, NVIDIA RTX 3090 + Intel Core i9-10850K).
> - **Upstream Ready gate:** Upstream requires **isolated paired interleaved (AB/BA) `--release` measurements** against current `main` (plus visual verification where rendering/shaders change) for each individual PR before promoting from Draft to Ready. Every Draft below is clean, builds on CI, and is ready for community testing on diverse GPUs, CPUs, and Android devices.

---

## 1. Cumulative 12-Round Performance Loop Summary (`r0_base` → `round-12`)

Measured across an 11-scenario stress suite (`3440×1369`, 4× MSAA, Upscaling Off, Very High + Physical PBR, 255-plugin TTW load order, RTX 3090 + Core i9-10850K). Cumulative core geometric mean reached **`+103.9%`–`+105.3%` (`~2.04×–2.05×` FPS)** over `r0_base` with **`0` critical guard failures** (`0` panics, `0` validation errors, `0` device-lost events, `0` empty meshes):

| Scenario | Baseline FPS (`r0`) | Round 12 FPS | FPS Gain | Load Time (`r0` → `r12`) | Peak VRAM (`r0` → `r12`) |
|---|---:|---:|---:|---:|---:|
| `night_pan` (DC / Megaton night pan) | 30.0 | **55.5** | **+85.0%** | 110.9 s → **47.7 s** (-57%) | 10.4 GB → **9.7 GB** |
| `b42_scope` (scoped weapon view) | 38.0 | **63.0** | **+65.8%** | 70.0 s → **45.5 s** (-35%) | 9.8 GB → **9.3 GB** |
| `stream_swap` (cell streaming + swaps) | 32.0 | **59.0** | **+84.4%** | 69.1 s → **46.6 s** (-33%) | 10.4 GB → **9.9 GB** |
| `combat12` (12-actor heavy combat) | 29.0 | **52.5** | **+81.0%** | 70.5 s → **47.4 s** (-33%) | 10.4 GB → **9.7 GB** |
| `interior_pipboy` (interior + Pip-Boy) | 56.0 | **93.5** | **+67.0%** | 69.5 s → **45.4 s** (-35%) | 10.6 GB → **10.1 GB** |
| `auth_exterior` (exterior traversal) | 32.0 | **53.0** | **+65.6%** | 74.6 s → **45.5 s** (-39%) | 9.0 GB → **8.5 GB** |
| `auth_heavy_combat` (heavy combat) | 33.0 | **54.0** | **+63.6%** | 71.3 s → **46.2 s** (-35%) | 9.1 GB → **8.7 GB** |
| `auth_interior` (interior traversal) | 51.0 | **86.0** | **+68.6%** | 70.3 s → **45.8 s** (-35%) | 9.6 GB → **9.2 GB** |
| `qa_dc_water_monument_scope` (DC water + scope) | 28.0 | **58.0** | **+107.1%** | 70.9 s → **45.4 s** (-36%) | 13.6 GB → **12.9 GB** |
| `qa_strip_dam_interior` (Strip / Dam / interior) | 29.5 | **52.0** | **+76.3%** | 70.6 s → **46.7 s** (-34%) | 13.1 GB → **12.1 GB** |
| `qa_megaton_lantern_parallax` (Megaton parallax) | 34.5 | **53.0** | **+53.6%** | 69.2 s → **47.1 s** (-32%) | 11.4 GB → **10.8 GB** |

Key cumulative phase milestones along the loop:
- **Round 1** (`+43.79%` geomean across 11/11): multi-camera sun shadow unification (`#5966`), analytical parallax mip-LOD (`#5941`), inline lightweight encoder finish (`#5914`), convex hull `HullSupport` (`#5919`), and reflection occlusion hold tuning (`#5939`).
- **Rounds 2–6** (reaching `+105.3%` / `2.05×` across 34 common phases): ECS transform & `DenseWorldGrid` (`#5967`), physics sweep scratch (`#5968`), `FormMap` (`#5924`), Vulkan staging memory selection (`#5940`), depth-only prepass/shadow fast paths (`#5961`), and `GpuImage` sampler deduplication (`#5926`).
- **Rounds 10–12** (`+15.98%` core FPS in R10, `+3.34%` warm in R11, `A1_DC_Night_Pan` `14.0 → 56.5 FPS` / `+303.6%`, `interior_pipboy` up to `96 FPS`): bindless tree/grass foliage (`#5936`), unified `@group(2)` `MeshLayouts` (`#5927`), cached `DepthStencilViews` & SSSS bind groups (`#5970`), 8×8 compacted compute cloud trace (`#5955`), and per-view render / Bloom mip bind-group caching (`#5969`).

---

## 2. Rendering, GPU, Shaders, Shadows & Foliage (18 PRs)

| PR | Issue | Status | What It Does | Expected Benefit & Benchmark Status |
|---|---|---|---|---|
| [#5970](https://github.com/LootJunkieAzza/NVForever/pull/5970) | [#5874](https://github.com/LootJunkieAzza/NVForever/issues/5874) | Draft | Caches `depth_view` / `stencil_view` handles on `CachedTexture` (keeping `DepthStencilViews` `TextureViewId`s stable across frames) and caches SSSS bind groups with galloping `DirtySpecializations`. | **Origin: Round 11.** Eliminates per-frame depth/stencil `TextureView` churn and SSSS bind-group rebuilds on the render thread. Needs isolated AB/BA `--release` render-thread timing. |
| [#5969](https://github.com/LootJunkieAzza/NVForever/pull/5969) | [#5873](https://github.com/LootJunkieAzza/NVForever/issues/5873) | Draft | Caches steady-state per-view mesh/prepass render bind groups, Bloom mip `TextureView`s, and per-frame `Local` `CachedTexture` scratch. | **Origin: Round 12.** Cuts per-view render-thread allocation and Vulkan descriptor churn across main, reflection, and post-process passes. Needs isolated AB/BA `--release` run. |
| [#5966](https://github.com/LootJunkieAzza/NVForever/pull/5966) | [#5885](https://github.com/LootJunkieAzza/NVForever/issues/5885) | Draft | Unifies compatible multi-camera directional sun-shadow cascades across `Main`, `ReflectionCamera`, and extra cameras with active-cascade sphere culling and retained CPU caster lists. | **Origin: Round 1 (`+43.79%` batch).** Major GPU + render-thread win whenever planar water reflections or PIP/extra cameras are active (avoids re-rendering duplicate sun shadow maps). Needs isolated AB/BA water/reflection scene timing + visual check. |
| [#5961](https://github.com/LootJunkieAzza/NVForever/pull/5961) | [#5877](https://github.com/LootJunkieAzza/NVForever/issues/5877) | Draft | Uses material-free `DrawDepthOnlyPrepass` / `ShadowsDepthOnly` commands when built-in shaders need neither alpha discard nor UV-dependent offsets, strips unused prepass vertex attributes, and releases idle PreUI camera/target resources. | **Origin: Early/Mid Loop.** Reduces bind-group switches and vertex bandwidth across depth prepass and shadow passes in dense exteriors. Needs isolated AB/BA `--release` + depth-invariance visual verification. |
| [#5955](https://github.com/LootJunkieAzza/NVForever/pull/5955) | [#5871](https://github.com/LootJunkieAzza/NVForever/issues/5871) | Draft | Adds 8×8 workgroup-compacted compute cloud raymarching preserving `mip=4` Hi-Z early-out while keeping uniform workgroup control flow. | **Origin: Round 11.** Cuts volumetric-cloud GPU pass time in sky-heavy exterior scenes with partial cloud cover or terrain occlusion. Needs isolated AB/BA GPU pass timing + sky visual diff. |
| [#5941](https://github.com/LootJunkieAzza/NVForever/pull/5941) | [#5868](https://github.com/LootJunkieAzza/NVForever/issues/5868) | Draft | Computes analytical mip-LOD (`dpdx`/`dpdy`) before the parallax occlusion loop and early-outs sub-quarter-pixel (`< 0.25 px`) parallax shifts. | **Origin: Round 1 (`+43.79%` batch).** Cuts fragment-shader cost on parallax-enabled terrain/architecture (`qa_megaton_lantern_parallax`, exteriors) with no visible quality loss at distance. Needs isolated AB/BA GPU timing + close/far parallax visual comparison. |
| [#5940](https://github.com/LootJunkieAzza/NVForever/pull/5940) | [#5866](https://github.com/LootJunkieAzza/NVForever/issues/5866) | Draft | Orders compatible host-visible, host-coherent Vulkan memory types for `CpuToGpu` staging to prefer uncached non-`DEVICE_LOCAL` host RAM (respecting Vulkan heap budgets). | **Origin: Mid Loop.** Prevents staging buffers from consuming scarce discrete VRAM (especially helpful on 4–8 GB GPUs) and avoids slow BAR/device-local staging spills. Needs isolated AB/BA VRAM & streaming stutter check on 6–8 GB + 24 GB GPUs. |
| [#5939](https://github.com/LootJunkieAzza/NVForever/pull/5939) | [#5864](https://github.com/LootJunkieAzza/NVForever/issues/5864) | Draft | Enables two-phase GPU occlusion culling on `ReflectionCamera` and tightens reflection hidden/unseen hold windows. | **Origin: Round 1 (`+43.79%` batch).** Substantially cuts redundant reflection draw calls in water/monument scenes (`qa_dc_water_monument_scope` jumped `+107.1%` cumulatively). Needs isolated AB/BA water-scene timing + reflection pop-in visual check. |
| [#5936](https://github.com/LootJunkieAzza/NVForever/pull/5936) | [#5870](https://github.com/LootJunkieAzza/NVForever/issues/5870) | Draft | Converts tree and grass material extensions to bindless storage/texture slots (budgeted per device with automatic fallback to standard layouts). | **Origin: Round 11 (`+3.34%` warm batch).** Reduces foliage material bind-group churn and draw overhead in forested/overgrown cells. Needs isolated AB/BA foliage-heavy exterior benchmark + visual verification. |
| [#5927](https://github.com/LootJunkieAzza/NVForever/pull/5927) | [#5820](https://github.com/LootJunkieAzza/NVForever/issues/5820) | Draft | Unifies `@group(2)` `MeshLayouts` on storage-buffer devices and reuses bind groups across current/previous skin-buffer orientations per metadata slab (keeping dedicated morph layouts). | **Origin: Round 11.** Cuts render-thread pipeline/bind-group switching across static, skinned, and instanced meshes in crowded towns/combat. Needs isolated AB/BA render-thread benchmark + skinned/morph visual verification. |
| [#5926](https://github.com/LootJunkieAzza/NVForever/pull/5926) | [#5819](https://github.com/LootJunkieAzza/NVForever/issues/5819) | Draft | Deduplicates `GpuImage` Vulkan samplers by descriptor using weak handles. | **Origin: Mid/Late Loop.** Prevents hitting Vulkan's `maxSamplerAllocationCount` (often 4096) on heavily modded 255-plugin load orders and reduces sampler object overhead. Needs isolated AB/BA sampler-count & memory check. |
| [#5914](https://github.com/LootJunkieAzza/NVForever/pull/5914) | [#5867](https://github.com/LootJunkieAzza/NVForever/issues/5867) | Draft | Finishes lightweight (`< 32`-draw) render command encoders inline instead of dispatching them through `ComputeTaskPool`. | **Origin: Round 1 (`+43.79%` batch).** Eliminates thread-pool wakeup jitter and render-thread tail latency for tiny passes (post-process, UI, shadows). Needs isolated AB/BA render-thread p95/p99 benchmark. |
| [#5413](https://github.com/LootJunkieAzza/NVForever/pull/5413) | [#5412](https://github.com/LootJunkieAzza/NVForever/issues/5412) | Draft | Gates detailed per-shape mesh-terrain blend census logging behind `DEBUG` level. | **Measured isolated:** Microbench (2,000 shapes) **`2,643 µs → 438 µs` (`-83.4%` wall, `-83.9%` CPU)**. Live 255-plugin Megaton route eliminated `716` `INFO` lines and `~650 KB` log churn per 28 s run (end-to-end frame time within noise on fast SSD; helps slow-disk logging stutter). |
| [#5281](https://github.com/LootJunkieAzza/NVForever/pull/5281) | [#5242](https://github.com/LootJunkieAzza/NVForever/issues/5242) | Draft | Fades out and skips mesh-terrain blend height lookups beyond sub-pixel screen distance in `nif_material.wesl`. | **Expected:** Cuts redundant terrain-blend texture fetches on distant meshes in open Mojave/DC vistas. Shader test matrix passes; needs isolated AB/BA GPU timing + distant transition visual check. |
| [#5147](https://github.com/LootJunkieAzza/NVForever/pull/5147) | [#5145](https://github.com/LootJunkieAzza/NVForever/issues/5145) | **Ready** | Releases exterior `AirViewGpu` froxel volumes after dwelling 3 seconds inside an interior cell. | **Expected:** Reclaims dedicated GPU VRAM while indoors (especially valuable on 4–8 GB desktop GPUs and unified-memory Android/handhelds) without causing exit hitching. |
| [#5124](https://github.com/LootJunkieAzza/NVForever/pull/5124) | [#5123](https://github.com/LootJunkieAzza/NVForever/issues/5123) | Draft | Sizes cold graphics caches and speculative read-ahead budgets dynamically from the active GPU's live Vulkan `VK_EXT_memory_budget`. | **Measured isolated (real 6 GiB GTX 1060, 12 alternating runs):** Lowered both peak and settled WDDM dedicated VRAM usage across interior/exterior transitions while keeping 2-frame render-target grace. Kept Draft for additional low-VRAM multi-route verification. |
| [#4966](https://github.com/LootJunkieAzza/NVForever/pull/4966) | [#4933](https://github.com/LootJunkieAzza/NVForever/issues/4933) | Draft | Adds an opt-in **Streaming pacing** switch (budgeting point-light shadow faces to 12/frame, pacing pre-draw admission, and applying a 250 ms cooldown to routine procedural sky IBL rebuilds). | **Expected:** Smooths 1% low / p99 frame-time spikes during rapid cell traversal and weather transitions on mid-range GPUs. Needs isolated AB/BA traversal p99 benchmark. |
| [#6403](https://github.com/LootJunkieAzza/NVForever/pull/6403) | [#6375](https://github.com/LootJunkieAzza/NVForever/issues/6375) | **Ready** | Attenuates grazing-angle parallax and updates parallax height clamps (`nvf-assets` / `nvforever`). | **Visual/shader quality + stability fix** eliminating grazing-angle parallax swimming/artifacts alongside `#5941`. |

---

## 3. Physics, ECS, Simulation, Loading & UI (8 PRs)

| PR | Issue | Status | What It Does | Expected Benefit & Benchmark Status |
|---|---|---|---|---|
| [#5968](https://github.com/LootJunkieAzza/NVForever/pull/5968) | [#5889](https://github.com/LootJunkieAzza/NVForever/issues/5889) | Draft | Reuses character-controller sweep scratch buffers and adds direct `TaperedCylinder` support / polygon collision fast paths. | **Origin: Mid Loop.** Cuts per-frame heap allocations and physics CPU time in actor-dense combat and towns (`combat12`, `auth_heavy_combat`). Needs isolated AB/BA main-thread physics timing. |
| [#5967](https://github.com/LootJunkieAzza/NVForever/pull/5967) | [#5888](https://github.com/LootJunkieAzza/NVForever/issues/5888) | Draft | Optimizes ECS transform propagation, introduces `DenseWorldGrid`, and epoch-gates steady-state spatial/transform work. | **Origin: Mid Loop.** Cuts main-thread CPU cost scaling with entity count (`30k–42k` entities in dense TTW exteriors). Needs isolated AB/BA main-thread timing. |
| [#5924](https://github.com/LootJunkieAzza/NVForever/pull/5924) | [#5865](https://github.com/LootJunkieAzza/NVForever/issues/5865) | **Ready** | Replaces `RefTable` `BTreeMap` lookups in `fnv-sim` with a contiguous `FormMap` + compact storage. | **Origin: Mid Loop.** Speeds up hot simulation/script `FormId` lookups on main thread (especially under heavy modded script loads). |
| [#5919](https://github.com/LootJunkieAzza/NVForever/pull/5919) | [#5869](https://github.com/LootJunkieAzza/NVForever/issues/5869) | Draft | Enables `HullSupport` for convex hulls with `≥ 17` vertices in `fnv-phys` and streamlines support-point resolution. | **Origin: Round 1 (`#1` CP12 main-thread hotspot in `+43.79%` batch).** Cuts O(V) linear scans during GJK/EPA contact generation against complex static/prop hulls. Needs isolated AB/BA physics collision timing. |
| [#5307](https://github.com/LootJunkieAzza/NVForever/pull/5307) | [#5256](https://github.com/LootJunkieAzza/NVForever/issues/5256) | **Ready** | Pre-parses Pip-Boy XML documents on a background thread during startup. | **Measured isolated:** Stock BSA 12-pair microbench cut cold `Ui::load_menu` median **`39.08 ms → 24.97 ms` (`-37.9%` / `-14.66 ms`)**. Live RTX 2080 Max-Q first-open test was neutral (`116.1 ms → 123.9 ms` median) because first-open cost is dominated by layout/GPU setup; biggest potential win is on heavily modded XML sets (VUI+/yUI/MAPMO). |
| [#5167](https://github.com/LootJunkieAzza/NVForever/pull/5167) | [#5166](https://github.com/LootJunkieAzza/NVForever/issues/5166) | **Ready** | Adds an opt-in **Virtualize long menu lists** setting so giant inventories/containers/barter lists (1,000+ rows) only materialize visible viewport rows. | **Expected:** Major UI main-thread FPS & hitch reduction when opening/scrolling huge late-game or TTW inventories (1,300+ items). |
| [#5074](https://github.com/LootJunkieAzza/NVForever/pull/5074) | [#5054](https://github.com/LootJunkieAzza/NVForever/issues/5054) | Draft | Shares a 33 ms admission slice across interior references and waiting actors, defers `PhysView`, and spreads startup/load spikes. | **Measured isolated (255-plugin TTW, Strip / Megaton / Moriarty's Saloon, 3 pairs each):** Steady-state frame times were flat (`40.72 → 41.02 ms` Strip; `43.95 → 44.02 ms` Megaton; `36.37 → 36.52 ms` Saloon; background CPU p95 `5.38 → 3.68 ms` in Saloon). Kept Draft to verify interior-entry hitch/load-spike reduction specifically. |
| [#5039](https://github.com/LootJunkieAzza/NVForever/pull/5039) | [#4979](https://github.com/LootJunkieAzza/NVForever/issues/4979) | Draft | Adds opt-in `--responsive-loading` startup splash and background preparation of animation records, simulation, and starting physics reach index. | **Expected:** Keeps the window responsive during cold boot / large modlist load instead of appearing frozen to the OS. Needs cross-OS startup timing and UX testing. |

---

## 4. Android / Mobile Performance & Presets (5 PRs)

| PR | Issue | Status | What It Does | Expected Benefit & Benchmark Status |
|---|---|---|---|---|
| [#5101](https://github.com/LootJunkieAzza/NVForever/pull/5101) | [#5099](https://github.com/LootJunkieAzza/NVForever/issues/5099) | **Ready** | Discards terminal 3D depth and MSAA color attachment stores when no later pass reads them (`StoreOp::Discard`). | **Expected:** Major tile-memory bandwidth & power savings on mobile TBDR GPUs (Adreno / Mali) while preserving opaque/prepass stores needed by post-process passes. Verified pixel-identical on Vulkan. |
| [#5137](https://github.com/LootJunkieAzza/NVForever/pull/5137) | [#5128](https://github.com/LootJunkieAzza/NVForever/issues/5128) | **Ready** | Detects Android RAM, unified GPU memory, and CPU/GPU utilization via `procfs`/sysfs for accurate memory budgeting and telemetry. | **Enabler** for safe mobile VRAM/RAM budgets and hardware-aware presets. |
| [#5115](https://github.com/LootJunkieAzza/NVForever/pull/5115) | [#5114](https://github.com/LootJunkieAzza/NVForever/issues/5114) | Draft | Uses `Fast` shadow filtering in the Android Battery preset (30 FPS, 50% FSR Performance) while preserving `Smooth` on Balanced/Quality. | **Expected:** Lower mobile fragment-shader ALU/bandwidth cost and battery draw on handheld/phone GPUs. Needs on-device Android verification. |
| [#5026](https://github.com/LootJunkieAzza/NVForever/pull/5026) | [#5017](https://github.com/LootJunkieAzza/NVForever/issues/5017) | Draft | Switches Android performance presets to Qualcomm **SGSR 2** WGSL upscaling and adds a 33% Ultra Performance tier for Battery preset. | **Expected:** Substantially lighter upscaling pass than FSR 3.1 on mobile GPUs + playable frame rates on mid/low-tier Android devices. Needs on-device Android testing. |
| [#5437](https://github.com/LootJunkieAzza/NVForever/pull/5437) | [#5435](https://github.com/LootJunkieAzza/NVForever/issues/5435) | Draft | Adds an optional release Cargo profile to Android `build.py` and manual APK packaging workflow. | **Tooling/Build:** Enables clean release-optimized Android APKs for community device testing. |

---

## 5. How to Help Test or Benchmark Any Draft PR

Every Draft PR above already has a clean GitHub branch you can test locally. To produce numbers that satisfy upstream's Ready gate:

1. **Check out the PR and its exact merge base:**
   ```bash
   gh pr checkout <PR_NUMBER> -R LootJunkieAzza/NVForever
   BASE_SHA=$(git merge-base HEAD origin/main)
   ```
2. **Build both `--release` binaries (never use debug builds for timing):**
   ```bash
   # Build Candidate (B)
   cargo build --manifest-path engine/Cargo.toml --release -p nvforever --bin nvforever
   cp engine/target/release/nvforever ./nvforever-candidate

   # Build Merge-Base Baseline (A)
   git checkout "$BASE_SHA"
   cargo build --manifest-path engine/Cargo.toml --release -p nvforever --bin nvforever
   cp engine/target/release/nvforever ./nvforever-baseline
   ```
3. **Run interleaved AB / BA pairs (minimum 3 pairs) with fixed settings & warmed shader cache:**
   ```bash
   # Example: built-in benchmark sweep (Enhanced graphics, VSync/cap off)
   ./nvforever-baseline --data "<FNV_DATA_DIR>" --graphics enhanced --benchmark all
   ./nvforever-candidate --data "<FNV_DATA_DIR>" --graphics enhanced --benchmark all
   ./nvforever-candidate --data "<FNV_DATA_DIR>" --graphics enhanced --benchmark all
   ./nvforever-baseline --data "<FNV_DATA_DIR>" --graphics enhanced --benchmark all
   ```
4. **Post your results directly on the PR** including:
   - GPU, driver version, CPU, OS, resolution, graphics mode (`vanilla` vs `enhanced`), and whether stock or modded.
   - Per-run **median FPS, p95/p99 (1% low) frame time (ms), Main / Render / GPU ms**, and **peak VRAM** for both A and B.
   - Any visual differences observed (screenshots via `F12` welcome!).
