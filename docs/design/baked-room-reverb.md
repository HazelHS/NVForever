# Baked room reverb from the world's collision (proposal)

**Status: stages 1 to 6 built locally** (crate `fnv-acoustics`; `fnvtool acoustics probe`,
`survey`, `outdoor` and `outdoor-survey`; in the game, the Sound tab's Baked room reverb,
`engine/nvf-play/src/baked_reverb.rs`; audio.md §14.9 to §14.14). Every interior with air
plays its rooms (by room markers, else grown); outdoors, each square the player walks in
plays its probe grid; a mod's hand-written file wins over the bake; each sound at a place
rings with the room it starts in; with Sound occlusion (#6028) on too, a sound behind a
wall is heard round through the doorways. It is all NVForever's own design [design]: the
original game plays no reverb on PC as shipped (`bEnableEnviroEffectsOnPC=0`,
docs/spec-notes/audio.md §14.6), so no part of this is a claim about it or a parity target.

## Why

As built, reverb is one environment per cell: the cell's acoustic space (ASPC, `XCAS`)
names one of DirectSound's 30 I3DL2 presets, played by NVForever's own processor
(`engine/nvf-play/src/reverb.rs`, audio.md §14.6). A whole house is one Small Room, a
corridor sounds like the hall it opens on, and outdoors is dry or Mountains everywhere.

The data cannot give room-by-room reverb. Placed acoustic-space boxes exist but are not
read, since the GECK wiki says they do not work in New Vegas, and they are sparse: 49
boxes in 39 of FalloutNV.esm's 388 interiors, none in its 14 worldspaces [observed
2026-12-05: `fnvtool world refs`, references whose base is an ASPC]. So the volumes have
to be made: **baked from the world's collision**, on the player's machine.

## Principles

