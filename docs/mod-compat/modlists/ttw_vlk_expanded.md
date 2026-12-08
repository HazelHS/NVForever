# TTW VLK Expanded — Installed Modlist & NVForever Verification Index

Snapshot date: **2026-12-08** | Target build: [`jojokengly/NVForever:main`](https://github.com/jojokengly/NVForever) | Back to [Full Compatibility Index](../MODPACK-COMPAT-INDEX.md)

> **Sanitized public reference** of the full **TTW VLK Expanded** playtest & regression modlist (**1,128 enabled mod packages**, **255 active `.esm`/`.esp` plugins**), built on top of **VeryLastKiss's Tale of Two Wastelands (VLK TTW, rev 66)** and tested live on NVForever (RTX-class Vulkan desktop + Pip-Boy/UI parity & automated mod regression suite).

## Executive Summary

| Metric | Count | Notes |
|---|---:|---|
| **Total Installed & Enabled Mod Packages** | **1128** | Full TTW VLK Expanded load order |
| **Active `.esm` / `.esp` Plugins** | **255** | Full 255-plugin TTW load order (`FalloutNV.esm` + all DLCs + FO3/TTW + expansions) |
| **Baseline Original VLK TTW (Rev 66)** | **906** | Unchanged: **811** · Updated/Swapped: **84** · Added: **233** · Removed: **14** |
| **Dedicated Action-Parity Verified (`Verified Live`)** | **135** | Core extenders, UI frameworks, gameplay/animation mods verified on live action-parity + save/reload |
| **Native Built-In (64-bit Bevy Superseded)** | **41** | 32-bit/D3D9 engine patches natively superseded by NVForever's 64-bit Rust/Bevy/Vulkan engine |
| **Active in Live 255-Plugin TTW Playtest** | **871** | Plugins, ScriptRunner/INI, UI XML, kNVSE anims, PBR/Parallax, textures, meshes, audio, and LOD running live with `0` errors |

### Breakdown by NVForever Support & Verification Status

| Support & Verification Status | Packages | Share | Meaning |
|---|---:|---:|---|
| **Verified Live (Action-Parity)** | 135 | 12.0% | Passed dedicated live gameplay action-parity checklist + save/reload verification with zero runtime errors |
| **Verified in Live 255-Plugin TTW** | 462 | 41.0% | Active plugin, UI XML, ScriptRunner/INI, or kNVSE animation mod loaded and running in the live 255-plugin TTW build |
| **Native VFS / Asset Support (Live TTW)** | 390 | 34.6% | Loose or BSA textures, meshes, audio, or LOD rendered natively by NVForever's VFS/NIF/DDS pipeline |
| **Native Asset / PBR-Parallax (Live TTW)** | 19 | 1.7% | Parallax and Physically Based texture/mesh packs rendered natively by NVForever Physical Lighting & parallax |
| **Installed (Plugin Merged/Inactive)** | 77 | 6.8% | Assets deployed in the load order; plugin merged into a patch or superseded by another active plugin |
| **Native Built-In (64-bit Bevy)** | 41 | 3.6% | 32-bit/D3D9 stability, heap, tick, lag, or shader bugfix natively superseded by NVForever's 64-bit Bevy/Vulkan engine |
| **Out of Scope (Native Alt)** | 3 | 0.3% | External D3D9 shader injector (NVR) superseded by NVForever's native Physical Lighting; script shims keep dependent mods running |
| **Loads in Live TTW (Code-Ready)** | 1 | 0.1% | Loads cleanly in live TTW; dedicated interactive action-parity audit still queued |

### Breakdown by Mod Type

| Mod Type | Packages | NVForever Engine Subsystem |
|---|---:|---|
| **Textures / Meshes / Audio** | 356 | Native VFS, DDS/BCn (incl. PNG-in-DDS fallback), NIF mesh/material, OGG/WAV/LIP audio |
| **ESP / ESM Plugin** | 294 | Native ESM/ESP record loader, FormStore, OBScript/xNVSE source compiler & VM |
| **ESPless / ScriptRunner / INI** | 219 | Native JIP Script Runner (`gr_`/`ln_`/`gn_`/`gl_`/`gx_`), UDFs, BOS, Stewie modular INIs, MCM JSON |
| **NVSE / Engine DLL** | 71 | Native Rust clean-room implementations of extender APIs (xNVSE, JIP, JG, ShowOff, kNVSE, Stewie, SUP, etc.) + 64-bit native engine |
| **UI / HUD XML** | 49 | Native XML tile engine, UIO prefab injection, VUI+/MAPMO/yUI/MCM/Pip-Boy CRT & vector rendering |
| **Config / Patch / Utility** | 47 | INI overrides, compatibility patches, and load-order configuration files |
| **kNVSE / Animation** | 30 | Native kNVSE `AnimGroupOverride` & `.kf` skeletal animation blending |
| **Animation + Plugin** | 27 | ESP/ESM plugin paired with kNVSE/`.kf` animation overrides |
| **PBR / Parallax Assets** | 17 | Native Physical Lighting, parallax depth mapping, and specular/envmap pipelines |
| **UI / HUD + Plugin** | 15 | ESP/ESM plugin paired with custom HUD/menu XML overlays |
| **LOD / World Assets** | 3 | Native distant terrain, object, and tree LOD streaming |

---

## 1. Changes vs. Original VeryLastKiss's TTW (Rev 66)

Compared directly against the baseline **VeryLastKiss's TTW (rev 66)** collection (**906** enabled packages):
- **Kept unchanged (`VLK Base`):** 811 packages
- **Updated / version-swapped (`VLK Updated`):** 84 packages (78 Nexus mods updated to newer versions/variants)
- **Added on top of VLK TTW (`Added`):** 233 packages
- **Removed / disabled from VLK TTW:** 14 packages

### 1.1 Removed / Disabled from Original VLK TTW (14 Packages)

| Mod | Original Version | Reason / Notes |
|---|---|---|
| [FNVLODGen Resources](https://www.nexusmods.com/newvegas/mods/58562) | `1.1` | Offline LOD generation resource package (pre-generated LOD assets retained) |
| [Heat Haze](https://www.nexusmods.com/newvegas/mods/76286) | `1.2.1` | D3D9 post-process effect removed in favor of NVForever native lighting/atmosphere |
| [Items Transformed - Enhanced Meshes (ITEM)](https://www.nexusmods.com/newvegas/mods/85622) | `3.0` | Replaced by alternative mesh/clutter overhaul stack |
| JIP Localized Damage Fix | `—` | 32-bit DLL fix not needed on NVForever |
| [Meshes and Collision - Totally Enhanced Nifs (MAC-10)](https://www.nexusmods.com/newvegas/mods/83815) | `14.5` | Replaced by updated TTW-compatible MAC-10 package in Added list |
| [MoreMojave](https://www.nexusmods.com/newvegas/mods/69809) | `5.4` | Disabled to avoid worldspace/cell conflicts with added TTW/Mojave expansion packs |
| [MoreMojave - Hotfix](https://www.nexusmods.com/newvegas/mods/69809) | `5.4b` | Disabled to avoid worldspace/cell conflicts with added TTW/Mojave expansion packs |
| [New Vegas Heap Replacer (NVHR)](https://www.nexusmods.com/newvegas/mods/69779) | `4.2` | 32-bit heap replacer — natively obsolete on 64-bit NVForever |
| [New Vegas Landscape Overhaul Re-Remastered](https://www.nexusmods.com/newvegas/mods/74218) | `2.2a` | Disabled in favor of alternative terrain/landscape texture stack |
| [NVAC - New Vegas Anti Crash](https://www.nexusmods.com/newvegas/mods/53635) | `7.5.1.0` | 32-bit crash patch — natively obsolete on 64-bit NVForever |
| Party Banter 2.0 | `—` | Disabled in expanded profile |
| Seven Small Tweaks Merged | `—` | Replaced by individual tweaks / native NVForever settings |
| [Simple Interior Lighting Enhancement (SILE)](https://www.nexusmods.com/newvegas/mods/71390) | `2.0.1` | Removed in favor of NVForever's native Physical Lighting / RTGI / SSGI / interior lighting pipeline |
| [Simple Interior Lighting Enhancement (SILE) - INI](https://www.nexusmods.com/newvegas/mods/71390) | `2.0` | Removed in favor of NVForever's native Physical Lighting / RTGI / SSGI / interior lighting pipeline |

### 1.2 Updated / Variant Swaps vs. Original VLK TTW (78 Mods / 84 Packages)

<details>
<summary>Expand all 78 updated / variant-swapped mods</summary>

| Mod | Original VLK Version | TTW VLK Expanded Version |
|---|---|---|
| [Accurate Stars](https://www.nexusmods.com/newvegas/mods/75522) | `2.11` | `2.3` |
| [Animated Location Discovery](https://www.nexusmods.com/newvegas/mods/94822) | `1.5` | `1.8` |
| [Animated Moments](https://www.nexusmods.com/newvegas/mods/92752) | `1.3.1` | `1.3.3` |
| [B42 Weapon Inertia](https://www.nexusmods.com/newvegas/mods/64335) | `1.4` | `1.5` |
| [Base Object Swapper (BOS)](https://www.nexusmods.com/newvegas/mods/83934) | `1.0` | `2.0.0` |
| [Baseball Bats Ratified - TTW](https://www.nexusmods.com/newvegas/mods/94305) | `1.0` | `1.2` |
| [Better Caravan](https://www.nexusmods.com/newvegas/mods/81002) | `1.6` | `1.9` |
| [Capital Wasteland Settlements Redesign TTW (CWSR)](https://www.nexusmods.com/newvegas/mods/88394) | `1.5` | `1.5.1` |
| [Companions and Traders Keywords](https://www.nexusmods.com/newvegas/mods/83126) | `1.3` | `1.4` |
| [Crafting and Repair Animations](https://www.nexusmods.com/newvegas/mods/92599) | `1.5` | `1.7` |
| [Dark's Desert Natural Weathers (DNW) Patch Emporium - Dry Wells Patch](https://www.nexusmods.com/newvegas/mods/88460) | `1.1.0` | `2.1.0` |
| [Decals Plus](https://www.nexusmods.com/newvegas/mods/93683) | `1` | `1.1` |
| [Deimos Loading Screens Optimized](https://www.nexusmods.com/newvegas/mods/93948) | `1.7` | `2.6` |
| [Depth Resolve - NVSE](https://www.nexusmods.com/newvegas/mods/93991) | `1.3.0` | `1.3.1` |
| [Economy Overhaul](https://www.nexusmods.com/newvegas/mods/62899) | `3.0.5` | `3.0.7` |
| [Enhanced Animations - 3rd Person Movement, Enhanced Animations - 3rd Person Movement - TOTNW Patch](https://www.nexusmods.com/newvegas/mods/95967) | `1.01` | `1.0, 1.03a` |
| [Enhanced Animations - Pip-Boy](https://www.nexusmods.com/newvegas/mods/96088) | `1.15` | `1.21` |
| [Essential DLC Enhancements Merged](https://www.nexusmods.com/newvegas/mods/73803) | `1.4.2` | `1.5.4` |
| [Essential Vanilla Enhancements Merged](https://www.nexusmods.com/newvegas/mods/78877) | `1.3.9` | `1.5.2` |
| [Exterior Emittance Fix - NVSE](https://www.nexusmods.com/newvegas/mods/80443) | `1.2` | `1.31` |
| [Fallout 3 Interior Optimization Project](https://www.nexusmods.com/newvegas/mods/85909) | `1.13` | `1.90` |
| [FNV Mod Limit Fix - MLF](https://www.nexusmods.com/newvegas/mods/68714) | `5` | `7` |
| [Friend of the Night and Atomic Perk Removal, Immersion Mods Merged - FPGE Patch, Just Assorted Mods (JAM) - VLK Settings, One HUD (oHUD) - INI, VLK Credits, VLK Firearms Preset, VLK TTW MAPMO, VLK TTW Tweaks Preset](https://www.nexusmods.com/newvegas/mods/77434) | `1.02` | `1.00, 1.01, 1.03, 1.06, 1.25, 1.26` |
| [Functional Post Game Ending (FPGE)](https://www.nexusmods.com/newvegas/mods/66726) | `8.2` | `8.8.1` |
| [Goodies - TTW, Goodies - TTW INI](https://www.nexusmods.com/newvegas/mods/91038) | `2.3.5a3` | `2.4, 2.4.1.3` |
| [Harder New Vegas Strip Access](https://www.nexusmods.com/newvegas/mods/71643) | `2.1.1` | `2.1.2` |
| [Helmet Overlay - Animation Addon](https://www.nexusmods.com/newvegas/mods/91850) | `1.1.1` | `1.2.0` |
| [High Resolution Screens](https://www.nexusmods.com/newvegas/mods/77989) | `1.1` | `1.2` |
| [High Resolution Water Fog](https://www.nexusmods.com/newvegas/mods/78400) | `1.0b` | `1.2` |
| [Idle Variety](https://www.nexusmods.com/newvegas/mods/85718) | `1.40a` | `1.40e` |
| [Idle Variety - Party Banter 2.0 Patch](https://www.nexusmods.com/newvegas/mods/93710) | `1.0.0` | `3.1.1` |
| [Idle Variety - Patches](https://www.nexusmods.com/newvegas/mods/87418) | `1.14` | `1.17` |
| [Improved Toolbox - 2K](https://www.nexusmods.com/newvegas/mods/82868) | `1.3` | `1.4` |
| [Inviting Vaults](https://www.nexusmods.com/newvegas/mods/80872) | `2.0` | `3.0` |
| [Iron Sights Aligned, Iron Sights Aligned - Mod Support](https://www.nexusmods.com/newvegas/mods/81933) | `1.9` | `2.4, 5.4` |
| [JohnnyGuitar - NVSE](https://www.nexusmods.com/newvegas/mods/66927) | `5.20` | `5.28` |
| [LStewieAL's Tweaks and Engine Fixes](https://www.nexusmods.com/newvegas/mods/66347) | `9.81` | `10.05` |
| [Lumen - Extended, Lumen - Extended - Ascended Hotel Lamp Patch, Lumen - Extended - Micro Clutter Patch, Lumen - Extended - Speed of Light Patch](https://www.nexusmods.com/newvegas/mods/94646) | `1.22` | `1, 1.01, 1.50` |
| [Machetes Ratified](https://www.nexusmods.com/newvegas/mods/94614) | `1.1` | `1.2` |
| [Main And Pause Menus Overhaul (MAPMO)](https://www.nexusmods.com/newvegas/mods/74365) | `6.0.2` | `6.4` |
| [Modern Help Menu](https://www.nexusmods.com/newvegas/mods/94135) | `1.0.4` | `1.0.6` |
| [Muzzle Flash Light Fix](https://www.nexusmods.com/newvegas/mods/81201) | `1.0a` | `2` |
| [New Vegas Script Extender (xNVSE)](https://www.nexusmods.com/newvegas/mods/67883) | `6.4.4` | `6.4.9` |
| [Novac Apartment Revised - TTW](https://www.nexusmods.com/newvegas/mods/88966) | `1.03` | `1.1` |
| [P6 - .32 Pistols - TTW](https://www.nexusmods.com/newvegas/mods/92095) | `1.2` | `3.0` |
| [P6 - BB Guns](https://www.nexusmods.com/newvegas/mods/94084) | `4.0` | `4.1` |
| [P6 - Classic Props](https://www.nexusmods.com/newvegas/mods/92285) | `1.61` | `1.73` |
| [P6 - Detonators](https://www.nexusmods.com/newvegas/mods/91222) | `1.7` | `3.0` |
| [P6 - Flare Guns - Modern](https://www.nexusmods.com/newvegas/mods/91931) | `1.0` | `3.0` |
| [P6 - LAER](https://www.nexusmods.com/newvegas/mods/92918) | `2.2` | `3.0` |
| [P6 - Melee Weapons](https://www.nexusmods.com/newvegas/mods/92350) | `2.3.1` | `2.8` |
| [P6 - Mentats - (BOS)](https://www.nexusmods.com/newvegas/mods/92615) | `2.0` | `3.0` |
| [P6 - Plasma Defenders](https://www.nexusmods.com/newvegas/mods/93828) | `2.1A` | `2.2` |
| [P6 - Power Fists](https://www.nexusmods.com/newvegas/mods/92979) | `1.5` | `2.0` |
| [P6 - Pulse Guns and Sonic Emitters](https://www.nexusmods.com/newvegas/mods/92696) | `1.2.0` | `2.0` |
| [Physically Based Textures - Everything](https://www.nexusmods.com/newvegas/mods/94227) | `1.04` | `1.06` |
| [Pip-Boy Screen Always On - No Plugin](https://www.nexusmods.com/newvegas/mods/72780) | `2.8.2` | `2.8.3` |
| [Pipboy Holo Panel ESPless, Pipboy Holo Panel ESPless - INI](https://www.nexusmods.com/newvegas/mods/86483) | `1.35` | `1.34, 1.36` |
| [Playing Hercules and Zeus](https://www.nexusmods.com/newvegas/mods/64922) | `2.00` | `2.01` |
| [PM's HD Legion Overhaul - 2K](https://www.nexusmods.com/newvegas/mods/67595) | `1.1` | `1.2` |
| [Quality of Life (QOL), Quality of Life (QOL) - INI](https://www.nexusmods.com/newvegas/mods/87280) | `1.16` | `1.20, 1.20d` |
| [Radiation Visuals](https://www.nexusmods.com/newvegas/mods/84917) | `3.4.0` | `4.1.1` |
| [Shader Loader - NVSE](https://www.nexusmods.com/newvegas/mods/87814) | `1.32` | `1.40` |
| [ShowOff xNVSE, ShowOff xNVSE - INI](https://www.nexusmods.com/newvegas/mods/72541) | `1.82` | `--, 1.84` |
| [Smoke for Smokers](https://www.nexusmods.com/newvegas/mods/89192) | `2.0.1` | `2.0.2` |
| [Snug Blankets - ESPless](https://www.nexusmods.com/newvegas/mods/95745) | `1.0` | `1.1` |
| [Stupendous Seats](https://www.nexusmods.com/newvegas/mods/80478) | `1.0` | `2.0` |
| [Sweet 6 Shooter Perk Pack - TTW](https://www.nexusmods.com/newvegas/mods/73438) | `17.09` | `17.15` |
| [The Great DC Interior Overhaul (TGDCIO)](https://www.nexusmods.com/newvegas/mods/90412) | `1.3.1` | `1.3.2` |
| [The Great Mojave Interior Overhaul (TGMIO)](https://www.nexusmods.com/newvegas/mods/70165) | `1.10.1` | `1.10.2` |
| [The Long 15 - Idle Variety Patch, The Long 15 - NCR Expansion](https://www.nexusmods.com/newvegas/mods/94306) | `1.2` | `1.0, 1.4` |
| [The Mod Configuration Menu (MCM) - Extender](https://www.nexusmods.com/newvegas/mods/93642) | `1.5.0` | `1.6.3` |
| [Titans of The New West (TOTNW), Titans of The New West (TOTNW) - INI](https://www.nexusmods.com/newvegas/mods/78688) | `2.1.51a` | `2.1.50, 2.1.51d` |
| [TTW Fallout 3 LOD](https://www.nexusmods.com/newvegas/mods/90327) | `1.7.2` | `1.7.3` |
| [TTW New Vegas Speech Checks, TTW New Vegas Speech Checks - Reputations Patch](https://www.nexusmods.com/newvegas/mods/68736) | `1.6` | `1.5, 1.6.3` |
| [Type4 (T4) - Compatibility Edition (VLK Body)](https://www.nexusmods.com/newvegas/mods/91157) | `1.3.1` | `2.1` |
| [Viewmodel Shake Fix - NVSE](https://www.nexusmods.com/newvegas/mods/84443) | `1.2` | `1.21` |
| [Window Ambient Light at Night Expanded](https://www.nexusmods.com/newvegas/mods/95957) | `1.4.1` | `2.4.5` |

</details>

### 1.3 Added on Top of Original VLK TTW (233 Packages)

<details>
<summary>Expand all 233 added packages (with Mod Type & Verification Status)</summary>

| Mod | Version | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|
| [-TTW 3.4- Alton IL - Huge Quest and World Mod - Alton IL TTW](https://www.nexusmods.com/newvegas/mods/75162) | `3.3.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Alton, IL.esm |
| [3D Trash](https://www.nexusmods.com/newvegas/mods/92592) | `1.13` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [3DNPC Fallout 3 Bundle for TTW All In One Plugin](https://www.nexusmods.com/newvegas/mods/83484) | `3.00` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFO3Bundle.esm |
| [3DNPC FO3 - District of Columbia Jackson patch](https://www.nexusmods.com/newvegas/mods/96778) | `1.0.0` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (3DNPCFO3_DCA_Jackson_Patch.esp) |
| [Aim Collision Indicator](https://www.nexusmods.com/newvegas/mods/90031) | `1.9.3` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Alt's Animation - Mesmetron](https://www.nexusmods.com/newvegas/mods/85416) | `1.0` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [AM Gun addon Unique Weapons Tracker Quest TTW](https://www.nexusmods.com/newvegas/mods/92384) | `1.0` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Another Ghoul Variation Mod TTW](https://www.nexusmods.com/newvegas/mods/82237) | `1.3c` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Another Millenia Gun Add-on](https://www.nexusmods.com/newvegas/mods/77358) | `2.2` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): mil_Add-On.esp |
| [Anya Volkova](https://www.nexusmods.com/newvegas/mods/91654) | `1.1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Anya.esp |
| [Armored Wastelands](https://www.nexusmods.com/newvegas/mods/91813) | `26.06` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp |
| [Assorted ySI Ex Mod Patches](https://www.nexusmods.com/newvegas/mods/84352) | `1.02` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ATrailOfCrumbs](https://www.nexusmods.com/newvegas/mods/66267) | `1.8` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): A Trail of Crumbs.esm |
| [aWRP resources](https://www.nexusmods.com/newvegas/mods/82558) | `2.1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [aWRP WTH TTW scripts](https://www.nexusmods.com/newvegas/mods/93494) | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Optics](https://www.nexusmods.com/newvegas/mods/81641) | `0.21b` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [B42 True Leaning - Q E](https://www.nexusmods.com/newvegas/mods/81872) | `0.20b` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [Barter Categories Icons](https://www.nexusmods.com/newvegas/mods/87508) | `0.1.8` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Better Flashlight NVSE](https://www.nexusmods.com/newvegas/mods/98905) | `1.1.6` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Bittercup Black Rose](https://www.nexusmods.com/newvegas/mods/99257) | `1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bread And Clutter](https://www.nexusmods.com/newvegas/mods/99574) | `1.02` | `ESPless / ScriptRunner / INI` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Bread And Clutter Bad Touch And Lumen Patch](https://www.nexusmods.com/newvegas/mods/99574) | `1.02` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Capital Content Compatibility | `1.0` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Capital Content Compatibility.esp) |
| [Capital Landscapes (TTW)](https://www.nexusmods.com/newvegas/mods/91339) | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Landscapes.esm |
| [Capital Landscapes 1.02 Update](https://www.nexusmods.com/newvegas/mods/91339) | `1.02` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Landscapes.esm |
| [Capital Wasteland Landscape](https://www.nexusmods.com/newvegas/mods/91506) | `1.12` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Wasteland Landscape.esp |
| [Capital Wasteland Settlements Redesign - Patch](https://www.nexusmods.com/newvegas/mods/95893) | `1.0.0` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [CarlZee's Weapon Pack](https://www.nexusmods.com/newvegas/mods/77320) | `1.5` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): CarlZeeWeaponPack.esp |
| [Cartographer](https://www.nexusmods.com/newvegas/mods/88451) | `1.2.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Cartographer.esp |
| CastImmediate Spell Context Compatibility Guard | `2026.10.21.1` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Colorful Icons Support](https://www.nexusmods.com/newvegas/mods/85075) | `2.3` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Combat Armor Retextures](https://www.nexusmods.com/newvegas/mods/59752) | `V1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Condition Meter Icons](https://www.nexusmods.com/newvegas/mods/91552) | `1.3.3` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consumables Widget](https://www.nexusmods.com/newvegas/mods/91698) | `1.3` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Crash Logger](https://www.nexusmods.com/newvegas/mods/82540) | `5.17a` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| Custom Meshes Patch (Local Archive) | `—` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [D.C NPCs - Fallout 3 Anniversary Patch (TTW)](https://www.nexusmods.com/newvegas/mods/25834) | `2.0.4.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): D.C NPCs - Fallout 3 Anniversary Patch.esm |
| [D.C NPCs TTW](https://www.nexusmods.com/newvegas/mods/25834) | `2.0.4.4` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): D.C NPCs.esm |
| [DC Anniversary Opt - FO3 interior opt project](https://www.nexusmods.com/newvegas/mods/96547) | `0.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): District of Columbia Optimization.esm |
| [DC Anniversary TTW Expansion](https://www.nexusmods.com/newvegas/mods/96555) | `2.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DC Anniversary TTW Expansion.esm |
| [DCRaiderArmorDistribution(TTW)](https://www.nexusmods.com/newvegas/mods/99759) | `1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Dead Man's Stash](https://www.nexusmods.com/newvegas/mods/94666) | `2.3` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dialogue History](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `UI / HUD XML` | `Verified Live (Action-Parity)` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [Dialogue History - INI](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [DNW-District of Columbia Patch](https://www.nexusmods.com/newvegas/mods/95307) | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dogtooth Enclave Officer - integrated](https://www.nexusmods.com/newvegas/mods/70483) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Dry Wells unsupported empty field repair | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DryWellsReloaded.esm |
| [Dynamic Interaction Prompts](https://www.nexusmods.com/newvegas/mods/91449) | `1.6` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enclave Radio Extended](https://www.nexusmods.com/newvegas/mods/99352) | `1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Enclave Radio.esp |
| [F4NV Stealth Suits - integrated](https://www.nexusmods.com/newvegas/mods/76673) | `V1.03` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | Custom FO4 Stealth Suit Mk II 3D 3P & 1P mesh + suit AI voice line live & post-F5 cold --load (0 errors) |
| [Faded Inventory Ycons](https://www.nexusmods.com/newvegas/mods/78674) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 101 TTW - Community Core 2.0](https://www.nexusmods.com/newvegas/mods/65404) | `2.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 4 style Mutant Ranks](https://www.nexusmods.com/newvegas/mods/93605) | `1.3` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [FNV 3DNPC Bundle Updated All In One Plugin](https://www.nexusmods.com/newvegas/mods/84274) | `4.011` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFNVBundle.esm |
| [FNV 3DNPC Bundle Updated TTW All In One Plugin](https://www.nexusmods.com/newvegas/mods/84274) | `4.011` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFNVBundle.esm |
| [FNV Adamowicz Vault Suits](https://www.nexusmods.com/newvegas/mods/77792) | `3` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FNV Anim Set - Jatimatic](https://www.nexusmods.com/newvegas/mods/94610) | `1.0` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [FO3 Adamowicz Vault Suits](https://www.nexusmods.com/newvegas/mods/77792) | `1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Follower Amata Dialogue Extended](https://www.nexusmods.com/newvegas/mods/93318) | `1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): FollowerAmataIdleChat.esp |
| [Follower Amata Remake](https://www.nexusmods.com/newvegas/mods/75288) | `2.3.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): FollowerAmata.esm, FollowerAmataScriptedEncounters.esm |
| [Galaxy News Radio Extended](https://www.nexusmods.com/newvegas/mods/99354) | `1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Galaxy News Radio.esp |
| [Galaxy News Radio Extended - Update 1.2](https://www.nexusmods.com/newvegas/mods/99354) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Galaxy News Radio.esp |
| [Ghoul Dismemberment](https://www.nexusmods.com/newvegas/mods/84683) | `1.02` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Girdershade Reborn TTW](https://www.nexusmods.com/newvegas/mods/86600) | `1.06` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Girdershade Reborn TTW.esm |
| [Harkness Companion](https://www.nexusmods.com/newvegas/mods/86286) | `1.2.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HarknessCompanion.esp |
| [Heffy AK AR Redux TTW Placement Patch](https://www.nexusmods.com/newvegas/mods/91757) | `V1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Heffy's AK and AR15 Full Pack Redux](https://www.nexusmods.com/newvegas/mods/91757) | `1.4` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hikikomori Remake - TTW configured](https://www.nexusmods.com/newvegas/mods/93406) | `2.6` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Millenia Animations - Part 2](https://www.nexusmods.com/newvegas/mods/85192) | `1.2` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [hkyss Realtime Pipboy HUD 1.4](https://www.nexusmods.com/newvegas/mods/98839) | `1.4` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [hkyss Realtime Pipboy Quests 1.4](https://www.nexusmods.com/newvegas/mods/98837) | `1.4` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Holo Panel Map](https://www.nexusmods.com/newvegas/mods/94922) | `1.081` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Home Is Where The Heart Aches](https://www.nexusmods.com/newvegas/mods/95320) | `1.14` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Home is Where the Heart Aches.esp |
| [Hopper Weapon Pack V 0.94](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Animation + Plugin` | `Verified Live (Action-Parity)` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| Hunted Hardcore + Capital and TTW Companion Compatibility | `2026.10.19.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Hunted.esp, Personal TTW Compatibility.esp |
| [I Finally Caved](https://www.nexusmods.com/newvegas/mods/90555) | `1.2` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [I Finally Caved Patch](https://www.nexusmods.com/newvegas/mods/93525) | `1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [IFC - Bad Touch Extended Patch](https://www.nexusmods.com/newvegas/mods/90555) | `1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [IMI Galil Reanimation](https://www.nexusmods.com/newvegas/mods/84846) | `1` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Interior - AIO](https://www.nexusmods.com/newvegas/mods/99405) | `1.1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Irradiant Muck - parallax patch](https://www.nexusmods.com/newvegas/mods/98678) | `1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Item Cards](https://www.nexusmods.com/newvegas/mods/85868) | `3.3.5` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Jatimatic_v1.4](https://www.nexusmods.com/newvegas/mods/65305) | `1.4` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): JatiMatic.esp |
| [Local Map Overhaul](https://www.nexusmods.com/newvegas/mods/88533) | `3.1.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [LOD tweaks and additions](https://www.nexusmods.com/newvegas/mods/81981) | `1.4` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [LTO - Architecture](https://www.nexusmods.com/newvegas/mods/98678) | `3` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [LTO - Roads](https://www.nexusmods.com/newvegas/mods/98678) | `2` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [LTO - Terrain](https://www.nexusmods.com/newvegas/mods/98678) | `3` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Lucy West Companion](https://www.nexusmods.com/newvegas/mods/85611) | `2.03` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): LucyWestCompanion.esp |
| [Lucy West Companion - Springvale Garage Go Home](https://www.nexusmods.com/newvegas/mods/89391) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RAP-FollowersGoHome_Lucy.esp |
| [Lucy West Companion Replacer](https://www.nexusmods.com/newvegas/mods/89391) | `1.1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| MAC-10 (Meshes and Collision) — Custom Package | `—` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| MAC-10 TTW Patch — Custom Package | `—` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Man On Fire NVSE](https://www.nexusmods.com/newvegas/mods/94962) | `1.0.1` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Megaton Radio Revision](https://www.nexusmods.com/newvegas/mods/99351) | `1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Megaton Illuminated.esp |
| [MJ 12 - Satellite Radio](https://www.nexusmods.com/newvegas/mods/98966) | `1` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | SATRStation tuned in Pip-Boy Radio + live MP3 playback (RMS 0.081) + oscilloscope waveform + cold --load (0 errors) |
| MMTV Trail of Crumbs Bunker Redux-v1.0 | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| MMTV_RivetCityLoft_TTW_v1.0 | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Modern Minimap](https://www.nexusmods.com/newvegas/mods/90574) | `4.2.1` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Modern Night Vision](https://www.nexusmods.com/newvegas/mods/84991) | `5.1.2` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Moira Brown Companion](https://www.nexusmods.com/newvegas/mods/85989) | `1.1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MoiraCompanion.esp |
| [Mojave Music Radio Extended](https://www.nexusmods.com/newvegas/mods/98967) | `1` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Mojave Music Radio Extended tuned in Pip-Boy with active audio waveform & 0 missing tracks live & cold --load (0 errors) |
| Mojave Scenery - DSE Navigation Compatibility | `—` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Mojave Scenery - DSE Navigation Compatibility.esp) |
| [Mojave Scenery Overhaul](https://www.nexusmods.com/newvegas/mods/89867) | `1.8` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Mojave Scenery Overhaul - TTW.esm, Mojave Scenery Overhaul.esm |
| [More Mojave Dark Side Edition](https://www.nexusmods.com/newvegas/mods/91060) | `1.07` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MoreMojave.esm |
| [MoreMojave DSE - Mojave Scenery Patch](https://www.nexusmods.com/newvegas/mods/91060) | `1.01` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (MoreMojave DSE- Mojave Scenery Patch.esp) |
| [Mysterious Broadcast Extended](https://www.nexusmods.com/newvegas/mods/99353) | `1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Mysterious Broadcast.esp |
| [Neutral Weathers TTW - integrated](https://www.nexusmods.com/newvegas/mods/83820) | `9.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Vegas Mesh Improvement - integrated](https://www.nexusmods.com/newvegas/mods/74295) | `1.14.hf2` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| New Vegas Reloaded 4.4.1 | `4.4.1` | `NVSE / Engine DLL` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| [No Barking TTW](https://www.nexusmods.com/newvegas/mods/76807) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nonday - Laser Array Animation](https://www.nexusmods.com/newvegas/mods/95664) | `1.0` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Nova Companion](https://www.nexusmods.com/newvegas/mods/86480) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): NovaCompanion.esp |
| [NS Weapons AIO TTW - Script Version](https://www.nexusmods.com/newvegas/mods/80263) | `1.2` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): NS Weapons AIO TTW - Script Version.esm |
| [Office Doorverhaul](https://www.nexusmods.com/newvegas/mods/93336) | `1.11` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [PARCS TTW Pack of Arcs Random Creatures 'N Stuff](https://www.nexusmods.com/newvegas/mods/84153) | `1.5` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Patch It Up - NPC Textures - Ties That Bind JD 1.0](https://www.nexusmods.com/newvegas/mods/96507) | `1.0` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal body and landscape material repairs - 2026-10-11 | `2026.10.11` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp, Personal TTW Compatibility.esp |
| Personal Compatibility Merge 2 | `1.0` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Personal Compatibility Merge 2.esp) |
| Personal Glass Collision Repair - Chryslus | `2026.10.11` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal integrated mesh armor and LOD inputs | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| Personal material path repairs - 2026-10-11 | `2026.10.11` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal Navigation Repair - TTW and Mojave | `2026.10.11.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Ammo Vending Machine.esp, Capital Additions Core.esp, Home is Where the Heart Aches.esp |
| Personal Override Merge | `1.0` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Personal Override Merge.esp) |
| Personal Tammer and Hopper texture isolation | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Custom TTW Inventory Search & Engine Helper Pack | `2026.10.19.1` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | Tiled Pip-Boy Ctrl+F inventory search verified live; bundled 32-bit engine helper DLLs are natively obsolete on 64-bit NVForever |
| Personal TTW CompanionOne - Unlimited Companions | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| Personal TTW Companions and UI Integration | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW Content Integration | `1.0` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW Crafting Icon Fix | `1.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Detailed Categories and Night Vision | `1.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Evening Content Integration | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW Fallout Categories and Controls | `2.1` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Generated LOD - 2026-10-09 | `2026.10.9` | `LOD / World Assets` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal TTW Navigation and Reference Repairs | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp, Glow when Irradiated.esp, Party Banter 2.esm |
| Personal TTW October 8 Content Integration | `1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW October 9 menu and controls | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| [Pip-Boy UI Tweaks](https://www.nexusmods.com/newvegas/mods/85343) | `5.2.4` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [Pipboy Holo Panel x Titans of The New West Patch](https://www.nexusmods.com/newvegas/mods/99418) | `1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [PM HD Troopers 2K](https://www.nexusmods.com/newvegas/mods/96613) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Psycho Engine Fixes 2.0.8 - Root Loader | `2026.10.19.1` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Model Render Compatibility Guard | `2026.10.26.1` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Texture Type Compatibility Guard | `2026.10.26.1` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Quick Select](https://www.nexusmods.com/newvegas/mods/82249) | `2.2.3-hotfix` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quick Select - ySI Additional Icons Support](https://www.nexusmods.com/newvegas/mods/93348) | `1.2` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Quick Trade ESPless](https://www.nexusmods.com/newvegas/mods/83128) | `2.6` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Paired with Companions & Traders KEYWORDS 1.4; Shift+E opened Chet BarterMenu directly & SetPrompt.gek ran cleanly live + F5 cold --load (0/0/0/0, ce=0) |
| [Raiders of the Capital Wasteland - TTW Edition](https://www.nexusmods.com/newvegas/mods/83487) | `1.7e` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen.esm |
| [Raiders of the Capital Wastelands - TTW Edition - D.C. NPCs TTW Patch](https://www.nexusmods.com/newvegas/mods/83487) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): EvergreenDCNPCsPatch.esp |
| [Raiders of the Capital Wastelands - TTW Edition - No Flame Bursts](https://www.nexusmods.com/newvegas/mods/83487) | `1.7c` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (EvergreenNoFlames.esp) |
| [Raiders of the Capital Wastelands - TTW Edition - No Hostile Settlements](https://www.nexusmods.com/newvegas/mods/83487) | `1.7c` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (EvergreenNoHostile.esp) |
| [Raiders of the Capital Wastelands - TTW Edition - Titans of the New West Patch](https://www.nexusmods.com/newvegas/mods/83487) | `1.1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Raiders Regulators Compatibility | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen.esm, EvergreenDCNPCsPatch.esp |
| [Raven - A Talon Company Remnant Companion](https://www.nexusmods.com/newvegas/mods/97263) | `0.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Raven.esp |
| [Real Time Reflections](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.8` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Real Time Reflections - Specular Roughness](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.6` | `Config / Patch / Utility` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Realtime Pip-Boy Map](https://www.nexusmods.com/newvegas/mods/92277) | `1.4.2` | `UI / HUD XML` | `Verified Live (Action-Parity)` | Paired with Modern Minimap 4.2.1; holding G projected live amber ModernMinimap onto 3D Pip-Boy arm live & post-F5 cold --load (0 errors) |
| [Red Line North - TTW](https://www.nexusmods.com/newvegas/mods/95893) | `1.0.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RedLineNorth.esm |
| [Regal Rubble](https://www.nexusmods.com/newvegas/mods/93525) | `1.11` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Reilly Companion](https://www.nexusmods.com/newvegas/mods/86818) | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ReillyCompanion.esp |
| [Release 7](https://www.nexusmods.com/newvegas/mods/80781) | `1.4.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BittercupRedux.esp |
| [Responsive Realtime Pip Boy Map Patch](https://www.nexusmods.com/newvegas/mods/98876) | `1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Retrievable Throwables Reforged - Extended](https://www.nexusmods.com/newvegas/mods/99212) | `1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): B42Retrievables.esp |
| [Retrievable Throwables Reforged 2.2](https://www.nexusmods.com/newvegas/mods/66461) | `2.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): B42Retrievables.esp |
| Rivet City Waterfront - TTW Merged Assets | `2026.11.09` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rockbiter Animation Preset](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| [RotCW 3DNPC Patch](https://www.nexusmods.com/newvegas/mods/95928) | `0.10` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen 3DNPC Patch.esm |
| [RRC](https://www.nexusmods.com/newvegas/mods/95834) | `7` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RRC-TTW.esm |
| RRTV_CapitalWasteland_Hideouts_TTW-v2.0 | `1.0` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Rubber I Barely Know Her](https://www.nexusmods.com/newvegas/mods/93641) | `1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rubble Blockade LOD Fix](https://www.nexusmods.com/newvegas/mods/94042) | `1.0` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sandstone Desert 3.00](https://www.nexusmods.com/newvegas/mods/88796) | `3.00` | `ESPless / ScriptRunner / INI` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Sandstone Desert TTW alpha fixes](https://www.nexusmods.com/newvegas/mods/88796) | `1.03` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Sandy Roads - 2K mixed RTR](https://www.nexusmods.com/newvegas/mods/87662) | `1.13d` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Sara Silver Companion](https://www.nexusmods.com/newvegas/mods/88527) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sarah Lyons Companion](https://www.nexusmods.com/newvegas/mods/86039) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SarahLyonsCompanion.esp |
| [Scrapyard Services - TTW](https://www.nexusmods.com/newvegas/mods/93099) | `1.0.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SSTScrapyardServiceBuildings.esm |
| [Screen Space Indirect Lighting - Ultra](https://www.nexusmods.com/newvegas/mods/94247) | `1.4v` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Scripted Two Wastelands Redesigned](https://www.nexusmods.com/newvegas/mods/97643) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Scripted Two Wastelands Redesigned.esm |
| [Sharpening Plus](https://www.nexusmods.com/newvegas/mods/94240) | `1.1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Skinned Mesh Improvement - TTW RTR](https://www.nexusmods.com/newvegas/mods/82042) | `29` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [SMAC - Simple Melee Attack Cancelling and Parry](https://www.nexusmods.com/newvegas/mods/82732) | `1.2c` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Stash Organizer 3.0.10 | `3.0.10` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Stash Organizer.esp |
| Stash Organizer configuration | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [STWR Config](https://www.nexusmods.com/newvegas/mods/97643) | `1.2` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Subtle Waters 4K](https://www.nexusmods.com/newvegas/mods/95228) | `1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Supplementary Weapons Pack](https://www.nexusmods.com/newvegas/mods/75890) | `1.3` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [Supplementary Weapons Pack - TTW Patch](https://www.nexusmods.com/newvegas/mods/75890) | `1.0` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [Sydney Follower TTW 3.3.3](https://www.nexusmods.com/newvegas/mods/69523) | `1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Sydney Follower.esm |
| [Tactapack](https://www.nexusmods.com/newvegas/mods/80219) | `1.10` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tactapack.esp |
| Tammer's NIF-Bashed Armor Mega-Pack v6.1 | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tammer's NIF-Bashed Armor Mega-Pack.esm |
| Tammer's NIF-Bashed Weapons Mega-Pack v6.3 | `1.0` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tammer's NIF-Bashed Weapons Mega-Pack.esm |
| Texture Lifetime Diagnostic Observer | `2026.10.26.1` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [There's No Such Thing As Bad Publicity TTW](https://www.nexusmods.com/newvegas/mods/92314) | `2.0a` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): There's No Such Thing As Bad Publicity.esp |
| [TheRegulators](https://www.nexusmods.com/newvegas/mods/66266) | `1.10` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Regulators.esm |
| [Ties that Bind](https://www.nexusmods.com/newvegas/mods/19941) | `1.01` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ties that Bind - JD's Edition](https://www.nexusmods.com/newvegas/mods/89685) | `1.4.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TiesThatBind.esm |
| [Ties That Bind Revised V1.9.1](https://www.nexusmods.com/newvegas/mods/68651) | `1.9.1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [True Colorful Map Marker Icons](https://www.nexusmods.com/newvegas/mods/89451) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [TTW (D.I.E.O.) Dialogue and Interactions Expansion](https://www.nexusmods.com/newvegas/mods/78189) | `2.5` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW Dialogue and Interactions Expansion Overhaul.esp |
| [TTW - Butch Overhaul](https://www.nexusmods.com/newvegas/mods/74058) | `1.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DMButchOverhaul.esp |
| [TTW add-on](https://www.nexusmods.com/newvegas/mods/94666) | `2.3` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| TTW Captives, Grayditch, Stronger Bosses and Failed FEV Integration | `2026.10.20.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal DC Navigation Repair.esm, Personal TTW Compatibility.esp |
| [TTW Companion pack](https://www.nexusmods.com/newvegas/mods/94416) | `1.2.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWCompanionPack.esp |
| [TTW Companion Pack](https://www.nexusmods.com/newvegas/mods/98127) | `1.2.2` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWCompanionPack.esp |
| [TTW Dupont Circle Interiors](https://www.nexusmods.com/newvegas/mods/99248) | `1.1` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Dupont Circle Interiors.esp |
| [TTW Edition](https://www.nexusmods.com/newvegas/mods/98770) | `0.5` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TammersUniques.esp |
| TTW November Update Compatibility - Rivet City and Effects | `2026.11.09` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal DC Navigation Repair.esm, Personal TTW Compatibility.esp |
| TTW Twin Hideouts, Redux, Sigma Squads and NVSE Menu Integration | `2026.10.21.1` | `NVSE / Engine DLL` | `Verified in Live 255-Plugin TTW` | ESP/asset integration active in live 255-plugin TTW; 32-bit NVSEModMenu.dll superseded by NVForever's native MCM/Settings UI |
| [Type4 NVR2 textures - STWR](https://www.nexusmods.com/newvegas/mods/68424) | `2.d` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Uncle Leo Companion](https://www.nexusmods.com/newvegas/mods/88522) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [v3.4.1b Below The Depths TTW3.4](https://www.nexusmods.com/newvegas/mods/82196) | `v3.4.1b` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BelowtheDepthTTW332.esp |
| [Vanilla Cubemaps Plus](https://www.nexusmods.com/newvegas/mods/98214) | `1` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vanilla Radio Remaster - Fallout 3](https://www.nexusmods.com/newvegas/mods/99355) | `1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vanilla Radio Remaster - Fallout New Vegas](https://www.nexusmods.com/newvegas/mods/99355) | `1.1` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vegas Elysium Perks](https://www.nexusmods.com/newvegas/mods/74052) | `11.69` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [We Want More Quest](https://www.nexusmods.com/newvegas/mods/90576) | `1.02` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): WWM.esm |
| [Weapon Retexture from EVE](https://www.nexusmods.com/newvegas/mods/76606) | `0.8.6` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Weapon Textures from Heaven 2K](https://www.nexusmods.com/newvegas/mods/69837) | `1.1` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Windows Ambient Light at Night - integrated](https://www.nexusmods.com/newvegas/mods/84945) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WTH TTW Hunting and 32 Rifle](https://www.nexusmods.com/newvegas/mods/69837) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WWM - We Want More - AI Voices - TTW - Michael Voice Fix](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WWM - We Want More - AI Voices - TTW - Terry Voice Fix](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WWM AI Voices](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Additional Icons](https://www.nexusmods.com/newvegas/mods/92324) | `2.1` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Assorted Fixes](https://www.nexusmods.com/newvegas/mods/86715) | `1.3.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Contextual Prompts](https://www.nexusmods.com/newvegas/mods/85117) | `2.9` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Crafting Recipe Tracking](https://www.nexusmods.com/newvegas/mods/96836) | `1.0.1` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Recipe Menu Support](https://www.nexusmods.com/newvegas/mods/95988) | `1.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Sorting Icons](https://www.nexusmods.com/newvegas/mods/74358) | `1.4b` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [ySI Ammo HUD Icon](https://www.nexusmods.com/newvegas/mods/96281) | `1.1.0` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI Sorting - Extended NV-TTW](https://www.nexusmods.com/newvegas/mods/84352) | `1.38` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [yUI](https://www.nexusmods.com/newvegas/mods/74357) | `1.4d` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [ZL Armaments Remastered](https://www.nexusmods.com/newvegas/mods/84213) | `2.601` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` | 40/40 NVSE + Jericho 941 3D 1P mesh with tritium sights + live shot + cold --load (0 errors) |

</details>

---

## 2. Core Frameworks, Extenders, UI & Gameplay — Dedicated Action-Parity Verified (135 Packages)

Every package below passed dedicated live gameplay + save/reload action-parity testing in NVForever:

| Mod | Version | Origin | Mod Type | Verified Behavior / Notes |
|---|---|---|---|---|
| [Anh - NVSE](https://www.nexusmods.com/newvegas/mods/74012) | `v1.3.1` | `VLK Base` | `NVSE / Engine DLL` | AnhNVSE math & utility functions + GetPluginVersion verified live on 255-plugin TTW |
| [Animated Location Discovery](https://www.nexusmods.com/newvegas/mods/94822) | `1.8` | `VLK Updated` | `UI / HUD XML` | 7/7 UDFs (GSIV/SSIV) + 1P Pip-Boy tap animation & Mojave map discovery on 3D Pip-Boy + cold --load (0 errors) |
| [Animated Moments](https://www.nexusmods.com/newvegas/mods/92752) | `1.3.3` | `VLK Updated` | `ESPless / ScriptRunner / INI` | 10/10 UDFs (GSIV/SSIV) + Hitman/VaultExit.kf 1P arm-shielding animation live & post-F5 cold --load (0 errors) |
| [Anniversary Anim Pack](https://www.nexusmods.com/newvegas/mods/70158) | `2.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | 316 .kf replacers + 9mm Pistol draw/fire/custom canted slide-back 1P reload + post-F5 cold --load (0 errors) |
| [Another Millenia](https://www.nexusmods.com/newvegas/mods/76133) | `2.7` | `VLK Base` | `UI / HUD + Plugin` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [Another Millenia - TTW Unique Placements](https://www.nexusmods.com/newvegas/mods/76133) | `TTW1.9` | `VLK Base` | `ESP / ESM Plugin` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [Another Millenia - Update 2.7a](https://www.nexusmods.com/newvegas/mods/76133) | `2.7a` | `VLK Base` | `UI / HUD XML` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [ATMOS Ambience Overhaul - Master - Hi-Fi](https://www.nexusmods.com/newvegas/mods/85939) | `1.9` | `VLK Base` | `ESP / ESM Plugin` | Custom acoustic space INTRuralHouseATMOSAlt + 153 spaces / 3,816 markers + ATMOS .wav loops live & cold --load (0 errors) |
| [B42 Descriptions](https://www.nexusmods.com/newvegas/mods/68049) | `0.3` | `VLK Base` | `UI / HUD + Plugin` |  |
| [B42 Dropmag and One in the Chamber](https://www.nexusmods.com/newvegas/mods/75461) | `1.2b` | `VLK Base` | `ESP / ESM Plugin` |  |
| [B42 Dropmag and One in the Chamber - CFWR Patch](https://www.nexusmods.com/newvegas/mods/75461) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [B42 Dynamic Pip-Boy](https://www.nexusmods.com/newvegas/mods/90847) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | ln_DynaBoy.txt + dynaboyN node + verified Pip-Boy bezel sway (50x-79x vs static) + cold --load (0 errors) |
| [B42 Inject - Animated Item Use - ESPless](https://www.nexusmods.com/newvegas/mods/80437) | `0.15b` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [B42 Inspect](https://www.nexusmods.com/newvegas/mods/71624) | `1.02` | `VLK Base` | `UI / HUD + Plugin` |  |
| [B42 Loot - Animated Physical Item Pickup - ESPless](https://www.nexusmods.com/newvegas/mods/82369) | `0.16b` | `VLK Base` | `ESPless / ScriptRunner / INI` | B42 Loot 0.16b physical [E] pickup animation 0x00FE0002 (0.43 s) grabbing 10mm Pistol + post-F5 cold --load verified (0 errors) |
| [B42 Melee Bash](https://www.nexusmods.com/newvegas/mods/68055) | `0.6b` | `VLK Base` | `UI / HUD + Plugin` |  |
| [B42 Notify - Corner Messages Overhaul - ESPless](https://www.nexusmods.com/newvegas/mods/80085) | `0.2b` | `VLK Base` | `UI / HUD XML` | gl_B42Notify.txt hides vanilla banner + renders stacked green Vault Boy icons & full item text + clean dismiss (0 errors) |
| [B42 Optics](https://www.nexusmods.com/newvegas/mods/81641) | `0.21b` | `Added` | `UI / HUD XML` |  |
| [B42 Quickthrow](https://www.nexusmods.com/newvegas/mods/66686) | `3.1b` | `VLK Base` | `UI / HUD + Plugin` |  |
| [B42 True Leaning - Q E](https://www.nexusmods.com/newvegas/mods/81872) | `0.20b` | `Added` | `ESPless / ScriptRunner / INI` |  |
| [B42 Weapon Inertia](https://www.nexusmods.com/newvegas/mods/64335) | `1.5` | `VLK Updated` | `ESPless / ScriptRunner / INI` |  |
| [Base Object Swapper (BOS)](https://www.nexusmods.com/newvegas/mods/83934) | `2.0.0` | `VLK Updated` | `NVSE / Engine DLL` |  |
| [Basic Console Autocomplete](https://www.nexusmods.com/newvegas/mods/82098) | `1.0` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Better Caravan](https://www.nexusmods.com/newvegas/mods/81002) | `1.9` | `VLK Updated` | `NVSE / Engine DLL` |  |
| [Better Flashlight NVSE](https://www.nexusmods.com/newvegas/mods/98905) | `1.1.6` | `Added` | `NVSE / Engine DLL` |  |
| [Book Menu Restored](https://www.nexusmods.com/newvegas/mods/67278) | `1.3` | `VLK Base` | `NVSE / Engine DLL` | Standalone BookMenu (1026) viewer & note reading verified live on 255-plugin TTW |
| [Bullet Snap - ReRedux](https://www.nexusmods.com/newvegas/mods/89474) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | Bullet Snap near-miss audio cues (General & HighCaliber) verified live on 255-plugin TTW |
| [Classic Fallout Weapons Remastered (CFWR)](https://www.nexusmods.com/newvegas/mods/73805) | `1.9.2` | `VLK Base` | `Animation + Plugin` | 9/9 NVSE + 1/1 SR + 14mm Pistol 3D 1P mesh + live shot (6/42->5/42) + cold --load (0 errors) |
| [Classical Radio Redux](https://www.nexusmods.com/newvegas/mods/82490) | `2.55` | `VLK Base` | `ESP / ESM Plugin` | Classical Radio in Pip-Boy Radio + live Offenbach & cold --load Brahms playback with active waveforms (0 errors) |
| [Clean Pip-Boy 2022](https://www.nexusmods.com/newvegas/mods/75414) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | Clean Pip-Boy 2022 glare-free screen texture verified live & post-F5 cold --load (0 errors) |
| [Clean Vanilla Hud](https://www.nexusmods.com/newvegas/mods/70001) | `1.01` | `VLK Base` | `UI / HUD XML` | Loose XML/DDS HUD overrides + Pip-Boy + F5 cold --load verified live in 3/3 PNGs (0 engine errors) |
| [Climate Control - NVSE](https://www.nexusmods.com/newvegas/mods/77205) | `1.0` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Cloud Upgrade](https://www.nexusmods.com/newvegas/mods/79612) | `1.0` | `VLK Base` | `NVSE / Engine DLL` |  |
| [CONELRAD 640-1240  -  Civil Defense Radio](https://www.nexusmods.com/newvegas/mods/35061) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | 175 scripts (0 errors) + Pip-Boy RadioCRAD tuned + live DJ OGG & MP3 playback + oscilloscope waveform live & post-cold-load |
| [Consistent Pip-Boy Icons (CPI) - Clean Companion Wheel - 512x512](https://www.nexusmods.com/newvegas/mods/70486) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | 512x512 HD Clean Companion Wheel textures verified over Veronica live & post-F5 cold --load (0 errors) |
| [Consistent Pip-Boy Icons (CPI) - Mod Patches](https://www.nexusmods.com/newvegas/mods/65046) | `4.01` | `VLK Base` | `Textures / Meshes / Audio` |  |
| [Consistent Pip-boy Icons v4 (CPI)](https://www.nexusmods.com/newvegas/mods/65046) | `4.5` | `VLK Base` | `Textures / Meshes / Audio` |  |
| [Crafting and Repair Animations](https://www.nexusmods.com/newvegas/mods/92599) | `1.7` | `VLK Updated` | `ESPless / ScriptRunner / INI` | RepairMenu Enter commit + Pip-Boy lower + AWR 1P repair idle 0x00FE0001 (2.53 s) & post-F5 cold --load verified (0 errors) |
| [Dead Money - Longer Lasting Christine Dialogue](https://www.nexusmods.com/newvegas/mods/87708) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | Christine (01001307) in NVDLC01ClinicMainFloor played extended 9.99 s loose .ogg voice override + cold --load (0 errors) |
| [Death Throes](https://www.nexusmods.com/newvegas/mods/81591) | `1.8` | `VLK Base` | `ESPless / ScriptRunner / INI` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Death Throes - Modified Ragdolls.esm TTW version](https://www.nexusmods.com/newvegas/mods/81591) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Death Throes - Modified Ragdolls.esm Turret Crash Fix](https://www.nexusmods.com/newvegas/mods/81591) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Death Throes - Projectile Forces](https://www.nexusmods.com/newvegas/mods/81591) | `2.0.` | `VLK Base` | `ESPless / ScriptRunner / INI` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Desert Natural Weathers (DNW) - TTW](https://www.nexusmods.com/newvegas/mods/75437) | `7.9.2` | `VLK Base` | `ESP / ESM Plugin` |  |
| [Diagonal Movement](https://www.nexusmods.com/newvegas/mods/64333) | `0.6b` | `VLK Base` | `Animation + Plugin` |  |
| [Dialogue History](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `Added` | `UI / HUD XML` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [Dialogue History - INI](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `Added` | `ESPless / ScriptRunner / INI` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [Dinner Bell Reworked - ESPless](https://www.nexusmods.com/newvegas/mods/88538) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | 1/1 SR mutated Dinner Bell stats (clip=7, dmg=85, proj=8) + live shot (24->23) + cold --load (0 errors) |
| [DLC Companions - All-In-One](https://www.nexusmods.com/newvegas/mods/74426) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | 1,548 scripts + Dean Domino custom recruitment dialogue, Unclean Living perk & follower package live & cold --load (0 errors) |
| [Dry Wells - Legion Expansion](https://www.nexusmods.com/newvegas/mods/88180) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | 1,566 scripts (25/25 NVSE) + Dry Wells custom interiors/NPCs + Blood Oath quest + cold --load (0 errors) |
| [Enhanced Animations - Pip-Boy](https://www.nexusmods.com/newvegas/mods/96088) | `1.21` | `VLK Updated` | `ESPless / ScriptRunner / INI` | gr_EAPipboy.txt + kNVSE EAPipboy pipboy.kf clip override (0.767s/1.233s) live & post-F5 cold --load (0 errors) |
| [Enhanced Movement](https://www.nexusmods.com/newvegas/mods/85459) | `1.43` | `VLK Base` | `Animation + Plugin` |  |
| [Enhanced Movement - INI](https://www.nexusmods.com/newvegas/mods/85459) | `1.41` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [Essential DLC Enhancements Merged](https://www.nexusmods.com/newvegas/mods/73803) | `1.5.4` | `VLK Updated` | `ESP / ESM Plugin` | 214 scripts (4/4 NVSE) + Gecko-Backed Armor 1P custom sleeve texture + DT/resists + cold --load verified live (0 errors) |
| [Expanded Mojave - Mojave Outpost](https://www.nexusmods.com/newvegas/mods/82713) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | 501 new REFRs (military tents, lockers, lanterns, campfire, traveler) live & post-F5 cold --load (0 errors) |
| [F4NV Stealth Suits - integrated](https://www.nexusmods.com/newvegas/mods/76673) | `V1.03` | `Added` | `Textures / Meshes / Audio` | Custom FO4 Stealth Suit Mk II 3D 3P & 1P mesh + suit AI voice line live & post-F5 cold --load (0 errors) |
| [Factions Reloaded - Legion](https://www.nexusmods.com/newvegas/mods/51983) | `2.9` | `VLK Base` | `ESP / ESM Plugin` | Custom Legion Deserter Camp (+20 XP) & 6+ armed Legion Deserters verified live & post-F5 cold --load (0 errors) |
| [Fallout NV Cheat Terminal Redux](https://www.nexusmods.com/newvegas/mods/49152) | `2.1.3` | `VLK Base` | `ESP / ESM Plugin` | 3,277 scripts (0 errors) + interactive Cheat Terminal UI + live SPECIAL=10 / HP 300 mutation + cold --load restore |
| [Faster Pip-Boy Light ESPless - 0.3s](https://www.nexusmods.com/newvegas/mods/93842) | `1.0` | `VLK Base` | `Config / Patch / Utility` | FPBL.ini Stewie GMST override (0.8->0.3s) + 0.45s Tab hold toggling Pip-Boy light ON at night + cold --load (0 errors) |
| [Freeside - Nightlife Expansion](https://www.nexusmods.com/newvegas/mods/90914) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | Custom FreesideDunes01 casino floor with Dunes Pit Boss walked cleanly live & post-F5 cold --load (0 errors) |
| [Functional Post Game Ending (FPGE)](https://www.nexusmods.com/newvegas/mods/66726) | `8.8.1` | `VLK Updated` | `ESP / ESM Plugin` |  |
| [Harder New Vegas Strip Access](https://www.nexusmods.com/newvegas/mods/71643) | `2.1.2` | `VLK Updated` | `ESP / ESM Plugin` | 29/29 NVSE + INI globals (4000/8000) + Strip Gate Securitron dialogue live & post-F5 cold --load (0 errors) |
| [Helmet Overlay](https://www.nexusmods.com/newvegas/mods/67870) | `1.10` | `VLK Base` | `UI / HUD + Plugin` | Landing #80 (0 skipped statements) + UIO + 1P NCR Ranger visor overlay live & post-F5 cold --load (0 errors) |
| [High Res Local Maps](https://www.nexusmods.com/newvegas/mods/77963) | `1.2` | `VLK Updated` | `NVSE / Engine DLL` | HighResLocalMaps.ini iResScale & scaled cold Local Map outline budget verified live on 255-plugin TTW |
| [High Res Local Maps](https://www.nexusmods.com/newvegas/mods/77963) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | HighResLocalMaps.ini iResScale & scaled cold Local Map outline budget verified live on 255-plugin TTW |
| [Hit - B42 Interact Animation Pack](https://www.nexusmods.com/newvegas/mods/83096) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` |  |
| [Hit - Crafting Animations](https://www.nexusmods.com/newvegas/mods/95249) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | Campfire RecipeMenu -> QuantityMenu QM_OKButton played Hit's custom CookHealingPowder.kf (4.63 s) on 1P rig live & post-F5 cold --load (0 errors) |
| [hNVSE](https://www.nexusmods.com/newvegas/mods/85748) | `1.2` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Hopper Weapon Pack V 0.94](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Added` | `Animation + Plugin` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| [I'm Not Done Crafting](https://www.nexusmods.com/newvegas/mods/86826) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | gl_SD_CraftingRedraw.txt + CRAFT_CAT=0013B2C0 + live Antivenom craft keeping RecipeMenu open + cold --load (0 errors) |
| [Immersive Recoil](https://www.nexusmods.com/newvegas/mods/61973) | `2.4.1` | `VLK Base` | `ESP / ESM Plugin` |  |
| [Imperium Radio - New Vegas Only](https://www.nexusmods.com/newvegas/mods/85830) | `1.3` | `VLK Base` | `ESP / ESM Plugin` | Imperium Radio tuned in Pip-Boy Radio + active oscilloscope waveform + DJ playback + cold --load (0 errors) |
| [Improved Console - NVSE](https://www.nexusmods.com/newvegas/mods/70801) | `3` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Improved Sunny Smiles Companion with Normal Armor](https://www.nexusmods.com/newvegas/mods/47329) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | 150 scripts + custom recruitment dialogue + live Sunny recruitment + Companion Wheel post-cold-load (0 errors) |
| [Inviting Vaults](https://www.nexusmods.com/newvegas/mods/80872) | `3.0` | `VLK Updated` | `Textures / Meshes / Audio` | 224 DDS Vault textures in Vault 21 Hotel verified live & post-F5 cold --load (0 errors) |
| [Iron Sights Aligned](https://www.nexusmods.com/newvegas/mods/81933) | `5.4` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [Iron Sights Aligned - Mod Support](https://www.nexusmods.com/newvegas/mods/81933) | `2.4` | `VLK Updated` | `ESPless / ScriptRunner / INI` |  |
| [ISControl Enabler and Ironsights Adjuster (ESPless)](https://www.nexusmods.com/newvegas/mods/75417) | `2.3` | `VLK Base` | `UI / HUD XML` |  |
| [JIP Improved Recipe Menu ESPless](https://www.nexusmods.com/newvegas/mods/75920) | `1.20` | `VLK Base` | `ESPless / ScriptRunner / INI` | EnableImprovedRecipeMenu + ToggleCraftingMessages 0: remembers selection across re-open vs Stock reset + cold --load (0 errors) |
| [JIP LN NVSE Plugin](https://www.nexusmods.com/newvegas/mods/58277) | `57.30` | `VLK Base` | `NVSE / Engine DLL` |  |
| [JIP LN NVSE Plugin - INI](https://www.nexusmods.com/newvegas/mods/58277) | `56.24` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [JohnnyGuitar - NVSE](https://www.nexusmods.com/newvegas/mods/66927) | `5.28` | `VLK Updated` | `NVSE / Engine DLL` |  |
| [Just Assorted Mods (JAM)](https://www.nexusmods.com/newvegas/mods/66666) | `4.6` | `VLK Base` | `UI / HUD + Plugin` |  |
| [Karma Perks](https://www.nexusmods.com/newvegas/mods/54056) | `1.22` | `VLK Base` | `ESP / ESM Plugin` | KarmaPerksQuest live karma grant + custom Drifter perk & Vault 21 icon in Pip-Boy + cold --load (0 errors) |
| [KEYWORDS](https://www.nexusmods.com/newvegas/mods/83088) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | KEYWORDS script runner executed cleanly at startup (KEYWORDS v1.0 loaded) live & cold --load (0 errors) |
| [kNVSE Animation Plugin](https://www.nexusmods.com/newvegas/mods/71336) | `37` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Legion Arena Expanded](https://www.nexusmods.com/newvegas/mods/86481) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | 101 scripts + Otho custom arena dialogue -> mod-script spawned fighters dueling in pit w/ spectators live & cold --load (0 errors) |
| [LStewieAL's Tweaks and Engine Fixes](https://www.nexusmods.com/newvegas/mods/66347) | `10.05` | `VLK Updated` | `NVSE / Engine DLL` |  |
| [Main And Pause Menus Overhaul (MAPMO)](https://www.nexusmods.com/newvegas/mods/74365) | `6.4` | `VLK Updated` | `UI / HUD + Plugin` |  |
| [Man On Fire NVSE](https://www.nexusmods.com/newvegas/mods/94962) | `1.0.1` | `Added` | `NVSE / Engine DLL` |  |
| [Menu Search](https://www.nexusmods.com/newvegas/mods/81743) | `1.0` | `VLK Base` | `Config / Patch / Utility` |  |
| [MJ 12 - Satellite Radio](https://www.nexusmods.com/newvegas/mods/98966) | `1` | `Added` | `ESP / ESM Plugin` | SATRStation tuned in Pip-Boy Radio + live MP3 playback (RMS 0.081) + oscilloscope waveform + cold --load (0 errors) |
| [Modern Help Menu](https://www.nexusmods.com/newvegas/mods/94135) | `1.0.6` | `VLK Updated` | `UI / HUD XML` | Modern Help Menu 6 category rows + Search/Back overlay rendered cleanly with Esc close & F5 cold --load (0 errors) |
| [Modern Minimap](https://www.nexusmods.com/newvegas/mods/90574) | `4.2.1` | `Added` | `NVSE / Engine DLL` |  |
| [Mojave Music Radio Extended](https://www.nexusmods.com/newvegas/mods/98967) | `1` | `Added` | `ESP / ESM Plugin` | Mojave Music Radio Extended tuned in Pip-Boy with active audio waveform & 0 missing tracks live & cold --load (0 errors) |
| [Moonlight - NVSE](https://www.nexusmods.com/newvegas/mods/77683) | `2.00` | `VLK Base` | `NVSE / Engine DLL` |  |
| [More Perks Reimagined](https://www.nexusmods.com/newvegas/mods/76584) | `3.2.1` | `VLK Base` | `ESP / ESM Plugin` | 125 scripts (38/38 NVSE) + custom perks/Vault Boy icon in Pip-Boy + cold --load verified live (0 errors) |
| [New Vegas Script Extender (xNVSE)](https://www.nexusmods.com/newvegas/mods/67883) | `6.4.9` | `VLK Updated` | `NVSE / Engine DLL` | xNVSE 6.4.9 script compiler, VM, UDFs, arrays, string_vars, and plugin APIs verified live |
| [Nova Arizona - A Legion Lands Expansion](https://www.nexusmods.com/newvegas/mods/85915) | `0.27` | `VLK Base` | `UI / HUD + Plugin` | 198,797 records + custom AZBaseCampWarRoomINT with Centurion Thrax & Red Rivers live & post-F5 cold --load (0 errors) |
| Custom TTW Inventory Search & Engine Helper Pack | `2026.10.19.1` | `Added` | `NVSE / Engine DLL` | Tiled Pip-Boy Ctrl+F inventory search verified live; bundled 32-bit engine helper DLLs are natively obsolete on 64-bit NVForever |
| [Pip-Boy UI Tweaks](https://www.nexusmods.com/newvegas/mods/85343) | `5.2.4` | `Added` | `UI / HUD XML` |  |
| [Pipboy Holo Panel ESPless](https://www.nexusmods.com/newvegas/mods/86483) | `1.36` | `VLK Updated` | `ESPless / ScriptRunner / INI` | Floating holographic Pip-Boy Holo Panel rendered over T-45d PA live & post-F5 cold --load (Landing #97, 0 errors) |
| [Pipboy Holo Panel ESPless - INI](https://www.nexusmods.com/newvegas/mods/86483) | `1.34` | `VLK Base` | `ESPless / ScriptRunner / INI` | Floating holographic Pip-Boy Holo Panel rendered over T-45d PA live & post-F5 cold --load (Landing #97, 0 errors) |
| [Platinum Perks](https://www.nexusmods.com/newvegas/mods/78537) | `2.1.0` | `VLK Base` | `ESP / ESM Plugin` | 16/16 NVSE + Big Gunner & Lone Wanderer perks with custom Vault Boy icon in Pip-Boy + cold --load (0 errors) |
| [Quest XP Overhaul](https://www.nexusmods.com/newvegas/mods/94842) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | gr_qxo.txt mutated DLC XP globals (400/800/600/2500) verified live & post-F5 cold --load (0 errors) |
| [Quick Trade ESPless](https://www.nexusmods.com/newvegas/mods/83128) | `2.6` | `Added` | `ESPless / ScriptRunner / INI` | Paired with Companions & Traders KEYWORDS 1.4; Shift+E opened Chet BarterMenu directly & SetPrompt.gek ran cleanly live + F5 cold --load (0/0/0/0, ce=0) |
| [Realtime Pip-Boy Map](https://www.nexusmods.com/newvegas/mods/92277) | `1.4.2` | `Added` | `UI / HUD XML` | Paired with Modern Minimap 4.2.1; holding G projected live amber ModernMinimap onto 3D Pip-Boy arm live & post-F5 cold --load (0 errors) |
| [Rockbiter Animation Preset](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Added` | `Config / Patch / Utility` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| [Save Cass Updated](https://www.nexusmods.com/newvegas/mods/87381) | `2.4` | `VLK Base` | `ESP / ESM Plugin` | SaveCass.esp 11 scripts + VMS32 quest/dialogue overrides + Cass at Mojave Outpost + cold --load (0 errors) |
| [Saxxons Quest Collection 0_85](https://www.nexusmods.com/newvegas/mods/52197) | `0.85` | `VLK Base` | `ESP / ESM Plugin` | 7,620 records + custom SQPWildmansSafehouse with Derek Wildman & SQPIKnowItHurts live & cold --load (0 errors) |
| [ShowOff xNVSE](https://www.nexusmods.com/newvegas/mods/72541) | `1.84` | `VLK Updated` | `NVSE / Engine DLL` |  |
| [ShowOff xNVSE - INI](https://www.nexusmods.com/newvegas/mods/72541) | `--` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [Simple Open Strip](https://www.nexusmods.com/newvegas/mods/73127) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | Walked straight South past The Tops toward Ultra-Luxe with zero Strip divider gate live & post-F5 cold --load (0 errors) |
| [Snow Globe Perks](https://www.nexusmods.com/newvegas/mods/38548) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | Goodspeed, Courier! & Big Dam Hero perks with custom Snowglobe icon in Pip-Boy live & post-F5 cold --load (0 errors) |
| [Sound Extender](https://www.nexusmods.com/newvegas/mods/78637) | `1.0` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Strip Cinematic Lighting Overhaul](https://www.nexusmods.com/newvegas/mods/86501) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | StripCinematicLighting.esp night marquee & cinematic street lighting verified live & cold --load (0 errors) |
| [SUP NVSE Plugin](https://www.nexusmods.com/newvegas/mods/73160) | `8.55` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Supplementary Weapons Pack](https://www.nexusmods.com/newvegas/mods/75890) | `1.3` | `Added` | `ESPless / ScriptRunner / INI` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [Supplementary Weapons Pack - TTW Patch](https://www.nexusmods.com/newvegas/mods/75890) | `1.0` | `Added` | `Config / Patch / Utility` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [The Great Mojave Interior Overhaul (TGMIO)](https://www.nexusmods.com/newvegas/mods/70165) | `1.10.2` | `VLK Updated` | `ESP / ESM Plugin` | 7,013 records + overhauled Prospector Saloon & Dino Bite Gift Shop interiors + cold --load (0 errors) |
| [The Living Desert (TLD) - INI](https://www.nexusmods.com/newvegas/mods/64623) | `2.7` | `VLK Base` | `ESPless / ScriptRunner / INI` | 486 scripts (25/25 NVSE) + TLDQuest + Prospector Merchant & Robobrain highway patrol + cold --load verified live (0 errors) |
| [The Living Desert - Travelers Patrols Consequences Increased Population and more](https://www.nexusmods.com/newvegas/mods/64623) | `2.7.3` | `VLK Base` | `ESP / ESM Plugin` | 486 scripts (25/25 NVSE) + TLDQuest + Prospector Merchant & Robobrain highway patrol + cold --load verified live (0 errors) |
| [The Long 15 - Idle Variety Patch](https://www.nexusmods.com/newvegas/mods/94306) | `1.0` | `VLK Base` | `Config / Patch / Utility` | The Long 15 NCR Expansion worldspace/quests + BookMenuRestored support verified live |
| [The Long 15 - NCR Expansion](https://www.nexusmods.com/newvegas/mods/94306) | `1.4` | `VLK Updated` | `NVSE / Engine DLL` | The Long 15 NCR Expansion worldspace/quests + BookMenuRestored support verified live |
| [The Mod Configuration Menu (MCM) - FOMOD](https://www.nexusmods.com/newvegas/mods/42507) | `1.5.1` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Titans of The New West (TOTNW)](https://www.nexusmods.com/newvegas/mods/78688) | `2.1.51d` | `VLK Updated` | `UI / HUD + Plugin` |  |
| [Titans of The New West (TOTNW) - INI](https://www.nexusmods.com/newvegas/mods/78688) | `2.1.50` | `VLK Base` | `ESPless / ScriptRunner / INI` |  |
| [Tops Casino Restored](https://www.nexusmods.com/newvegas/mods/73412) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | Restored Tops Casino upper mezzanine lounge overlooking tables & patrons live & post-F5 cold --load (0 errors) |
| [UIO - User Interface Organizer](https://www.nexusmods.com/newvegas/mods/57174) | `2.30` | `VLK Base` | `NVSE / Engine DLL` |  |
| [Ulysses Companion Mod](https://www.nexusmods.com/newvegas/mods/48600) | `1.31` | `VLK Base` | `ESP / ESM Plugin` | 206 scripts + Ulysses post-LR recruitment dialogue, Shadow of the Bull perk & follow package live & cold --load (0 errors) |
| [Wasteland Flora Overhaul](https://www.nexusmods.com/newvegas/mods/39856) | `3.85` | `VLK Base` | `ESP / ESM Plugin` | Custom WFO desert trees, Joshua trees & flowering bushes rendered live & post-F5 cold --load (0 errors) |
| [Wasteland Flora Overhaul - Honest Hearts](https://www.nexusmods.com/newvegas/mods/39856) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | Custom WFO desert trees, Joshua trees & flowering bushes rendered live & post-F5 cold --load (0 errors) |
| [ySI - Sorting Icons](https://www.nexusmods.com/newvegas/mods/74358) | `1.4b` | `Added` | `UI / HUD XML` |  |
| [yUI](https://www.nexusmods.com/newvegas/mods/74357) | `1.4d` | `Added` | `NVSE / Engine DLL` |  |
| [ZL Armaments Remastered](https://www.nexusmods.com/newvegas/mods/84213) | `2.601` | `Added` | `UI / HUD + Plugin` | 40/40 NVSE + Jericho 941 3D 1P mesh with tritium sights + live shot + cold --load (0 errors) |

---

## 3. Native Built-In (64-Bit Superseded) & Shader Injectors (44 Packages)

These 32-bit/D3D9 patches and external shader injectors are present in the Vortex install for original `FalloutNV.exe` compatibility, and are natively superseded by NVForever's 64-bit Rust/Bevy/Vulkan engine:

| Mod | Version | Origin | Status | How NVForever Handles It |
|---|---|---|---|---|
| [ActorCause Save Bloat Fix](https://www.nexusmods.com/newvegas/mods/80666) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [Audio Region Fix - NVSE](https://www.nexusmods.com/newvegas/mods/91241) | `1.3.2` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Audio region handling superseded natively by NVForever audio engine |
| CastImmediate Spell Context Compatibility Guard | `2026.10.21.1` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Cell Offset Generator - NVSE](https://www.nexusmods.com/newvegas/mods/92182) | `1.08` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Cell offset streaming superseded natively by NVForever 64-bit world streaming |
| [Combat Lag Fix](https://www.nexusmods.com/newvegas/mods/71973) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Console Paste Support](https://www.nexusmods.com/newvegas/mods/65906) | `2.3` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [Crash Logger](https://www.nexusmods.com/newvegas/mods/82540) | `5.17a` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Cursor Unilaterally Matched (NVSE) - Vanilla](https://www.nexusmods.com/newvegas/mods/72934) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Consistent cursor scaling handled natively by NVForever UI/window input |
| [Depth of Field Fix](https://www.nexusmods.com/newvegas/mods/81200) | `1.2` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [Depth Resolve - NVSE](https://www.nexusmods.com/newvegas/mods/93991) | `1.3.1` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Dramatic Main Menu Theme (Requires New Vegas Reloaded (NVR))](https://www.nexusmods.com/newvegas/mods/89859) | `1.1` | `VLK Base` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| [Engine Optimizations](https://www.nexusmods.com/newvegas/mods/80993) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [Exterior Emittance Fix - NVSE](https://www.nexusmods.com/newvegas/mods/80443) | `1.31` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [FNV Mod Limit Fix - MLF](https://www.nexusmods.com/newvegas/mods/68714) | `7` | `VLK Updated` | `Native Built-In (64-bit Bevy)` |  |
| [Fog-based Object Culling](https://www.nexusmods.com/newvegas/mods/79516) | `2` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [High Resolution Bloom](https://www.nexusmods.com/newvegas/mods/77933) | `6` | `VLK Base` | `Native Built-In (64-bit Bevy)` | High-resolution bloom handled natively by NVForever Bevy HDR bloom pipeline |
| [High Resolution Screens](https://www.nexusmods.com/newvegas/mods/77989) | `1.2` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [High Resolution Water Fog](https://www.nexusmods.com/newvegas/mods/78400) | `1.2` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [LOD Fixes and Improvements - NVSE - INI](https://www.nexusmods.com/newvegas/mods/84171) | `1.33` | `VLK Base` | `Native Built-In (64-bit Bevy)` | LOD rendering & precision handled natively by NVForever 64-bit Bevy terrain/LOD renderer |
| [LOD Fixes and Improvements - NVSE - Main File](https://www.nexusmods.com/newvegas/mods/84171) | `1.33` | `VLK Base` | `Native Built-In (64-bit Bevy)` | LOD rendering & precision handled natively by NVForever 64-bit Bevy terrain/LOD renderer |
| [LOD Flicker Fix - NVSE](https://www.nexusmods.com/newvegas/mods/91705) | `1.2.1` | `VLK Base` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Main Menu Volume Fix](https://www.nexusmods.com/newvegas/mods/94470) | `1` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Main menu volume scaling handled natively by NVForever audio mixer |
| [Muzzle Flash Light Fix](https://www.nexusmods.com/newvegas/mods/81201) | `2` | `VLK Updated` | `Native Built-In (64-bit Bevy)` |  |
| New Vegas Reloaded 4.4.1 | `4.4.1` | `Added` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| [New Vegas Tick Fix (NVTF)](https://www.nexusmods.com/newvegas/mods/66537) | `10.61` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| NVR 4.4.0 | `—` | `VLK Base` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| OneTweak But Really Updated | `2.1.0.4` | `VLK Base` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Preferred Pathing Combat Fix](https://www.nexusmods.com/newvegas/mods/84178) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Combat pathing handled natively by NVForever fnv-nav / fnv-ai pathfinder |
| Psycho Engine Fixes 2.0.8 - Root Loader | `2026.10.19.1` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Model Render Compatibility Guard | `2026.10.26.1` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Texture Type Compatibility Guard | `2026.10.26.1` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Real Time Reflections](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.8` | `Added` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Real Time Reflections - Specular Roughness](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.6` | `Added` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Shader Loader - NVSE](https://www.nexusmods.com/newvegas/mods/87814) | `1.40` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Slow Motion Physics Fix - NVSE](https://www.nexusmods.com/newvegas/mods/94865) | `1.1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Time-scaled physics stepping handled natively by NVForever Rapier3D physics |
| Texture Lifetime Diagnostic Observer | `2026.10.26.1` | `Added` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [TTW NVSE Plugin](https://www.nexusmods.com/newvegas/mods/77415) | `3.3.3b` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Covered & audited verified_live in Wave 1 (ttw_nvse); duplicate Wave 2 extender entry |
| [Ultrawide Black Box Fix](https://www.nexusmods.com/newvegas/mods/68621) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Native ultrawide / arbitrary aspect-ratio viewport support built into NVForever |
| [Vanilla Plus Particles](https://www.nexusmods.com/newvegas/mods/94073) | `1.0.3` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Particle shading & lighting handled natively by NVForever Bevy renderer |
| [Vanilla Plus Terrain](https://www.nexusmods.com/newvegas/mods/92519) | `1.0.2` | `VLK Base` | `Native Built-In (64-bit Bevy)` | Terrain shading & biplanar/parallax blending handled natively by NVForever terrain renderer |
| [VATS Lag Fix](https://www.nexusmods.com/newvegas/mods/84823) | `1.0` | `VLK Base` | `Native Built-In (64-bit Bevy)` |  |
| [Viewmodel Shading Fix - NVSE](https://www.nexusmods.com/newvegas/mods/84781) | `2.2` | `VLK Base` | `Native Built-In (64-bit Bevy)` | First-person viewmodel lighting handled natively by NVForever Bevy PBR/Physical Lighting |
| [Viewmodel Shake Fix - NVSE](https://www.nexusmods.com/newvegas/mods/84443) | `1.21` | `VLK Updated` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [zlib Updated - NVSE](https://www.nexusmods.com/newvegas/mods/85267) | `1.1` | `VLK Base` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |

---

## 4. Complete Installed Mod Catalog (1128 Packages)

Grouped by mod payload type so every installed package, its origin relative to VLK TTW, and its NVForever support/verification status can be inspected cleanly:

<details>
<summary><strong>NVSE / Engine DLL (71 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [ActorCause Save Bloat Fix](https://www.nexusmods.com/newvegas/mods/80666) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Anh - NVSE](https://www.nexusmods.com/newvegas/mods/74012) | `v1.3.1` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | AnhNVSE math & utility functions + GetPluginVersion verified live on 255-plugin TTW |
| [Audio Region Fix - NVSE](https://www.nexusmods.com/newvegas/mods/91241) | `1.3.2` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Audio region handling superseded natively by NVForever audio engine |
| [Base Object Swapper (BOS)](https://www.nexusmods.com/newvegas/mods/83934) | `2.0.0` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Basic Console Autocomplete](https://www.nexusmods.com/newvegas/mods/82098) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Better Caravan](https://www.nexusmods.com/newvegas/mods/81002) | `1.9` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Better Flashlight NVSE](https://www.nexusmods.com/newvegas/mods/98905) | `1.1.6` | `Added` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Book Menu Restored](https://www.nexusmods.com/newvegas/mods/67278) | `1.3` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | Standalone BookMenu (1026) viewer & note reading verified live on 255-plugin TTW |
| [Bullet Snap - ReRedux](https://www.nexusmods.com/newvegas/mods/89474) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | Bullet Snap near-miss audio cues (General & HighCaliber) verified live on 255-plugin TTW |
| CastImmediate Spell Context Compatibility Guard | `2026.10.21.1` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Cell Offset Generator - NVSE](https://www.nexusmods.com/newvegas/mods/92182) | `1.08` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Cell offset streaming superseded natively by NVForever 64-bit world streaming |
| [Climate Control - NVSE](https://www.nexusmods.com/newvegas/mods/77205) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Cloud Upgrade](https://www.nexusmods.com/newvegas/mods/79612) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Combat Lag Fix](https://www.nexusmods.com/newvegas/mods/71973) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Console Paste Support](https://www.nexusmods.com/newvegas/mods/65906) | `2.3` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Crash Logger](https://www.nexusmods.com/newvegas/mods/82540) | `5.17a` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Cursor Unilaterally Matched (NVSE) - Vanilla](https://www.nexusmods.com/newvegas/mods/72934) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Consistent cursor scaling handled natively by NVForever UI/window input |
| [Depth of Field Fix](https://www.nexusmods.com/newvegas/mods/81200) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Depth Resolve - NVSE](https://www.nexusmods.com/newvegas/mods/93991) | `1.3.1` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [Engine Optimizations](https://www.nexusmods.com/newvegas/mods/80993) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Exterior Emittance Fix - NVSE](https://www.nexusmods.com/newvegas/mods/80443) | `1.31` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [FNV Mod Limit Fix - MLF](https://www.nexusmods.com/newvegas/mods/68714) | `7` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Fog-based Object Culling](https://www.nexusmods.com/newvegas/mods/79516) | `2` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [High Res Local Maps](https://www.nexusmods.com/newvegas/mods/77963) | `1.2` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | HighResLocalMaps.ini iResScale & scaled cold Local Map outline budget verified live on 255-plugin TTW |
| [High Res Local Maps](https://www.nexusmods.com/newvegas/mods/77963) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | HighResLocalMaps.ini iResScale & scaled cold Local Map outline budget verified live on 255-plugin TTW |
| [High Resolution Bloom](https://www.nexusmods.com/newvegas/mods/77933) | `6` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | High-resolution bloom handled natively by NVForever Bevy HDR bloom pipeline |
| [High Resolution Screens](https://www.nexusmods.com/newvegas/mods/77989) | `1.2` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [High Resolution Water Fog](https://www.nexusmods.com/newvegas/mods/78400) | `1.2` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [hNVSE](https://www.nexusmods.com/newvegas/mods/85748) | `1.2` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Improved Console - NVSE](https://www.nexusmods.com/newvegas/mods/70801) | `3` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [JIP LN NVSE Plugin](https://www.nexusmods.com/newvegas/mods/58277) | `57.30` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [JohnnyGuitar - NVSE](https://www.nexusmods.com/newvegas/mods/66927) | `5.28` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [kNVSE Animation Plugin](https://www.nexusmods.com/newvegas/mods/71336) | `37` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [LOD Fixes and Improvements - NVSE - Main File](https://www.nexusmods.com/newvegas/mods/84171) | `1.33` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | LOD rendering & precision handled natively by NVForever 64-bit Bevy terrain/LOD renderer |
| [LOD Flicker Fix - NVSE](https://www.nexusmods.com/newvegas/mods/91705) | `1.2.1` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [LStewieAL's Tweaks and Engine Fixes](https://www.nexusmods.com/newvegas/mods/66347) | `10.05` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Main Menu Volume Fix](https://www.nexusmods.com/newvegas/mods/94470) | `1` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Main menu volume scaling handled natively by NVForever audio mixer |
| [Man On Fire NVSE](https://www.nexusmods.com/newvegas/mods/94962) | `1.0.1` | `Added` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Modern Minimap](https://www.nexusmods.com/newvegas/mods/90574) | `4.2.1` | `Added` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Moonlight - NVSE](https://www.nexusmods.com/newvegas/mods/77683) | `2.00` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Muzzle Flash Light Fix](https://www.nexusmods.com/newvegas/mods/81201) | `2` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| New Vegas Reloaded 4.4.1 | `4.4.1` | `Added` | `NVSE / Engine DLL` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| [New Vegas Script Extender (xNVSE)](https://www.nexusmods.com/newvegas/mods/67883) | `6.4.9` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | xNVSE 6.4.9 script compiler, VM, UDFs, arrays, string_vars, and plugin APIs verified live |
| [New Vegas Tick Fix (NVTF)](https://www.nexusmods.com/newvegas/mods/66537) | `10.61` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| NVR 4.4.0 | `—` | `VLK Base` | `NVSE / Engine DLL` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| OneTweak But Really Updated | `2.1.0.4` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| Custom TTW Inventory Search & Engine Helper Pack | `2026.10.19.1` | `Added` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | Tiled Pip-Boy Ctrl+F inventory search verified live; bundled 32-bit engine helper DLLs are natively obsolete on 64-bit NVForever |
| [Preferred Pathing Combat Fix](https://www.nexusmods.com/newvegas/mods/84178) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Combat pathing handled natively by NVForever fnv-nav / fnv-ai pathfinder |
| Psycho Engine Fixes 2.0.8 - Root Loader | `2026.10.19.1` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Model Render Compatibility Guard | `2026.10.26.1` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| Queued Texture Type Compatibility Guard | `2026.10.26.1` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [Real Time Reflections](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.8` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Shader Loader - NVSE](https://www.nexusmods.com/newvegas/mods/87814) | `1.40` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [ShowOff xNVSE](https://www.nexusmods.com/newvegas/mods/72541) | `1.84` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Slow Motion Physics Fix - NVSE](https://www.nexusmods.com/newvegas/mods/94865) | `1.1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Time-scaled physics stepping handled natively by NVForever Rapier3D physics |
| [Sound Extender](https://www.nexusmods.com/newvegas/mods/78637) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [SUP NVSE Plugin](https://www.nexusmods.com/newvegas/mods/73160) | `8.55` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| Texture Lifetime Diagnostic Observer | `2026.10.26.1` | `Added` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit FalloutNV.exe crash guard / memory helper natively obsolete on 64-bit Rust/Bevy NVForever |
| [The Long 15 - NCR Expansion](https://www.nexusmods.com/newvegas/mods/94306) | `1.4` | `VLK Updated` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` | The Long 15 NCR Expansion worldspace/quests + BookMenuRestored support verified live |
| [The Mod Configuration Menu (MCM) - FOMOD](https://www.nexusmods.com/newvegas/mods/42507) | `1.5.1` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [TTW NVSE Plugin](https://www.nexusmods.com/newvegas/mods/77415) | `3.3.3b` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Covered & audited verified_live in Wave 1 (ttw_nvse); duplicate Wave 2 extender entry |
| TTW Twin Hideouts, Redux, Sigma Squads and NVSE Menu Integration | `2026.10.21.1` | `Added` | `NVSE / Engine DLL` | `Verified in Live 255-Plugin TTW` | ESP/asset integration active in live 255-plugin TTW; 32-bit NVSEModMenu.dll superseded by NVForever's native MCM/Settings UI |
| [UIO - User Interface Organizer](https://www.nexusmods.com/newvegas/mods/57174) | `2.30` | `VLK Base` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [Ultrawide Black Box Fix](https://www.nexusmods.com/newvegas/mods/68621) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Native ultrawide / arbitrary aspect-ratio viewport support built into NVForever |
| [Vanilla Plus Particles](https://www.nexusmods.com/newvegas/mods/94073) | `1.0.3` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Particle shading & lighting handled natively by NVForever Bevy renderer |
| [Vanilla Plus Terrain](https://www.nexusmods.com/newvegas/mods/92519) | `1.0.2` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | Terrain shading & biplanar/parallax blending handled natively by NVForever terrain renderer |
| [VATS Lag Fix](https://www.nexusmods.com/newvegas/mods/84823) | `1.0` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` |  |
| [Viewmodel Shading Fix - NVSE](https://www.nexusmods.com/newvegas/mods/84781) | `2.2` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | First-person viewmodel lighting handled natively by NVForever Bevy PBR/Physical Lighting |
| [Viewmodel Shake Fix - NVSE](https://www.nexusmods.com/newvegas/mods/84443) | `1.21` | `VLK Updated` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |
| [yUI](https://www.nexusmods.com/newvegas/mods/74357) | `1.4d` | `Added` | `NVSE / Engine DLL` | `Verified Live (Action-Parity)` |  |
| [zlib Updated - NVSE](https://www.nexusmods.com/newvegas/mods/85267) | `1.1` | `VLK Base` | `NVSE / Engine DLL` | `Native Built-In (64-bit Bevy)` | 32-bit/D3D9 engine patch natively superseded by NVForever's 64-bit Bevy/Vulkan runtime |

</details>

<details>
<summary><strong>UI / HUD XML & UI Plugins (64 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [3D Grenade Indicator](https://www.nexusmods.com/newvegas/mods/86243) | `2.4` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [AidUI](https://www.nexusmods.com/newvegas/mods/77782) | `2.3` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Aim Collision Indicator](https://www.nexusmods.com/newvegas/mods/90031) | `1.9.3` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Animated Location Discovery](https://www.nexusmods.com/newvegas/mods/94822) | `1.8` | `VLK Updated` | `UI / HUD XML` | `Verified Live (Action-Parity)` | 7/7 UDFs (GSIV/SSIV) + 1P Pip-Boy tap animation & Mojave map discovery on 3D Pip-Boy + cold --load (0 errors) |
| [Another Millenia](https://www.nexusmods.com/newvegas/mods/76133) | `2.7` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [Another Millenia - Update 2.7a](https://www.nexusmods.com/newvegas/mods/76133) | `2.7a` | `VLK Base` | `UI / HUD XML` | `Verified Live (Action-Parity)` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [Assorted ySI Ex Mod Patches](https://www.nexusmods.com/newvegas/mods/84352) | `1.02` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Descriptions](https://www.nexusmods.com/newvegas/mods/68049) | `0.3` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [B42 Inspect](https://www.nexusmods.com/newvegas/mods/71624) | `1.02` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [B42 Melee Bash](https://www.nexusmods.com/newvegas/mods/68055) | `0.6b` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [B42 Notify - Corner Messages Overhaul - ESPless](https://www.nexusmods.com/newvegas/mods/80085) | `0.2b` | `VLK Base` | `UI / HUD XML` | `Verified Live (Action-Parity)` | gl_B42Notify.txt hides vanilla banner + renders stacked green Vault Boy icons & full item text + clean dismiss (0 errors) |
| [B42 Optics](https://www.nexusmods.com/newvegas/mods/81641) | `0.21b` | `Added` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [B42 Quickthrow](https://www.nexusmods.com/newvegas/mods/66686) | `3.1b` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [Barter Categories Icons](https://www.nexusmods.com/newvegas/mods/87508) | `0.1.8` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Clean Vanilla Hud](https://www.nexusmods.com/newvegas/mods/70001) | `1.01` | `VLK Base` | `UI / HUD XML` | `Verified Live (Action-Parity)` | Loose XML/DDS HUD overrides + Pip-Boy + F5 cold --load verified live in 3/3 PNGs (0 engine errors) |
| [Colorful Icons Support](https://www.nexusmods.com/newvegas/mods/85075) | `2.3` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Condition Meter Icons](https://www.nexusmods.com/newvegas/mods/91552) | `1.3.3` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consumables Widget](https://www.nexusmods.com/newvegas/mods/91698) | `1.3` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dialogue History](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `Added` | `UI / HUD XML` | `Verified Live (Action-Parity)` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [Distributed Necklaces and Chains](https://www.nexusmods.com/newvegas/mods/56198) | `4.7.0` | `VLK Base` | `UI / HUD + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Distributed Necklaces and Chains.esp |
| [Drowning Visuals](https://www.nexusmods.com/newvegas/mods/84841) | `2.1` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dynamic Interaction Prompts](https://www.nexusmods.com/newvegas/mods/91449) | `1.6` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced FOV](https://www.nexusmods.com/newvegas/mods/92406) | `1.12` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gambling Passes the Time](https://www.nexusmods.com/newvegas/mods/82896) | `1.1` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Helmet Overlay](https://www.nexusmods.com/newvegas/mods/67870) | `1.10` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` | Landing #80 (0 skipped statements) + UIO + 1P NCR Ranger visor overlay live & post-F5 cold --load (0 errors) |
| [Helmet Overlay - Animation Addon](https://www.nexusmods.com/newvegas/mods/91850) | `1.2.0` | `VLK Updated` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [HIPControl - Weapon Idle Position Adjuster - ESPless](https://www.nexusmods.com/newvegas/mods/81967) | `0.1b3` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Misc - Animated Instruments and More](https://www.nexusmods.com/newvegas/mods/94995) | `1.03` | `VLK Base` | `UI / HUD + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HitMisc.esp |
| [hkyss Realtime Pipboy HUD 1.4](https://www.nexusmods.com/newvegas/mods/98839) | `1.4` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [hkyss Realtime Pipboy Quests 1.4](https://www.nexusmods.com/newvegas/mods/98837) | `1.4` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ISControl Enabler and Ironsights Adjuster (ESPless)](https://www.nexusmods.com/newvegas/mods/75417) | `2.3` | `VLK Base` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [Item Cards](https://www.nexusmods.com/newvegas/mods/85868) | `3.3.5` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Just Assorted Mods (JAM)](https://www.nexusmods.com/newvegas/mods/66666) | `4.6` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [Local Map Overhaul](https://www.nexusmods.com/newvegas/mods/88533) | `3.1.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Main And Pause Menus Overhaul (MAPMO)](https://www.nexusmods.com/newvegas/mods/74365) | `6.4` | `VLK Updated` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [Modern Help Menu](https://www.nexusmods.com/newvegas/mods/94135) | `1.0.6` | `VLK Updated` | `UI / HUD XML` | `Verified Live (Action-Parity)` | Modern Help Menu 6 category rows + Search/Back overlay rendered cleanly with Esc close & F5 cold --load (0 errors) |
| [Modern Night Vision](https://www.nexusmods.com/newvegas/mods/84991) | `5.1.2` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Nova Arizona - A Legion Lands Expansion](https://www.nexusmods.com/newvegas/mods/85915) | `0.27` | `VLK Base` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` | 198,797 records + custom AZBaseCampWarRoomINT with Centurion Thrax & Red Rivers live & post-F5 cold --load (0 errors) |
| [P6 - Missile Launchers](https://www.nexusmods.com/newvegas/mods/94334) | `2.4A` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Patch for ySI](https://www.nexusmods.com/newvegas/mods/76503) | `1.4` | `VLK Updated` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Crafting Icon Fix | `1.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Detailed Categories and Night Vision | `1.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal TTW Fallout Categories and Controls | `2.1` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Pip-Boy UI Tweaks](https://www.nexusmods.com/newvegas/mods/85343) | `5.2.4` | `Added` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [Quality of Life (QOL)](https://www.nexusmods.com/newvegas/mods/87280) | `1.20d` | `VLK Updated` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quick Select](https://www.nexusmods.com/newvegas/mods/82249) | `2.2.3-hotfix` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quickthrow Stylized FNV Icons](https://www.nexusmods.com/newvegas/mods/66876) | `1.1` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Radiation Visuals](https://www.nexusmods.com/newvegas/mods/84917) | `4.1.1` | `VLK Updated` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Realtime Pip-Boy Map](https://www.nexusmods.com/newvegas/mods/92277) | `1.4.2` | `Added` | `UI / HUD XML` | `Verified Live (Action-Parity)` | Paired with Modern Minimap 4.2.1; holding G projected live amber ModernMinimap onto 3D Pip-Boy arm live & post-F5 cold --load (0 errors) |
| [Sierra Madre Vending Machine Quest](https://www.nexusmods.com/newvegas/mods/77512) | `2.1` | `VLK Base` | `UI / HUD + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SinkDeadMoneyMachineUpgrade.esp |
| [Sleep Wait Hardcore Needs](https://www.nexusmods.com/newvegas/mods/85148) | `3.0.1` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [The Mod Configuration Menu (MCM) - Extender](https://www.nexusmods.com/newvegas/mods/93642) | `1.6.3` | `VLK Updated` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Titans of The New West (TOTNW)](https://www.nexusmods.com/newvegas/mods/78688) | `2.1.51d` | `VLK Updated` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` |  |
| [True Condition](https://www.nexusmods.com/newvegas/mods/78796) | `2.0` | `VLK Base` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Vanilla UI+ (VUI+) v9.48 | `—` | `VLK Base` | `UI / HUD + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Vanilla UI Plus.esp |
| [ySI - Additional Icons](https://www.nexusmods.com/newvegas/mods/92324) | `2.1` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Assorted Fixes](https://www.nexusmods.com/newvegas/mods/86715) | `1.3.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Contextual Prompts](https://www.nexusmods.com/newvegas/mods/85117) | `2.9` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Crafting Recipe Tracking](https://www.nexusmods.com/newvegas/mods/96836) | `1.0.1` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Recipe Menu Support](https://www.nexusmods.com/newvegas/mods/95988) | `1.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI - Sorting Icons](https://www.nexusmods.com/newvegas/mods/74358) | `1.4b` | `Added` | `UI / HUD XML` | `Verified Live (Action-Parity)` |  |
| [ySI Ammo HUD Icon](https://www.nexusmods.com/newvegas/mods/96281) | `1.1.0` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ySI Sorting - Extended NV-TTW](https://www.nexusmods.com/newvegas/mods/84352) | `1.38` | `Added` | `UI / HUD XML` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ZL Armaments Remastered](https://www.nexusmods.com/newvegas/mods/84213) | `2.601` | `Added` | `UI / HUD + Plugin` | `Verified Live (Action-Parity)` | 40/40 NVSE + Jericho 941 3D 1P mesh with tritium sights + live shot + cold --load (0 errors) |

</details>

<details>
<summary><strong>ESPless / ScriptRunner / INI Overhauls (219 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [.32 Pistol Fix](https://www.nexusmods.com/newvegas/mods/75052) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [A Bunch of B42 Descriptions Patches](https://www.nexusmods.com/newvegas/mods/81320) | `2.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Accurate Stars](https://www.nexusmods.com/newvegas/mods/75522) | `2.3` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Animated Moments](https://www.nexusmods.com/newvegas/mods/92752) | `1.3.3` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 10/10 UDFs (GSIV/SSIV) + Hitman/VaultExit.kf 1P arm-shielding animation live & post-F5 cold --load (0 errors) |
| [Anniversary Anim Pack](https://www.nexusmods.com/newvegas/mods/70158) | `2.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 316 .kf replacers + 9mm Pistol draw/fire/custom canted slide-back 1P reload + post-F5 cold --load (0 errors) |
| [ANVIL - Ammo New Variants In Loot](https://www.nexusmods.com/newvegas/mods/78561) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Any Glasses With Any Mask Revised](https://www.nexusmods.com/newvegas/mods/75689) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Ascended Lantern](https://www.nexusmods.com/newvegas/mods/86531) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Ascended Microscope](https://www.nexusmods.com/newvegas/mods/85956) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Assorted Securitron Upgrades](https://www.nexusmods.com/newvegas/mods/87934) | `5.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [aWRP WTH TTW scripts](https://www.nexusmods.com/newvegas/mods/93494) | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Dropmag and One in the Chamber - CFWR Patch](https://www.nexusmods.com/newvegas/mods/75461) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [B42 Dropmag Another Millenia Patch](https://www.nexusmods.com/newvegas/mods/79678) | `2.3b` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Dropmag TTW Patches](https://www.nexusmods.com/newvegas/mods/78998) | `1.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Dynamic Pip-Boy](https://www.nexusmods.com/newvegas/mods/90847) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | ln_DynaBoy.txt + dynaboyN node + verified Pip-Boy bezel sway (50x-79x vs static) + cold --load (0 errors) |
| [B42 Inject - Animated Item Use - ESPless](https://www.nexusmods.com/newvegas/mods/80437) | `0.15b` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [B42 Interact](https://www.nexusmods.com/newvegas/mods/83119) | `0.17b` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Loot - Animated Physical Item Pickup - ESPless](https://www.nexusmods.com/newvegas/mods/82369) | `0.16b` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | B42 Loot 0.16b physical [E] pickup animation 0x00FE0002 (0.43 s) grabbing 10mm Pistol + post-F5 cold --load verified (0 errors) |
| [B42 True Leaning - Q E](https://www.nexusmods.com/newvegas/mods/81872) | `0.20b` | `Added` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [B42 Weapon Inertia](https://www.nexusmods.com/newvegas/mods/64335) | `1.5` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [Baseball Bats Ratified - TTW](https://www.nexusmods.com/newvegas/mods/94305) | `1.2` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Beautiful Brains](https://www.nexusmods.com/newvegas/mods/88583) | `v1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Begin Again - Dead Money Furniture Mesh Replacers](https://www.nexusmods.com/newvegas/mods/89174) | `v1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Better Fire Barrels - Visuals Only](https://www.nexusmods.com/newvegas/mods/84599) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Better Trap Disarm](https://www.nexusmods.com/newvegas/mods/94121) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Bloodbath - 2K](https://www.nexusmods.com/newvegas/mods/87271) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Bozar Rework](https://www.nexusmods.com/newvegas/mods/81345) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Bread And Clutter](https://www.nexusmods.com/newvegas/mods/99574) | `1.02` | `Added` | `ESPless / ScriptRunner / INI` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Bullet Drop](https://www.nexusmods.com/newvegas/mods/81550) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Casino Rewards Fix](https://www.nexusmods.com/newvegas/mods/89252) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Cattle Prod Ratified](https://www.nexusmods.com/newvegas/mods/94463) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Cave Fungus Sane Weight](https://www.nexusmods.com/newvegas/mods/89580) | `1.0.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [CFWR B42 Descriptions Patch](https://www.nexusmods.com/newvegas/mods/73998) | `0.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Classic-esque Super Mutant Retexture](https://www.nexusmods.com/newvegas/mods/80582) | `Final` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Classy Clutter Compilation](https://www.nexusmods.com/newvegas/mods/88919) | `V1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Clean Just Assorted Mods](https://www.nexusmods.com/newvegas/mods/82724) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Comprehensible Think Tank Dialogues](https://www.nexusmods.com/newvegas/mods/95950) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Configurable Energy Weapons Damage Buff](https://www.nexusmods.com/newvegas/mods/75885) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Karma Titles - ESPless](https://www.nexusmods.com/newvegas/mods/89822) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons (CPI) - Framework](https://www.nexusmods.com/newvegas/mods/83432) | `5.07` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons (CPI) - Map Marker Icons](https://www.nexusmods.com/newvegas/mods/83575) | `2.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons (CPI) - Pop-Up Message Icons](https://www.nexusmods.com/newvegas/mods/76516) | `2.04` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons - TTW Goodies](https://www.nexusmods.com/newvegas/mods/83603) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons v5 (CPI) - Addendumb](https://www.nexusmods.com/newvegas/mods/85024) | `3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons v5 (CPI) - Challenges](https://www.nexusmods.com/newvegas/mods/94875) | `2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons v5 (CPI) - Dynamicon](https://www.nexusmods.com/newvegas/mods/85411) | `3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons v5 (CPI) - Extension](https://www.nexusmods.com/newvegas/mods/83639) | `3.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Consistent Pip-Boy Icons v5 (CPI) - Vault Girl Extension](https://www.nexusmods.com/newvegas/mods/84838) | `1.5` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [CR Enhanced Sink Drink Animation](https://www.nexusmods.com/newvegas/mods/91547) | `1.1.0a` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Crafting and Repair Animations](https://www.nexusmods.com/newvegas/mods/92599) | `1.7` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | RepairMenu Enter commit + Pip-Boy lower + AWR 1P repair idle 0x00FE0001 (2.53 s) & post-F5 cold --load verified (0 errors) |
| [Crafting Consistency Fix ESP-less](https://www.nexusmods.com/newvegas/mods/81130) | `1.1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dark's Desert Natural Weathers (DNW) Patch Emporium - Dry Wells Patch](https://www.nexusmods.com/newvegas/mods/88460) | `2.1.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [DC Arsenal - INI](https://www.nexusmods.com/newvegas/mods/73152) | `15.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dead Man's Stash](https://www.nexusmods.com/newvegas/mods/94666) | `2.3` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dead Money - Longer Lasting Christine Dialogue](https://www.nexusmods.com/newvegas/mods/87708) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Christine (01001307) in NVDLC01ClinicMainFloor played extended 9.99 s loose .ogg voice override + cold --load (0 errors) |
| [Death Throes](https://www.nexusmods.com/newvegas/mods/81591) | `1.8` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Death Throes - Projectile Forces](https://www.nexusmods.com/newvegas/mods/81591) | `2.0.` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Dialogue History - INI](https://www.nexusmods.com/newvegas/mods/93405) | `2.5.1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | DialogMenu sync + OnMenuClose + WriteToJSON /- persistence + live click-to-expand Easy Pete row live & cold --load (0 errors) |
| [Dinner Bell Reworked - ESPless](https://www.nexusmods.com/newvegas/mods/88538) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 1/1 SR mutated Dinner Bell stats (clip=7, dmg=85, proj=8) + live shot (24->23) + cold --load (0 errors) |
| [DKS and Friends](https://www.nexusmods.com/newvegas/mods/79689) | `2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [DNW-District of Columbia Patch](https://www.nexusmods.com/newvegas/mods/95307) | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Dog Sneak Animations](https://www.nexusmods.com/newvegas/mods/96002) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Don't Block Me](https://www.nexusmods.com/newvegas/mods/90082) | `1.4.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced Animations - 3rd Person Movement](https://www.nexusmods.com/newvegas/mods/95967) | `1.03a` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced Animations - Pip-Boy](https://www.nexusmods.com/newvegas/mods/96088) | `1.21` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | gr_EAPipboy.txt + kNVSE EAPipboy pipboy.kf clip override (0.767s/1.233s) live & post-F5 cold --load (0 errors) |
| [Enhanced Creatures](https://www.nexusmods.com/newvegas/mods/92824) | `1.11a` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced FOV - INI](https://www.nexusmods.com/newvegas/mods/92406) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced Movement - INI](https://www.nexusmods.com/newvegas/mods/85459) | `1.41` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [ETJ Miniguns - Vanilla Stats](https://www.nexusmods.com/newvegas/mods/78325) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Explosion Reactions](https://www.nexusmods.com/newvegas/mods/92667) | `1.5.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Fallout 4 style Mutant Ranks](https://www.nexusmods.com/newvegas/mods/93605) | `1.3` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Fast Doctors](https://www.nexusmods.com/newvegas/mods/92704) | `1.05` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gas Trap Performance Fix](https://www.nexusmods.com/newvegas/mods/88587) | `1.5` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Generic Safe & Intercom Replacer - 2K](https://www.nexusmods.com/newvegas/mods/86997) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Ghoul Dismemberment](https://www.nexusmods.com/newvegas/mods/84683) | `1.02` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gloomy Graves - 2k](https://www.nexusmods.com/newvegas/mods/92732) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gold Bar Value Change - Dead Money Value](https://www.nexusmods.com/newvegas/mods/81416) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Goodies - TTW INI](https://www.nexusmods.com/newvegas/mods/91038) | `2.4` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gore Dismember and Explode Edits LE](https://www.nexusmods.com/newvegas/mods/77452) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Gore Dismember and Explode Edits LE - TTW](https://www.nexusmods.com/newvegas/mods/77452) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Grulags Library of Simple Scriptrunners (GLOSS)](https://www.nexusmods.com/newvegas/mods/80984) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hackpicking Choice](https://www.nexusmods.com/newvegas/mods/93136) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Handsome Heart](https://www.nexusmods.com/newvegas/mods/88656) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Heffy AK AR Redux TTW Placement Patch](https://www.nexusmods.com/newvegas/mods/91757) | `V1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Heffy's AK and AR15 Full Pack Redux](https://www.nexusmods.com/newvegas/mods/91757) | `1.4` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Higher Poly Rocks](https://www.nexusmods.com/newvegas/mods/75878) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hikikomori Remake - TTW configured](https://www.nexusmods.com/newvegas/mods/93406) | `2.6` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Binoculars Anim Set](https://www.nexusmods.com/newvegas/mods/81154) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Millenia Animations - Part 2](https://www.nexusmods.com/newvegas/mods/85192) | `1.2` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hitman Wester Eggs - NVAO-G Vanilla](https://www.nexusmods.com/newvegas/mods/85488) | `1.1.2a` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Holo Panel Map](https://www.nexusmods.com/newvegas/mods/94922) | `1.081` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [I'm Not Done Crafting](https://www.nexusmods.com/newvegas/mods/86826) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | gl_SD_CraftingRedraw.txt + CRAFT_CAT=0013B2C0 + live Antivenom craft keeping RecipeMenu open + cold --load (0 errors) |
| [Iron Sights Aligned](https://www.nexusmods.com/newvegas/mods/81933) | `5.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [Iron Sights Aligned - Mod Support](https://www.nexusmods.com/newvegas/mods/81933) | `2.4` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [JIP Improved Recipe Menu ESPless](https://www.nexusmods.com/newvegas/mods/75920) | `1.20` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | EnableImprovedRecipeMenu + ToggleCraftingMessages 0: remembers selection across re-open vs Stock reset + cold --load (0 errors) |
| [JIP LN NVSE Plugin - INI](https://www.nexusmods.com/newvegas/mods/58277) | `56.24` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [JLM Grab Tweak](https://www.nexusmods.com/newvegas/mods/83847) | `1.1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [JSRS Sound Mod 2.0 - DC Arsenal Patch](https://www.nexusmods.com/newvegas/mods/81167) | `2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Just Assorted Mods (JAM) - VLK Settings](https://www.nexusmods.com/newvegas/mods/77434) | `1.03` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [KEYWORDS](https://www.nexusmods.com/newvegas/mods/83088) | `1.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | KEYWORDS script runner executed cleanly at startup (KEYWORDS v1.0 loaded) live & cold --load (0 errors) |
| [Kid Clothes - Immersive Abolitionism Patch](https://www.nexusmods.com/newvegas/mods/95722) | `1.0.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [kNVSE Fixpack](https://www.nexusmods.com/newvegas/mods/88243) | `2.00` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Legate Lanius Leveled (ESPless)](https://www.nexusmods.com/newvegas/mods/92011) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Legate Lanius Walks](https://www.nexusmods.com/newvegas/mods/89587) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Legion Salute](https://www.nexusmods.com/newvegas/mods/86820) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Locks Overhaul](https://www.nexusmods.com/newvegas/mods/92563) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [LOD Fixes and Improvements - NVSE - INI](https://www.nexusmods.com/newvegas/mods/84171) | `1.33` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Native Built-In (64-bit Bevy)` | LOD rendering & precision handled natively by NVForever 64-bit Bevy terrain/LOD renderer |
| [LOD Specular - merged INI](https://www.nexusmods.com/newvegas/mods/88902) | `4.4` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lonesome Road Dusters Rename](https://www.nexusmods.com/newvegas/mods/78059) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lootable Safehouse Keys](https://www.nexusmods.com/newvegas/mods/87253) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lumen - Ambient Lighting](https://www.nexusmods.com/newvegas/mods/81060) | `2.2.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lumen - Ambient Lighting - LLL](https://www.nexusmods.com/newvegas/mods/81060) | `2.2.3.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lumen - Ambient Lighting - Lumen Essence](https://www.nexusmods.com/newvegas/mods/81060) | `2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Lumen - Extended](https://www.nexusmods.com/newvegas/mods/94646) | `1.50` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Machetes Ratified](https://www.nexusmods.com/newvegas/mods/94614) | `1.2` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Menace of The New West](https://www.nexusmods.com/newvegas/mods/78217) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Menace of The New West - TTW](https://www.nexusmods.com/newvegas/mods/80951) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| MMTV Trail of Crumbs Bunker Redux-v1.0 | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| MMTV_RivetCityLoft_TTW_v1.0 | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Modify By Ini (MBI) Better Euclid's C-Finder - Settings](https://www.nexusmods.com/newvegas/mods/86277) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Money Fixer](https://www.nexusmods.com/newvegas/mods/71614) | `2.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Motorcycle Helmet Replacer](https://www.nexusmods.com/newvegas/mods/93915) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [NCR Salute](https://www.nexusmods.com/newvegas/mods/86809) | `1.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Neutral Weathers TTW - integrated](https://www.nexusmods.com/newvegas/mods/83820) | `9.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Game World Map Fix](https://www.nexusmods.com/newvegas/mods/92717) | `1.0.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Vegas Animation Overhaul (NVAO) - Guns](https://www.nexusmods.com/newvegas/mods/86354) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Vegas Animation Overhaul (NVAO) - Melee](https://www.nexusmods.com/newvegas/mods/88830) | `1.0.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| New Vegas Animation Overhaul (NVAO) - Throwverhaul (Throwing) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Vegas Tick Fix (NVTF) - INI](https://www.nexusmods.com/newvegas/mods/66537) | `10.6` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Night Sky Tweaks (No Plugin)](https://www.nexusmods.com/newvegas/mods/73529) | `1.6` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [No Behemoth Knockdown](https://www.nexusmods.com/newvegas/mods/74505) | `2.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [No Exit to Main Menu](https://www.nexusmods.com/newvegas/mods/86136) | `1.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [No Pushups In Combat Fix](https://www.nexusmods.com/newvegas/mods/90841) | `1.2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [NPC Accuracy Manager (NVSE)](https://www.nexusmods.com/newvegas/mods/88215) | `0.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [NPCS Snore](https://www.nexusmods.com/newvegas/mods/92512) | `1.2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [NPCs Sprint - TOTNW](https://www.nexusmods.com/newvegas/mods/83745) | `1.32` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Nut Water Overhaul](https://www.nexusmods.com/newvegas/mods/75995) | `1.0.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [One HUD (oHUD) - INI](https://www.nexusmods.com/newvegas/mods/77434) | `1.03` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Owned Bed Mod](https://www.nexusmods.com/newvegas/mods/78660) | `2.2.3` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - .32 Pistols - TTW](https://www.nexusmods.com/newvegas/mods/92095) | `3.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - BB Guns](https://www.nexusmods.com/newvegas/mods/94084) | `4.1` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Classic Miniguns - TTW](https://www.nexusmods.com/newvegas/mods/93069) | `2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Detonators](https://www.nexusmods.com/newvegas/mods/91222) | `3.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Explosives - TTW](https://www.nexusmods.com/newvegas/mods/93058) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Flare Guns - Modern](https://www.nexusmods.com/newvegas/mods/91931) | `3.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - LAER](https://www.nexusmods.com/newvegas/mods/92918) | `3.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Melee Weapons](https://www.nexusmods.com/newvegas/mods/92350) | `2.8` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Mentats - (BOS)](https://www.nexusmods.com/newvegas/mods/92615) | `3.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Plasma Defenders](https://www.nexusmods.com/newvegas/mods/93828) | `2.2` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Power Fists](https://www.nexusmods.com/newvegas/mods/92979) | `2.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [P6 - Pulse Guns and Sonic Emitters](https://www.nexusmods.com/newvegas/mods/92696) | `2.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [PARCS TTW Pack of Arcs Random Creatures 'N Stuff](https://www.nexusmods.com/newvegas/mods/84153) | `1.5` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Physically Based Beverages](https://www.nexusmods.com/newvegas/mods/80546) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Physically Based Blaster](https://www.nexusmods.com/newvegas/mods/86111) | `1.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Physically Based Chems](https://www.nexusmods.com/newvegas/mods/78798) | `1.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Physically Based Plasma Rifles](https://www.nexusmods.com/newvegas/mods/83883) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Physically Based Plasma Rifles - TTW Patch](https://www.nexusmods.com/newvegas/mods/84989) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Pip-Boy Screen Always On - No Plugin](https://www.nexusmods.com/newvegas/mods/72780) | `2.8.3` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Pipboy Holo Panel ESPless](https://www.nexusmods.com/newvegas/mods/86483) | `1.36` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Floating holographic Pip-Boy Holo Panel rendered over T-45d PA live & post-F5 cold --load (Landing #97, 0 errors) |
| [Pipboy Holo Panel ESPless - INI](https://www.nexusmods.com/newvegas/mods/86483) | `1.34` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Floating holographic Pip-Boy Holo Panel rendered over T-45d PA live & post-F5 cold --load (Landing #97, 0 errors) |
| [Pipboy Holo Panel x Titans of The New West Patch](https://www.nexusmods.com/newvegas/mods/99418) | `1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Police Baton Ratified - TTW](https://www.nexusmods.com/newvegas/mods/94402) | `1.11` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Prodlimen Creature Integration Pack - Config File](https://www.nexusmods.com/newvegas/mods/71569) | `13.01` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quality of Life (QOL) - INI](https://www.nexusmods.com/newvegas/mods/87280) | `1.20` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quest XP Overhaul](https://www.nexusmods.com/newvegas/mods/94842) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | gr_qxo.txt mutated DLC XP globals (400/800/600/2500) verified live & post-F5 cold --load (0 errors) |
| [Quick Drop Items](https://www.nexusmods.com/newvegas/mods/84886) | `1.0.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Quick Trade ESPless](https://www.nexusmods.com/newvegas/mods/83128) | `2.6` | `Added` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | Paired with Companions & Traders KEYWORDS 1.4; Shift+E opened Chet BarterMenu directly & SetPrompt.gek ran cleanly live + F5 cold --load (0/0/0/0, ce=0) |
| [Raiders of the Capital Wastelands - TTW Edition - Titans of the New West Patch](https://www.nexusmods.com/newvegas/mods/83487) | `1.1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Responsive Realtime Pip Boy Map Patch](https://www.nexusmods.com/newvegas/mods/98876) | `1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Robots Don't Eat](https://www.nexusmods.com/newvegas/mods/82722) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Robots Don't Sleep](https://www.nexusmods.com/newvegas/mods/83405) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Rolling Pin Ratified](https://www.nexusmods.com/newvegas/mods/94286) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Sandstone Desert 3.00](https://www.nexusmods.com/newvegas/mods/88796) | `3.00` | `Added` | `ESPless / ScriptRunner / INI` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Sandstone Desert TTW alpha fixes](https://www.nexusmods.com/newvegas/mods/88796) | `1.03` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Shot Up Signs](https://www.nexusmods.com/newvegas/mods/86128) | `2.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Shovel and Friend](https://www.nexusmods.com/newvegas/mods/80846) | `1.1a` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [ShowOff xNVSE - INI](https://www.nexusmods.com/newvegas/mods/72541) | `--` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [Sierra Madre Grand Entrance - Desert Natural Weathers (DNW) Patch](https://www.nexusmods.com/newvegas/mods/88690) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Slideshow FOV Fix](https://www.nexusmods.com/newvegas/mods/87119) | `0.1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [SMAC - Simple Melee Attack Cancelling and Parry](https://www.nexusmods.com/newvegas/mods/82732) | `1.2c` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Smoke for Smokers](https://www.nexusmods.com/newvegas/mods/89192) | `2.0.2` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Snug Blankets](https://www.nexusmods.com/newvegas/mods/95598) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Snug Blankets - ESPless](https://www.nexusmods.com/newvegas/mods/95745) | `1.1` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Sophisticated Spine](https://www.nexusmods.com/newvegas/mods/88668) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Stash Organizer configuration | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [STWR Config](https://www.nexusmods.com/newvegas/mods/97643) | `1.2` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Super Simple Water Bottling - ESPless](https://www.nexusmods.com/newvegas/mods/89429) | `1.0.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Supplementary Weapons Pack](https://www.nexusmods.com/newvegas/mods/75890) | `1.3` | `Added` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [Surgical Tools Ratified](https://www.nexusmods.com/newvegas/mods/94230) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [TGDCIO - GirderShade Reborn Patch](https://www.nexusmods.com/newvegas/mods/90919) | `1.0` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [The Living Desert (TLD) - INI](https://www.nexusmods.com/newvegas/mods/64623) | `2.7` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` | 486 scripts (25/25 NVSE) + TLDQuest + Prospector Merchant & Robobrain highway patrol + cold --load verified live (0 errors) |
| [The Long 15 - TOTNW Patch](https://www.nexusmods.com/newvegas/mods/95174) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Titans of The New West (TOTNW) - INI](https://www.nexusmods.com/newvegas/mods/78688) | `2.1.50` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified Live (Action-Parity)` |  |
| [TOTNW One Hand Animations For Another Millenia Plus Addon Patch](https://www.nexusmods.com/newvegas/mods/83616) | `1.3A1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Toy Cars Ratified - Blue](https://www.nexusmods.com/newvegas/mods/93980) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [TTW - Wasteland Supplements - Hardcore Perk Every Level](https://www.nexusmods.com/newvegas/mods/79005) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [TTW Ending Hardcore No Death - SR](https://www.nexusmods.com/newvegas/mods/87689) | `2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Two Bears High-Fiving](https://www.nexusmods.com/newvegas/mods/84021) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Type4 (T4) - Compatibility Edition (VLK Body)](https://www.nexusmods.com/newvegas/mods/91157) | `2.1` | `VLK Updated` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Ultimate Cowboy and Grunt Perk Expansion - TTW](https://www.nexusmods.com/newvegas/mods/90994) | `1.1c` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Unique Books ESPless](https://www.nexusmods.com/newvegas/mods/84048) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Unique Journals ESPless](https://www.nexusmods.com/newvegas/mods/84158) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Universal Antivenom](https://www.nexusmods.com/newvegas/mods/82881) | `1.02` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Uranium Bullet Casings](https://www.nexusmods.com/newvegas/mods/89051) | `3.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vanilla Plus Tonemapper - Sky Brightness Tweak](https://www.nexusmods.com/newvegas/mods/91500) | `1.1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vanilla Radio Remaster - Fallout 3](https://www.nexusmods.com/newvegas/mods/99355) | `1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vanilla Radio Remaster - Fallout New Vegas](https://www.nexusmods.com/newvegas/mods/99355) | `1.1` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vegas Elysium Perks](https://www.nexusmods.com/newvegas/mods/74052) | `11.69` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Vending Machine Flicker Emits Light - ESPless](https://www.nexusmods.com/newvegas/mods/84832) | `1.2` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Veronicas Hood and Dress Solution](https://www.nexusmods.com/newvegas/mods/93944) | `1.0` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [VLK Firearms Preset](https://www.nexusmods.com/newvegas/mods/77434) | `1.26` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [VLK TTW MAPMO](https://www.nexusmods.com/newvegas/mods/77434) | `1.00` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [VLK TTW Tweaks Preset](https://www.nexusmods.com/newvegas/mods/77434) | `1.25` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [WAP - ALSID Remastered](https://www.nexusmods.com/newvegas/mods/85064) | `1.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [WAP Bozar and LMG - Main file](https://www.nexusmods.com/newvegas/mods/78498) | `1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [WAP Year One and Bonus](https://www.nexusmods.com/newvegas/mods/78140) | `2.4` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Water Depth Radiation](https://www.nexusmods.com/newvegas/mods/89347) | `1.0.1` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Weapon Jamming Tweaks](https://www.nexusmods.com/newvegas/mods/82898) | `2.73` | `VLK Base` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [WWM AI Voices](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `Added` | `ESPless / ScriptRunner / INI` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |

</details>

<details>
<summary><strong>ESP / ESM Gameplay, Quest, World & Patch Plugins (294 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [(OPTIONAL) Dead Money Annoyance Reducer](https://www.nexusmods.com/newvegas/mods/61347) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DeadMoneyAnnoyanceReducer.esp |
| [(TTW) Fallout 3 Anniversary - District of Columbia - TTW Main](https://www.nexusmods.com/newvegas/mods/95276) | `v1.4.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DCAnniversary.esm |
| [-TTW 3.4- Alton IL - Huge Quest and World Mod - Alton IL TTW](https://www.nexusmods.com/newvegas/mods/75162) | `3.3.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Alton, IL.esm |
| [1.3b Exploration Districts of Columbia Landmark1.3](https://www.nexusmods.com/newvegas/mods/96223) | `1.3b` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DC13Exploration.esp |
| [3DNPC Fallout 3 Bundle for TTW All In One Plugin](https://www.nexusmods.com/newvegas/mods/83484) | `3.00` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFO3Bundle.esm |
| [3DNPC FO3 - District of Columbia Jackson patch](https://www.nexusmods.com/newvegas/mods/96778) | `1.0.0` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (3DNPCFO3_DCA_Jackson_Patch.esp) |
| [_TTW Interiors Combo v6.5](https://www.nexusmods.com/newvegas/mods/66449) | `v6.5` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWInteriorsProject_Combo.esm |
| [A Little More Lamplight](https://www.nexusmods.com/newvegas/mods/69226) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Little More Lamplight.esp |
| [A Music Addition - Revised](https://www.nexusmods.com/newvegas/mods/84554) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW Music Addition.esp |
| [Afterglow - Neon Illumination](https://www.nexusmods.com/newvegas/mods/83736) | `2.02` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): AfterglowNeonIllumination.esp |
| [Aim Down Sites - Backpack - Jump Impact Sound Effects](https://www.nexusmods.com/newvegas/mods/75334) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TacticalADSPlusFX.esp) |
| [All Explosion Sounds Overhaul - Main](https://www.nexusmods.com/newvegas/mods/66946) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Explosive Sounds Overhaul.esp) |
| [Ammo Script Fixes](https://www.nexusmods.com/newvegas/mods/63997) | `5.6.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): AmmoScriptFixes.esp |
| [Ammo Vending Machines](https://www.nexusmods.com/newvegas/mods/72896) | `2.05` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Ammo Vending Machine.esp |
| [Another Interior Mod - TTW](https://www.nexusmods.com/newvegas/mods/66611) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): AnotherInteriorMod.esm |
| [Another Millenia - TTW Unique Placements](https://www.nexusmods.com/newvegas/mods/76133) | `TTW1.9` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 16/16 NVSE + 2/2 SR + 5/5 UDF + Beretta 92FS 3D 1P mesh + live shot + cold --load (0 errors) |
| [Anya Volkova](https://www.nexusmods.com/newvegas/mods/91654) | `1.1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Anya.esp |
| [Armored Wastelands](https://www.nexusmods.com/newvegas/mods/91813) | `26.06` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp |
| [ATMOS Ambience Overhaul - Master - Hi-Fi](https://www.nexusmods.com/newvegas/mods/85939) | `1.9` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Custom acoustic space INTRuralHouseATMOSAlt + 153 spaces / 3,816 markers + ATMOS .wav loops live & cold --load (0 errors) |
| [ATMOS Ambient Sound Overhaul - TTW](https://www.nexusmods.com/newvegas/mods/84054) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ATMOS Sound Overhaul - TTW.esp |
| [ATrailOfCrumbs](https://www.nexusmods.com/newvegas/mods/66267) | `1.8` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): A Trail of Crumbs.esm |
| [Automatic Console Commands List](https://www.nexusmods.com/newvegas/mods/81141) | `1.01` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Automatic Console Commands List.esp |
| [B42 Dropmag and One in the Chamber](https://www.nexusmods.com/newvegas/mods/75461) | `1.2b` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` |  |
| [Bathroom Doors Overhaul - TTW](https://www.nexusmods.com/newvegas/mods/69486) | `1.5` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Bathroom Doors Overhaul.esm |
| [Better Sunset Sarsaparilla HQ](https://www.nexusmods.com/newvegas/mods/94990) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BetterSunsetSarsaparillaHQ.esm |
| [Beyond the Beef Tweaks - TTW](https://www.nexusmods.com/newvegas/mods/64093) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Beyond The Beef Tweaks.esp |
| [Breakdown and Craft Mininukes and Fat Man Ammo](https://www.nexusmods.com/newvegas/mods/74583) | `1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (breakingdownnuclearwarheads.esp) |
| [Canvas Backpacks -  OleksAdm's Extra TTW Patch](https://www.nexusmods.com/newvegas/mods/93620) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): QwibNewBackpacks.esp |
| [Canvas Backpacks - NV](https://www.nexusmods.com/newvegas/mods/71510) | `v2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): QwibNewBackpacks.esp |
| [Canvas Backpacks - TTW Patch](https://www.nexusmods.com/newvegas/mods/71510) | `v1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): QwibNewBackpacksTTWAddon.esp |
| Capital Content Compatibility | `1.0` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Capital Content Compatibility.esp) |
| [Capital Landscapes (TTW)](https://www.nexusmods.com/newvegas/mods/91339) | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Landscapes.esm |
| [Capital Landscapes 1.02 Update](https://www.nexusmods.com/newvegas/mods/91339) | `1.02` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Landscapes.esm |
| [Capital Wasteland Landscape](https://www.nexusmods.com/newvegas/mods/91506) | `1.12` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Wasteland Landscape.esp |
| [Capital Wasteland Settlements Redesign TTW (CWSR)](https://www.nexusmods.com/newvegas/mods/88394) | `1.5.1` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Wasteland Settlements Redesign.esm |
| [Cartographer](https://www.nexusmods.com/newvegas/mods/88451) | `1.2.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Cartographer.esp |
| [CIBS - Customizable Integrated Backpack System](https://www.nexusmods.com/newvegas/mods/75218) | `4.1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): CIBS-Customizable-Integrated-Backpack-System.esm |
| [Classical Radio Redux](https://www.nexusmods.com/newvegas/mods/82490) | `2.55` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Classical Radio in Pip-Boy Radio + live Offenbach & cold --load Brahms playback with active waveforms (0 errors) |
| [Climate Control - 3D Rain](https://www.nexusmods.com/newvegas/mods/79661) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (CC - 3D Rain.esp) |
| [Climate Control - Rain](https://www.nexusmods.com/newvegas/mods/79661) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (CC - Rain.esp) |
| [Cloud Shadows](https://www.nexusmods.com/newvegas/mods/79147) | `1.0.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Cloud Shadows.esp) |
| [CONELRAD 640-1240  -  Civil Defense Radio](https://www.nexusmods.com/newvegas/mods/35061) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 175 scripts (0 errors) + Pip-Boy RadioCRAD tuned + live DJ OGG & MP3 playback + oscilloscope waveform live & post-cold-load |
| [Courier Head Bandage](https://www.nexusmods.com/newvegas/mods/80476) | `v1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): QwibHeadBandage.esp |
| [D.C NPCs - Fallout 3 Anniversary Patch (TTW)](https://www.nexusmods.com/newvegas/mods/25834) | `2.0.4.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): D.C NPCs - Fallout 3 Anniversary Patch.esm |
| [D.C NPCs TTW](https://www.nexusmods.com/newvegas/mods/25834) | `2.0.4.4` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): D.C NPCs.esm |
| [DC Anniversary Opt - FO3 interior opt project](https://www.nexusmods.com/newvegas/mods/96547) | `0.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): District of Columbia Optimization.esm |
| [DC Anniversary TTW Expansion](https://www.nexusmods.com/newvegas/mods/96555) | `2.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DC Anniversary TTW Expansion.esm |
| [DC Arsenal](https://www.nexusmods.com/newvegas/mods/73152) | `15.03` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DC Arsenal 2.esp |
| [Dead Money - Respawning Ghost People](https://www.nexusmods.com/newvegas/mods/45942) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Ghost People back to Dead Money.esp |
| [Death Throes - Modified Ragdolls.esm TTW version](https://www.nexusmods.com/newvegas/mods/81591) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Death Throes - Modified Ragdolls.esm Turret Crash Fix](https://www.nexusmods.com/newvegas/mods/81591) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Reactive Ragdolls INI loader + physics consumer verified on live kill & ragdoll collapse + cold --load (Landings #93/#99, 0 errors) |
| [Decent LOD Kit](https://www.nexusmods.com/newvegas/mods/88979) | `1.12` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Decent LOD Kit.esp) |
| [Decent LOD Kit - A Little More Lamplight Patch](https://www.nexusmods.com/newvegas/mods/88979) | `1.02` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Decent LOD Kit -- LML Patch.esp) |
| [Desert Natural Weathers (DNW) - TTW](https://www.nexusmods.com/newvegas/mods/75437) | `7.9.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` |  |
| [DLC Companions - All-In-One](https://www.nexusmods.com/newvegas/mods/74426) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 1,548 scripts + Dean Domino custom recruitment dialogue, Unclean Living perk & follower package live & cold --load (0 errors) |
| [DLC Enemies De-Leveled](https://www.nexusmods.com/newvegas/mods/77883) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (DLCdeleveled.esp) |
| [DM's Jacobstown](https://www.nexusmods.com/newvegas/mods/92068) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DM's JacobsTown.esm |
| [Dry Wells - Legion Expansion](https://www.nexusmods.com/newvegas/mods/88180) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 1,566 scripts (25/25 NVSE) + Dry Wells custom interiors/NPCs + Blood Oath quest + cold --load (0 errors) |
| Dry Wells unsupported empty field repair | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DryWellsReloaded.esm |
| [Economy Overhaul](https://www.nexusmods.com/newvegas/mods/62899) | `3.0.7` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Economy Overhaul.esp |
| [ED-E 3D Sound](https://www.nexusmods.com/newvegas/mods/37278) | `—` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (ED-E 3D Sound.esp) |
| [ED-E Combat Bugfix](https://www.nexusmods.com/newvegas/mods/83242) | `1.25` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (AC_ED-E_BUGFIX_TTW.esp) |
| [Empty Clicks - Improved Dry Fire Sounds](https://www.nexusmods.com/newvegas/mods/68941) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): hz_Empty Clicks.esp |
| [Enclave Radio Extended](https://www.nexusmods.com/newvegas/mods/99352) | `1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Enclave Radio.esp |
| [Energy Visuals Plus 2.0 - TTW](https://www.nexusmods.com/newvegas/mods/80000) | `2.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW - Energy Visuals Plus.esp |
| [Energy Visuals Plus 2.0 - TTW - Patch](https://www.nexusmods.com/newvegas/mods/88854) | `2.5` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW - Energy Visuals Plus.esp |
| [Enhanced Blood and Gore](https://www.nexusmods.com/newvegas/mods/88111) | `4.0.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Enhanced Blood and Gore.esp) |
| [Essential Capital Enhancements Merged](https://www.nexusmods.com/newvegas/mods/89636) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Essential Capital Enhancements Merged.esm |
| [Essential DLC Enhancements Merged](https://www.nexusmods.com/newvegas/mods/73803) | `1.5.4` | `VLK Updated` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 214 scripts (4/4 NVSE) + Gecko-Backed Armor 1P custom sleeve texture + DT/resists + cold --load verified live (0 errors) |
| [Essential DLC Enhancements Merged - TTW Patch](https://www.nexusmods.com/newvegas/mods/77674) | `40` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DLC Enhancements TTW Patch.esp |
| [Essential Vanilla Enhancements Merged](https://www.nexusmods.com/newvegas/mods/78877) | `1.5.2` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Vanilla Enhancements.esm |
| [Essential Vanilla Enhancements Merged - TTW Patch](https://www.nexusmods.com/newvegas/mods/77674) | `41.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Vanilla Enhancements TTW Patch.esp) |
| [Even More Accurate Geiger Clicking - (Without Rad Meter)](https://www.nexusmods.com/newvegas/mods/74901) | `0.92c` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Even More Accurate Geiger Clicking.esp |
| [Expanded Mojave - Mojave Outpost](https://www.nexusmods.com/newvegas/mods/82713) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 501 new REFRs (military tents, lockers, lanterns, campfire, traveler) live & post-F5 cold --load (0 errors) |
| [Extended Roombounds (ExRB)](https://www.nexusmods.com/newvegas/mods/71501) | `2.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ExRB-TTW.esp |
| [Factions Reloaded - Legion](https://www.nexusmods.com/newvegas/mods/51983) | `2.9` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Custom Legion Deserter Camp (+20 XP) & 6+ armed Legion Deserters verified live & post-F5 cold --load (0 errors) |
| [Fade To Black Visual Death Effect](https://www.nexusmods.com/newvegas/mods/51672) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (FadeToBlack.esp) |
| [Fallout 3 Interior Optimization Project](https://www.nexusmods.com/newvegas/mods/85909) | `1.90` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): FO3_Optimization.esm |
| [Fallout Food Package Retexture Compilation - Dirty](https://www.nexusmods.com/newvegas/mods/59232) | `3.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (majormodder's Junk Food to Barbeque Crisps.esp) |
| [Fallout NV Cheat Terminal Redux](https://www.nexusmods.com/newvegas/mods/49152) | `2.1.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 3,277 scripts (0 errors) + interactive Cheat Terminal UI + live SPECIAL=10 / HP 300 mutation + cold --load restore |
| [Fallout Street Lights for TTW](https://www.nexusmods.com/newvegas/mods/74283) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): StreetLights.esm |
| [Fast V.A.T.S. and Kill Camera](https://www.nexusmods.com/newvegas/mods/73504) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Fast V.A.T.S. and Kill Camera.esp) |
| [Fiends Friendly to Khans](https://www.nexusmods.com/newvegas/mods/72381) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Fiends Friendly to Khans.esp) |
| [Fixed FaceGen Tints - TTW](https://www.nexusmods.com/newvegas/mods/71577) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTW FaceGen Fix.esp) |
| [FNV 3DNPC Bundle Updated All In One Plugin](https://www.nexusmods.com/newvegas/mods/84274) | `4.011` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFNVBundle.esm |
| [FNV 3DNPC Bundle Updated TTW All In One Plugin](https://www.nexusmods.com/newvegas/mods/84274) | `4.011` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): 3DNPCFNVBundle.esm |
| [Follower Amata Dialogue Extended](https://www.nexusmods.com/newvegas/mods/93318) | `1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): FollowerAmataIdleChat.esp |
| [Follower Amata Remake](https://www.nexusmods.com/newvegas/mods/75288) | `2.3.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): FollowerAmata.esm, FollowerAmataScriptedEncounters.esm |
| [Freeside - Nightlife Expansion](https://www.nexusmods.com/newvegas/mods/90914) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Custom FreesideDunes01 casino floor with Dunes Pit Boss walked cleanly live & post-F5 cold --load (0 errors) |
| [Friend of the Night and Atomic Perk Removal](https://www.nexusmods.com/newvegas/mods/77434) | `1.01` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Friend of the Night and Atomic Perk Removal.esp) |
| [Friends With Benefits Perk Pack](https://www.nexusmods.com/newvegas/mods/74682) | `2.10` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Friends With Benefits Perk Pack.esp |
| [Functional Post Game Ending (FPGE)](https://www.nexusmods.com/newvegas/mods/66726) | `8.8.1` | `VLK Updated` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` |  |
| [Galaxy News Radio Extended](https://www.nexusmods.com/newvegas/mods/99354) | `1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Galaxy News Radio.esp |
| [Galaxy News Radio Extended - Update 1.2](https://www.nexusmods.com/newvegas/mods/99354) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Galaxy News Radio.esp |
| [Girdershade Reborn TTW](https://www.nexusmods.com/newvegas/mods/86600) | `1.06` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Girdershade Reborn TTW.esm |
| [Glow When Irradiated](https://www.nexusmods.com/newvegas/mods/90401) | `1.0b` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Glow when Irradiated.esp |
| [Goodies](https://www.nexusmods.com/newvegas/mods/91028) | `2.3.5a` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Goodies - FPGE Patch.esp, Goodies.esp |
| [Goodies - TTW](https://www.nexusmods.com/newvegas/mods/91038) | `2.4.1.3` | `VLK Updated` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Goodies - TTW.esp) |
| [Gore To Items](https://www.nexusmods.com/newvegas/mods/91540) | `1.02` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): GoreToItems.esp |
| [Harder New Vegas Strip Access](https://www.nexusmods.com/newvegas/mods/71643) | `2.1.2` | `VLK Updated` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 29/29 NVSE + INI globals (4000/8000) + Strip Gate Securitron dialogue live & post-F5 cold --load (0 errors) |
| [Harkness Companion](https://www.nexusmods.com/newvegas/mods/86286) | `1.2.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HarknessCompanion.esp |
| [Headshot Splatter](https://www.nexusmods.com/newvegas/mods/86038) | `1.8a` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (HeadShotSplatter.esp) |
| [Heartache by the Number Fix](https://www.nexusmods.com/newvegas/mods/58530) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Heartache By the Number Fix.esp) |
| [Hidden Valley Overhauled](https://www.nexusmods.com/newvegas/mods/70859) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HiddenValleyOverhauled.esm |
| [Home Is Where The Heart Aches](https://www.nexusmods.com/newvegas/mods/95320) | `1.14` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Home is Where the Heart Aches.esp |
| Hunted Hardcore + Capital and TTW Companion Compatibility | `2026.10.19.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Hunted.esp, Personal TTW Compatibility.esp |
| [Idle Variety - Party Banter 2.0 Patch](https://www.nexusmods.com/newvegas/mods/93710) | `3.1.1` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Party Banter 2.esm |
| [Immersion Mods Merged - FPGE Patch](https://www.nexusmods.com/newvegas/mods/77434) | `1.00` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Immersion Mods Merged - FPGE Patch.esp) |
| [Immersive Abolitionism](https://www.nexusmods.com/newvegas/mods/88693) | `1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Immersive Abolitionism.esp |
| [Immersive Hit Reactions](https://www.nexusmods.com/newvegas/mods/66646) | `2.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Immersive Hit Reactions.esp |
| [Immersive Pickup Sound - Remastered](https://www.nexusmods.com/newvegas/mods/61815) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ImmersivePickupSoundsRemastered.esp |
| [Immersive Pickup Sounds - TTW Patch](https://www.nexusmods.com/newvegas/mods/89062) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Immersive Pickup Sounds Remastered TTW.esp) |
| [Immersive Recoil](https://www.nexusmods.com/newvegas/mods/61973) | `2.4.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` |  |
| [Immersive Recoil NPC](https://www.nexusmods.com/newvegas/mods/69971) | `1.4.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): IRNPC.esp |
| [Imperium Radio - New Vegas Only](https://www.nexusmods.com/newvegas/mods/85830) | `1.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Imperium Radio tuned in Pip-Boy Radio + active oscilloscope waveform + DJ playback + cold --load (0 errors) |
| [Improved Quest Objectives (IQO)](https://www.nexusmods.com/newvegas/mods/66411) | `3.0.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (IQO4FNV [EVEM].esp, IQO4FNV [FNV].esp) |
| [Improved Sunny Smiles Companion with Normal Armor](https://www.nexusmods.com/newvegas/mods/47329) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 150 scripts + custom recruitment dialogue + live Sunny recruitment + Companion Wheel post-cold-load (0 errors) |
| [Improved Vanilla Male Body (IVMB) - Whitelegs Tribal Fix (VLK Body)](https://www.nexusmods.com/newvegas/mods/75352) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TribalFixes.esp) |
| Installed TTW | `—` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Anchorage.esm, BrokenSteel.esm, CaravanPack.esm |
| [Interior Rain](https://www.nexusmods.com/newvegas/mods/79656) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Interior Rain.esp |
| [Interior Rain - TTW Patch](https://www.nexusmods.com/newvegas/mods/79656) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Interior Rain - TTW.esp) |
| [Jacobstown Pond Fix](https://www.nexusmods.com/newvegas/mods/64103) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (JacobstownPondFix.esp) |
| [Jatimatic_v1.4](https://www.nexusmods.com/newvegas/mods/65305) | `1.4` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): JatiMatic.esp |
| [Joshua Graham's Revenge](https://www.nexusmods.com/newvegas/mods/70236) | `V1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Joshua Graham's Revenge.esp |
| [JSRS Sound Mod 2.0 - Main File](https://www.nexusmods.com/newvegas/mods/81585) | `2.21` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): JSRS.esp |
| [Karma Perks](https://www.nexusmods.com/newvegas/mods/54056) | `1.22` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | KarmaPerksQuest live karma grant + custom Drifter perk & Vault 21 icon in Pip-Boy + cold --load (0 errors) |
| [Kid Clothes](https://www.nexusmods.com/newvegas/mods/95722) | `1.1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): KidClothing.esm |
| [Legion Arena Expanded](https://www.nexusmods.com/newvegas/mods/86481) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 101 scripts + Otho custom arena dialogue -> mod-script spawned fighters dueling in pit w/ spectators live & cold --load (0 errors) |
| [Less Empty Nellis](https://www.nexusmods.com/newvegas/mods/70716) | `0.081` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Less Empty Nellis.esp |
| [Light Armor Perks Fixed](https://www.nexusmods.com/newvegas/mods/76262) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Light Armor Perks Fixed.esp) |
| [Lively 13th Floor Ultimate - ExRB FULL Patch](https://www.nexusmods.com/newvegas/mods/80023) | `exrbPatch.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Lively 13th Floor Ultimate - ExRB Full Patch.esp) |
| [Location Reputations](https://www.nexusmods.com/newvegas/mods/88824) | `2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Faction Locations.esp) |
| [LOD Additions](https://www.nexusmods.com/newvegas/mods/61206) | `1.07` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (tmzLODadditions.esp) |
| [LODIFY](https://www.nexusmods.com/newvegas/mods/84165) | `0.8` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTWLods.esp) |
| [LODIFY - Wall_SoGB Edition](https://www.nexusmods.com/newvegas/mods/84165) | `0.8.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (LODIFY_FNV.esp) |
| [Lone Wanderer's Secret Stash](https://www.nexusmods.com/newvegas/mods/80395) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Lone Wanderer's Secret Stash.esm |
| [Lore-Friendly Securitron Weapons](https://www.nexusmods.com/newvegas/mods/87865) | `1.0.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Lore-Accurate Securitron Weapons.esp) |
| [Lucky 38 Exterior Remastered](https://www.nexusmods.com/newvegas/mods/81005) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Lucky38ExtRemasterNew.esp |
| [Lucky 38 Presidential Suite Extra Upgrades](https://www.nexusmods.com/newvegas/mods/73033) | `1.26` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): L38SuiteExtraUpgrades.esp |
| [Lucy West Companion](https://www.nexusmods.com/newvegas/mods/85611) | `2.03` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): LucyWestCompanion.esp |
| [Lucy West Companion - Springvale Garage Go Home](https://www.nexusmods.com/newvegas/mods/89391) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RAP-FollowersGoHome_Lucy.esp |
| [Lumen - Skinned Meshes - TTW](https://www.nexusmods.com/newvegas/mods/92826) | `3.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): LumenSkinnedTTW.esp |
| [Megaton Illuminated TTW](https://www.nexusmods.com/newvegas/mods/90930) | `7` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Megaton Illuminated.esp |
| [Megaton Radio Revision](https://www.nexusmods.com/newvegas/mods/99351) | `1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Megaton Illuminated.esp |
| [MJ 12 - Satellite Radio](https://www.nexusmods.com/newvegas/mods/98966) | `1` | `Added` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | SATRStation tuned in Pip-Boy Radio + live MP3 playback (RMS 0.081) + oscilloscope waveform + cold --load (0 errors) |
| [Modify By Ini (MBI) Better Euclid's C-Finder - Stable](https://www.nexusmods.com/newvegas/mods/86277) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BetterArchimedesII.esp |
| [Moira Brown Companion](https://www.nexusmods.com/newvegas/mods/85989) | `1.1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MoiraCompanion.esp |
| [Mojave Music Radio Extended](https://www.nexusmods.com/newvegas/mods/98967) | `1` | `Added` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Mojave Music Radio Extended tuned in Pip-Boy with active audio waveform & 0 missing tracks live & cold --load (0 errors) |
| Mojave Scenery - DSE Navigation Compatibility | `—` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Mojave Scenery - DSE Navigation Compatibility.esp) |
| [Mojave Scenery Overhaul](https://www.nexusmods.com/newvegas/mods/89867) | `1.8` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Mojave Scenery Overhaul - TTW.esm, Mojave Scenery Overhaul.esm |
| [More Distinctive Cigarette Butts](https://www.nexusmods.com/newvegas/mods/91524) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (More Distinctive Cigarette Butts.esp) |
| [More LOD for Wasteland Flora Overhaul](https://www.nexusmods.com/newvegas/mods/84597) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (More LOD for Wasteland Flora Overhaul.esp) |
| [More Mojave Dark Side Edition](https://www.nexusmods.com/newvegas/mods/91060) | `1.07` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MoreMojave.esm |
| [More Perks Reimagined](https://www.nexusmods.com/newvegas/mods/76584) | `3.2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 125 scripts (38/38 NVSE) + custom perks/Vault Boy icon in Pip-Boy + cold --load verified live (0 errors) |
| [MoreMojave DSE - Mojave Scenery Patch](https://www.nexusmods.com/newvegas/mods/91060) | `1.01` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (MoreMojave DSE- Mojave Scenery Patch.esp) |
| [Much Needed LOD](https://www.nexusmods.com/newvegas/mods/64805) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (MuchNeededLOD.esp) |
| [Mysterious Broadcast Extended](https://www.nexusmods.com/newvegas/mods/99353) | `1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Mysterious Broadcast.esp |
| [Nova Companion](https://www.nexusmods.com/newvegas/mods/86480) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): NovaCompanion.esp |
| [Nuclear LOD - Core](https://www.nexusmods.com/newvegas/mods/88902) | `4.5.3` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Nuclear_LOD.esp) |
| [NV Collectibles - Merged](https://www.nexusmods.com/newvegas/mods/80939) | `2.2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): NVCollectiblesMerged.esp |
| [P6 - Radiation Suits](https://www.nexusmods.com/newvegas/mods/94212) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (P6 - Rad Suits.esp) |
| [Particle Shishkebabs](https://www.nexusmods.com/newvegas/mods/81758) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (ParticleShishkebabs.esp) |
| [Performance of the Titans](https://www.nexusmods.com/newvegas/mods/89069) | `3.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): PerformanceOfTheTitans.esm |
| [Perk Sorter](https://www.nexusmods.com/newvegas/mods/69084) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MigPerkSorter.esp |
| Personal Compatibility Merge 2 | `1.0` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Personal Compatibility Merge 2.esp) |
| Personal integrated mesh armor and LOD inputs | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| Personal Navigation Repair - TTW and Mojave | `2026.10.11.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Ammo Vending Machine.esp, Capital Additions Core.esp, Home is Where the Heart Aches.esp |
| Personal Override Merge | `1.0` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Personal Override Merge.esp) |
| Personal TTW CompanionOne - Unlimited Companions | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| Personal TTW Companions and UI Integration | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW Evening Content Integration | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW Navigation and Reference Repairs | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp, Glow when Irradiated.esp, Party Banter 2.esm |
| Personal TTW October 8 Content Integration | `1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| Personal TTW October 9 menu and controls | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal TTW Compatibility.esp |
| [Physically Based Textures - Everything](https://www.nexusmods.com/newvegas/mods/94227) | `1.06` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): PhysicallyBasedTexturing.esp |
| [Physically Based Vehicles](https://www.nexusmods.com/newvegas/mods/87590) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (PBVehicles.esp) |
| [Platinum Perks](https://www.nexusmods.com/newvegas/mods/78537) | `2.1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 16/16 NVSE + Big Gunner & Lone Wanderer perks with custom Vault Boy icon in Pip-Boy + cold --load (0 errors) |
| [Playing Hercules and Zeus](https://www.nexusmods.com/newvegas/mods/64922) | `2.01` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Playing Hercules and Zeus.esp |
| [Primm Reputation Restored Revised](https://www.nexusmods.com/newvegas/mods/72384) | `4.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): PrimmReputationRestored.esp |
| [Prodlimen Creature Integration Pack - Main File](https://www.nexusmods.com/newvegas/mods/71569) | `14.02` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): S6S's Prodlimen Creature Pack.esp |
| [Prodlimen Creature Integration Pack - VATS Gore Fix](https://www.nexusmods.com/newvegas/mods/81752) | `0.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (S6SProdlimenCreaturesFixes.esp) |
| [Progressive Hardcore Needs](https://www.nexusmods.com/newvegas/mods/77730) | `1.1a` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Progressive Needs.esp |
| [Project Reality Footsteps - TTW](https://www.nexusmods.com/newvegas/mods/68430) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Project Reality Footsteps.esp) |
| [Project Reality Footsteps FNV - Main](https://www.nexusmods.com/newvegas/mods/68430) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Project Reality Footsteps.esp) |
| [Radioactive Muck](https://www.nexusmods.com/newvegas/mods/77661) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RadioactiveMuck.esp |
| [Raiders of the Capital Wasteland - TTW Edition](https://www.nexusmods.com/newvegas/mods/83487) | `1.7e` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen.esm |
| [Raiders of the Capital Wastelands - TTW Edition - D.C. NPCs TTW Patch](https://www.nexusmods.com/newvegas/mods/83487) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): EvergreenDCNPCsPatch.esp |
| [Raiders of the Capital Wastelands - TTW Edition - No Flame Bursts](https://www.nexusmods.com/newvegas/mods/83487) | `1.7c` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (EvergreenNoFlames.esp) |
| [Raiders of the Capital Wastelands - TTW Edition - No Hostile Settlements](https://www.nexusmods.com/newvegas/mods/83487) | `1.7c` | `Added` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (EvergreenNoHostile.esp) |
| Raiders Regulators Compatibility | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen.esm, EvergreenDCNPCsPatch.esp |
| [Raven - A Talon Company Remnant Companion](https://www.nexusmods.com/newvegas/mods/97263) | `0.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Raven.esp |
| [Red Line North - TTW](https://www.nexusmods.com/newvegas/mods/95893) | `1.0.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RedLineNorth.esm |
| [Reilly Companion](https://www.nexusmods.com/newvegas/mods/86818) | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ReillyCompanion.esp |
| [Release 7](https://www.nexusmods.com/newvegas/mods/80781) | `1.4.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BittercupRedux.esp |
| [Reload Animation Fix](https://www.nexusmods.com/newvegas/mods/62994) | `2.2` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (hz_1 by 1 Reload Fix.esp) |
| [Remastered Quarries - 2K](https://www.nexusmods.com/newvegas/mods/76632) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SSTRemasteredQuarries.esm |
| [Rendezvous at Union](https://www.nexusmods.com/newvegas/mods/83386) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWUSMarker.esp |
| [Respawning Deathclaws](https://www.nexusmods.com/newvegas/mods/52515) | `1.00` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Respawning Deathclaws.esp) |
| [Restored Physics Sounds](https://www.nexusmods.com/newvegas/mods/90895) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Restored Physics Sounds.esm) |
| [Retrievable Throwables Reforged - Extended](https://www.nexusmods.com/newvegas/mods/99212) | `1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): B42Retrievables.esp |
| [Retrievable Throwables Reforged 2.2](https://www.nexusmods.com/newvegas/mods/66461) | `2.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): B42Retrievables.esp |
| [Return to Sierra Madre](https://www.nexusmods.com/newvegas/mods/40567) | `v3` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): return_deadmoney.esp |
| [RotCW 3DNPC Patch](https://www.nexusmods.com/newvegas/mods/95928) | `0.10` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Evergreen 3DNPC Patch.esm |
| [RRC](https://www.nexusmods.com/newvegas/mods/95834) | `7` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RRC-TTW.esm |
| [Sarah Lyons Companion](https://www.nexusmods.com/newvegas/mods/86039) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SarahLyonsCompanion.esp |
| [Save Cass](https://www.nexusmods.com/newvegas/mods/36023) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SaveCass.esp |
| [Save Cass Updated](https://www.nexusmods.com/newvegas/mods/87381) | `2.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | SaveCass.esp 11 scripts + VMS32 quest/dialogue overrides + Cass at Mojave Outpost + cold --load (0 errors) |
| [Saxxons Quest Collection 0_85](https://www.nexusmods.com/newvegas/mods/52197) | `0.85` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 7,620 records + custom SQPWildmansSafehouse with Derek Wildman & SQPIKnowItHurts live & cold --load (0 errors) |
| [Scrapyard Services - TTW](https://www.nexusmods.com/newvegas/mods/93099) | `1.0.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SSTScrapyardServiceBuildings.esm |
| [Scripted Two Wastelands Redesigned](https://www.nexusmods.com/newvegas/mods/97643) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Scripted Two Wastelands Redesigned.esm |
| [Scripture Honest Hearts](https://www.nexusmods.com/newvegas/mods/63758) | `1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): scripture.esp |
| [Securitrons On Alert](https://www.nexusmods.com/newvegas/mods/69245) | `4.5.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Securitrons On Alert.esm |
| [Semi-Transparent Door Glass - TTW BOS](https://www.nexusmods.com/newvegas/mods/89066) | `2.1a` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): STDG.esp |
| [Sierra Madre Grand Entrance](https://www.nexusmods.com/newvegas/mods/74665) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Sierra Madre.esp |
| [Sierra Madre Suite Windows](https://www.nexusmods.com/newvegas/mods/80655) | `1.1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Sierra Madre Suite Windows.esp |
| [Sierra Madre Vending Machine Codes - Glowing](https://www.nexusmods.com/newvegas/mods/84080) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (MadrePass.esp) |
| [Simple Drug Visuals - TTW](https://www.nexusmods.com/newvegas/mods/74051) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DrugVisualsTTW.esp |
| [Simple Open Strip](https://www.nexusmods.com/newvegas/mods/73127) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Walked straight South past The Tops toward Ultra-Luxe with zero Strip divider gate live & post-F5 cold --load (0 errors) |
| [Skillful Lockpickery](https://www.nexusmods.com/newvegas/mods/70206) | `1.20` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): lockpicky.esp |
| [Slightly More Interesting - Gun Runners](https://www.nexusmods.com/newvegas/mods/75562) | `V2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Lazarus - Interesting GunRunners.esp |
| [Snow Globe Display](https://www.nexusmods.com/newvegas/mods/35850) | `0.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SnowglobeDisplay.esp |
| [Snow Globe Perks](https://www.nexusmods.com/newvegas/mods/38548) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Goodspeed, Courier! & Big Dam Hero perks with custom Snowglobe icon in Pip-Boy live & post-F5 cold --load (0 errors) |
| [Special FX (SFX) - TTW](https://www.nexusmods.com/newvegas/mods/87817) | `1.8.34` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (SFX.esp) |
| Stash Organizer 3.0.10 | `3.0.10` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Stash Organizer.esp |
| [Strip Cinematic Lighting Overhaul](https://www.nexusmods.com/newvegas/mods/86501) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | StripCinematicLighting.esp night marquee & cinematic street lighting verified live & cold --load (0 errors) |
| [Super Lively New Vegas](https://www.nexusmods.com/newvegas/mods/86605) | `1.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SUPER Lively New Vegas.esm |
| [Super Lively New Vegas - Lux Aeterna Patch](https://www.nexusmods.com/newvegas/mods/86605) | `luxPatch.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded ((Patch) SUPER Lively New Vegas - Lux Aeterna Patch.esp) |
| [Super Lively Travels](https://www.nexusmods.com/newvegas/mods/87344) | `2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SUPER Lively Travels.esm |
| [Sweet 6 Shooter Perk Pack - TTW](https://www.nexusmods.com/newvegas/mods/73438) | `17.15` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): S6S Perks.esp |
| [Sydney Follower TTW 3.3.3](https://www.nexusmods.com/newvegas/mods/69523) | `1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Sydney Follower.esm |
| [Tale of Two Landscapes](https://www.nexusmods.com/newvegas/mods/92564) | `2.04` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TaleOfTwoLandscapes.esm |
| [Tale of Two Landscapes - High Priority LOD Patch](https://www.nexusmods.com/newvegas/mods/92564) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTL High Prio Patch.esp) |
| Tammer's NIF-Bashed Armor Mega-Pack v6.1 | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tammer's NIF-Bashed Armor Mega-Pack.esm |
| Tammer's NIF-Bashed Weapons Mega-Pack v6.3 | `1.0` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tammer's NIF-Bashed Weapons Mega-Pack.esm |
| [The Bible](https://www.nexusmods.com/newvegas/mods/82774) | `1.01` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): The Bible.esp |
| [The Courier Looks Like a Headshot Patient](https://www.nexusmods.com/newvegas/mods/80897) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): CourierPatientClothing.esp |
| [The Final Resting Place - A Lucky 38 Control Room Overhaul](https://www.nexusmods.com/newvegas/mods/74141) | `0.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TFRP - L38 Control Room Overhaul.esp |
| [The Game Was Rigged From The Start (Benny Dialogue Change)](https://www.nexusmods.com/newvegas/mods/76831) | `1.4` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (The Game Was Rigged From The Start.esp) |
| [The Great DC Interior Overhaul (TGDCIO)](https://www.nexusmods.com/newvegas/mods/90412) | `1.3.2` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TGDCIO.esm |
| [The Great DC Interior Overhaul (TGDCIO) - CWSR Patch](https://www.nexusmods.com/newvegas/mods/90919) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TGDCIO - CWSR Patch.esm |
| [The Great Mojave Interior Overhaul (TGMIO)](https://www.nexusmods.com/newvegas/mods/70165) | `1.10.2` | `VLK Updated` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 7,013 records + overhauled Prospector Saloon & Dino Bite Gift Shop interiors + cold --load (0 errors) |
| [The Living Desert - Travelers Patrols Consequences Increased Population and more](https://www.nexusmods.com/newvegas/mods/64623) | `2.7.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 486 scripts (25/25 NVSE) + TLDQuest + Prospector Merchant & Robobrain highway patrol + cold --load verified live (0 errors) |
| [The Mogul Mausoleum - A Lucky 38 Overhaul](https://www.nexusmods.com/newvegas/mods/66622) | `0.17` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Lucky38Overhaul.esp |
| [The Thorn Overhauled](https://www.nexusmods.com/newvegas/mods/81405) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TheThornOverhauled.esm |
| [The TTW Interiors Project Patch](https://www.nexusmods.com/newvegas/mods/95369) | `1.2` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWInteriorsProject_Combo.esm |
| [TheRegulators](https://www.nexusmods.com/newvegas/mods/66266) | `1.10` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Regulators.esm |
| [Ties that Bind - JD's Edition](https://www.nexusmods.com/newvegas/mods/89685) | `1.4.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TiesThatBind.esm |
| [To-Do List](https://www.nexusmods.com/newvegas/mods/72920) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ToDoList.esp |
| [Tops Casino Restored](https://www.nexusmods.com/newvegas/mods/73412) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Restored Tops Casino upper mezzanine lounge overlooking tables & patrons live & post-F5 cold --load (0 errors) |
| [Trooper's Patch Page - Less Empty Nellis - FPGE Patch](https://www.nexusmods.com/newvegas/mods/78465) | `--` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Less Empty Nellis - FPGE Patch.esp) |
| [Trooper's Patch Page - Lux Aeterna - The True Revival of Luxury - FPGE](https://www.nexusmods.com/newvegas/mods/78465) | `--` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Lux Aeterna - The True Revival of Luxury - An Ultra-Luxe Overhaul - FPGE Patch.esp) |
| [Trooper's Patch Page - Simple Open Strip - FPGE Patch](https://www.nexusmods.com/newvegas/mods/78465) | `--` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Simple Open Strip - FPGE Patch.esp |
| [Trooper's Patch Page - The Town of Vice  - FPGE Patch](https://www.nexusmods.com/newvegas/mods/78465) | `--` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (The Town of Vice - A Gomorrah Overhaul - FPGE Patch.esp) |
| [Trophies for Megaton Player Home (TTW)](https://www.nexusmods.com/newvegas/mods/88844) | `2.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): MegatonHouseTrophies.esp |
| [TTW (D.I.E.O.) Dialogue and Interactions Expansion](https://www.nexusmods.com/newvegas/mods/78189) | `2.5` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW Dialogue and Interactions Expansion Overhaul.esp |
| [TTW - Butch Overhaul](https://www.nexusmods.com/newvegas/mods/74058) | `1.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): DMButchOverhaul.esp |
| [TTW - Robco Lights](https://www.nexusmods.com/newvegas/mods/79641) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW - Robco Lights.esp |
| [TTW - Springvale Garage](https://www.nexusmods.com/newvegas/mods/76503) | `1.6` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): SpringvaleGarage.esm |
| TTW Captives, Grayditch, Stronger Bosses and Failed FEV Integration | `2026.10.20.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Personal DC Navigation Repair.esm, Personal TTW Compatibility.esp |
| [TTW Collectibles - Merged](https://www.nexusmods.com/newvegas/mods/75829) | `4.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWCollectiblesMerged.esp |
| [TTW Companion pack](https://www.nexusmods.com/newvegas/mods/94416) | `1.2.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWCompanionPack.esp |
| [TTW Companion Pack](https://www.nexusmods.com/newvegas/mods/98127) | `1.2.2` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWCompanionPack.esp |
| [TTW Dupont Circle Interiors](https://www.nexusmods.com/newvegas/mods/99248) | `1.1` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Dupont Circle Interiors.esp |
| [TTW Edition](https://www.nexusmods.com/newvegas/mods/98770) | `0.5` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TammersUniques.esp |
| [TTW Fallout 3 LOD](https://www.nexusmods.com/newvegas/mods/90327) | `1.7.3` | `VLK Updated` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTW Fallout 3 LOD.esp) |
| [TTW Interiors Core v4.3.3](https://www.nexusmods.com/newvegas/mods/66449) | `v4.3.3` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTWInteriors_Core.esm |
| [TTW LOD Overhaul](https://www.nexusmods.com/newvegas/mods/79139) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTW LOD Overhaul.esp) |
| [TTW New Vegas Speech Checks](https://www.nexusmods.com/newvegas/mods/68736) | `1.6.3` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW New Vegas Speech Checks.esm |
| [TTW New Vegas Speech Checks - Reputations Patch](https://www.nexusmods.com/newvegas/mods/68736) | `1.5` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTW New Vegas Speech Checks - TTW Reputations Patch.esm) |
| TTW November Update Compatibility - Rivet City and Effects | `2026.11.09` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal DC Navigation Repair.esm, Personal TTW Compatibility.esp |
| [TTW Reputations](https://www.nexusmods.com/newvegas/mods/68604) | `1.6.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW Reputations.esm |
| [TTW Ultimate Invisible Wall Remover - .ESM](https://www.nexusmods.com/newvegas/mods/77975) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (TTW Ultimate Invisible Wall Remover.esm) |
| [TTWQuickStart](https://www.nexusmods.com/newvegas/mods/65937) | `1.8` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TTW Quick Start.esp |
| [Tweaks for TTW](https://www.nexusmods.com/newvegas/mods/77934) | `1.72` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): TweaksTTW.esm |
| [Ultra-Luxe Slot Machines](https://www.nexusmods.com/newvegas/mods/41322) | `v1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Ultra-Luxe slot machines - v1.1.esp |
| [Ulysses Companion Mod](https://www.nexusmods.com/newvegas/mods/48600) | `1.31` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | 206 scripts + Ulysses post-LR recruitment dialogue, Shadow of the Bull perk & follow package live & cold --load (0 errors) |
| [Underwater FX - Updated with DLC](https://www.nexusmods.com/newvegas/mods/75514) | `1.1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): UnderwaterFX.esp |
| [Unique Think Tank Members - Colored Tanks](https://www.nexusmods.com/newvegas/mods/70891) | `1.15` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (UniqueThinkTank.esp) |
| [Universal Pyromaniac Buff](https://www.nexusmods.com/newvegas/mods/71505) | `4.1` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (PyromaniacEffectsBuff.esp) |
| [Unlimited Intense Training](https://www.nexusmods.com/newvegas/mods/54743) | `—` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Infinite Intense Training.esp) |
| [v3.4.1b Below The Depths TTW3.4](https://www.nexusmods.com/newvegas/mods/82196) | `v3.4.1b` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BelowtheDepthTTW332.esp |
| [Vanilla Placement Fixes - TTW](https://www.nexusmods.com/newvegas/mods/90593) | `1.8` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Placement Fixes.esm |
| [Vikki and Vance Improvements](https://www.nexusmods.com/newvegas/mods/71531) | `1.5` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Vikki and Vance Improvements.esm |
| [Walking Inertia](https://www.nexusmods.com/newvegas/mods/71373) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Walking_Inertia.esm |
| [Wasted LOD - Cliffs of DC](https://www.nexusmods.com/newvegas/mods/79734) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Wasted LOD rocks.esp) |
| [Wasted LOD - Cliffs of Mojave](https://www.nexusmods.com/newvegas/mods/83316) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Wasted Mojave Rock LOD.esp) |
| [Wasteland Flora Overhaul](https://www.nexusmods.com/newvegas/mods/39856) | `3.85` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Custom WFO desert trees, Joshua trees & flowering bushes rendered live & post-F5 cold --load (0 errors) |
| [Wasteland Flora Overhaul - Honest Hearts](https://www.nexusmods.com/newvegas/mods/39856) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified Live (Action-Parity)` | Custom WFO desert trees, Joshua trees & flowering bushes rendered live & post-F5 cold --load (0 errors) |
| [Wasteland Flora Overhaul - Patch](https://www.nexusmods.com/newvegas/mods/81446) | `2.0` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Vurt's WFO.esp |
| [Wasteland Flora Overhaul - TTW DC Forrested](https://www.nexusmods.com/newvegas/mods/71839) | `1.7` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Flora Overhaul.esp |
| [We Want More Quest](https://www.nexusmods.com/newvegas/mods/90576) | `1.02` | `Added` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): WWM.esm |
| [Wild Wasteland Prompt](https://www.nexusmods.com/newvegas/mods/79005) | `1.0` | `VLK Base` | `ESP / ESM Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (Wild Wasteland Prompt.esp) |
| [Window Ambient Light at Night Expanded](https://www.nexusmods.com/newvegas/mods/95957) | `2.4.5` | `VLK Updated` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): WindowsAmbientLightAtNightExpanded.esp |
| [Zion Landscape Enhanced](https://www.nexusmods.com/newvegas/mods/88337) | `1.1` | `VLK Base` | `ESP / ESM Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Zion landscape enhanced.esp |

</details>

<details>
<summary><strong>kNVSE & Animation Packs (57 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [3rd Person Animation Fixpack](https://www.nexusmods.com/newvegas/mods/85198) | `1.31` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Another Millenia Gun Add-on](https://www.nexusmods.com/newvegas/mods/77358) | `2.2` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): mil_Add-On.esp |
| [B42 Inject - TTW Food Plus](https://www.nexusmods.com/newvegas/mods/89083) | `2.5` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Inject Animation Pack - Season 2](https://www.nexusmods.com/newvegas/mods/89032) | `1.01` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [B42 Inspect for All Melee Weapons](https://www.nexusmods.com/newvegas/mods/83760) | `1.01` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Better Archimedes II](https://www.nexusmods.com/newvegas/mods/65918) | `2.05` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): BetterArchimedesII.esp |
| [Better Stand Up Animation](https://www.nexusmods.com/newvegas/mods/76443) | `2` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [CarlZee's Weapon Pack](https://www.nexusmods.com/newvegas/mods/77320) | `1.5` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): CarlZeeWeaponPack.esp |
| [Character Kit Remake (CKR) - Teeth (VLK Body)](https://www.nexusmods.com/newvegas/mods/82146) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Classic Fallout Weapons Remastered (CFWR)](https://www.nexusmods.com/newvegas/mods/73805) | `1.9.2` | `VLK Base` | `Animation + Plugin` | `Verified Live (Action-Parity)` | 9/9 NVSE + 1/1 SR + 14mm Pistol 3D 1P mesh + live shot (6/42->5/42) + cold --load (0 errors) |
| [Consistent Spread](https://www.nexusmods.com/newvegas/mods/77974) | `1.3` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Diagonal Movement](https://www.nexusmods.com/newvegas/mods/64333) | `0.6b` | `VLK Base` | `Animation + Plugin` | `Verified Live (Action-Parity)` |  |
| [ED-E Sneak Animations](https://www.nexusmods.com/newvegas/mods/94901) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Elijah's Prototype Holorifle](https://www.nexusmods.com/newvegas/mods/45126) | `1.3` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): PrototypeHolorifle.esp |
| [Enhanced Animations - 3rd Person Movement - TOTNW Patch](https://www.nexusmods.com/newvegas/mods/95967) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced Locomotion](https://www.nexusmods.com/newvegas/mods/88446) | `1.22` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Enhanced Movement](https://www.nexusmods.com/newvegas/mods/85459) | `1.43` | `VLK Base` | `Animation + Plugin` | `Verified Live (Action-Parity)` |  |
| [FNV Anim Set - Jatimatic](https://www.nexusmods.com/newvegas/mods/94610) | `1.0` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Assorted Items 1](https://www.nexusmods.com/newvegas/mods/84439) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Liquid Courage](https://www.nexusmods.com/newvegas/mods/85641) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Meat Anims](https://www.nexusmods.com/newvegas/mods/83906) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Stimpaks](https://www.nexusmods.com/newvegas/mods/91200) | `1.01` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Sunset Sarsaparilla Animations](https://www.nexusmods.com/newvegas/mods/83993) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject - Water Anims](https://www.nexusmods.com/newvegas/mods/83812) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - B42 Inject Anim Pack - Season 1](https://www.nexusmods.com/newvegas/mods/80531) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Classic Fallout Weapon Animations - Part 1](https://www.nexusmods.com/newvegas/mods/77258) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Hit - Drugs - TTW](https://www.nexusmods.com/newvegas/mods/86257) | `1` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HitDrugsTTW.esp |
| [Hit - Explosives](https://www.nexusmods.com/newvegas/mods/89503) | `1.03` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): HitExplosives.esp |
| [Hopper Weapon Pack V 0.94](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Added` | `Animation + Plugin` | `Verified Live (Action-Parity)` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| [Idle Variety](https://www.nexusmods.com/newvegas/mods/85718) | `1.40e` | `VLK Updated` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Idle Variety.esp |
| [IMI Galil Reanimation](https://www.nexusmods.com/newvegas/mods/84846) | `1` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Immersion Mods Merged](https://www.nexusmods.com/newvegas/mods/75283) | `2.0.1` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Immersion Mods Merged.esp |
| [Improved Vanilla Male Body (IVMB) (VLK Body)](https://www.nexusmods.com/newvegas/mods/70160) | `2.3` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Luxe Aeterna - The True Revival of Luxury - Dark Side Edition](https://www.nexusmods.com/newvegas/mods/91786) | `1.0` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): The True Revival of Luxury - An Ultra-Luxe Overhaul.esp |
| [Martialize](https://www.nexusmods.com/newvegas/mods/77542) | `0.75` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Martialize.esp |
| [Melee VATS Animation Restoration](https://www.nexusmods.com/newvegas/mods/73480) | `1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Modern Stagger Animations](https://www.nexusmods.com/newvegas/mods/80456) | `1.2` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [New Vegas Mesh Improvement - integrated](https://www.nexusmods.com/newvegas/mods/74295) | `1.14.hf2` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Nonday - Laser Array Animation](https://www.nexusmods.com/newvegas/mods/95664) | `1.0` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Novac Apartment Revised - TTW](https://www.nexusmods.com/newvegas/mods/88966) | `1.1` | `VLK Updated` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Novac Apartment Revised.esp |
| [NS Weapons AIO TTW - Script Version](https://www.nexusmods.com/newvegas/mods/80263) | `1.2` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): NS Weapons AIO TTW - Script Version.esm |
| [NV Compatibility Skeleton - NVCS Installer](https://www.nexusmods.com/newvegas/mods/68776) | `13` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| Personal body and landscape material repairs - 2026-10-11 | `2026.10.11` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): ArmoredWastelands.esp, Personal TTW Compatibility.esp |
| Personal TTW Content Integration | `1.0` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Capital Additions Core.esp, Personal TTW Compatibility.esp |
| [Player Headtracking](https://www.nexusmods.com/newvegas/mods/66741) | `0.1b` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Player Headtracking.esp |
| [Ragdolls - TTW](https://www.nexusmods.com/newvegas/mods/59147) | `5.3.9.` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): RagdollsTTW.esm |
| [Rainier AK - Remastered](https://www.nexusmods.com/newvegas/mods/80290) | `1.1` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Rainier AK.esp |
| [Skinned Mesh Improvement - TTW RTR](https://www.nexusmods.com/newvegas/mods/82042) | `29` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Tactapack](https://www.nexusmods.com/newvegas/mods/80219) | `1.10` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): Tactapack.esp |
| [The Long 15 - NVAO Patch](https://www.nexusmods.com/newvegas/mods/94938) | `1.0` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [The Town of Vice (TTOV) - A Gomorrah Overhaul - Updated](https://www.nexusmods.com/newvegas/mods/91794) | `1.0` | `VLK Base` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): The Town of Vice - A Gomorrah Overhaul.esp |
| [There's No Such Thing As Bad Publicity TTW](https://www.nexusmods.com/newvegas/mods/92314) | `2.0a` | `Added` | `Animation + Plugin` | `Verified in Live 255-Plugin TTW` | Active plugin(s): There's No Such Thing As Bad Publicity.esp |
| [Type4 (T4) - Body and Armors (VLK Body)](https://www.nexusmods.com/newvegas/mods/66903) | `2.e` | `VLK Base` | `Animation + Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (T4-plugin.esp) |
| [Type4 (T4) - Body and Armors - FO3 (VLK Body)](https://www.nexusmods.com/newvegas/mods/24677) | `1.c` | `VLK Base` | `Animation + Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (T4-plugin.esp) |
| [Type4 (T4) - More Modest (VLK Body)](https://www.nexusmods.com/newvegas/mods/69642) | `2.7c` | `VLK Base` | `Animation + Plugin` | `Installed (Plugin Merged/Inactive)` | Assets active; plugin(s) merged or superseded (T4-modest.esp) |
| [Type4 NVR2 textures - STWR](https://www.nexusmods.com/newvegas/mods/68424) | `2.d` | `Added` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |
| [Windows To The Soul (VLK Body)](https://www.nexusmods.com/newvegas/mods/79906) | `2.1` | `VLK Base` | `kNVSE / Animation` | `Verified in Live 255-Plugin TTW` | Loaded and active in live 255-plugin TTW playtest & UI/gameplay regression suite |

</details>

<details>
<summary><strong>PBR & Parallax Asset Packs (17 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [Decals Plus](https://www.nexusmods.com/newvegas/mods/93683) | `1.1` | `VLK Updated` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Dinky the Deluxe Dinosaur - Definitive Dinky Retexture](https://www.nexusmods.com/newvegas/mods/80064) | `0.01` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [HiRes Asphalt Cracks](https://www.nexusmods.com/newvegas/mods/80865) | `1.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [I Finally Caved](https://www.nexusmods.com/newvegas/mods/90555) | `1.2` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [LTO - Architecture](https://www.nexusmods.com/newvegas/mods/98678) | `3` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [LTO - Terrain](https://www.nexusmods.com/newvegas/mods/98678) | `3` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [NillaPlus Crate Expectations 2K](https://www.nexusmods.com/newvegas/mods/84696) | `1.01` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [NMCs Texture Pack - Large Part 1](https://www.nexusmods.com/newvegas/mods/43135) | `1.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [NMCs Texture Pack - Large Part 2](https://www.nexusmods.com/newvegas/mods/43135) | `1.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Office Doorverhaul](https://www.nexusmods.com/newvegas/mods/93336) | `1.11` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Parallax Shaders - Objects](https://www.nexusmods.com/newvegas/mods/89445) | `1.5.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Parallax Shaders - Terrain](https://www.nexusmods.com/newvegas/mods/92708) | `1.0.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Regal Rubble](https://www.nexusmods.com/newvegas/mods/93525) | `1.11` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| RRTV_CapitalWasteland_Hideouts_TTW-v2.0 | `1.0` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Sandy Roads - 2K mixed RTR](https://www.nexusmods.com/newvegas/mods/87662) | `1.13d` | `Added` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Special FX (SFX) - NVR Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1.8.34` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |
| [Vanilla Style Pip-Boy 3000](https://www.nexusmods.com/newvegas/mods/91369) | `1.0` | `VLK Base` | `PBR / Parallax Assets` | `Native Asset / PBR-Parallax (Live TTW)` | Parallax/PBR textures & meshes rendered natively via NVForever Physical Lighting / parallax pipeline |

</details>

<details>
<summary><strong>Textures, Meshes, Audio, LOD & Config Packs (406 packages)</strong></summary>

| Mod | Version | Origin | Mod Type | Support & Verification Status | Notes |
|---|---|---|---|---|---|
| [2K Wooden Barrels Replacer - Wood and Festus](https://www.nexusmods.com/newvegas/mods/73634) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [3D Rain](https://www.nexusmods.com/newvegas/mods/79652) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [3D Trash](https://www.nexusmods.com/newvegas/mods/92592) | `1.13` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [4GB Patcher](https://www.nexusmods.com/newvegas/mods/62552) | `1.5` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [6IXES Clutter Texture Pack NV Edition](https://www.nexusmods.com/newvegas/mods/78608) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Acoraito HD Textures Pack - 2K](https://www.nexusmods.com/newvegas/mods/59194) | `—` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Agility Actually Matters](https://www.nexusmods.com/newvegas/mods/83780) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Alt's Animation - Mesmetron](https://www.nexusmods.com/newvegas/mods/85416) | `1.0` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Alternate Holographic Panel](https://www.nexusmods.com/newvegas/mods/82636) | `1.11` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Alternate Mr. House Body and Chamber Textures - Chamber](https://www.nexusmods.com/newvegas/mods/80246) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Alternate Mr. House Body and Chamber Textures - HD Body](https://www.nexusmods.com/newvegas/mods/80246) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Alternative Swaying - Less Pronounced](https://www.nexusmods.com/newvegas/mods/72687) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [AM Gun addon Unique Weapons Tracker Quest TTW](https://www.nexusmods.com/newvegas/mods/92384) | `1.0` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated and illuminated Metro Signs - Slow & Illuminated](https://www.nexusmods.com/newvegas/mods/26525) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Decorations](https://www.nexusmods.com/newvegas/mods/72413) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Fallout New Vegas Tents](https://www.nexusmods.com/newvegas/mods/72629) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Immersive Lanterns](https://www.nexusmods.com/newvegas/mods/72289) | `1.00` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Industrial Pack](https://www.nexusmods.com/newvegas/mods/72420) | `V3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Khan Assets - Recommended](https://www.nexusmods.com/newvegas/mods/72798) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Lucky 38 Sign](https://www.nexusmods.com/newvegas/mods/73507) | `V3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Main Menu Replacer for TTW](https://www.nexusmods.com/newvegas/mods/83614) | `1` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Maize Fields](https://www.nexusmods.com/newvegas/mods/72307) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Market Stall Cloth](https://www.nexusmods.com/newvegas/mods/73754) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Neon Signs - Replacer](https://www.nexusmods.com/newvegas/mods/91730) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Park Equipment Pack - Physically Based Parkware Patch](https://www.nexusmods.com/newvegas/mods/72264) | `V5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Pylon Wires - Recommended](https://www.nexusmods.com/newvegas/mods/72230) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Raider Dressings](https://www.nexusmods.com/newvegas/mods/72311) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Ranch House Panels](https://www.nexusmods.com/newvegas/mods/72453) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Urban and Suburban Architecture](https://www.nexusmods.com/newvegas/mods/72867) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Vault 21 Hotel Sign](https://www.nexusmods.com/newvegas/mods/73741) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Vault 22 Foliage](https://www.nexusmods.com/newvegas/mods/72403) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Animated Wasteland Trees - Recommended](https://www.nexusmods.com/newvegas/mods/72597) | `V3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Another Ghoul Variation Mod TTW](https://www.nexusmods.com/newvegas/mods/82237) | `1.3c` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ascended Hotel Lamp](https://www.nexusmods.com/newvegas/mods/85845) | `1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ascended Stools - 2K](https://www.nexusmods.com/newvegas/mods/86159) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ascended Tables](https://www.nexusmods.com/newvegas/mods/86848) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ascended Telephone](https://www.nexusmods.com/newvegas/mods/86518) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ascended TV Set](https://www.nexusmods.com/newvegas/mods/85921) | `1.3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Assorted Leather Armor Retexture - 2k](https://www.nexusmods.com/newvegas/mods/77745) | `0.02` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Auto-Save Manager](https://www.nexusmods.com/newvegas/mods/67248) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Automatic Archive Invalidation](https://www.nexusmods.com/newvegas/mods/89184) | `1.00` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Awesome Apples](https://www.nexusmods.com/newvegas/mods/77195) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Awnings of Vegas](https://www.nexusmods.com/newvegas/mods/85400) | `3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [aWRP resources](https://www.nexusmods.com/newvegas/mods/82558) | `2.1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bathroom Essentials HD Collection](https://www.nexusmods.com/newvegas/mods/95647) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Benches - Workbenches Retextured](https://www.nexusmods.com/newvegas/mods/76321) | `v1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Bones](https://www.nexusmods.com/newvegas/mods/88101) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Boomers HD](https://www.nexusmods.com/newvegas/mods/89722) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Casing Performance](https://www.nexusmods.com/newvegas/mods/63061) | `Experiment` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Cigarettes](https://www.nexusmods.com/newvegas/mods/69702) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Explosives Indicator - Grenade](https://www.nexusmods.com/newvegas/mods/68950) | `1.2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Better Securitrons HD - Blue - 2K](https://www.nexusmods.com/newvegas/mods/88113) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Billboards HD Remade - 4K](https://www.nexusmods.com/newvegas/mods/83464) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Binoculars - 1K](https://www.nexusmods.com/newvegas/mods/79503) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bittercup Black Rose](https://www.nexusmods.com/newvegas/mods/99257) | `1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Blood Decal Flashing Fix](https://www.nexusmods.com/newvegas/mods/87830) | `1.1` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bread And Clutter Bad Touch And Lumen Patch](https://www.nexusmods.com/newvegas/mods/99574) | `1.02` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Broc Flower HD](https://www.nexusmods.com/newvegas/mods/84088) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bullet Casings Redone](https://www.nexusmods.com/newvegas/mods/69925) | `2.0.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bullet Impact LOD Increased ESPless](https://www.nexusmods.com/newvegas/mods/78789) | `69` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Bulletin Board HD](https://www.nexusmods.com/newvegas/mods/84152) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Cables of Fallout Animated - Recommended](https://www.nexusmods.com/newvegas/mods/72270) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Canvas Backpacks - Forced Consistent Icons](https://www.nexusmods.com/newvegas/mods/85583) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Canvas Backpacks - Wasteland Weathering](https://www.nexusmods.com/newvegas/mods/87693) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Capital Wasteland Billboards HD](https://www.nexusmods.com/newvegas/mods/83414) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Capital Wasteland Settlements Redesign - Patch](https://www.nexusmods.com/newvegas/mods/95893) | `1.0.0` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Caravan HD Retexture](https://www.nexusmods.com/newvegas/mods/94024) | `1.0.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Casino Posters and Signs HD](https://www.nexusmods.com/newvegas/mods/84302) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Chairs HD Collection](https://www.nexusmods.com/newvegas/mods/93204) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Chessboard - 2K](https://www.nexusmods.com/newvegas/mods/79400) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Classic Fallout Music Restored](https://www.nexusmods.com/newvegas/mods/87107) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Classy Clutter Compilation - Cleaner Cabinets](https://www.nexusmods.com/newvegas/mods/94533) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clean Just Assorted Mods - Clean Companion Wheel Patch](https://www.nexusmods.com/newvegas/mods/82724) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clean Pip-Boy 2022](https://www.nexusmods.com/newvegas/mods/75414) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | Clean Pip-Boy 2022 glare-free screen texture verified live & post-F5 cold --load (0 errors) |
| [Clipboards Retexture](https://www.nexusmods.com/newvegas/mods/66843) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clocks HD](https://www.nexusmods.com/newvegas/mods/82904) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Brotherhood - 2K](https://www.nexusmods.com/newvegas/mods/85789) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Doctors - 2K](https://www.nexusmods.com/newvegas/mods/84497) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Gamblers - 2K](https://www.nexusmods.com/newvegas/mods/84445) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Great Khans - 2K](https://www.nexusmods.com/newvegas/mods/84476) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Kids - 2K](https://www.nexusmods.com/newvegas/mods/85394) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Kings - 2K](https://www.nexusmods.com/newvegas/mods/84429) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Powder Gangers - 2K](https://www.nexusmods.com/newvegas/mods/84483) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Prewar - 2K](https://www.nexusmods.com/newvegas/mods/84460) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Unique - 2K](https://www.nexusmods.com/newvegas/mods/85646) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Wasteland - 2K](https://www.nexusmods.com/newvegas/mods/84418) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Clothes HD - Workers - 2K](https://www.nexusmods.com/newvegas/mods/84411) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Collision Meshes FNV](https://www.nexusmods.com/newvegas/mods/59149) | `1.6.3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Combat Armor Retextures](https://www.nexusmods.com/newvegas/mods/59752) | `V1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Companions and Traders Keywords](https://www.nexusmods.com/newvegas/mods/83126) | `1.4` | `VLK Updated` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Compass Height Indicator](https://www.nexusmods.com/newvegas/mods/67068) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons (CPI) - Clean Companion Wheel - 512x512](https://www.nexusmods.com/newvegas/mods/70486) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | 512x512 HD Clean Companion Wheel textures verified over Veronica live & post-F5 cold --load (0 errors) |
| [Consistent Pip-Boy Icons (CPI) - Clean Vault Boy Paper Doll](https://www.nexusmods.com/newvegas/mods/76966) | `5.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons (CPI) - HD Missing Item Icon](https://www.nexusmods.com/newvegas/mods/73375) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons (CPI) - Mod Patches](https://www.nexusmods.com/newvegas/mods/65046) | `4.01` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` |  |
| [Consistent Pip-Boy Icons (CPI) - Vanilla Fonts Revisited](https://www.nexusmods.com/newvegas/mods/85136) | `6FONTS-5BETA` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons - My Mommie Says I'm Special](https://www.nexusmods.com/newvegas/mods/85858) | `4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-boy Icons v4 (CPI)](https://www.nexusmods.com/newvegas/mods/65046) | `4.5` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` |  |
| [Consistent Pip-Boy Icons v5 (CPI) - Apparel](https://www.nexusmods.com/newvegas/mods/83248) | `5.06` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons v5 (CPI) - DLC Items](https://www.nexusmods.com/newvegas/mods/83629) | `1.6` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons v5 (CPI) - Items](https://www.nexusmods.com/newvegas/mods/82074) | `5.06` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons v5 (CPI) - Reputation](https://www.nexusmods.com/newvegas/mods/83840) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons v5 (CPI) - Stats (And Some Perks)](https://www.nexusmods.com/newvegas/mods/86122) | `8` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Consistent Pip-Boy Icons v5 (CPI) - Weapons](https://www.nexusmods.com/newvegas/mods/82740) | `5.02` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Cooking Equipment Now With Idle Movements - Both](https://www.nexusmods.com/newvegas/mods/72967) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Cottonwood Cove Sign - 2K](https://www.nexusmods.com/newvegas/mods/82694) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Creatures HD - 2K](https://www.nexusmods.com/newvegas/mods/82849) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Creatures HD - 2K - FO3](https://www.nexusmods.com/newvegas/mods/25852) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Crunchy Carrots](https://www.nexusmods.com/newvegas/mods/77253) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Custom Meshes Patch (Local Archive) | `—` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [DCRaiderArmorDistribution(TTW)](https://www.nexusmods.com/newvegas/mods/99759) | `1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Dead Money DLC Sierra Madre Misc Texture Pack](https://www.nexusmods.com/newvegas/mods/67768) | `0.1b-hf` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Decayed Ghost People - Fixed](https://www.nexusmods.com/newvegas/mods/82941) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Loads in Live TTW (Code-Ready)` |  |
| [Decaying Ferals](https://www.nexusmods.com/newvegas/mods/83726) | `0.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Deimos Loading Screens Optimized](https://www.nexusmods.com/newvegas/mods/93948) | `2.6` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Dogs and Coyote Overhaul](https://www.nexusmods.com/newvegas/mods/89187) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Dogtooth Enclave Officer - integrated](https://www.nexusmods.com/newvegas/mods/70483) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Dramatic Main Menu Theme (Requires New Vegas Reloaded (NVR))](https://www.nexusmods.com/newvegas/mods/89859) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Out of Scope (Native Alt)` | D3D9 shader injector superseded by NVForever native Physical Lighting (RTGI/SSGI/GTAO/Froxel/Clouds); NVR*Setting* script shims keep NVR-aware mods running cleanly |
| [dree74 More Perks Upscaled and Regular-ified Art pack](https://www.nexusmods.com/newvegas/mods/79122) | `0.0.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Elegant Sun and Sunglare - Main](https://www.nexusmods.com/newvegas/mods/75086) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ending and Intro Slides HD - Full](https://www.nexusmods.com/newvegas/mods/82988) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [F4NV Auto Doc](https://www.nexusmods.com/newvegas/mods/71332) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [F4NV Stealth Suits - integrated](https://www.nexusmods.com/newvegas/mods/76673) | `V1.03` | `Added` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | Custom FO4 Stealth Suit Mk II 3D 3P & 1P mesh + suit AI voice line live & post-F5 cold --load (0 errors) |
| [Fabulous New Vegas](https://www.nexusmods.com/newvegas/mods/83470) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Faded Inventory Ycons](https://www.nexusmods.com/newvegas/mods/78674) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 101 TTW - Community Core 2.0](https://www.nexusmods.com/newvegas/mods/65404) | `2.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 HD Overhaul - Anchorage](https://www.nexusmods.com/newvegas/mods/25657) | `1.02` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 HD Overhaul - Broken Steel](https://www.nexusmods.com/newvegas/mods/25657) | `1.03` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 HD Overhaul - Mothership Zeta](https://www.nexusmods.com/newvegas/mods/25657) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 HD Overhaul - Point Lookout](https://www.nexusmods.com/newvegas/mods/25657) | `1.04` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 HD Overhaul - The Pitt](https://www.nexusmods.com/newvegas/mods/25657) | `1.02` | `VLK Base` | `LOD / World Assets` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout 3 Robots HD - 2K](https://www.nexusmods.com/newvegas/mods/25857) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout Flag Animation Overhaul](https://www.nexusmods.com/newvegas/mods/79328) | `V4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fallout Food Package Retexture Compilation - Steakbox Fix](https://www.nexusmods.com/newvegas/mods/59232) | `Gravy` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Faster Pip-Boy Light ESPless - 0.3s](https://www.nexusmods.com/newvegas/mods/93842) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | FPBL.ini Stewie GMST override (0.8->0.3s) + 0.45s Tab hold toggling Pip-Boy light ON at night + cold --load (0 errors) |
| [Faster Sleep Wait](https://www.nexusmods.com/newvegas/mods/66785) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Faster Start Menu](https://www.nexusmods.com/newvegas/mods/67811) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Fire Extinguisher HD](https://www.nexusmods.com/newvegas/mods/82960) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Flags HD - 2K](https://www.nexusmods.com/newvegas/mods/85595) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FNV Adamowicz Vault Suits](https://www.nexusmods.com/newvegas/mods/77792) | `3` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FNV LOD Supplementation](https://www.nexusmods.com/newvegas/mods/72099) | `0.11a` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FO3 Adamowicz Vault Suits](https://www.nexusmods.com/newvegas/mods/77792) | `1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FO3 Intro HD 60 FPS](https://www.nexusmods.com/newvegas/mods/25708) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [FO3 Loading Screens Remastered for TTW](https://www.nexusmods.com/newvegas/mods/67019) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Food HD](https://www.nexusmods.com/newvegas/mods/83082) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Forgotten Desk Texture Pack](https://www.nexusmods.com/newvegas/mods/75309) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Freeside Structure Rotation Animation](https://www.nexusmods.com/newvegas/mods/74208) | `V2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Gauntlets Debulked](https://www.nexusmods.com/newvegas/mods/80615) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Gnomed - HD](https://www.nexusmods.com/newvegas/mods/78218) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Goodsprings Sign - 2K](https://www.nexusmods.com/newvegas/mods/82678) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Gore Overhaul](https://www.nexusmods.com/newvegas/mods/67666) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Graffiti Redone AIO - TTW](https://www.nexusmods.com/newvegas/mods/90654) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Grass Remesh](https://www.nexusmods.com/newvegas/mods/85926) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hanging Fish Swaying Replacer](https://www.nexusmods.com/newvegas/mods/72949) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Harold Retextured (TTW) - 2K](https://www.nexusmods.com/newvegas/mods/83716) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Currencies](https://www.nexusmods.com/newvegas/mods/82434) | `1.05` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Key and Pass Cards B42 Interact](https://www.nexusmods.com/newvegas/mods/85421) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Keys Notes And Holotapes](https://www.nexusmods.com/newvegas/mods/72802) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Memorials and Monuments](https://www.nexusmods.com/newvegas/mods/83260) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Miscellaneous Utility Objects](https://www.nexusmods.com/newvegas/mods/82632) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Miscellaneous War Objects](https://www.nexusmods.com/newvegas/mods/83630) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Nuts - 1K](https://www.nexusmods.com/newvegas/mods/82916) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Ravens and Vultures](https://www.nexusmods.com/newvegas/mods/81030) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Signs Overhaul - Part 2](https://www.nexusmods.com/newvegas/mods/82770) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Signs Overhaul - Part 3](https://www.nexusmods.com/newvegas/mods/82778) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Spacecraft and Aircraft - TTW](https://www.nexusmods.com/newvegas/mods/85292) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HD Upscaled Posters - Part 2](https://www.nexusmods.com/newvegas/mods/82845) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hectrol Lockinterface Deluxe HighRes Retex](https://www.nexusmods.com/newvegas/mods/39945) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hectrol Tumbleweed Deluxe HighRes Retex](https://www.nexusmods.com/newvegas/mods/40333) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hectrol Vegas Sewer Deluxe HighRes Retex](https://www.nexusmods.com/newvegas/mods/40223) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Helmet Overlay - Goodies Patch](https://www.nexusmods.com/newvegas/mods/94739) | `1.0.1` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Helmet Overlay - Sunglasses Fix](https://www.nexusmods.com/newvegas/mods/92343) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Helmet Overlay - TTW Patch](https://www.nexusmods.com/newvegas/mods/78903) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hi-Res Historical Documents](https://www.nexusmods.com/newvegas/mods/3394) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hi-Res Typewriter](https://www.nexusmods.com/newvegas/mods/63641) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [High School Sign 2K](https://www.nexusmods.com/newvegas/mods/91286) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Higher Quality Tranquility Lane Assets](https://www.nexusmods.com/newvegas/mods/25479) | `1.00` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HiRes Weapons v3](https://www.nexusmods.com/newvegas/mods/481) | `—` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hit - B42 Interact - Weapons](https://www.nexusmods.com/newvegas/mods/91522) | `1.04` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hit - B42 Interact Animation Pack](https://www.nexusmods.com/newvegas/mods/83096) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` |  |
| [Hit - B42 Interact Skinning](https://www.nexusmods.com/newvegas/mods/83161) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hit - B42 Interact Skinning - Human Addon](https://www.nexusmods.com/newvegas/mods/83161) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hit - Crafting Animations](https://www.nexusmods.com/newvegas/mods/95249) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | Campfire RecipeMenu -> QuantityMenu QM_OKButton played Hit's custom CookHealingPowder.kf (4.63 s) on 1P rig live & post-F5 cold --load (0 errors) |
| [Holy13 Canteen](https://www.nexusmods.com/newvegas/mods/78948) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Honest Hearts Signs HD](https://www.nexusmods.com/newvegas/mods/82969) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hoover Dam Signs HD](https://www.nexusmods.com/newvegas/mods/84069) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Hospital Screen HD - 2K](https://www.nexusmods.com/newvegas/mods/89101) | `1.3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [House Displays an Error Message Upon Death](https://www.nexusmods.com/newvegas/mods/75687) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HQ Damaged Books](https://www.nexusmods.com/newvegas/mods/63924) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HQ Freeside Shop Signs](https://www.nexusmods.com/newvegas/mods/82542) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HQ Main Menu Music](https://www.nexusmods.com/newvegas/mods/81109) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HQ Pre-War Books](https://www.nexusmods.com/newvegas/mods/63924) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [HQ Underworld Art - Ruined](https://www.nexusmods.com/newvegas/mods/24683) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [I Finally Caved Patch](https://www.nexusmods.com/newvegas/mods/93525) | `1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [I Showed You My Dinky - Dinky Dino Toy Re-texture](https://www.nexusmods.com/newvegas/mods/78986) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Idle Variety - Patches](https://www.nexusmods.com/newvegas/mods/87418) | `1.17` | `VLK Updated` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Idle Variety TTW](https://www.nexusmods.com/newvegas/mods/86639) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [IFC - Bad Touch Extended Patch](https://www.nexusmods.com/newvegas/mods/90555) | `1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Pickaxe - 2K](https://www.nexusmods.com/newvegas/mods/80551) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Toolbox - 2K](https://www.nexusmods.com/newvegas/mods/82868) | `1.4` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Vanilla Male Body (IVMB) - FO3 Patch (VLK Body)](https://www.nexusmods.com/newvegas/mods/70160) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Vanilla Male Body (IVMB) - Legion Armor Fixes - Default (VLK Body)](https://www.nexusmods.com/newvegas/mods/80389) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Vanilla Male Body (IVMB) - Outfit Conversions (VLK Body)](https://www.nexusmods.com/newvegas/mods/70160) | `1.5.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Improved Vertibird Sounds](https://www.nexusmods.com/newvegas/mods/90799) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Industrial Pipes Remade - 2K](https://www.nexusmods.com/newvegas/mods/87080) | `0.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Inspiring Interiors](https://www.nexusmods.com/newvegas/mods/89694) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Interior - AIO](https://www.nexusmods.com/newvegas/mods/99405) | `1.1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Inviting Vaults](https://www.nexusmods.com/newvegas/mods/80872) | `3.0` | `VLK Updated` | `Textures / Meshes / Audio` | `Verified Live (Action-Parity)` | 224 DDS Vault textures in Vault 21 Hotel verified live & post-F5 cold --load (0 errors) |
| [Irradiant Muck](https://www.nexusmods.com/newvegas/mods/75868) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Irradiant Muck - parallax patch](https://www.nexusmods.com/newvegas/mods/98678) | `1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [JHouser's Cinder Blocks - Dark](https://www.nexusmods.com/newvegas/mods/86584) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [JHouser's Traffic Cone - 2K](https://www.nexusmods.com/newvegas/mods/87539) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Jump While Aiming](https://www.nexusmods.com/newvegas/mods/66031) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Kikue's FNV Intro Upscale - 60 FPS](https://www.nexusmods.com/newvegas/mods/88890) | `0.1.2a` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Legate Armor HD](https://www.nexusmods.com/newvegas/mods/81009) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lily Outfit HD - 2K](https://www.nexusmods.com/newvegas/mods/82046) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [LOD tweaks and additions](https://www.nexusmods.com/newvegas/mods/81981) | `1.4` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [LTO - Roads](https://www.nexusmods.com/newvegas/mods/98678) | `2` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lucy West Companion Replacer](https://www.nexusmods.com/newvegas/mods/89391) | `1.1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Ambient Lighting - LLL - Physically Based Collection 2 Patch](https://www.nexusmods.com/newvegas/mods/81060) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Ambient Lighting - Physically Based Beverages Patch](https://www.nexusmods.com/newvegas/mods/81060) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Ambient Lighting - Physically Based Chems Patch](https://www.nexusmods.com/newvegas/mods/81060) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Ambient Lighting - Physically Based Plasma Rifles Patch](https://www.nexusmods.com/newvegas/mods/81060) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Ambient Lighting - Physically Based Terminals Patch](https://www.nexusmods.com/newvegas/mods/81060) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Extended - Ascended Hotel Lamp Patch](https://www.nexusmods.com/newvegas/mods/94646) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Extended - Micro Clutter Patch](https://www.nexusmods.com/newvegas/mods/94646) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Lumen - Extended - Speed of Light Patch](https://www.nexusmods.com/newvegas/mods/94646) | `1.01` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| MAC-10 (Meshes and Collision) — Custom Package | `—` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| MAC-10 TTW Patch — Custom Package | `—` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Magazines of Unparalleled Aesthetic Quality - 1K](https://www.nexusmods.com/newvegas/mods/74304) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Main Menu Redone - TTW](https://www.nexusmods.com/newvegas/mods/76352) | `1.3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Marvellous Mirrors](https://www.nexusmods.com/newvegas/mods/85827) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Marvelous Maize](https://www.nexusmods.com/newvegas/mods/77270) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Marvelous Maize - B42 Inject](https://www.nexusmods.com/newvegas/mods/89123) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [McCarran Main Terminal Transparent Glass - NMC](https://www.nexusmods.com/newvegas/mods/69041) | `1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Medical Clinic Sign](https://www.nexusmods.com/newvegas/mods/82696) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Megaton Signs HD (TTW)](https://www.nexusmods.com/newvegas/mods/83424) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Menu Search](https://www.nexusmods.com/newvegas/mods/81743) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` |  |
| [Mesh Replacer - Cazador Nest](https://www.nexusmods.com/newvegas/mods/87976) | `1.02` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Metal Armors Metalized - Khaki Leather](https://www.nexusmods.com/newvegas/mods/57813) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [MGs Neat Clutter Retextures - MGs NCR Pack 7](https://www.nexusmods.com/newvegas/mods/42551) | `7.0` | `VLK Base` | `LOD / World Assets` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Micro Clutter - 2K](https://www.nexusmods.com/newvegas/mods/74267) | `1.4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Military Truck Replacer Animation](https://www.nexusmods.com/newvegas/mods/74103) | `V1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Minimod - High Res Clutter Battery Cigarette Pack and Carton](https://www.nexusmods.com/newvegas/mods/37709) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Minimod - High Resolution Newspapers](https://www.nexusmods.com/newvegas/mods/50812) | `1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Misc Audio Tweaks and Fixes - Assorted Voice Popping Fixes](https://www.nexusmods.com/newvegas/mods/77073) | `2.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Misc Audio Tweaks and Fixes - Elijah Missing Distortion Fix](https://www.nexusmods.com/newvegas/mods/77073) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Miscellaneous Musical Objects](https://www.nexusmods.com/newvegas/mods/80407) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Mojave Bighorners](https://www.nexusmods.com/newvegas/mods/75324) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [More LODs - NMC Satellite Dish Patch](https://www.nexusmods.com/newvegas/mods/81751) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [More LODs Additions and Fixes](https://www.nexusmods.com/newvegas/mods/81751) | `1.9` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Mr. House Painting Redone](https://www.nexusmods.com/newvegas/mods/72568) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Much Needed LOD - NMC Patch](https://www.nexusmods.com/newvegas/mods/64805) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nail Gun Re-Texture](https://www.nexusmods.com/newvegas/mods/66086) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NCR Sharecropper Farms Sign Retexture](https://www.nexusmods.com/newvegas/mods/82771) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [New Vegas Animation Overhaul (NVAO) - Melee - B42 Loot Patch](https://www.nexusmods.com/newvegas/mods/88830) | `1.0.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [New Vegas Palm Trees Enhanced](https://www.nexusmods.com/newvegas/mods/83261) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NillaPlus Rebar McEntire - 2K](https://www.nexusmods.com/newvegas/mods/85281) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NillaPlus Vault Doors 4K](https://www.nexusmods.com/newvegas/mods/86110) | `2.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NillaPlus Wood - Vanilla Upscaled 2K](https://www.nexusmods.com/newvegas/mods/85008) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NMCs Texture Pack -  Large Part 3](https://www.nexusmods.com/newvegas/mods/43135) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [No Barking TTW](https://www.nexusmods.com/newvegas/mods/76807) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [No Moaning](https://www.nexusmods.com/newvegas/mods/85179) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [No Pickpocket Hard Cap](https://www.nexusmods.com/newvegas/mods/79831) | `1` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Novac Sign Animated](https://www.nexusmods.com/newvegas/mods/86223) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Now That's a Clean Loading Wheel x1024](https://www.nexusmods.com/newvegas/mods/83936) | `v1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nuka Cola Truck Ratified](https://www.nexusmods.com/newvegas/mods/94143) | `1.03` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nuka Fridge HD - 2k](https://www.nexusmods.com/newvegas/mods/63941) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nut's Litter Redone](https://www.nexusmods.com/newvegas/mods/73824) | `1.1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Nut's Natural Grass](https://www.nexusmods.com/newvegas/mods/73774) | `1.3.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NV Gutsy Handy Animated Eyes](https://www.nexusmods.com/newvegas/mods/66641) | `3.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [NV Playing Cards HD Retexture](https://www.nexusmods.com/newvegas/mods/74394) | `1.3.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Old World Blues - Sweet Switches With Mipmaps](https://www.nexusmods.com/newvegas/mods/84335) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Operation Anchorage 2K](https://www.nexusmods.com/newvegas/mods/23923) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [OWB Hanging Objects Animation Restored](https://www.nexusmods.com/newvegas/mods/87591) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [OWB Heart in the Tank Beating Animation](https://www.nexusmods.com/newvegas/mods/88805) | `1.00` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [P6 - Classic Props](https://www.nexusmods.com/newvegas/mods/92285) | `1.73` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [P6 - Missile Launchers - TOTNW Patch](https://www.nexusmods.com/newvegas/mods/94334) | `2.4A` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [P6 - MREs](https://www.nexusmods.com/newvegas/mods/92296) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Palm Tree Idle Sway - Only Top Leaves](https://www.nexusmods.com/newvegas/mods/72306) | `v1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Paradise Falls HD](https://www.nexusmods.com/newvegas/mods/83417) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Parking Blocks - 2K](https://www.nexusmods.com/newvegas/mods/79356) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Patch It Up - NPC Textures - Ties That Bind JD 1.0](https://www.nexusmods.com/newvegas/mods/96507) | `1.0` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Pause Menu HD - 2048](https://www.nexusmods.com/newvegas/mods/63934) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Perfect Potatoes](https://www.nexusmods.com/newvegas/mods/77210) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal Glass Collision Repair - Chryslus | `2026.10.11` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal material path repairs - 2026-10-11 | `2026.10.11` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal Tammer and Hopper texture isolation | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Personal TTW Generated LOD - 2026-10-09 | `2026.10.9` | `Added` | `LOD / World Assets` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PhySFX](https://www.nexusmods.com/newvegas/mods/87832) | `0.2.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Collection - 2K](https://www.nexusmods.com/newvegas/mods/77524) | `1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Collection 2](https://www.nexusmods.com/newvegas/mods/85122) | `1.3` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Graham](https://www.nexusmods.com/newvegas/mods/88834) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Kitchenware](https://www.nexusmods.com/newvegas/mods/79541) | `1.4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based LOD](https://www.nexusmods.com/newvegas/mods/93393) | `1.9` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Mail - 2K](https://www.nexusmods.com/newvegas/mods/89869) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Parkware](https://www.nexusmods.com/newvegas/mods/79684) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Rangers](https://www.nexusmods.com/newvegas/mods/70319) | `1.6` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Terminals](https://www.nexusmods.com/newvegas/mods/84386) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Physically Based Wood Crates](https://www.nexusmods.com/newvegas/mods/76089) | `1.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PipBoyOn Node Fixes - TTW](https://www.nexusmods.com/newvegas/mods/81775) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Planet Rextexture](https://www.nexusmods.com/newvegas/mods/75212) | `1.1v` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PM HD Troopers 2K](https://www.nexusmods.com/newvegas/mods/96613) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PM's HD Ammo Boxes - 2K](https://www.nexusmods.com/newvegas/mods/64007) | `1.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PM's HD Legion Overhaul - 2K](https://www.nexusmods.com/newvegas/mods/67595) | `1.2` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PM's HD Ranger Outfits - 2K](https://www.nexusmods.com/newvegas/mods/67866) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [PM's Med-Textures](https://www.nexusmods.com/newvegas/mods/62946) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Pool Table and items - Redone](https://www.nexusmods.com/newvegas/mods/82577) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Posters HD Remade - 2K](https://www.nexusmods.com/newvegas/mods/83463) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Pre-War Money HD - 2K](https://www.nexusmods.com/newvegas/mods/86231) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Precision Collision - Clutter NV](https://www.nexusmods.com/newvegas/mods/54455) | `0.80` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Prettier Pears](https://www.nexusmods.com/newvegas/mods/77182) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Prodlimen Creature Integration Pack - Asset Pack](https://www.nexusmods.com/newvegas/mods/71569) | `14` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Quick Select - ySI Additional Icons Support](https://www.nexusmods.com/newvegas/mods/93348) | `1.2` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Quickthrow HUD Icons With Shadows](https://www.nexusmods.com/newvegas/mods/81874) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ragdolls - ED-E Fix](https://www.nexusmods.com/newvegas/mods/59147) | `5.3.9.` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Raider Corpse Dressing Fix](https://www.nexusmods.com/newvegas/mods/90019) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Random Stuff HD](https://www.nexusmods.com/newvegas/mods/83095) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Real Time Reflections - Specular Roughness](https://www.nexusmods.com/newvegas/mods/82343) | `1.3.6` | `Added` | `Config / Patch / Utility` | `Native Built-In (64-bit Bevy)` | Screen-space & planar reflections handled natively by NVForever Physical Lighting SSR/water |
| [Rectified Carts - 2K](https://www.nexusmods.com/newvegas/mods/75611) | `1.0.4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rectified Water Tower](https://www.nexusmods.com/newvegas/mods/75611) | `1.0.4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Red Rock Canyon Sign HD Retexture - Graffiti](https://www.nexusmods.com/newvegas/mods/82829) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Reforged Platinum Chip](https://www.nexusmods.com/newvegas/mods/83803) | `2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Remastered HD Mr House](https://www.nexusmods.com/newvegas/mods/66155) | `V1.4` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Revised Lucky 38 Newspapers](https://www.nexusmods.com/newvegas/mods/86219) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Revised Lucky 38 Posters](https://www.nexusmods.com/newvegas/mods/86219) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rivet City Signs HD (TTW)](https://www.nexusmods.com/newvegas/mods/83416) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| Rivet City Waterfront - TTW Merged Assets | `2026.11.09` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Robots HD - 2K](https://www.nexusmods.com/newvegas/mods/82892) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rock Remesh - DC](https://www.nexusmods.com/newvegas/mods/91528) | `1.22` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rock Remesh - LOD - 1024](https://www.nexusmods.com/newvegas/mods/85127) | `1.11` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rock Remesh - Meshes](https://www.nexusmods.com/newvegas/mods/85127) | `1.12a` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rock Remesh - Textures - 2k](https://www.nexusmods.com/newvegas/mods/85127) | `1.11` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rockbiter Animation Preset](https://www.nexusmods.com/newvegas/mods/95142) | `0.94` | `Added` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | 36/36 NVSE + custom Gauss Shotgun 1P 3D mesh + 5-projectile live blast (50->45) + cold --load (0 errors) |
| [Rubber I Barely Know Her](https://www.nexusmods.com/newvegas/mods/93641) | `1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Rubble Blockade LOD Fix](https://www.nexusmods.com/newvegas/mods/94042) | `1.0` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sandbags - 2K](https://www.nexusmods.com/newvegas/mods/75757) | `5.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sara Silver Companion](https://www.nexusmods.com/newvegas/mods/88527) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [School Art HD (TTW) - 2K](https://www.nexusmods.com/newvegas/mods/89072) | `1.6` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Screen Space Indirect Lighting - Ultra](https://www.nexusmods.com/newvegas/mods/94247) | `1.4v` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Semi-Transparent Door Glass - Escalators](https://www.nexusmods.com/newvegas/mods/63742) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Semi-Transparent Door Glass - Glass Overhaul](https://www.nexusmods.com/newvegas/mods/93361) | `1.11` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sharpening Plus](https://www.nexusmods.com/newvegas/mods/94240) | `1.1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Shell Casings Stay Longer](https://www.nexusmods.com/newvegas/mods/85362) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Shiny Gold Bars](https://www.nexusmods.com/newvegas/mods/95380) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sierra Madre Vending Machine Animation - Lumen Version](https://www.nexusmods.com/newvegas/mods/91709) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Simply Overhauled Dialogue - Ontologically Metapho](https://www.nexusmods.com/newvegas/mods/86916) | `1` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Smooth True Ironsights](https://www.nexusmods.com/newvegas/mods/69074) | `2.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Snap Off Tire Iron - Replacer](https://www.nexusmods.com/newvegas/mods/87856) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Snow Globe Retexture - All In One](https://www.nexusmods.com/newvegas/mods/68649) | `v1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - 3D Rain Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - Accurate NASA Stars Patch (Mothership Zeta)](https://www.nexusmods.com/newvegas/mods/87817) | `1.8.32` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - Better Archimedes II Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - Energy Visuals Plus 2.0 Ashpile Fix for NVR Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - Energy Visuals Plus 2.0 Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1.01` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Special FX (SFX) - Lumen Patch](https://www.nexusmods.com/newvegas/mods/87817) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Speed of Light](https://www.nexusmods.com/newvegas/mods/94734) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sports Equipment Ratified](https://www.nexusmods.com/newvegas/mods/94058) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Starlet Overhaul - Vera Keyes Improved - Elizabeth](https://www.nexusmods.com/newvegas/mods/68050) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Street Signs HD Overhaul](https://www.nexusmods.com/newvegas/mods/82760) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Strip and Freeside HD Signs](https://www.nexusmods.com/newvegas/mods/82999) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Stupendous Seats](https://www.nexusmods.com/newvegas/mods/80478) | `2.0` | `VLK Updated` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Subtle Waters 4K](https://www.nexusmods.com/newvegas/mods/95228) | `1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Suburban Furniture HD Collection](https://www.nexusmods.com/newvegas/mods/92166) | `1.03` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Sunset Sarsaparilla HD](https://www.nexusmods.com/newvegas/mods/84314) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Supplementary Weapons Pack - TTW Patch](https://www.nexusmods.com/newvegas/mods/75890) | `1.0` | `Added` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | 7/7 NVSE + 1/1 SR + custom 3D 1P Sub Machine Gun live shot (30->27) + cold --load (0 errors) |
| [TCM's LOD Overhaul](https://www.nexusmods.com/newvegas/mods/70155) | `2.2` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [The Long 15 - Idle Variety Patch](https://www.nexusmods.com/newvegas/mods/94306) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Verified Live (Action-Parity)` | The Long 15 NCR Expansion worldspace/quests + BookMenuRestored support verified live |
| [The Molerat Extravaganza](https://www.nexusmods.com/newvegas/mods/60110) | `M0L3.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [The Pitt 2K](https://www.nexusmods.com/newvegas/mods/23947) | `2.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [The Pitt Steel Ingot Retexture - Scratched](https://www.nexusmods.com/newvegas/mods/22876) | `1.05` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ties that Bind](https://www.nexusmods.com/newvegas/mods/19941) | `1.01` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Ties That Bind Revised V1.9.1](https://www.nexusmods.com/newvegas/mods/68651) | `1.9.1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [True Colorful Map Marker Icons](https://www.nexusmods.com/newvegas/mods/89451) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [TTW add-on](https://www.nexusmods.com/newvegas/mods/94666) | `2.3` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Tweaked Tundra - 2K](https://www.nexusmods.com/newvegas/mods/82875) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Tweaked Vanilla Plant Textures - 2K](https://www.nexusmods.com/newvegas/mods/82874) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Type4 (T4) - Alternate Prostitute Outfits (VLK Body)](https://www.nexusmods.com/newvegas/mods/93577) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Type4 (T4) - Alternate Prostitute Outfits - Panties (VLK Body)](https://www.nexusmods.com/newvegas/mods/93577) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Uncle Leo Companion](https://www.nexusmods.com/newvegas/mods/88522) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vanilla Cubemaps Plus](https://www.nexusmods.com/newvegas/mods/98214) | `1` | `Added` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vanilla Placement Fixes - Graffiti Redone Patch](https://www.nexusmods.com/newvegas/mods/90593) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vanilla Plus Tonemapper](https://www.nexusmods.com/newvegas/mods/91500) | `1.1.2` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Various Signs HD](https://www.nexusmods.com/newvegas/mods/84292) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vintage Globe](https://www.nexusmods.com/newvegas/mods/69393) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [VLK Credits](https://www.nexusmods.com/newvegas/mods/77434) | `1.06` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Vurt's Improved Plants](https://www.nexusmods.com/newvegas/mods/66898) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WAP Year One - No More Green Dropmag](https://www.nexusmods.com/newvegas/mods/88814) | `1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WASD Menu Controls](https://www.nexusmods.com/newvegas/mods/81717) | `1.0` | `VLK Base` | `Config / Patch / Utility` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wasted LOD - Cliffs of DC - Rock Remesh](https://www.nexusmods.com/newvegas/mods/85168) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wasted Pines](https://www.nexusmods.com/newvegas/mods/84471) | `2.5` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wasteland Beds HD Collection](https://www.nexusmods.com/newvegas/mods/94876) | `1.05` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Weapon Retexture from EVE](https://www.nexusmods.com/newvegas/mods/76606) | `0.8.6` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Weapon Textures from Heaven 2K](https://www.nexusmods.com/newvegas/mods/69837) | `1.1` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Weather Animated Tent - Version 1 Type 2](https://www.nexusmods.com/newvegas/mods/85492) | `1.1` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wheelchairs Ratified](https://www.nexusmods.com/newvegas/mods/94259) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [White Horsenettle HD](https://www.nexusmods.com/newvegas/mods/84078) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Windows Ambient Light at Night - integrated](https://www.nexusmods.com/newvegas/mods/84945) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Windows To The Soul - Livelier Eye Colors (VLK Body)](https://www.nexusmods.com/newvegas/mods/91792) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wonderful WonderGlue](https://www.nexusmods.com/newvegas/mods/82872) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Wood Wall Shelves - 2K](https://www.nexusmods.com/newvegas/mods/79401) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [World Map HD - TTW](https://www.nexusmods.com/newvegas/mods/82979) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WTH TTW Hunting and 32 Rifle](https://www.nexusmods.com/newvegas/mods/69837) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WWM - We Want More - AI Voices - TTW - Michael Voice Fix](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [WWM - We Want More - AI Voices - TTW - Terry Voice Fix](https://www.nexusmods.com/newvegas/mods/90667) | `1.0` | `Added` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |
| [Xander Root HD](https://www.nexusmods.com/newvegas/mods/84150) | `1.0` | `VLK Base` | `Textures / Meshes / Audio` | `Native VFS / Asset Support (Live TTW)` | Loose/BSA textures, meshes, audio, or LOD loaded natively via NVForever VFS/NIF/DDS renderer |

</details>

---

## 5. Active 255-Plugin Load Order

<details>
<summary>Expand all 255 active `.esm`/`.esp` plugins</summary>

```text
00  FalloutNV.esm
01  DeadMoney.esm
02  HonestHearts.esm
03  OldWorldBlues.esm
04  LonesomeRoad.esm
05  GunRunnersArsenal.esm
06  Fallout3.esm
07  Anchorage.esm
08  ThePitt.esm
09  BrokenSteel.esm
0A  PointLookout.esm
0B  Zeta.esm
0C  CaravanPack.esm
0D  ClassicPack.esm
0E  MercenaryPack.esm
0F  TribalPack.esm
10  TaleOfTwoWastelands.esm
11  YUPTTW.esm
12  Scripted Two Wastelands Redesigned.esm
13  Placement Fixes.esm
14  PerformanceOfTheTitans.esm
15  Functional Post Game Ending.esm
16  Vanilla Enhancements.esm
17  DLC Enhancements.esp
18  Functional Post Game Ending - TTW Patch.esm
19  NovaArizona.esm
1A  Mojave Scenery Overhaul.esm
1B  Vurt's WFO.esp
1C  TaleOfTwoLandscapes.esm
1D  Goodies.esp
1E  TGMIO.esm
1F  DCAnniversary.esm
20  StreetLights.esm
21  Capital Landscapes.esm
22  Capital Wasteland Settlements Redesign.esm
23  TGDCIO.esm
24  SSTRemasteredQuarries.esm
25  TTW Reputations.esm
26  Bathroom Doors Overhaul.esm
27  MoreMojave.esm
28  TLD_Travelers.esm
29  Factions Reloaded Legion.esp
2A  Essential Capital Enhancements Merged.esm
2B  FO3_Optimization.esm
2C  DC13Exploration.esp
2D  SUPER Lively New Vegas.esm
2E  Capital Wasteland Landscape.esp
2F  3DNPCFO3Bundle.esm
30  Vikki and Vance Improvements.esm
31  DC Anniversary TTW Expansion.esm
32  The True Revival of Luxury - An Ultra-Luxe Overhaul.esp
33  Freeside Nightlife Expansion 1.1.esm
34  AnotherInteriorMod.esm
35  SaxxonsQuestPack.esm
36  Simple Open Strip.esm
37  TGDCIO - CWSR Patch.esm
38  District of Columbia Optimization.esm
39  Goodies - FPGE Patch.esp
3A  mil.esp
3B  mil-TTWPlacements.esp
3C  Party Banter 2.esm
3D  DM's JacobsTown.esm
3E  3DNPCFNVBundle.esm
3F  HiddenValleyOverhauled.esm
40  Novac Apartment Revised.esp
41  Long15Reloaded.esm
42  Mojave Scenery Overhaul - TTW.esm
43  BetterSunsetSarsaparillaHQ.esm
44  Revitalized Mojave Outpost.esm
45  SUPER Lively Travels.esm
46  More Perks v3.esm
47  CIBS-Customizable-Integrated-Backpack-System.esm
48  TTW New Vegas Speech Checks.esm
49  StripCinematicLighting.esp
4A  WindowsAmbientLightAtNightExpanded.esp
4B  TweaksTTW.esm
4C  AfterglowNeonIllumination.esp
4D  RagdollsTTW.esm
4E  Ragdolls.esm
4F  SpringvaleGarage.esm
50  DLC Enhancements TTW Patch.esp
51  Harder New Vegas Strip Access.esm
52  SSTScrapyardServiceBuildings.esm
53  LegionRadio.esp
54  DryWellsReloaded.esm
55  MegatonHouseTrophies.esp
56  Dupont Circle Interiors.esp
57  Alton, IL.esm
58  Lone Wanderer's Secret Stash.esm
59  TTWInteriors_Core.esm
5A  TTWInteriorsProject_Combo.esm
5B  Helmet Overlay.esm
5C  Walking_Inertia.esm
5D  KidClothing.esm
5E  Main And Pause Menus Overhaul.esm
5F  PhysicallyBasedTexturing.esp
60  Platinum Perks.esm
61  PrimmReputationRestored.esp
62  Securitrons On Alert.esm
63  Sierra Madre.esp
64  Sierra Madre Suite Windows.esp
65  SinkDeadMoneyMachineUpgrade.esp
66  TheThornOverhauled.esm
67  The Town of Vice - A Gomorrah Overhaul.esp
68  A Trail of Crumbs.esm
69  WWM.esm
6A  D.C NPCs.esm
6B  D.C NPCs - Fallout 3 Anniversary Patch.esm
6C  Regulators.esm
6D  Evergreen.esm
6E  Evergreen 3DNPC Patch.esm
6F  ATMOS Ambient Overhaul.esp
70  TTW Dialogue and Interactions Expansion Overhaul.esp
71  Girdershade Reborn TTW.esm
72  mil_Add-On.esp
73  RedLineNorth.esm
74  NS Weapons AIO TTW - Script Version.esm
75  ZL_Armaments_Remastered.esm
76  There's No Such Thing As Bad Publicity.esp
77  TiesThatBind.esm
78  BelowtheDepthTTW332.esp
79  Anya.esp
7A  Sydney Follower.esm
7B  RRC-TTW.esm
7C  HopperWeaponPack.esm
7D  Tactapack.esp
7E  Tammer's NIF-Bashed Armor Mega-Pack.esm
7F  Tammer's NIF-Bashed Weapons Mega-Pack.esm
80  FollowerAmata.esm
81  FollowerAmataScriptedEncounters.esm
82  Ammo Vending Machine.esp
83  return_deadmoney.esp
84  Immersive Abolitionism.esp
85  S6S's Prodlimen Creature Pack.esp
86  TFRP - L38 Control Room Overhaul.esp
87  Home is Where the Heart Aches.esp
88  Capital Additions Core.esp
89  Personal DC Navigation Repair.esm
8A  AmmoScriptFixes.esp
8B  Lucky38ExtRemasterNew.esp
8C  DLC Followers All-In-One.esp
8D  Zion landscape enhanced.esp
8E  ExRB-TTW.esp
8F  NVCollectiblesMerged.esp
90  Less Empty Nellis.esp
91  Little More Lamplight.esp
92  DeadMoneyAnnoyanceReducer.esp
93  Flora Overhaul.esp
94  TTW Music Addition.esp
95  Immersion Mods Merged.esp
96  RadioactiveMuck.esp
97  CCO - Ulysses Companion.esp
98  FalloutNVCheatTerminal.esp
99  TTWCollectiblesMerged.esp
9A  Megaton Illuminated.esp
9B  LegionArenaExpanded.esp
9C  Simple Open Strip - FPGE Patch.esp
9D  SunnyCompanion.esp
9E  Classic Fallout Weapons Remastered v1.2.esp
9F  QwibNewBackpacks.esp
A0  Ghost People back to Dead Money.esp
A1  L38SuiteExtraUpgrades.esp
A2  Lazarus - Interesting GunRunners.esp
A3  The Bible.esp
A4  HitExplosives.esp
A5  SaveCass.esp
A6  Joshua Graham's Revenge.esp
A7  AC_RadioClassicalREDUX.esp
A8  MJ-12 Satellite Radio.esp
A9  Ultra-Luxe slot machines - v1.1.esp
AA  UnderwaterFX.esp
AB  ATMOS Sound Overhaul - TTW.esp
AC  Automatic Console Commands List.esp
AD  B42Descriptions.esp
AE  B42Dropmag.esp
AF  B42Inspect.esp
B0  B42Bash.esp
B1  Quickthrow.esp
B2  BetterArchimedesII.esp
B3  Beyond The Beef Tweaks.esp
B4  QwibNewBackpacksTTWAddon.esp
B5  HitMisc.esp
B6  QwibHeadBandage.esp
B7  DC Arsenal 2.esp
B8  Distributed Necklaces and Chains.esp
B9  Economy Overhaul.esp
BA  PrototypeHolorifle.esp
BB  hz_Empty Clicks.esp
BC  TTW - Energy Visuals Plus.esp
BD  Enhanced Movement.esp
BE  Friends With Benefits Perk Pack.esp
BF  Glow when Irradiated.esp
C0  GoreToItems.esp
C1  HitDrugsTTW.esp
C2  Idle Variety.esp
C3  Immersive Hit Reactions.esp
C4  ImmersivePickupSoundsRemastered.esp
C5  ImmersiveRecoil.esp
C6  IRNPC.esp
C7  Interior Rain.esp
C8  JSRS.esp
C9  JustAssortedMods.esp
CA  Karma Perks.esp
CB  LumenSkinnedTTW.esp
CC  Martialize.esp
CD  MigPerkSorter.esp
CE  Player Headtracking.esp
CF  Playing Hercules and Zeus.esp
D0  Progressive Needs.esp
D1  Rainier AK.esp
D2  TTWUSMarker.esp
D3  scripture.esp
D4  STDG.esp
D5  DrugVisualsTTW.esp
D6  lockpicky.esp
D7  SnowglobeDisplay.esp
D8  SnowGlobePerks.esp
D9  S6S Perks.esp
DA  CourierPatientClothing.esp
DB  Lucky38Overhaul.esp
DC  ToDoList.esp
DD  TTW - Robco Lights.esp
DE  Even More Accurate Geiger Clicking.esp
DF  Vanilla UI Plus.esp
E0  The Mod Configuration Menu.esp
E1  Titans of The New West.esp
E2  TTW Quick Start.esp
E3  DNWeathers.esp
E4  Galaxy News Radio.esp
E5  Enclave Radio.esp
E6  Mojave Music Radio.esp
E7  Mysterious Broadcast.esp
E8  EvergreenDCNPCsPatch.esp
E9  LucyWestCompanion.esp
EA  RAP-FollowersGoHome_Lucy.esp
EB  CarlZeeWeaponPack.esp
EC  TTWCompanionPack.esp
ED  Raven.esp
EE  B42Retrievables.esp
EF  BittercupRedux.esp
F0  HarknessCompanion.esp
F1  ReillyCompanion.esp
F2  MoiraCompanion.esp
F3  NovaCompanion.esp
F4  DMButchOverhaul.esp
F5  SarahLyonsCompanion.esp
F6  ArmoredWastelands.esp
F7  JatiMatic.esp
F8  TammersUniques.esp
F9  FollowerAmataIdleChat.esp
FA  Conelrad 640-1240.esp
FB  Stash Organizer.esp
FC  Cartographer.esp
FD  Hunted.esp
FE  Personal TTW Compatibility.esp
```

</details>
