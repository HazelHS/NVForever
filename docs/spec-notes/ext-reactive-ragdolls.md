# Reactive Ragdolls INI overrides (2026-12-08, #6767)

Clean-room INI loader (`crates/fnv-game/src/reactive_ragdolls.rs`) and physics
consumers (`crates/fnv-phys/src/ragdoll.rs`, `engine/nvforever/src/ragdoll.rs`) for
the Reactive Ragdolls mod's INI configuration.

## 1. Scope and provenance

No third-party mod DLL or script source was consulted
(`docs/design/extender-compat.md`).

- **Mod page & version:** Reactive Ragdolls v1.8 (Nexus Mods #81591,
  <https://www.nexusmods.com/newvegas/mods/81591>).
- **How read:** `[documented: Reactive Ragdolls v1.8 (Nexus Mods #81591),
  Config\Ragdolls\RagdollSettings.ini read directly as plain text; no mod DLL or
  scripts consulted]`.
- **No INI comments / no copied values:** The shipped `RagdollSettings.ini`
  contains no comments explaining any of the four keys (`fProjectileForce`,
  `bExtraDeathForce`, `fExtraDeathForceAmount`, `fLandFriction`). Zero values
  from the mod's shipped INI files are quoted or copied into NVForever or its
  tests.
- Because `RagdollSettings.ini` provides only the section/key names and no
  explanatory comments, all four behavioral formulas below are tagged
  `[hypothesis]` or `[design]`.

| File | Status in NVForever |
|---|---|
| `Data/Config/Ragdolls/RagdollSettings.ini` | Parsed when present in active `mod_files` roots for the 4 consumed `[Settings]` keys below; absent leaves vanilla physics completely unchanged (`active == false`). |
| `Data/Config/Ragdolls/RagdollReactionSettings.ini` | Not parsed / not built yet. |

## 2. Consumed keys (`[Settings]` in `RagdollSettings.ini`)

Only keys with a live engine consumer are parsed; all other keys in
`RagdollSettings.ini` are ignored.

| Key | Type | Live consumer | NVForever behaviour & provenance |
|---|---|---|---|
| `fProjectileForce` | float (default `1.0`) | `engine/nvforever/src/ragdoll.rs` (`scale_actor_push`) | Scales `ActorPush::dv` on projectile pushes (`push.projectile == true`), clamped to `>= 0.0` `[hypothesis: direct multiplier on projectile ragdoll velocity delta]`. |
| `bExtraDeathForce` | bool (default `false`) | `engine/nvforever/src/ragdoll.rs` (`scale_actor_push`) | Gates `fExtraDeathForceAmount`; when `false`, multiplier stays `1.0` `[hypothesis]`. |
| `fExtraDeathForceAmount` | float (default `0.0`) | `engine/nvforever/src/ragdoll.rs` (`scale_actor_push`) | When `bExtraDeathForce` is true, multiplies non-at-rest (`!at_rest`) `ActorPush::dv` by `(1.0 + amount).max(0.0)` and leaves settled corpses (`at_rest == true`) untouched `[hypothesis: additive 1 + amount scaling on active/killing pushes]`. |
| `fLandFriction` | optional float (default `None`) | `engine/nvforever/src/ragdoll.rs` (`start`) -> `crates/fnv-phys/src/ragdoll.rs` (`set_actor_ragdoll_friction_override`, `map_havok_land_friction`) | Overrides collider friction on actor (`!object`) ragdolls only (never object ragdolls), mapping Havok-scale `h >= 0` into Rapier's stable range `[0.0, MAX_FRICTION * 0.95]` via `h / (h + 1.0)` so `1.0 -> 0.50` `[design: NVForever Havok-to-Rapier friction mapping]`. |

## 3. Not parsed / not built

- Unconsumed `[Settings]` keys in `RagdollSettings.ini` (such as explosion force
  multipliers, buoyancy, grab strength, water physics LOD, melee/unarmed force,
  momentum/feedback/corpse-toucher/death-reaction flags) have no live engine
  consumers yet and are not parsed.
- All sections and keys in `Data/Config/Ragdolls/RagdollReactionSettings.ini`
  (hit, fire, explosion, electrocution, simple-death reaction tuning) are not parsed
  or built yet.