- **Bake locally, never ship a pack.** The boxes and values are derived from Bethesda's
  level geometry, so the repository ships the baker and not its output (CLAUDE.md:
  no game-derived dumps). It runs the way generated LOD does (generated-lod.md §3): on
  first need, into `<home>\cache\acoustics\<key>\`, `<key>` an FNV-1a hash of the baker's
  version, its settings and the load order. A changed load order bakes again; deleting
  the cache only costs a bake. Nothing is written to the game folder.
- **Collision, not render meshes.** The physics world (`fnv-phys`, built headless as
  `fnvtool phys cell` does) is simpler than the drawn meshes, leaves out grass and
  decals, and every ray hit carries the triangle's Havok material (`RayHit::material`,
  numbered as nif.xml's `Fallout3HavokMaterial` [documented: audio.md §11.1]). Rays pass
  what a sound passes (as #6029's `occlusion::sound_filter`: no actors, loose objects,
  clutter, debris, trees, water, triggers).
- **Output is parameters, not presets.** Each volume holds what the existing processor
  already takes from a preset (Room, Room HF, Decay Time, Decay HF Ratio, Reflections and
  Reverb levels and delays, Diffusion, Density), so the runtime change is where the
  numbers come from, not how they sound.
- **The authored preset stays the fallback.** No bake, or a listener outside every
  volume, plays the cell's acoustic space as today. Hand-written files override baked
  ones, so a modder can tune a famous room or a total conversion can ship its own.

## Interiors: rooms from flooded air

1. **Air grid.** Points every 64 units through the cell's bounds. Keep those reachable
   from where a player can stand (flooded from the cell's doors and the navmesh), by the
   bounce-light solver's rule (`engine/nvf-rtgi` `grid.rs`; the code is not shared: that
   one floods the drawn triangles in the engine, this one the physics world, and the
   baker's core must sit under `crates/` for `fnvtool`). A point inside a collider (a ray
   starts in one) is dropped, and so is a point in the void about the cell (more than
   0.4 of its rays escape). Not the solver's back-face rule: the collision meshes'
   triangles do not all face the rooms (built: audio.md §14.9).
2. **Measure.** At each point, 64 rays over a Fibonacci sphere, each up to 4096 units:
   the mean and spread of hit distances, the share that escape (hit nothing), the mean
   absorption of the materials hit (a table from Havok material to absorption, low and
   high bands [design]), and the nearest hits' distances (first reflections).
3. **Regions.** Where the cell has room markers and portals (`engine/nvforever/src/rooms.rs`
   reads them for culling), each room box seeds a region. Elsewhere, grow regions over
   the grid's neighbours, and cut where the air narrows (doorways: a few points across).
   Merge regions under a minimum size into a neighbour. Each region is stored as
   axis-aligned boxes in cell space, made from its points. Built (stage 3, audio.md
   §14.11): a watershed over each point's horizontal clearance, long basins cut in
   lengths, neighbours opening wide onto each other joined again. Not built: cutting
   where the mean hit distance jumps (the lengths and joins did what it was for).
4. **Acoustics per region.** Volume `V` = its points × 64³; surface `S` and mean absorption
   `ā` from the rays' hits; mean free path `4V / S` [documented: the standard room
   acoustics relation]. Decay time by Sabine, `T60 = 0.161 V / (S ā)` in metres and
   seconds, or by Eyring where `ā` is high [documented: textbook room acoustics].
   Reflections Delay from the mean nearest-hit distance at the speed of sound; Room and
   Reverb levels from size and enclosure (1 − escape share); Decay HF Ratio from the
   high band's absorption against the low band's. Every value is clamped to the range the
   30 presets span, so nothing sounds stranger than a stock environment.
5. **Openings.** Where two regions touch, store the opening (its centre and area). The
   runtime does not need it at first; it is the portal graph that sound around corners
   (#6028's next step) needs. Built (stage 6, audio.md §14.14): the shortest way through
   at most 4 openings, a muffle by the openings and the way's extra length, the sound
   panned from the first opening.

## Exteriors: a 2D grid at head height

Outdoors has no rooms, but streets, canyons, alleys and the space under a bridge do echo.

1. **Probes.** For each exterior cell (4096 units), a 16 × 16 grid (256 apart). Each probe
   stands at the ground under it (a vertical ray against terrain and statics, as
   `fnvtool phys heights` finds ground) plus a head height of 120 units [design]. Probes
   under water or inside geometry are marked empty. Built (stage 4, audio.md §14.12):
   the topmost land the ray meets, so roofs and bridge decks are passed through; a probe
   no ray escapes from (a building's closed shell) is empty too.
2. **Measure.** 32 rays: a ring of 16 level ones, 12 aimed up at 30° and 60°, and 4 nearly
   straight up, each up to 4096 units. Kept: openness (share escaping), the ring's
   nearest and mean wall distance, how many ring directions are walled (a street walls
   two sides, a canyon more), and cover overhead. Built: only a hit within 60° of
   head-on returns sound; grazing hits (the land's slopes) count as open.
3. **Acoustics per probe.** Open desert stays dry. Walls add early reflections at their
   distance (a slap-back echo off a cliff or a building front), and enclosure raises the
   wet level. Decay stays short outside, longer under cover (a bridge, an overhang).
4. **Storage.** Four quantized bytes per probe: openness, wall distance, wall share,
   cover. 256 probes are 1 KB a cell.
5. **Runtime.** Blend the 4 probes around the listener (bilinear); an empty probe takes
   its neighbours' values. The grid is 2D: a listener on a roof reads the street's probe.
   This is accepted for a first version.

## The files

- `<home>\cache\acoustics\<key>\<cell FormID>.bin`: an interior's regions (boxes and
  parameters; openings from stage 3) or an exterior cell's probe grid. The format is
  NVForever's own, versioned (`fnv_acoustics::cache`). `<key>` hashes the baker's version,
  its settings and the whole load order (each plugin's name, size and modification time),
  so one folder holds one load order's bakes and a cell's FormID is unique within it; a
  `manifest.txt` beside the files says what was hashed.
- `Data\acoustics\<plugin>\<cell>.toml` (read only, from a mod): hand-written regions or
  probes that win over the bake for that cell, like the PBR packs under `textures\pbr\`.
  Built (stage 5, audio.md §14.13): regions of boxes, each a stock environment, parameters
  written out, or the bake's with some changed; `replace` leaves the bake out. An exterior
  square's file is `<worldspace>_<x>_<y>.toml`. Probes are not written by hand: a region
  over a stretch of a square does it.

## At runtime

- The listener's region (a point-in-box test over the cell's few boxes) or blended probe
  gives the environment. Crossing into another region fades the parameters over about
  0.5 s [design].
- Each sound also takes the region it starts in, so a shot in the next room rings with
  that room. The listener's environment is used when the sound's region is not known.
  Built (stage 5): sound effects, placed loops and lines said at a place; outdoors a
  sound takes its spot's blend when that rings, the listener's on open ground.
- One Sound tab row, off by default; whether it belongs on NVF Features is the owner's
  decision. A `baked reverb summary` line, and a smoke scenario per stage.

## Cost [hypothesis, to be measured in the first slice]

A large interior is about 60,000 air points × 64 rays, roughly 4 M rays: seconds on all
cores. All 388 interiors take a few minutes. Exteriors: about 30,000 cells × 256 probes ×
32 rays, roughly 250 M rays, a few minutes more. The runtime cost is a box test and a
parameter fade.

## Stages (one pull request each)

1. `fnvtool acoustics probe`: the air grid and the per-point measures for one cell, as
   JSON. No game change; it lets the measures be checked against the authored presets
   (caves should come out cave-like).
2. Interior regions from room markers only, with their acoustics, the cache, and the
   runtime with the fallback. This is the first stage you can hear.
3. Regions grown where a cell has no room markers, and openings.
4. The exterior probe grid and its blending.
5. Hand-written overrides from `Data\acoustics\`, and the per-sound region.
6. Sound through openings, using the stored openings (with #6028).

## Open

- The absorption per Havok material, and the mapping from measures to parameters: both
  are tuned by ear, with no reference to hold them against.
- Region splitting in irregular spaces (stairwells, caves): stage 3's rules (audio.md
  §14.11) are by design and checked on a handful of cells; whether the rooms they make
  sound right is for listening. A cave's length is set by STONE's absorption more than by
  its split.
- Whether packs may be shared between players (a player's own bake, as people share LOD
  packs) is the owner's call; the repository never hosts one.
