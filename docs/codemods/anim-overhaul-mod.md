# Motion overhaul mod (design, working title)

Status: **milestones A to F built** (A and B 2026-12-10, C to F by 2026-12-12, branch
`feat/anim-overhaul-design`; each section's "As built" says how far):
[examples/codemods/motion-overhaul](../../examples/codemods/motion-overhaul/README.md)
holds the `motion-bake` tool, the shared `motion-core` crate and the mod. The
player stands, walks, runs, sprints, sneaks and jumps by motion matching (§7.4) over
root-motion clips, behind a character simulation, retargeted at run time (§4.2); the
fallback graph (§7.5) poses a bank without root motion. This was seen and played in game
on the owner's install with a locally baked bank: smoke `codemod-motion-overhaul`,
`-inertia`, `-wall` and `-air` and their screenshots; the later milestones each have
their smoke scenarios, named where they are described.
It needs the proposed Code Mods 0.4 motion tier:
[docs/design/code-mods-0.4-animation.md](../design/code-mods-0.4-animation.md) (called
"the tier doc" below; its section numbers are written T§n).

Tags: **[observed]** and **[documented]** cite their source, **[hypothesis]** needs
checking, **[design]** is a choice this document makes.

## 1. What the mod does

Replaces how humanoid characters move and react in NVForever, for the player in third
person and for NPCs:

- **Locomotion by motion matching**: starts, stops, turns, pivots and speed changes picked
  from a database of motion clips by matching the character's pose and predicted path,
  instead of a fixed walk/run grid. Reference point: modern motion-matched locomotion
  such as Unreal Engine's Game Animation Sample. [design]
- **Physics-driven hit reactions**: a hit in the leg makes the character stumble, try to
  catch their balance and fall if they can't; hits to the arm, torso or head react
  locally; fallen characters get up. Reference point: the physics-driven characters of
  late-2000s and later action games, described here only by what a player sees. [design]
- **Clips from common skeletons**: animation authored for the Unreal Engine mannequin
  skeleton, Mixamo's skeleton or other humanoids, imported as glTF 2.0 and retargeted
  onto New Vegas skeletons through profiles. [design]

Nothing of any game is shipped or read for its code: no decompiled code, no ripped
animation. All clips come from licensed sources (§3).

## 2. Parts

| Part | What | Runs |
|---|---|---|
| `motion-bake` | Rust command-line tool: imports glTF, retargets, mirrors, extracts features, builds the motion database and clip bank | On the author's machine (and in the mod repo's CI) |
| `motion-overhaul` | Rust code mod, `api = "0.4"`, built with `fnvtool codemod build` | In the game, motion tier |
| Data package | Retarget profiles, the baked clip bank and database, `config.toml` | Shipped in the mod's package |

Rust is the language of choice for the runtime part: the per-frame work (sampling,
blending, IK, search) needs SIMD and tight loops; the script hosts are for lighter mods.
[design]

Manifest sketch:

```toml
id = "motion-overhaul"
name = "Motion Overhaul"
version = "0.1.0"
api = "0.4"
component = "mod.wasm"
authors = ["…"]
license = "MIT OR Apache-2.0"
function-prefix = "MotionOverhaul_"
permissions = ["anim.pose", "anim.movement", "physics.rig", "anim.assets",
               "events", "hooks", "game.read", "config", "debug.draw"]

[limits]
memory-mb = 256
```

## 3. Animation sources and licences

| Source | Use | Check |
|---|---|---|
| Your own motion capture or hand-keyed clips | Yes | — |
| CC0 and permissively licensed sets on the UE mannequin or Mixamo skeleton | Yes | Keep the licence notice in the package |
| Mixamo | Likely yes in a game mod | Adobe's terms on redistributing the files themselves |
| Epic's own sample content (e.g. Game Animation Sample clips) | **No** by default | Epic's content licence generally limits it to Unreal Engine projects |
| Research datasets (e.g. LAFAN1) | **No** by default | Several are non-commercial or no-derivatives |
| Any game's files | **No** | Copyright; the NVForever charter ships no game data |

Vanilla New Vegas clips are not shipped; the mod may read them from the player's own
install at run time (`anim-assets.read-game-clip`, T§6.6), e.g. to fall back on vanilla
weapon handling.

## 4. Retargeting

### 4.1 Profiles

One profile maps one source skeleton onto one target skeleton. Target skeletons are named
by their skeleton file, which `pose-control.skeleton-info` reports (T§6.2).

```toml
# profiles/ue-mannequin__characters_male.toml
source = "ue5-mannequin"          # bone names as authored in the glTF
target = 'characters\_male\skeleton.nif'
source-up = "y"                   # glTF is Y-up
source-forward = "z"
unit-scale = "auto"               # from leg length: source hip height → target hip height

[root]
source = "root"                   # ground-level root carrying root motion
target = "Bip01"                  # NV accumulation root
pelvis-source = "pelvis"
pelvis-target = "Bip01 Pelvis"
pelvis-height = "scale"           # scale, keep, or ik

[[chain]]
name = "spine"
source = ["spine_01", "spine_02", "spine_03", "spine_04", "spine_05"]
target = ["Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2"]
mode = "distribute"               # 5 bones onto 3 by accumulated rotation

[[chain]]
name = "leg_l"
source = ["thigh_l", "calf_l", "foot_l", "ball_l"]
target = ["Bip01 L Thigh", "Bip01 L Calf", "Bip01 L Foot", "Bip01 L Toe0"]
mode = "rotation"

# … arms, neck/head, clavicles, fingers …

[rest-pose]
source-pose = "t"                 # t or a; the tool aligns both skeletons' rest poses first
```

- **Target bone names.** `Bip01`, `Bip01 NonAccum`, the spine, neck, head, thigh, calf,
  foot, upper arm, forearm and hand names are from the human skeleton's ragdoll bodies
  and hierarchy [observed: ragdoll.md §1, animation.md §9.5]; `Bip01 L Toe0` and the
  clavicle names follow the usual Biped convention [hypothesis: confirm with
  `skeleton-info`].
- **Source bone names** (`root`, `pelvis`, `spine_01`…, `thigh_l`…) are the UE5
  mannequin's; a Mixamo profile uses `mixamorig:Hips`, `mixamorig:Spine`… instead
  [documented: the skeletons as exported to glTF]. A profile per source skeleton, per
  target skeleton.

### 4.2 Steps

**As built (milestone A) [design, observed in game 2026-12-10].** The retarget is
split. `motion-bake` writes motion that does not depend on any skeleton, and the
mod finishes the retarget at run time against the rest pose the engine sends in
`skeleton-info` (T§6.2). The bank holds nothing of any target skeleton, and one
bank serves every skeleton a profile names.

- **Bake.** Per bone, it stores the world rotation delta from the source rest
  pose, `D(t) = R(t) · R_rest⁻¹`, in a canonical frame: +X right, +Y forward, +Z up.
  Forward is where the source's toes point at rest. It also stores, per bone, the
  rest direction towards its aim bone, the pelvis offset (metres), the mean ground
  velocity from the planted feet, and the left heel strikes (step cycles).
- **Mod.** Each posed bone gets the world rotation `A · D(t) · A⁻¹ · S · R_rest`.
  - `A` turns the canonical frame into the target's model frame; the target's
    forward is found from its toes.
  - `S` is the smallest turn that lays the target bone's rest direction onto the
    source's (rest shape: A-pose onto T-pose). A bone without an aim inherits its
    parent's.
  - Locals are `G_parent⁻¹ · G`.
  - The pelvis offset is scaled by the ratio of the leg lengths (hip to ankle).
  - It moves the nearest bone that every mapped bone hangs from (on the New Vegas
    skeleton `Bip01 NonAccum`), not the pelvis alone: `Bip01 Spine` is the pelvis's
    sibling there [observed: the male skeleton's parents, 2026-12-10], so moving only
    the pelvis left the torso at rest height and stretched the skin between them.
  - The skeleton's root is never written: the engine places it in the world.
- **Measured on the male skeleton** (offline preview against the rest pose and in
  game):
  - 74.8 units a metre and +Y forward.
  - Planted ankles sit at the rest ankle height (7.07 units).
  - Planted feet slide back at the clip's own speed to within about 10 %, so with
    the playback rate matched to the movement speed they stay put.

The steps below are all done: 1 to 5 as above, 6 and 7 as follows. The feet (6) are
kept on the ground at run time:
- one ray under each ankle;
- the pelvis lowered when a foot must reach lower;
- two-bone IK on each leg.

That is §8 step 5, heights only.

**Foot locking** (step 6 at run time, as built 2026-12-12; core `lock`, config
`foot_lock`, Movement, on). The bake keeps the source's feet; what slides in game is the
gap between the clip's travel and the capsule's (play rate, blends, the simulation's turn).
After the ground IK, each foot of an actor walking or standing in full detail (not
crossing, sliding, falling or in the air) is watched in the world: when the clip's ankle
almost stops (under 30 units/s on the ground and up), its place is held, and the leg bends
by two-bone IK to keep it there on the ground plane (the height stays the clip's and the
ground IK's; `Rig::place_ankles`). It lets go when the clip lifts it (over 60 units/s) or
the held place lies 10 units from the clip's foot, easing in over 0.08 s and out over
0.15 s. The ankle's speeds are averaged over 0.05 s: NPCs' capsules move in the physics'
steps, and unaveraged their holds broke after 0.06 to 0.13 s. Logged once an actor after
20 holds: "20 planted feet held where they landed, S s each on average, at most N units
from where the clips had them"; in the main and crowd smokes 0.37 to 0.73 s, at most 10
[observed 2026-12-12]. [design; values by eye, our own after the common practice of
locking planted feet]

**Validation** (step 7, as built 2026-12-12; `motion-bake import`). Each clip's line
ends with two measures, for clips with root motion and not of the air (jumps, slides,
deaths and get-ups do not keep their feet still):
- **slide**: how fast the planted feet move over the ground, cm/s: each foot's lowest
  point (ankle or toe) placed in the world by the root's place and turn, over the middle
  half of each plant (a heel strike and a toe-off move the lowest point while it is still
  within 3 cm of the ground);
- **root**: on travelling loops, how far the root's mean speed is from the speed the
  planted feet give (a start, a stop or a turn changes speed over the clip).
Bone length needs no measure: the retarget turns bones and never stretches them, so the
target's lengths are kept by construction. A summary gives each measure's median and
worst. `--max-slide CM_PER_S` and `--max-root-off PERCENT` fail the bake, writing no bank,
when a clip is past them; without them it only reports. On the GASPALS bank: slide median
7.7 cm/s, worst 103 (`M_Neutral_Run_Loop_B`); root median 5.7 %, worst 28 % (the walk
loops' roots run ahead of their feet, `M_Neutral_Walk_Loop_F` 2.0 m/s against 1.62)
[observed 2026-12-12]. In game the play rate follows the feet's speed (§7.4), so the
roots' lead does not show as sliding. [design]

1. **Rest-pose alignment**: put source and target in the same reference pose (T or A),
   then express every source rotation as a change from its rest pose.
2. **Axes**: glTF is Y-up and right-handed; New Vegas is Z-up. Convert once at import.
3. **Scale**: from hip height ratio (`unit-scale = "auto"`) or a fixed factor.
4. **Chains**: copy rotation changes bone to bone, or spread them (`distribute`) where
   bone counts differ.
5. **Root motion**: move the source root's ground-plane translation and yaw onto `Bip01`,
   the bone New Vegas movement clips drive [observed: animation.md §9.2]; the pelvis
   (`Bip01 NonAccum`'s children) keeps only the local motion.
6. **Feet**: planted feet kept on the ground and in place where proportions and play
   rates differ: at run time, by ground IK and foot locking (above).
7. **Validation**: report bone-length error, foot slide (cm per step) and root-speed
   change per clip; fail the bake above a threshold.

### 4.3 Mirroring

Every locomotion clip is also baked mirrored (left↔right bones from the profile's chain
pairs, root yaw negated). Halves the capture needed for a full set of turns and side
steps. [design]

## 5. Clip bank and metadata

Each clip carries, besides its tracks:

- **Tags**: `locomotion`, `stance:stand|crouch|sneak`, `weapon:none|1hp|2hr|…`,
  `get-up:front|back`, `stumble`, `start|stop|turn|pivot`.
- **Events**: footstep L/R, foot planted (ranges), weapon attach/detach, reload stages,
  throw release. Turned into `anim-events.emit` keys at run time (T§6.7).
- **Curves**: foot-planted weight per foot, speed, "can-interrupt".
- **Sync markers**: foot contacts, used to keep blended cycles in phase.

Authoring: glTF has no standard for these, so they live in a sidecar per clip
(`clip-name.meta.toml`), edited by hand or written by `motion-bake detect` (foot contacts
from foot height and velocity). [design]

Bank format: per-clip key frames resampled to 30 Hz, rotations quantised to 3 × 16 bit
(smallest-three), translations only for the root, pelvis and bones that need them.
**As built**: four 16-bit components a rotation, kept as stored in memory once read and
decoded when sampled (core `bank.rs` `Clip::rot_at`), the load being one copy a clip
inside the start-up fuel (§8 idle breaks).
Uploaded once to `motion-kernels.upload-clip-bank` when the kernels exist, else kept in
the mod's memory. [design]

## 6. The character model

### 6.1 Trajectory

- **Prediction**: a critically damped spring from current velocity towards
  `intent.desired-velocity`, sampled at 0.33, 0.67 and 1.0 s ahead; facing likewise
  towards `intent.desired-facing`. Halflife is a tuning value per speed class.
  [documented: Holden, "Spring-It-On" and "Code vs Data Driven Displacement"]
- **Collision**: each predicted segment is swept with the character's capsule
  (`spatial-batch.sweep-batch`, one call for all actors); on a hit the remaining points
  slide along the surface. The Godot reference does the same with its physics test motion
  [documented: godot-motion-matching `MMCharacter::_move_with_collisions`].
- **History**: a ring buffer of the last second of actual root transforms, sampled at the
  same three offsets back.

### 6.2 Root motion and reconciliation

The mod claims movement with `root-motion-mode = mod-displacement` (T§6.3) and chooses
per frame how much of the clip's root motion to use, in three modes adopted from the Godot
reference's "synchronizers" [documented: godot-motion-matching `MMRootMotionSynchronizer`,
`MMClampSynchronizer`, `MMMixSynchronizer`]:

| Mode | Displacement sent | Use |
|---|---|---|
| Root motion | The clip's root motion | Starts, stops, pivots, get-ups: the animation is the truth |
| Clamped | Root motion, clamped to within a radius of the simulated trajectory | Normal locomotion: responsive but no sliding |
| Mixed | A weighted blend of the two | Tuning per stance |

Then **pose correction** for what remains: stride warping (scale leg motion to the actual
speed), orientation warping (turn the lower body towards the actual travel direction) and
distance matching (pick the stop clip's time so the feet land where the capsule stops).
The engine's `actual-displacement` (T§6.1) feeds the next frame. [design]

**As built [design]** (`examples/codemods/motion-overhaul`): the mixed mode, by speed, and
play-rate matching in place of stride warping:
- under 220 units/s the playing clip's root carries up to 80 % of the capsule's move (all of
  it the simulation's from 220 on), so a start's still first moments, a slow walk and a tight
  turn do not move the capsule ahead of the feet (play feedback of 2026-12-10);
- the playing clip runs at 0.75 to 1.35 of its rate so its root's ground speed meets the
  capsule's (`mm::warp_rate`); a non-looping clip still standing while the capsule moves (a
  start's first moments) plays at 1.35; a standing loop keeps its rate; in the air clips play
  at their own rate.

## 7. Motion matching

### 7.1 Features (per database frame, then normalised)

| Feature | Dimensions | Notes |
|---|---|---|
| Future trajectory positions (ground plane, 3 points) | 6 | Relative to the character, in its facing frame |
| Future trajectory directions (3 points) | 6 | |
| Left and right foot positions | 6 | Relative to the root |
| Left and right foot velocities | 6 | |
| Hip velocity | 3 | |
| **Total** | **27** | The common starting set [documented: Holden; the Godot reference uses the same split of trajectory and bone features] |

- **Normalisation**: each dimension by its mean and standard deviation over the database,
  then a weight per feature group. [documented: both references]
- **Schema hash**: the bake writes a hash of the feature settings into the database; the
  mod refuses a database whose hash does not match its own settings (the Godot reference's
  `schema_hash`). [documented; design]

### 7.2 Databases and choosing between them

One database per situation, picked by a table (the "chooser" idea): stance × weapon
drawn/holstered × injured. Switching database forces a search. A database holds
only clips tagged for it, mirrored ones included. [design]

**As built: styles (2026-12-11).** One database, its entries tagged by style instead of
split: the Neutral set (every clip so far) and GASP's Relaxed set (106 clips, `M_Relaxed_`:
the idle, turns on the spot, and walk, run and sprint loops, starts, stops, pivots and
turns; `clips-matching.toml`). The style comes from the clip's name (`core/src/mm.rs`
`Style::of`); each search block notes the styles it holds, so a search for one style skips
whole blocks of the other and checks entries only in a block that holds both. The caller
sets `Player.style`; a bank without the wanted style matches Neutral. The mod wants Relaxed
for a person standing (not crouched) with no weapon drawn and not in combat
(`frame.flags` `IN_COMBAT`), Neutral otherwise; the player stays Neutral unless
`relaxed_player` is set (config `relaxed`, default on, turns the style off for everyone).
When the wanted style changes, the playing clip no longer counts as the one to beat and the
next search is due at once, so the switch is inertialized like any other. GASP has Relaxed
crouch clips too, but the bank leaves them out: a crouch in the game is sneaking, which
reads as ready, so a crouch is Neutral. The fallback graph keeps Neutral: the Relaxed moves
are gait "other" and the first idle in the bank is the Neutral one. A person at ease gets
the Relaxed idle breaks (12; §8), anyone else the Neutral ones. Logged once per change:
"{actor}: moves relaxed" or "moves ready (the Neutral style)". [design; by eye]

**Gait transitions (2026-12-11).** GASP's walk-to-run, run-to-sprint and back clips, off
either foot, in both styles (24), are matched like starts and stops: when the wish changes
pace, a transition's trajectory fits better than the loop's, and the step changes pace on
the foot it should [observed: inertia smoke run, `M_Neutral_Transition_Walk_to_Run_Lfoot`
chosen as the walk speeds up]. The crouch and stand transitions (no root motion) are not
in the bank. The bank is now 503 clips (43,166 matching frames, 31 MB).

**Strafe direction changes (2026-12-12).** GASP's Box, Diamond and Hourglass sets, a
strafe that turns a corner planted off either foot, walking, running and crouched (287
clips, Neutral only: the mod strafes in the Neutral style). They are unarmed base motion,
the legs and root under the weapon's layers (§8), not weapon clips: GASPALS has none,
its weapon poses are overlays [observed: the source folder; owner 2026-12-12]. Before
them the bank held strafe loops, starts, stops and pivots, but no step that plants and
redirects a strafe. The bank is now 878 clips (68,684 matching frames, 52 MB of the 64 MiB
a package file may be). Six people and the player: 0.70 ms a frame on average, peak 2.5 ms
[observed: crowd smoke, three games running]. Loading it ran past the 4 ms budget on a
busy machine, so an instance's first motion call now has 1 s (API design §5.2).
[design]

### 7.3 Searching

- **When**: every 0.1 s, plus immediately when the wanted velocity or facing changes faster
  than a threshold, or when the current clip is about to end (the Godot reference's
  `query_frequency`, `velocity_change_threshold` and end-of-clip rule). [documented; design]
- **Query**: current pose features (from the mod's own forward kinematics) plus the
  predicted trajectory.
- **Search**: KD-tree over the weighted features to start (as both open references); an
  AABB hierarchy if it is too slow. Frames within ±0.2 s of the current one, and frames
  near a clip's end, are excluded. Skip the transition if the best match is the current
  clip within 0.05 s of the current time. [design]
- **Where**: `motion-kernels.nearest` over the uploaded feature matrix with the
  `aabb-tree` index: M2 measured a brute-force search at ~1 ms in Wasm and the indexed
  kernel at ~55 µs (T§15). The exclusions above map to its `exclude` ranges.

### 7.4 Transitions: inertialization

Not crossfades. On a transition the mod records the per-bone offset between the old and
the new pose (and its velocity) and decays it to zero with a spring over about 0.2 s, while
playing only the new clip [documented: Holden, "Dead Blending" and the inertialization
section of "Code vs Data Driven Displacement"]. One clip sampled per actor instead of a
queue of fading clips: cheaper and sharper than the Godot reference's crossfade queue.
[design]

**As built [design, observed in game 2026-12-10]** (`examples/codemods/motion-overhaul/core/src/mm.rs`):
- the database is every frame of the bank's clips with root motion (and the idles), 29 features
  in source metres in the root's frame: ankle places and velocities, hip velocity, the root's
  place and facing 1/3, 2/3 and 1 s ahead, the stance and a sprint flag (a clip named for the
  sprint; the query's while the engine's speed class is `sprint`, so a hard run start does not
  play a sprint start); each group normalised by its spread and weighted (feet 0.75,
  velocities 1, trajectory places 1, facings 1.5, stance 4, sprint 2);
- motion-bake builds it and stores it in the bank (building it at start-up overruns the mod's
  start-up fuel); the GASP-style set of 288 clips gives 28,169 frames;
- the query's trajectory is the character simulation run ahead in closed form; its pose half is
  the playing frame (the trajectory alone before anything plays);
- brute-force search every 0.1 s, at a clip's end and on a stance change; a switch must beat the
  playing frame's cost by 5 % and land more than 6 frames away; inertialization decays the old
  pose's difference with a 0.1 s half-life;
- the visible body yaw follows the playing clip's root turn, pulled towards the simulation's yaw
  (half-life 0.35 s, at most 1 rad apart); the capsule stays on the simulation.

Unreal's glTF exporter drops the root's motion; FBX exports converted with Blender keep it
(`tools/fbx2gltf.py`) [observed, 2026-12-10].

With the sprint and jump clips the list is 326 clips, 313 of them searched (30,236 frames).
The sprint is matched like any gait: the engine's player frame carries the sprint's velocity
and `speed-class` `sprint` (code-mods-0.4-animation.md §6.3), so the faster trajectory finds
the sprint clips. [design]

**Jumps, as built [design]** (`src/lib.rs` `air_step`, `core/src/air.rs`): clips of gait
`air` are never searched; a small state machine plays them through the matcher's held-clip
mode (`Player::play`: no search while held, the switch inertialized as any other):
- leaving the ground rising faster than 60 units/s, or within 0.3 s of the Jump control,
  plays the take-off for the pace (standing, walk, run, sprint at 60, 230, 400 units/s);
  otherwise the fall loop;
- the take-off shows for up to 0.45 s or until the capsule falls at 150 units/s, then the
  fall loop;
- touching down plays the landing for the pace and the drop (heavy from 650 units/s down)
  for 0.7 s standing or 0.3 s moving, then matching resumes;
- the source clips include their run-up and their fall: a take-off starts 0.08 s before its
  clip leaves the ground and a landing 0.03 s before its clip touches down, both found from
  the ankles' heights against the clip's root (the root rises with the body in these clips,
  so the ankles sink under their standing height in the air) [observed: the
  `M_Neutral_Jump_F_*` clips' ankle heights frame by frame, 2026-12-10];
- the hips may not rise above their rest offset in the air (the capsule already rises).

### 7.5 Fallback without motion matching

A small blend-space graph (idle, walk/run in 8 directions, starts/stops) driven by the
same trajectory. Used for actors at LOD 1–2 (T§5.3), when a database is missing, and as
the first milestone before the databases exist. [design]

**As built (milestone A) [design, observed in game 2026-12-10].** The graph runs behind a
character simulation (`examples/codemods/motion-overhaul/core/src/sim.rs`):
- the capsule's ground velocity follows the player's wish through a critically damped
  spring (half-life 0.17 s; 0 to a run in about 0.7 s), and the graph reads that velocity;
- the visible body yaw trails the heading through a spring (half-life 0.09 s). The engine
  does not apply the `facing` output of the motion tier, so the turn is posed at the hips
  carrier;
- the body leans with the simulated acceleration (a share of atan(a/g), at most 11 degrees
  forward or back and 13 to the side), spread up the spine;
- standing and crouching blend over 0.35 s, both stances sampled at the shared phase.

Smoke `codemod-motion-overhaul-inertia` measures each change. Run start: 0.74 s, leaning
10 degrees forward. Run to walk: 0.70 s, leaning 10 degrees back. A 90-degree heading snap
is caught up in 0.34 s, leaning 12 degrees to the side. Crouching takes 0.34 s.

## 8. Layers on top of locomotion

Evaluated in this order every frame:

1. **Locomotion** (motion matching or the fallback graph), full body.
2. **Weapons**: the game's own weapon clips (holding, aiming, firing, reloading,
   equip/unequip per weapon type) drive the arms; the mod's hands follow them by IK from
   its matched shoulders (§8 as built). No weapon clips or poses of the mod's own: the
   owner kept the game's (2026-12-12), so no weapon needs grip points of its own. Weapon
   types are the vanilla prefixes (`1hp`, `1hm`, `2ha`, `2hr`, `2hh`, `2hl`, `2hm`,
   `1gt`, `h2h`) [observed: animation.md §9.1].
3. **Aim offset**: yaw × pitch pose blend toward `intent.aim-target`, spread over
   `Bip01 Spine`, `Spine1`, `Spine2` (vanilla has `aim`, `aimup`, `aimdown` per weapon
   [observed: animation.md §9.1]).
4. **Additives**: recoil, breathing, flinch.
5. **IK**: feet on the ground (rays from `spatial-batch`, pelvis lowered to the lower
   foot), left hand to the weapon's foregrip (`pose-control.weapon-nodes`), look-at.
6. **Physical blend** (§9).

Reload, equip and attack clips are **time-stretched to the engine's own timings** from
the `reload-start` and similar events (T§6.7 timing rule). [design]

**As built, first step of milestone C (2026-12-10): the game's own weapon clips,
reached for by IK.** Layers 2, 3 and the hand IK of layer 5 come from the game's pose:
the mod claims with `vanilla-as-input` and, with a weapon drawn, reads the engine's
pose from `actor-post.vanilla-pose` [design]. The matched body keeps its spine and
shoulders, and `motion_core::retarget::aim` does three things:

- the spine bends `aim_spine` (config, default 0.5) of the turn between the matched
  chest and the game's, spread over `Bip01 Spine`, `Spine1` and `Spine2`;
- each hand goes where the game holds it, turned the way the game turns it (the
  weapon's aim), moved along with the matched chest;
- each upper arm and forearm reach that hand by two-bone IK from the matched
  shoulder, the elbow swung toward the side the game's elbow is on.
- **the grip kept** (2026-12-12): a hand still out of reach once its shoulder has
  swung moves the whole grip (both hands, the weapon with them, its aim kept) toward
  that shoulder until the hand is at 0.98 of the arm, so the foregrip hand stays on
  the weapon. The game's grip was made for its own arms: on the matched body the
  left hand fell 1 to 12% of the arm short of it in most samples [observed
  2026-12-12: the smoke logs' "reach 0.81, 1.10 of the arms"]. This is the foregrip
  IK of layer 5 without the engine's `weapon-nodes`: the game's clips already put
  the left hand on the foregrip, so keeping the two hands as the game holds them
  keeps it there. Logged as "(the grip moved N units for both hands to hold it)".
  [design]

Both model spaces take the mod's root, so the engine's root motion does not turn
the aim. The bones under the hands (the fingers' grip, the weapon) stay the game's.
The aim eases in and out over 0.25 s.

While aiming (`intent.aim-target` set) the spine takes `aim_spine_aiming` (default
0.85) of the turn instead. The hands are moved out ahead of the body along its
heading, by `aim_ahead` (default 8 units) at a sprint, eased in from 150 units/s and
full at 550: a body leaning into a sprint took the handgun behind the chest
[observed: owner, 2026-12-10]. The mod asks for `movement-control.set-turn`
`free-aim`: the camera turns freely about the body, the weapon out too, and the body
faces the camera's way only while aiming (§6.3 of the API design). Not aiming, the
hands also turn about the chest with the body's yaw lag (what the spine does not take
of it), and move `aim_turn_ahead` (default 6 units) further out in a turn: turning
right at a run took the gun hand behind the shoulder [observed: owner, 2026-12-10].
The engine's lean into starts, stops and turns is off under `free-aim`; the owner found
the movement more natural without it [observed, 2026-12-10].

**Head look** (as built, 2026-12-11; core `look`, config `look_*`). The fifth layer's
look-at: the neck and head turn toward the intent's `look-target`, which for the player
is where the camera looks, as the Game Animation Sample and the Advanced Locomotion
System turn the head with the camera [design: owner 2026-12-11, "as close as possible to
Unreal's GASP/GASPALS"; the references described only by what a player sees]. The turn
is a yaw and a pitch in the chest's frame (`Bip01 Spine2`), laid on top of the pose after
the weapon aim and shared up the chain: `Bip01 Neck` 0.2, `Neck1` 0.3, `Head` 0.5. It is
held within 70° either way, 35° up and 40° down (`look_yaw`, `look_up`, `look_down`);
a point past 115° (behind the body, as when the camera looks back at the player) lets go,
the head easing back ahead rather than swinging across. It eases over about 0.15 s,
alike at any frame rate. NPCs look where the engine's intent says, when it says (none
yet). `look_at` turns it off. Unit tests in `core/src/look.rs`.

**Authored look poses** (as built, 2026-12-12; core `look::Offsets`, config `look_poses`,
on by default). Layer 3, the aim offset, from GASP's own grid: the 42 `M_Neutral_AO_*`
clips (yaw −135° to +135° by 45°, pitch −90°, 0 and +90°, standing and crouched; each a
held pose, read at 0.2 s). For each skeleton the mod retargets every cell and keeps each
bone's turn in its own frame from the straight-ahead cell (`X0_Y0`) to it, for `Bip01
Spine`, `Spine1`, `Spine2`, `Neck`, `Neck1` and `Head`. The look's yaw and pitch (the same
eased, limited angles as above) then pick the four cells around them, mixed, and each
bone's turn is laid on top of its pose: the chest and spine join the neck and head the way
GASP's poses have them, instead of the neck and head turning alone by shares. While a
weapon is drawn only the neck and head take it (the hands hold the game's grip, placed
before the look). The crouched grid is used while crouched. The 42 retargeted poses are
built after a skeleton's own frame, one stance a frame (`Motion::step_offsets`), the
neck-and-head look standing in until they are: built in the skeleton's frame they took
it past the motion budget [observed: the tier interrupted in smoke
`codemod-motion-overhaul-idle`, 2026-12-12]. The axes' signs come from the clips' names
(`X+` right, `Y+` up) and are checked in game: once per actor the mod measures the head's
turn by the poses against the neck-and-head turn for the same look, and logs it; in the
crowd smoke they agree in both directions and within a few degrees across (pitch a little
less, the spine taking part) [observed: 2026-12-12; the crowd scenario expects the line
and forbids "opposite ways"]. The bake needed one fix for these clips: Blender writes the
buffer's file name percent-encoded (`X%2B135`), now decoded (glTF 2.0 §2.8, URIs are
RFC 3986 references; `bake/src/gltf.rs`).

**The arms under a look** (2026-12-12). The owner saw people who turned to look swing an
arm out from the hip as they walked: the arms hang from the chest, so a look that turns
the chest turned the whole arm with it, its swing carried away from the body. Now, after
the look (poses or shares), each upper arm (`Bip01 L/R UpperArm`) is turned back 85% of the
way toward its world rotation before the look (`LOOK_ARMS_KEEP`; core
`Rig::keep_world`): the shoulder still moves with the chest, the arm still swings as the
walk swings it, from the hips' way. Not while a weapon is drawn (the hands hold the game's
grip). Logged once an actor for a look past 20°: "a look N degrees to the side: the arms
keep 85% of their swing from the hips, the hands A and B units from where the chest would
swing them". In the co-op run's looks of 20 to 63° the hands moved 0.2 to 6.7 units
[observed 2026-12-12]. [design; the share by eye]

**The shoulders under a look** (2026-12-12). The owner then saw the shoulders tilt up and
down as people looked to the side, where they should go round. In the game's skeleton the
clavicles hang from the neck, not the chest [observed: "Bip01 L Clavicle"'s parent is
"Bip01 Neck", logged in the crowd smoke], and the neck leans forward: the look's turn of
the neck rocked one shoulder down and the other up, the shoulders' heights apart moving by
up to 3.7 units in a 31° look. The look poses themselves turn the chest about the vertical
(measured in the same run: within about 20° of it, the rest the look's pitch). Now, after
the look, the clavicles (`LOOK_CLAVICLES`) are turned with the chest (`LOOK_CHEST`) instead
of the neck (core `Rig::turn_with`), always, weapon or not; the arms' 85% keep follows.
In the crowd smoke's looks of 20 to 25° the shoulders' heights apart moved 0.1 to 1.0
units, against up to 2.3 had they rocked with the neck (logged with the arms' line:
"the shoulders' heights apart A before the look and B after (C had they rocked with the
neck)") [observed 2026-12-12]. Laying GASP's look poses on in the model's frame instead of
each bone's own was tried and dropped: it turned the head's pitch against the look on
combined looks (the crowd smoke's "opposite ways" check). [design]

**Breathing** (as built, 2026-12-12; core `breath`, config `breathing`). Layer 4's
breathing additive from GASP's `M_Additive_Stand_Breath` (a 1.57 s loop; through it the
upper arms move up to 8°, the clavicles 6°, the spine 5° and the neck 4° [observed: the
clip's own keys]). For each skeleton, after its own frame (with the look poses, one step a
frame), the mod retargets each of its 48 frames and keeps, for `Bip01 Spine`, `Spine1`,
`Spine2`, `Neck`, `Head` and both clavicles, the turn from the bone's mean over the cycle
(so the breath swings about the standing pose). Each frame the turns at the actor's phase
are laid on the pose, under the head look, scaled by a depth from an exertion level: a
sprint asks for all of it and a run (from 250 units/s) half, climbing at 1/6 a second;
at rest it falls back with a 6 s half-life. The depth runs from 0.35 at rest to 1 out of
breath, the cycle's pace from half the clip's to all of it, and it fades out between 50
and 200 units/s (moving, the clips' own breathing shows). While a weapon is drawn the
clavicles are left (the hands hold the grip); the spine's breath carries the weapon, as
the recoil's does. `breathing` scales it (0 none, up to 2). Logs "out of breath" past an
exertion of 0.7 and "has caught its breath" under 0.2; smoke
`codemod-motion-overhaul-traverse` expects the first after its sprint, and
`codemod-motion-overhaul-idle` the skeleton's breathing. [design; values by eye]

**Recoil** (as built, 2026-12-11; core `kick`, config `recoil`). Layer 4's first additive:
each `fire` event kicks a damped spring (28 rad/s, damping 0.55: the peak about 0.05 s
after the shot, settled within about 0.3 s, stepped by its exact solution so any frame
rate shows the same kick) that tips the upper body back, spread up `Bip01 Spine` 0.2,
`Spine1` 0.3 and `Spine2` 0.5 in the chest's frame, and a little aside (up to 0.3 of the
kick either way, varying shot to shot). The arms and the weapon ride the chest; the head
look, laid on after it, keeps the eyes on the point. By weapon type: `1hp` 2.5°, `2ha`
2°, `2hr` 4.5°, `2hh` 3°, `2hl` 6°, none for melee and unarmed; kicks pile up to at most
20° [design; values by eye]. `recoil` scales it (0 none, up to 3). The game's own attack
clips still move the hands as they do. Smoke `codemod-motion-overhaul-sling` fires once.

**Flinch** (as built, 2026-12-11; core `kick::flinch`, config `flinch`). Each `hit-taken`
kicks the same spring as a shot: the upper body is thrown the way the hit travels (back
when it travels toward the back) and twisted by the side it struck, as a push there
would; by body part, the head 7°, the torso 5°, an arm 3.5°, a leg 2° (a leg's stumble
is milestone E's) [design; values by eye]. The player's own hits reach mods since this
step (code-mods-0.4-animation.md §24). `flinch` scales it (0 none, up to 3). Smoke
`codemod-motion-overhaul-flinch`.

**Idle breaks** (as built, 2026-12-11; `src/lib.rs` `idle_step`). The bank holds the six
neutral standing idle breaks of the source (`M_Neutral_Stand_Idle_Break_v01`-`v06`,
gait "air": held, never searched). Standing still for 8 s plus up to 4 s by actor (so a
crowd does not break together), with no wish to move, no weapon drawn, not crouched, on
the ground and not hit that frame, a person in full detail plays the next break
(`Player::play`, held for its length less 0.3 s); matching then blends back into the
idle. Any move lets go of the break at once, matching finding the start. People in
reduced detail (§10) do not break. Smoke `codemod-motion-overhaul-idle` [design; values
by eye]. Six 5 to 8 s clips made the bank too big to load inside the motion tier's
start-up fuel (200 million instructions; it had been close): a loaded bank now keeps
each clip's rotations as their stored bytes and decodes the two keys a sample needs
(`Clip::rot_at`), so loading is a copy a clip (§5). A person at ease (§7.2, Relaxed style) plays the twelve
Relaxed breaks instead (`M_Relaxed_Stand_Idle_Break_v01`-`v12`, `IdleBreaks::of`); the
smoke run's player is Neutral, and the Goodsprings people moved beside it walk off on their
errands before 8 s still, so no run shows a Relaxed break yet [hypothesis: they play as the
Neutral ones do].

**Fixes from the owner's play of 2026-12-13** [observed: owner, 2026-12-13; design for
each fix]:
- *Flinches that stayed, people left crumpled.* A person thrown or stumbling keeps full
  detail whatever the near-N choice (`lod::full_detail` only picks clip-graph people, who
  never got up: a settler fleeing out of the nearest few lay down for good). A rig whose
  person is not posed for 5 frames running (`REACT_MISSED_MAX`) has its loosened bodies
  given back to the pose. The flinch is gentler by default: `flinch` 0.6 (was 1.0),
  `hit_push` 3500 (was 6000).
- *Falls on flat ground.* A person counts as falling only once it sinks faster than 40
  units/s after the grace (`AIR_SINK`) or has been off the ground half a second
  (`AIR_LONG`): a capsule's flicker beside a wall or on a step was 8 "falls" of 0.29 s in
  the owner's log.
- *Two-handed guns, sling off:* the put-away clip did not play: the player's intent read
  the weapon away as the put-away began, so the matching dropped its weapon set at once;
  it now stays drawn until the put-away ends (`codemod_p4a`, `WeaponAnim::holstering`).
  *Sling on:* the game's equip and unequip timings were still waited out with their clips
  skipped; a slung weapon now changes hands in 0.1 s (`player_body` `SLUNG_HANDOVER`).
- *A one-handed gun's free arm.* In third person the left arm swings with the matched body
  while a pistol is out, and follows the gun's clip fully only while aiming or reloading
  (eased over the aim's quarter second; `ONE_HANDED_GUNS`, `Pending::left_free`).
- *Sharp right turns.* The gun hand's turn lead is 1.75 times as strong turning right as
  left (`AIM_RIGHT_TURN`), bringing the hand further forward.
- *The motion tier's time limit.* A call past the 4 ms budget is now let finish up to 25 ms
  (`MOTION_HARD_LIMIT_MS`) and logged, the first and every 100th; only a call past that
  stops the instance. The owner's play had one stop from an OS pause of the game
  (code-mods-0.4-animation.md §5.2).

**Second play of 2026-12-13** [observed: owner; design for each fix]:
- *A flinch for every hit.* After a hit the body reacts to (the flinch spring, a reaction
  clip, a shove, the physical push), hits in the next second (`FLINCH_REST`) leave the pose
  alone unless they cripple; a killing hit still kills ("a hit 0.40 s after the last
  flinch: no flinch", smoke `codemod-motion-overhaul-flinch-rest`).
- *A flinch while aiming a two-handed gun looked broken*: the reaction clip loosened the
  aim to half (`HIT_AIM`), the arms between the grip and the clip's. Aiming, the hands now
  stay on the gun and the spring is halved (`HIT_FLINCH_AIMING`).
- *A settler knocked down in a Goodsprings garden never got up* ("its get-up never
  started", again 00104F0A, while the game had it stagger, flee and holster). A fallen
  body's capsule in the air (on what the body lies across) no longer hands the pose back
  to the game; a get-up that waits over half a second logs why (`RISE_WAIT_TOLD`: the
  frame's flags and stance) [hypothesis: the air was the cause; the next such log says].
- *A two-handed weapon's flinch* (the owner, after the above: "the gun/hand IK should
  remain for the most part in the same place, while the head, shoulders and torso should
  continue to flinch"). The physical push was the irregular part: it loosened the arms'
  bodies with the spine, and the rifle's left hand went 123 degrees off the pose, the
  rifle pointing at the sky a tenth of a second after the hit. Left out of the push, the
  arms' bodies (posed from their bones a frame late) dragged the loose spine 52 units
  instead [observed: smoke `codemod-motion-overhaul-flinch-two-handed`]. So an actor
  holding a two-handed weapon (`2hr`, `2ha`, `2hh`, `2hl`, `2hm`) now gets no physical
  push: its flinch is a spring of its own on the torso and head (`flinch_kicks`, three
  times the size, `HIT_FLINCH_TWO_HANDED`, about 3.4 degrees for a hit to the torso),
  after which the arms reach by IK back to where the hands held the weapon a moment
  before (carried only with the chest's place), so the gun keeps its place and aim. Its
  hands keep the game's grip through a reaction clip whether aiming or not (no `HIT_AIM`
  loosening), and an aimed flinch is not halved (`HIT_FLINCH_AIMING` now only for
  one-handed weapons). Recoil still kicks the gun with the chest. A one-handed weapon's
  flinch, push included, is unchanged.
- *A settler felled beside a house wall never rose* (00104F0A again; log of 13:13). The
  crippling hit felled him in his rig, the game began its cower idle (`CowerIdles`) and
  that idle suspended the mod's pose, so the get-up waited ("the game holds its pose
  (SUSPENDED | RAGDOLLED)") until the fall was dropped ten seconds on. The engine's own
  idles no longer suspend an actor while its rig is down or for 3 s after
  (`codemod_rig::RISE_GRACE`, `MotionFrame::rising`).
- *The sling for everyone:* with `holster_sling` on, NPCs' back-carried weapons hang in
  the same sling and swing as the player's (tier doc §30).
- *VATS would not select NPCs the mod poses* (13:13:59, and again in the next play: Easy
  Pete fighting 600 units in front of the camera). The mod's free camera
  (`movement-control.set-turn`, the detached camera) looks along the camera's way, not the
  body's heading, but classic VATS took its targets within 55 degrees of the body's heading
  (`player.look_dir()`): Pete was "more than 55 degrees off the view" whenever the body
  faced elsewhere. VATS now takes the camera's view line in third person
  (`vats_mode::view_dir`, unit test `classic_vats_looks_where_the_camera_looks`). It also
  logs what the sight line to an actor with no part in sight stops at; the others it
  passed over in that play were behind buildings, 3500 units and more away.
- *VATS still would not select close NPCs, in first and third person; far ones it would*
  (the third play). Every NPC near the player has the mod's physical rig, and the hit
  volumes dropped the volume of any actor with a ragdoll, taking it for a corpse: VATS, aim
  assist and the AI's checks find actors by their volumes, so no one inside the rig radius
  could be targeted. A living rig now keeps its actor's volume (`hitvol::sync_volumes`,
  `PhysWorld::has_living_ragdoll`, tested in `a_living_ragdoll_starts_kinematic_on_the_living_layer`).
- *An NPC's revolver reload let go of the gun half way* (the third play). A round-by-round
  reload sent the mod one `reload-start`, with the reload clip's length (1.76 s for the .357),
  while the whole reload runs its opening, each round and the close (about 6 s for six
  rounds); the mod's left arm went back to swinging with the body when its timer ran out.
  The engine now sends one for the opening clip and one for each round
  (`codemod_motion::combat_event`; tier doc §6.7 notes), and the mod's timer runs to the end.
  The player's own round-by-round reloads had the same gap and send the same now
  (`codemod_p4a::combat_events`, from `WeaponAnim::reload_rounds`).
- *Defaults from the owner's settings:* the stick's `stick_walk_at` 0.5, `stick_run_at` 0.9,
  `stick_least` 0.4; the slide sound 0.5.

**Slides** (as built, 2026-12-10). Crouching at a sprint's pace slides: GASP's
`Slide_KneesOut` way in (from its drop, 0.65 s), loop and four ways out, held clips the
mod plays while it carries the capsule at the entry speed less friction (260 units/s²),
steered at most 0.8 rad/s, until 170 units/s, 1.6 s, or standing up.

**The slide's sound** (2026-12-13, the owner's own recording). The player's slide plays
`assets/audio/slide.wav` from the mod's folder (16-bit mono, 44.1 kHz, about 1.8 s; the
owner's, not in the repository) on the player through `audio-3d.attach-sound-to-ref`
(permission `audio.play`), at `slide_sound_volume` (0.5, after 0.8 was "slightly too loud compared to foot steps"; 0 for none), heard fully to 150
units and not past 2500. A slide that ends before the sound does fades it out over a
quarter second and stops it; a new slide stops one still fading. No file: the slide is
silent and the log says why once (`SlideSound`). [design: owner 2026-12-13]

**Slides: a setting, and first person** (2026-12-12, the owner: the slide optional in the
mod's menu, and usable in first person). The settings `slide` and `slide_first_person`
(Movement, both on) turn it off altogether or in first person only. In first person the
same slide carries the capsule (the mod moves the player in both views), with no clips:
the first-person body is the game's, and the game's crouch lowers the view. A change of
view ends a slide ("slide: over, the view changed"). Two fixes found on the way, for both
views: a slide off the ground for less than 0.2 s (`SLIDE_AIR_GRACE`, a bump at speed) goes
on, and the game's stance in the air (not a crouch) no longer reads as standing up; before,
a first-person slide downhill ended after 1.07 s at 220 units/s. Smoke
`codemod-motion-overhaul-slide-first-person`: 497 units/s in, over after 1.27 s at 167,
as in third person [observed 2026-12-12]. The first-person view dips with it: 14 units
below the crouch's eye and rolled 4° to the right, easing in and out over about 0.12 s
(`SLIDE_VIEW_DROP`, `SLIDE_VIEW_ROLL`, `SLIDE_VIEW_EASE`, values to be judged by eye),
sent each frame through `motion-out.view` (code-mods-0.4-animation.md §31), which lowers
the arms rig with the view so the arms stay in place. [design]

**Traversal** (as built, 2026-12-10; core `traverse`). On a jump, or at a sprint, the mod
casts rays ahead: face rays at six heights (0.25 to 1.5 m), in the middle and 0.2 m either
side so a picket fence's gaps do not hide it, and one at 2.4 m that must not meet a wall
just behind the face; down rays at the edge (3, 8 and 15 cm past the face, the highest
taken: a fence's top is only centimetres deep), 0.5 m and 0.9 m in, and where a hurdle comes
down; then rays for room (over the top, standing room on it or at the landing). Hurdles and
vaults go up to 1.5 m, raised from 1.35 m after garden fences were not crossed every time;
mantles to 1.8 m (2.1 m was tried and was too high) [observed: owner, 2026-12-10]. A jump
that crosses nothing logs why. A thin
obstacle with level ground beyond is a hurdle, a deeper top or a drop beyond a vault, a top
that goes on 0.9 m a mantle (jumps only). GASP's 1 m clips are fitted: the run-up warped so
the face comes where it is (a jump reaches 0.6 m past a clip's whole run-up; a sprint
starts at the latest start, 0.15 s before the rise), the rise scaled to the top. The
capsule passes through the obstacle while the clip crosses it (engine
`motion-out.pass-through`, code-mods-0.4-animation.md §27), until the mantle stands 0.55 m
in or the hurdle and vault are back down; the clip then holds a moment and matching takes
over. Where each clip's face lies is read from its root path [observed: motion-bake report
--frames, 2026-12-10]; that the hands meet the top in game is not checked yet.

**Controller sprint toggle** (as built, 2026-12-10; config `pad_sprint_toggle`, on by
default). The mod asks for it through `movement-control.set-sprint` (code-mods-0.4-animation.md
§28): a press of the controller's Sprint button sprints until a second press or anything
that interrupts the sprint, then needs a new press [design: owner 2026-12-10].

**Camera** (as built, 2026-12-10; config `camera_*`). Through `movement-control.set-camera`
(code-mods-0.4-animation.md §29): a press of one controller button (D-pad left by default,
`camera_shoulder_button`: D-pad left, right, up or down) puts the third-person camera behind
the other shoulder, as in the Red Dead games, the control on that button (Hotkey 4 on D-pad
left) moving to a hold of it [design: owner 2026-12-13, one toggle in place of a tap of
each side]; and a spring arm's lag, 0.12 s behind the player's moves and 0.06 s behind
the view's turns (none while aiming) [design: owner 2026-12-10, "similar to that of the
spring arm found in UE5"].

**Camera lag settings** (2026-12-12, the owner: the lag optional in the menu, a slider for
the rotation lag and one for the follow lag, and a toggle for it while aiming). Camera:
`camera_lag` (on), `camera_turn_lag` "Rotation lag" (0.06 s), `camera_follow_lag` "Follow
lag" (0.12 s) and `camera_lag_aiming` "Rotation lag while aiming" (off). Off, the camera
follows at once; the aiming toggle sends the rotation lag as `camera-spec.aim-turn-lag`,
which the engine uses while a gun is aimed in place of none (code-mods-0.4-animation.md
§29). The follow lag applies while aiming either way. Smoke
`codemod-motion-overhaul-camera-lag` sees 0.2, 0.3 and 0.2 s reach the engine [observed
2026-12-12]; the feel is for play. [design]

**Holster** (as built, 2026-12-10; config `holster_*`, on by default). Through
`movement-control.set-holster` (code-mods-0.4-animation.md §30): a weapon the game carries
on the back hangs in a sling at the left side instead, as Metal Gear Solid V carries a
rifle: from the chest (`Bip01 Spine2`), the weapon's middle 11 units left of it, 8 in front
and 15 below (a hand's width lower than the first 8 and a hand's width further forward
than the first 1, owner 2026-12-11), at the lower ribs, the barrel 50° down and back and 30° out from the body (measured from the owner's
front and side views of a rifle slung so, 43°, then 7° more down at their word,
2026-12-11), the trigger toward the floor, each weapon held a tenth of its length behind
its own middle, toward the stock (`holster_pivot` 10, owner 2026-12-11),
swinging freely about that one pivot as a hanging weight with inertia (`holster_sway` 1)
[design: owner 2026-12-10, from a reference picture; 2026-12-11]. The left hip, tried
first, looked wrong [observed: owner, 2026-12-10]. Drawing it and putting it away play
none of the game's clips (their reach over the shoulder): the weapon goes between the
hand and the sling as the hands time it [design: owner 2026-12-11, "disable the grab and
put away animations while the new holstering / sling is enabled"]. The place and the
angles are first guesses, to be checked in play.

The first try grafted the game's whole upper body at `Spine1`. It held the weapon
right, but the owner found the spine too rigid in play [observed, 2026-12-10].

## 9. Physical reactions

### 9.1 States

| State | Bodies | Animation |
|---|---|---|
| Animated | Kinematic, follow the pose | Full |
| Reacting | Hit region powered (stiff, then loosening), rest kinematic | Full, blended under the physical region |
| Stumbling | Lower body powered, balance controller active | Stumble clips as motor targets |
| Falling | All powered, low stiffness, "protect" pose targets (arms toward the fall direction) | GASP's ragdoll reach clips as motor targets (built, §9.6) |
| Down | Limp, then powered toward a lying pose | — |
| Getting up | Kinematic again | Get-up clip chosen from `pose-from-bodies` (face up or down) |

### 9.2 Hit routing

From the `hit-taken` event (body part, point, direction, force, weapon type, crippled)
[the event exists with `body-part` today: api 0.1 `events`; the rest is T§6.7]:

- Head, arms, torso: local impulse (`physical-rig.impulse-at`) and Reacting for 0.3–0.8 s.
- Legs, or force above a threshold, or a crippled leg: Stumbling.
- The `hit-reaction` hook returns `suppress` so the engine's own stagger does not play on
  top (T§6.7).

### 9.3 Balance

A simple controller, our own: keep the centre of mass (from `physical-rig.center-of-mass`)
over the support area of the feet that are in contact (`actor-post.contacts`). When it
leaves the area, take a step: pick the foot to move, place it along the centre of mass's
velocity, drive it with an IK target on the powered leg. Two or three failed steps, or the
centre of mass dropping too fast → Falling. Tunables: step time, max steps, stiffness
falloff by damage taken. [design]

### 9.4 Death

On `death`, the mod releases the rig and the engine's own death ragdoll takes over from
the current body positions (T§6.5). As built, a death is first played on the rig (§9.9).

### 9.5 As built: Reacting (first step of milestone E, 2026-12-11)

The player and each claimed NPC get a physical rig (`physical-rig.create-rig`, gameplay
tier; released with the NPC's claim), every body kinematic, and the engine's own staggers
turned off on them (`set-hit-reactions(actor, false)`). On a `hit-taken` (core
`react.rs`):

- **The struck body**: the first of the body part's bones the rig has (`Torso`: Spine2,
  `Head`: Head, `Right Arm 1`: R UpperArm, `Right Arm 2`: R Forearm, legs alike), else
  the body nearest the hit's point; with neither (the engine sends zeros for a point it
  does not know, as the hit test aid's hits on NPCs) the torso.
- **The region**: the struck body and every body under it, and its joint parent's too
  when it is that parent's only child (a forearm looses the whole arm, the head the neck;
  an upper arm not the chest), never a root; a torso hit looses the spine, neck, head and
  both arms. The whole limb out to its end goes loose: a body left kinematic under a
  powered one is held where the animation puts it and pins the chain between two places
  it cannot both reach (the joints were 30 to 170 degrees off their targets that way)
  [observed: 2026-12-11, smoke `codemod-motion-overhaul-flinch`].
- **The push**: `impulse-at` on the struck body, at the hit's point when it lies within
  40 units of the body, else at the body, the way the hit travelled, `hit_push` (3500; 6000 until 2026-12-13,
  0 off: no rig, the game's staggers) mass × units/s, times the hit's `force` against a
  shot's (2026-12-12): the engine sends the struck part's change of speed, a shot 140
  units/s, a melee blow 220, a power attack 352 [observed: engine combat.rs], so a blow
  pushes 1.6 times a shot and a power attack 2.5 times, kept within 0.5 to 3; a hit with
  no force (the player's) pushes 1 time, one with no way told not at all (`hit_share`;
  logged "N times a shot's push"). [design]
- **Motors**: each frame, every loose body's target is its bone's rotation relative to
  its joint parent's bone in the mod's final pose (after foot IK, aim, recoil and head
  look). Stiffness 120 for 0.15 s, then a smooth rise to 2500 over 0.35 s, damping
  0.7·√k (a ratio of 0.35: the region rocks and springs back; near critical took the
  push's speed away within a few hundredths of a second). Rapier's motors are
  acceleration-based, so these are natural frequencies of about 11 and 50 radians a
  second whatever the body's mass; at 30 to 400 the arms fell across the body under the
  game units' gravity [design; values by eye; observed 2026-12-11].
- **Back to the pose**: at 0.5 s the bodies turn kinematic again; the engine eases their
  bones from where physics left them into the pose over 0.2 s (code-mods-0.4-animation.md
  §16).

Measured in the flinch smoke [observed: 2026-12-11]: a torso hit on the player moves the
chest 3.4 units (the spine's joint limits hold it; a larger push moves it little more)
and the joints end up to 35 degrees off the pose as it takes them back, the neck the
farthest (on Pete, walking off to fight, the head, 48); an arm hit looses the arm alone,
20 degrees at the forearm. Why the neck and head stay that far off is not known: their
joint limits against the head look's turn are one guess [hypothesis].

**Hit reaction clips** (2026-12-11; `src/lib.rs` `HitReacts`). The bank holds the
source's 13 `MM_HitReact_*` clips (gait "air", 0.8 to 1.4 s), by the side the hit came
from (Front, Back, Left, Right) and its weight (Lgt, Med, Hvy). A hit on a person in full
detail standing or walking (under 150 units/s, on the ground, not crouched, crossing or
sliding) plays one, chosen by the way the hit travels in the body's frame (travelling
back: it came from the front) and by weight (crippling: heavy; an arm: light; else
medium; a side without that weight takes the next lighter), the variants in turn; it is
held for its length less 0.3 s, a move taking over after 0.35 s. A hit with no known way
(the hit aid's on NPCs) counts as from the front. The physical push and the flinch spring
still run on top. Faster than that, the step is shoved instead (below). Smoke
`codemod-motion-overhaul-flinch`: the player's front torso hit plays
`MM_HitReact_Front_Med_01`, Pete's arm hits `MM_HitReact_Right_Lgt_01`, and Easy Pete,
hit with no way, a front one [observed: 2026-12-11; the 0.2 s shot hunched forward, the
0.5 s one staggering with an arm out] [design; values by eye].

**A step shoved** (first step toward Stumbling, 2026-12-11; core `react::stumble`, config
`stumble`). A hit on the player adds to the character simulation's ground velocity the
way it went, when no hit reaction clip plays (moving at 150 units/s or more): a leg 150 units/s (250 crippled), the torso 70, the head 50, an arm 30,
scaled by `stumble` (1; 0 none, up to 3) [design; values by eye]. The velocity springs
back to the wish, the capsule moves the step, and motion matching picks the clips that
catch it, the lean following the change. Not while crossing, in the air or sliding;
NPCs' movement is the game's, so not on them. Smoke `codemod-motion-overhaul-flinch`
sees the torso's 70 (the hit aid's limb option does not reach the player's hit
location, so a leg hit is not seen there). Built later: the balance (§9.10), falling,
down and getting up (§9.6); a hit's push sized by its force (§9.5).

### 9.6 As built: falling and getting up (milestone E, 2026-12-11)

`core/src/fall.rs`, `src/lib.rs` `start_fall` and `fall_down`. A hit that cripples a leg
(`hit-taken` with `crippled` and a leg body part) fells a person in full detail who is on
the ground and not crossing, sliding or already down: the struck body is pushed the way the
hit went by `hit_push` (backwards from the way the body faces when the hit carries no
direction), and the fall goes through §9.1's Falling state before Down. **Falling** (the
first 0.9 s, `fall_reach`): every body is powered, softly, toward a reaching pose from
GASP's ragdoll set (`M_ragdoll_reach_forward`, `_right`, `_back`, `_left`, played on from
the fall's start): the two for the way the body tips (the head's place over the pelvis
against where it was as it fell, in the frame the body faced; the push's way until it has
tipped 5 units) mixed by angle. The arms are held hardest (1500), the head and neck next
(800), the spine loosely (300) and the legs hardly (60), so the body still falls while the
hands go out to the ground and the head is kept off it [design; stiffness by eye]. Logged
when the way it reaches most changes ("falling, it reaches back to break the fall").
**Down**: then every body goes limp ("down after N s: the body goes limp"). The engine sees the root body is not
kinematic and makes the actor `ragdolled` (stunned: no root motion, an NPC does not attack;
code-mods-0.4-animation.md §M4), so the mod stops posing it and physics draws the body. The
mod times the fall in the prepare stage: once the body has been down 1.2 s and every body
moves slower than 40 units/s, or after 4 s whatever it does, it reads how the body lies:
the chest's roll about the line from the pelvis to the head (`fall::chest_roll`: 0 face up,
±180° face down, about ±90° on a side), the chest's forward taken from the pose it fell from.
Each get-up clip was measured the same way on the skeleton when it was built (its first pose's
roll, the way it lies, its pelvis, and when it is up: the first frame from which the hips
have climbed 85 % of the way to their last height and stay above 70 %; `fall::up_at`). The
get-up's end follows what the actor wants as it lies: crouched when sneaking, running from a
wanted 180 units/s, walking from 40, else standing (`fall::rise_end`); of the clips with that
end the one whose first pose lies nearest is played (`fall::pick_getup`; none of that end:
the nearest standing one). The bank holds GASP's `M_Neutral_GetUp_Back` and `_Front` and
GASPALS' `M_ragdoll_getup_{stand,walk,run,crouch}_{B,F,L,R}` and `_roll_L`/`_R`, 20 in all;
measured on the New Vegas skeleton `_B` lies at about 0°, `_F` at 180°, `_L` at +100° and
`_R` at −100° [observed: smoke codemod-motion-overhaul-fall, 2026-12-12]. The rig goes
back to kinematic: the engine moves the character under the pelvis and eases each bone from
where physics drew it to the pose (0.2 s). The get-up clip is cut in at its start, with no
blend from the pose shown before the fall (a blend from that standing pose passed through a
crumpled body in the air for its first moments [observed by the owner, 2026-12-12]), held until
it is up and 0.25 s more, at the heading that lays its first pose the way the fallen body lies
(pelvis to head, `fall::rise_heading`), the capsule moved once so the clip's pelvis lands on
the fallen one. While it rises the clip plays at its own rate and its root carries the capsule
(a get-up that ends walking walks off, the simulation keeping that pace for matching); the
actor faces that heading, has no foot IK and no airborne state (stood back under its pelvis
the capsule may drop a little, which played a take-off and landing over the get-up before
this was held off); matching takes over once it is up. The hit that fells sends nothing to the finalize stage, so no hit reaction powers
the limb it struck. Config `fall` (people, default on) and `fall_player` (you, default off:
a few seconds without control); with `hit_push` 0 there is no rig and no fall. Logs: "a hit
crippling the {part} fells it", "skeleton N: get-ups measured: …", "lay still after N s, face
up|face down|on its side (roll R°); gets up standing|walking|running|crouched by CLIP (its
first pose D° off, up at T s)", "up again N s after the fall"; "the game holds the pose while
it gets up" if posing stops before then, and "the fall is dropped after N s: …" when a fall
outlasts 10 s. The engine sent an NPC to the motion tier only while the residents walked it
(a standing NPC has no walking body), so an Easy Pete who stood still to shoot as he got up
dropped out of the tier mid-get-up and the game's pose showed; the engine now sends a claimed
NPC standing without a body where it is drawn, wishing nothing
(code-mods-0.4-animation.md) [observed: smoke codemod-motion-overhaul-fall, 2026-12-12]. Smoke `codemod-motion-overhaul-fall` (the hit aid's new
`:at=<location>` puts the hit on the left leg: the aid's hits otherwise land at location 0,
the torso); its shots show Easy Pete falling, lying on his back, sitting up and on his feet
fighting, and at 6.4 and 6.6 s (shots `motion-fall-reach-*`) sitting down hard with a
hand out behind him, then down with both arms out [observed, 2026-12-11]. The reach can
flip for a frame between ways while the tip is near nothing (back, forward, back in one
run). Stumbling is built from GASPALS' shove clips (§9.7), the balance of §9.3
deciding when a push needs a step (§9.10). The engine's own stagger fired too for an actor's first hit
while the mod read the rig (and turned the engine's reactions off) only on that hit; it
now reads it as soon as the engine has built it, and no engine stagger shows in the fall
or flinch smoke [observed: 2026-12-12]. [design; values by eye]

### 9.7 As built: stumbling (milestone E, 2026-12-12)

`src/lib.rs` `HitReacts::stumbles`. A heavy hit (one that cripples, not a leg: a crippled leg
fells, §9.6) on a person standing (under 150 units/s, not crouched, crossing or sliding)
plays GASPALS' stumble for the side the hit comes from, the one shoved
(`M_relaxed_ragdoll_shove_stand_F_V`, `_B_V`, `_L_V`, `_R_V`: 1.4 s, a step or two of 1.1 to
1.6 m away from the hit), instead of the in-place heavy reaction clip. It is played out (to its
end less 0.3 s, no move cutting it short) at its own rate, its root carrying the capsule as a
get-up's does; then matching takes over. The physical reaction (§9.5) still powers the struck
limb. You keep the in-place reaction: a stumble takes a second of control. Logs: "hit
reactions: N clips; stumbles from 4 sides", "a heavy hit from the front (Left Arm 1) stumbles it
(CLIP)", "the stumble is over; matching takes over". Smoke `codemod-motion-overhaul-stumble`
(the hit aid cripples Easy Pete's left arm, location 3) [observed, 2026-12-12]. An NPC
standing without a walking body is given a character while the clip's root carries it
(code-mods-0.4-animation.md, NPCs standing without a walking body), so its stumble and
get-ups move it rather than stepping on the spot. [design; values by eye]

**Stumbles shaped by the hit and the ground** (2026-12-12, the owner's go-ahead for the
four steps below over a balance controller of more physics; core `stumble`, `mm::Shape`,
`src/lib.rs` `start_stumble`). Every stumble, a heavy hit's and a balance step's (§9.10):
1. **The hit's force** sets the step: its push share (`hit_share`, 1 a shot's ordinary
   push) gives the reach, its square root within 0.7 to 1.5, by which the root's travel is
   scaled, and the play rate, one over the reach's square root: a light hit steps shorter
   and a little quicker, a hard one further and slower, the feet moving at most about a
   fifth off the clip's pace. A balance step takes share 1.
2. **Between two sides**: the clips of the two sides nearest the way the push goes play
   together, the second's share the angle off the first over a right angle (half at 45°;
   none under 2%): poses mixed bone by bone, roots mixed over the same span of time
   (`Player::play_shaped`).
3. **The ground first**: one ray along the way at 40 units up, as far as the step and 20
   more, and three down at points along it. A wall shortens the step to stop 20 units
   short of it, or, with less than 30% of it left, gives no step (the hit plays its
   reaction clip; "would stumble it, but a wall is there"). No ground within 50 units
   below a point the step reaches: the body goes over the edge as a fall (§9.6) ("stumbles
   it over an edge: it falls").
4. **A hit during a stumble** with a way starts it again from the new way, whatever its
   weight ("a hit while it stumbles from the S (P) stumbles it: …"). Each restart counts as
   a balance step (`balance::Watch::restep`); with the steps spent (2), the next hit fells
   the body the way it went ("finds its steps spent: it falls").
Logs end with the clips, the mix, the step's length and pace: "… stumbles it:
M_relaxed_ragdoll_shove_stand_B_V and 33% of M_relaxed_ragdoll_shove_stand_L_V, 60 units at
1.00 times its pace". Smokes `codemod-motion-overhaul-stumble` (48 units from the front) and
`-balance` (mixed steps of 59 to 68 units, a hit restarting one) [observed 2026-12-12]; the
wall and the edge by unit tests `walls_shorten_a_stumble_and_ledges_fell_it`, the rest by
`a_hit_between_two_sides_mixes_their_stumbles`, `a_harder_hit_steps_further_and_slower`,
`a_shaped_clip_mixes_its_two_roots_and_scales_rate_and_reach` and
`hits_restarting_a_step_spend_the_steps_then_fell`. A co-op guest plays the first clip of a
mix alone; the host moves the body. [design; values by eye]

### 9.8 As built: the owner's play of 2026-12-12

What the owner saw playing the build of 2026-12-12, and what changed for it:

- **Vaulting with a gun drawn** kept the aim layer and the arms' reach for the game's grip
  over the vault. Now a crossing (hurdle, vault, mantle), a fall and a get-up are the clip's
  whole body: with a weapon drawn the aim and the reach ease out over 0.25 s as it starts
  and back in once it is over, the weapon carried in the clip's hands. Log: "weapon drawn:
  the whole body follows the clip; the aim eases out", then "… ease back in". [design:
  owner 2026-12-12]
- **Reactions looked odd**: a hit's reaction clip played warped to the still capsule's pace
  (slowed to the warp's least rate) with its root dropped, the feet sliding, and the flinch
  spring at full on top of the clip's own flinch, the hands held to the game's aim
  throughout. Now a reaction clip plays at its own rate, its root carrying the body (the
  hit's knock-back is the clip's step back, NPCs given a character for it as a stumble
  is); the flinch spring is half as strong while it plays (`HIT_FLINCH_WITH_CLIP`); with a
  weapon drawn the aim loosens to half (`HIT_AIM`) so the arms and weapon ride the flinch,
  then eases back. [design: owner 2026-12-12; values by eye]
- **A frame of another pose getting up**: the engine eased the rig's bones back from where
  physics drew them as local transforms, but the get-up moves the actor's root under the
  pelvis, turns it to the clip's heading and changes the bones above the body (`Bip01`) in
  that frame; the lying pose was drawn moved and turned with them for the ease's first
  frames. The ease now starts from where each bone lay in the world, turned into its
  parent as it stands each frame (`codemod_rig::ease_back`). [observed: owner 2026-12-12]
- **Shot by your own gun**: the player's physical rig gave the player living hit bodies
  under the player's reference, and the player's shots, which pass the player's capsule,
  did not pass them; firing (even standing) could strike yourself. The player's shots and
  swings now pass the player's own bodies, and another's shot on them is a hit on the
  player (`combat::PhysView::ray`). [observed: owner 2026-12-12]
- **A dot crosshair** in third person (config `crosshair_dot`, on; `crosshair_dot_size` 3,
  2 to 5 HUD units): through `movement-control.set-camera`'s `crosshair-dot` the plain
  crosshair is a single dot whatever its style, except through a scope; first person keeps
  the player's crosshair. [design: owner 2026-12-12, "a single dot only 2-5 pixels in size"]
- **Hard landings stumble** (config `landing_stumble`, on): landing faster than 850 units/s
  (`HARD_LANDING`, about where the game's falls start to hurt) carried at a walk or more
  plays GASPALS' `M_Neutral_Jump_F_Land_Stumble_Lfoot`/`_Rfoot` (taking turns) instead of
  the heavy landing, its first 1.4 s held (`LAND_STUMBLE_HOLD`: the clips run on 3.3 s and
  14 m) at its own rate, its root carrying the body; then matching takes over. Log: "landed
  hard after T s falling at V units/s, carried at C: it stumbles (CLIP)". Smoke
  `codemod-motion-overhaul-hard-landing` (a run lifted 690 units: landed at 961 units/s, 39
  damage, the stumble, then matching) [observed, 2026-12-12]. [design; values by eye]
- **A long fall flails**: 0.9 s in the air and falling faster than 700 units/s (past any
  jump's: a sprint jump lands within 0.9 s) the fall loop gives way to GASPALS'
  `M_Neutral_Flail` (a 0.73 s loop) until the landing. Log: "a long fall (T s, V units/s
  down): it flails (M_Neutral_Flail)". The hard-landing smoke flails before it lands; the air
  smoke's jumps never do [observed, 2026-12-12]. [design; values by eye]
- **Down, braced, not limp** (config `fall_down_pose`, on): once the fall's reach is over
  (0.9 s) the body no longer goes limp: its bodies stay powered, held at a quarter of the
  reach's stiffness (`fall::rest_stiffness`) to GASPALS' lying pose
  `M_ragdoll_poses_OnGround`, the pelvis free, so it lies as a person bracing on the ground
  until it gets up. Log: "down after N s: B bodies held softly to M_ragdoll_poses_OnGround"
  (off: "… the body goes limp"). Smoke fall: Easy Pete held so, lies still at 1.5 s, up at
  2.7 s [observed, 2026-12-12]. [design; values by eye]

### 9.8b As built: the fall reads the centre of mass and contacts (2026-12-12)

With `physical-rig.center-of-mass` and `contacts` (T§16), the fall (§9.6) reads them where
the engine gives them:
- **The tip** a falling body reaches against is its centre of mass past the middle of
  where its feet (foot, calf, toe bodies) are held up from below (a contact normal more than
  0.5 up), while one is; else, as before, the head past the pelvis from how it leaned. The
  reach line then ends ", its centre of mass N units past its feet".
- **Lying still**: the centre of mass slower than 40 units/s and at least 3 bodies held up
  from below (`fall::settled_on_ground`), from 1.2 s, or 4 s down whatever; no longer the
  fastest body, so a limb still swinging does not keep the body from getting up, and one
  caught on an edge, held up by too few bodies, waits. The lay-still line ends ", lying on
  N bodies".

The balance of §9.3 is built as §9.10. [design; values by eye]

### 9.10 As built: balance after a hit (2026-12-12)

§9.3's controller, with GASPALS' stumbles for the steps (config `balance`, on):
- **Watched**: a person posed (not the player) pushed by a hit (one with a way: a shot
  or blow that `ActorPush`es) while standing or moving on the ground has its balance
  watched for 1.5 s from the last hit (`core/src/balance.rs`). A hit with no way does
  not start a watch: the upper body lagging a reaction clip read as a loss.
- **The measure** is a capture point, our own use of the textbook one: how far the rig's
  physical centre of mass is from where the animated pose puts the same bodies (the
  bones of the rig's bodies, weighed by their masses from `rig-layout`), plus how much
  faster it moves times sqrt(height / g). A clip's lean, a step or a carry moves both
  alike; only a push moves the physical one. Measured from where it lay at the hit. The
  speed is the offset's own, smoothed (30% a frame): the animated centre differenced
  frame to frame spiked to 124 units/s. A jump of more than a quarter metre in one frame
  (the rig caught up at a stumble's end) starts the measure afresh.
- **A step**: off by more than 15% of a metre (11 units on the male skeleton), it plays
  the stumble for the way the hit went (`M_relaxed_ragdoll_shove_stand_{F,B,L,R}_V`, its
  root carrying it), not judged again while the step plays and 0.3 s after (the clip stops
  the feet while the body still moves). **A fall**: off again with 2 steps spent, or 4
  times that far at once, the fall of §9.6 the way the hit went.
- Logs: "it loses its balance, its capture point N units off its feet: a step to the W
  (CLIP, step K)", "… after K steps: it falls", "it keeps its balance (… N units at most, K
  steps)". Smoke `codemod-motion-overhaul-balance`: Sunny fights Easy Pete (essential);
  her varmint rifle shots step him right, then front, then fell him after 2 steps
  [observed 2026-12-12, smoke].
- The first try measured the centre of mass against the foot bodies: a reaction clip's
  knock-back moves the feet back under the body, which read as a loss forward, and the
  feet stopping at a stumble's end read 179 units off [observed 2026-12-12, smoke]. Hence
  the animated centre as the reference. [design; values by eye]

### 9.9 As built: deaths on the rig (2026-12-12)

§9.4 planned to hand a death straight to the engine's ragdoll. Built instead (owner
2026-12-12, "yes build the death hold"): the mod plays the death first, on the rig.
- **The hold** (config `death_animation`, on; `death_hold` 1.5 s, 0.5 to 3): the mod asks
  `physical-rig.set-death-hold(actor, seconds)` on each person's rig, again every 2 s (a rig
  built again starts with none). A killing hit then leaves the rig the mod's that long
  before the corpse (T§16). The player has none.
- **The death** (`core/src/death.rs`): sent dead and not suspended, the actor's whole rig
  goes powered, the pelvis free, pushed at the struck body the way the killing hit went
  (`hit_push`); the motors follow GASPALS' `MM_Death_{Front,Back,Left,Right}_0N` for the
  side the hit came from (`hit_side`; the front's when the side has none; variants in
  turn), their stiffness (arms 1200, head 800, spine 900, legs 700) fading as the square of
  the time left, to nothing at the hold's end. The corpse's ragdoll then starts from the
  bones as the rig left them, moving at the rig's mean velocity.
- People are kept claimed while dead for the hold and 1 s more (`DEAD_KEEP`), then let go.
- Logs: "deaths: 6 clips (3 Front, 1 Back, 1 Left, 1 Right)", "killed by a hit to the P
  from the S, it dies by CLIP over H s", "its corpse falls T s into its death"; the
  engine's "death hold: …". Smoke `codemod-motion-overhaul-death`: Chet, killed by a hit to
  the torso from the front, dies by `MM_Death_Front_01`, down on his knees at 1 s; the hold
  ends at 1.5 s and his corpse is at rest 2.5 s later [observed, 2026-12-12]. The mod's search
  for people near the player finds no dead, so a dead person is kept where people are let go.
  [design; values by eye]

## 10. NPCs

- Claim pose and movement for humanoid actors whose skeleton has a profile, when their 3D
  loads (`actor-3d-loaded`). Creatures stay vanilla.
- Intent comes from vanilla AI (T§6.3): the mod does not decide where NPCs go.
- LOD (T§5.3): LOD 0 full; LOD 1–2 fallback graph, no search, no foot IK; LOD 3 vanilla.
- Budget target: 20 NPCs at LOD 0 within the tier budget [hypothesis: measured in T§11 M2].

**As built, first step of milestone D (2026-12-11).** The gameplay instance looks each
second for people near the player (`spatial_query::actors-in-radius`; an actor with a
race, so creatures stay the game's) and claims the pose of the nearest within 1500 units,
up to `npc_count` (default 6, 0 none), letting go past 2000 units, at death or past the
count. With the pose it takes their movement (`mod-displacement`; config `npc_root_motion`,
default on; before 2026-12-12 only the pose, the mod's capsule moves unused): the game's AI
still says where they go (its walk is the `desired-velocity` the simulation follows), the
mod's displacement moves them there, and a get-up or a stumble carries them, one standing
without a walk given a character for it by the engine (§9.7); the character simulation
follows the capsule through `actual-displacement`. The same per-actor motion matching, foot IK, weapon aim, recoil
and flinch as the player's run on them, and the head look: the engine's head tracking
still chooses whom an NPC looks at (the player or another actor near it) but leaves the
bones to the mod and sends that point as the NPC's `look-target`. The engine sends their real heading as the root yaw (a
standing NPC was sent 0 before) and suspends, as `scripted`, an NPC on furniture or
playing a special idle, so sitting, leaning and package idles stay the game's
(code-mods-0.4-animation.md §23). The engine's LOD thins far ones (every 2nd or 4th
frame). Smoke `codemod-motion-overhaul-flinch` checks that Easy Pete, brought near, is
claimed and posed. Two engine fixes came with it: the foot rays (`ignore-actor` the NPC)
started inside the NPC's own capsule and hit it, so the foot IK lifted each foot its whole
24 units and the NPC stood in the air with bent knees [observed: Easy Pete, 2026-12-11];
the engine's rays now honour `ignore-actor` and the mask's `actors` bit. And the engine's
own foot placement and head turning leave the bones a mod's pose claim covers alone.
**A crowd (2026-12-11).** Smoke `codemod-motion-overhaul-crowd` brings six Goodsprings
people around the player. The first try stopped the motion tier: a motion call that runs
past the frame's budget (4 ms) is interrupted, and the instance stops (0.4 doc §3, the
budget table). Three things keep a crowd inside it, all in the mod:
- at most `NPC_NEW_EACH` (2) people are claimed in one look, the next look 0.3 s later
  while more wait;
- one rig is built for each skeleton file and shared (`shape_key`), and at most one new
  rig is built in a frame (the others wait in `waiting`);
- beyond the player's, one motion-matching search runs in a frame (`NPC_SEARCHES`): a
  search walks the whole database (about 30,000 entries), and people claimed together
  searched in the same frames. A search due by its timer waits (`Player::hold_search`);
  a forced one (the first, a clip's end) does not.
- the search skips blocks of 16 entries whose bounds cannot beat the best so far (the
  same answer as comparing every entry, unit-tested; the bounds are built 128 blocks a
  frame after start, building them all in `init` ran out of its fuel).
Measured with six people and the player: before the bounds, about 0.8 ms a frame on
average and peaks of 2.6 to 3.4 ms (alone on the machine); with them, 0.8 ms and a peak
of 1.8 ms with three games running [observed: the run's exit line
`codemod[motion-overhaul] motion: ...`, nvf-play `MotionFrame::summary`; the line now
ends with each stage's mean, `prepare N us and finalize M us a frame on average`: about
two thirds is the prepare stage, 335 to 464 µs against 169 to 205 with five people,
2026-12-11].
The walk cycle's phase wraps without a loop now (`graph.rs` `wrap_phase`).

**Levels of detail (2026-12-11; core `lod.rs`).** Of the people posed, the 3 nearest the
player within 1000 units get full detail: motion matching and foot IK. One who has it
keeps it out to 1250 units and is ranked as if 250 units nearer, so two at about the same
distance do not trade it. The others get the clip graph of milestone A (no search) and no
foot IK rays; head look, aim, recoil, flinch and hit reactions stay on all of them. A
change of level fades from the last pose over 0.3 s. Each change is logged once
("full detail (motion matching, foot IK) at N units", "reduced detail (the clip graph,
no foot IK) at N units"). An actor is not sent in every motion call, so the levels'
memory of one is dropped only after 5 s unsent [observed: dropping it when a call left
one out re-logged it every frame, 2026-12-11]. Measured in the crowd smoke with five
people posed [observed: 2026-12-11]: 0.68 to 0.74 ms a frame on average and peaks of 1.7
to 1.8 ms, against 0.73 ms and 2.6 ms before; the search was already one a frame, so
most of the 135 to 155 µs per actor and frame is elsewhere (the pose's retargeting and
the finalize stage) [hypothesis: not yet split by stage]. Goodsprings put no more than
five people near the player, so `npc_count` stays 6 until a busier place measures more.
**The third level: the game's own pose** (2026-12-12; core `lod::hand_back`). Past 1700
units from the player a person's pose eases into the game's own (`vanilla_pose`, the
claims read it as input), all of it by 1900, on a smoothstep; the gameplay instance lets
the claim go at 2000 (`NPC_LET_GO`), so the game takes over a pose that already is its
own, with no pop. Logged once per person ("past 1700 units its pose eases into the
game's, all of it by 1900"). Unit test `far_people_ease_into_the_game_s_pose`; smoke
`codemod-motion-overhaul-hand-back` (Easy Pete moved 1800 units away) [observed:
2026-12-12]. [design]

**Twenty at full detail (2026-12-12).** Smoke `codemod-motion-overhaul-crowd-20` adds 14
settlers (`PlaceAtMe`) behind the crowd's six and sets `npc_count` and `npc_full_detail`
(new: how many of the nearest get full detail, default 3, 0 to 20) to 20 by the test aid
`NVF_PLAY_TEST_CODEMOD_INI`. With 19 people and the player posed, 19 at full detail: the
motion tier 1.1 to 1.2 ms a frame on average, peak 2.3 ms, 84 µs per actor and frame
(the bounds of the search and the engine's own thinning of far actors keep it far under
the 4 ms budget); the whole frame 15.0 ms on average against 15.8 with the mod posing no
one, 1% low 25.9 against 40.9 ms [observed: one run each, alone on the machine,
`NVF_PLAY_TEST_SAMPLE`'s `stress frames` line]. The engine's 16 rigs a mod (§9) left four
people without one; it is 24 now. With three games running at once the motion tier took
1.55 ms on average and peaked at 3.7 ms, near the budget, so the defaults stay 6 people
and 3 at full detail: a slower machine has not been measured. [observed; design]
Instead of trusting the setting, the mod reads `motion-types.motion-load()` (the share of
the budget its calls took the last frame, new in the engine) and sheds full detail past
75%, one person a frame, giving one back after each second under 50%, never past
`npc_full_detail` (core `lod::Shed`). Logged, at most every 2 s: "the motion budget N%
used: full detail for at most K people (setting S)". [design; values by eye]

**As built: co-op, a guest plays the host's clips** (2026-12-12). The engine's motion
channel (T§20, T§26) sends each NPC's state from the host and hands it to a guest's copy
of the mod in place of the guest's own. The state carried the simulation but not which
clip played, so a guest's copy matched clips of its own choosing and its people stepped
differently from the host's. Now the state ends with the motion-matching playback: the
clip, the time in it and the body's facing (12 bytes then, 20 with the look below; 96 in all, under the channel's 512).
On a guest the engine sends the same round's state every frame for half a second, so a
playback that is neither the one the mod wrote nor one it already followed is a new
round: the guest plays the host's clip from the host's time (an inertialized switch,
§7.4) and holds it 0.3 s with no search of its own, past the slowest round (0.27 s). The
same clip within 0.3 s of the host's time is left alone. On the host the state is always
its own, so nothing changes there (core `follow`). Logged once an actor: "plays the host's
clips (co-op): CLIP at T s". [design]

A round that finds the host on the clip the guest plays, within 0.3 s, renews the hold:
without it the guest's own search took over between rounds and switched away and back
(`Stop`, `Turn_180`, `Stop` in a second) [observed 2026-12-12, fixed]. Logged on a guest
each time a round switches its clip: "the host's clip: CLIP at T s".

Run on one machine, a host and a guest joined by `--host`/`--join` with the mod in both,
the guest standing by the fight (Sunny against Easy Pete, essential) [observed 2026-12-12]:

- The guest's copy of Easy Pete followed the host's clips through the walk, the hit
  reactions (`MM_HitReact_Back_Med_01`, `_Left_`), the balance steps
  (`M_relaxed_ragdoll_shove_stand_*`) and the get-up (`M_ragdoll_getup_walk_F`): 78 clip
  switches, each a round after the host's.
- When the host's Pete fell, the guest mirrored his rig 35 ms later ("mirrors the host's
  physical rig (4 of 18 bodies held where the host has them, the rest limp)") and let it
  go back to the animation when the host's did, 1.3 s later (T§26).
- The host's motion tier was stopped three times as the guest joined, its calls running
  35 times past the budget ("the motion budget 3522% used") while the guest's game
  loaded on the same machine; it came back within 2 s. Two games on one machine share its
  cores; a guest on its own machine would not load on the host's. [observed; hypothesis
  for two machines]

**The guest's pose stage, and looks** (2026-12-12). The owner watched the two games and
saw the guest's people not posed as the host's: looks not copied, and Sunny running ahead
while she moved sideways. Three causes, each fixed:

- The guest's copy of the mod never found NPCs the host moves: they have no walking body
  on a guest, so its search for people near the player (`actors_in_radius`) skipped them;
  Sunny played the game's own clips. The engine now lists them for code mods' spatial
  queries (`PhysState::host_drawn`, filled by the residents from the host's poses in the
  player's space; T§20).
- The pose stage (finalize) skipped every actor with no walking body, so on a guest the
  copy followed the host's clips in the prepare stage but its pose was never shown. The
  stage now takes such an actor where it is drawn, as the prepare stage does
  (`codemod_motion::actor_state`); this also poses an NPC the residents stopped walking.
- The look came from each game's own AI, which a guest does not run for the host's NPCs.
  The state now carries the look's angles after the playback (`Playback.look`, 20 bytes);
  a guest eases its look toward the host's (10 a second). Logged once an actor: "looks
  where the host's looks (co-op): N degrees to the left/right".

In the run after the fixes the guest's copy posed Pete and Sunny, followed 109 clip
switches and turned their heads to the host's looks (40° right, 33° left) [observed
2026-12-12].

Not checked: the poses frame by frame side by side (the two games' pictures are taken at
their own times). [hypothesis]

## 11. Living alongside the game

- **Suspension** (T§6.2): scripted idles, dialogue, furniture, VATS and kill-cams, death →
  the mod stops writing that actor and blends back in on resume with inertialization.
- **First person**: left to vanilla in the first version (the first-person rig is a
  separate skeleton [observed: animation.md §9.5]).
- **Other mods**: claims carry a priority; a mod that claims fewer bones (a cape, a
  bone-override mod) layers on top through the existing bone-override order.
- **Co-op**: host-authoritative motion state (T§10).

## 12. Settings (`config.toml`)

Every setting, as built (2026-12-12; `examples/codemods/motion-overhaul/config.toml`, in
its order, the order the Code Mods tab shows them):

| Key | Heading | Label | Type | Default |
|---|---|---|---|---|
| `camera_shoulder_switch` | Camera | Shoulder switch | bool | true |
| `camera_shoulder_button` | Camera | Shoulder switch button | list: D-pad left, right, up, down | D-pad left |
| `camera_lag` | Camera | Camera lag | bool | true |
| `camera_turn_lag` | Camera | Rotation lag | float 0 to 1 | 0.06 |
| `camera_follow_lag` | Camera | Follow lag | float 0 to 1 | 0.12 |
| `camera_lag_aiming` | Camera | Rotation lag while aiming | bool | false |
| `camera_aim_zoom` | Camera | Aiming zoom | float 0 to 50 | 50 |
| `crosshair_dot` | Camera | Dot crosshair | bool | true |
| `crosshair_dot_size` | Camera | Dot size | float 2 to 5 | 3 |
| `holster_sling` | Weapon sling | Sling at your side | bool | true |
| `holster_sway` | Weapon sling | Sway | float 0 to 1 | 1 |
| `holster_angle` | Weapon sling | Barrel down | float 0 to 85 | 50 |
| `holster_flare` | Weapon sling | Barrel out | float 0 to 60 | 30 |
| `holster_out` | Weapon sling | Out from the chest | float 0 to 40 | 11 |
| `holster_back` | Weapon sling | Behind the chest | float -20 to 20 | -8 |
| `holster_down` | Weapon sling | Below the chest | float -20 to 40 | 15 |
| `holster_pivot` | Weapon sling | Hanging point | float -50 to 50 | 10 |
| `aim_spine` | Aiming | Spine in the aim | float 0 to 1 | 0.5 |
| `aim_spine_aiming` | Aiming | Spine in the aim, aiming | float 0 to 1 | 0.85 |
| `aim_ahead` | Aiming | Hands ahead at a sprint | float 0 to 30 | 8 |
| `aim_turn_ahead` | Aiming | Hands ahead in a turn | float 0 to 30 | 6 |
| `recoil` | Hits and falls | Recoil | float 0 to 3 | 1 |
| `flinch` | Hits and falls | Flinch | float 0 to 3 | 0.6 |
| `hit_push` | Hits and falls | Hit push | float 0 to 60000 | 3500 |
| `stumble` | Hits and falls | Your stumble | float 0 to 3 | 1 |
| `landing_stumble` | Hits and falls | Stumble on hard landings | bool | true |
| `fall` | Hits and falls | People fall from leg hits | bool | true |
| `fall_down_pose` | Hits and falls | Lie braced when down | bool | true |
| `fall_player` | Hits and falls | You fall from leg hits | bool | false |
| `balance` | Hits and falls | Balance after hits | bool | true |
| `death_animation` | Hits and falls | Death animations | bool | true |
| `death_hold` | Hits and falls | Death length | float 0.5 to 3 | 1.5 |
| `relaxed` | Style | Relaxed style | bool | true |
| `relaxed_player` | Style | Relaxed style for you | bool | false |
| `breathing` | Style | Breathing | float 0 to 2 | 1 |
| `look_at` | Head look | Head look | bool | true |
| `look_poses` | Head look | Follow the look poses | bool | true |
| `look_yaw` | Head look | Turn either way | float 0 to 90 | 70 |
| `look_up` | Head look | Tip up | float 0 to 60 | 35 |
| `look_down` | Head look | Tip down | float 0 to 60 | 40 |
| `npc_count` | People | People animated | float 0 to 20 | 6 |
| `npc_full_detail` | People | People in full detail | float 0 to 20 | 3 |
| `npc_root_motion` | People | People move by their animation | bool | true |
| `slide` | Movement | Slide | bool | true |
| `slide_first_person` | Movement | Slide in first person | bool | true |
| `slide_sound_volume` | Movement | Slide sound volume | float 0 to 1 | 0.5 |
| `stick_walk_at` | Controller | Full walk at stick push | float 0.05 to 0.95 | 0.5 |
| `stick_run_at` | Controller | Run from stick push | float 0.1 to 1 | 0.9 |
| `stick_least` | Controller | Slowest pace | float 0 to 1 | 0.4 |
| `pad_sprint_toggle` | Controller | Sprint button toggles | bool | true |
| `debug_overlay` | Tools | Debug overlay | bool | false |

The plan's keys, where they went: `npcs` and `max-npcs-full` 20 are `npc_count` (0 to 20) and
`npc_full_detail` (0 to 20, §10); `physical-reactions` and
`reaction-strength` split into `flinch`, `hit_push`, `stumble`, `fall`, `balance` and
`death_animation`; `player-root-motion` has no switch (the player's root motion is mixed
with the capsule's speed, §7.4); foot IK has no switch (always on at full detail);
`debug-overlay` is `debug_overlay` (§13). [design]

**As built** (`examples/codemods/motion-overhaul/config.toml`): the stick's pace curve only,
`stick_walk_at` 0.5, `stick_run_at` 0.9 and `stick_least` 0.4 (`core/src/stick.rs`; the owner's settings from play, 2026-12-13, were 0.45, 0.95 and 0.35). The
engine reports the stick's push and the walk's and a full push's speeds (`intent.analog`);
the mod turns them into a pace: the walk grows with the push to `stick_walk_at`, then eases
to the run by `stick_run_at`, instead of the engine's switch at 0.6. [design]
`relaxed` (bool, default true) and `relaxed_player` (bool, default false) choose who moves
in the Relaxed style at ease (§7.2). `fall` (bool, default true) and `fall_player` (bool,
default false): a hit crippling a leg fells people, and you (§9.6). [design]

**On the settings page** (as built, 2026-12-12): every key has a `label` and a `category`,
so the pause menu's Settings › Code Mods tab lists the overhaul's settings under the
headings Camera, Weapon sling, Aiming, Hits and falls, Style, Head look, People,
Controller and Tools, in that order (`code-mods.md` §8.9). The mod's options live there, not in
the game's own tabs: the holster sling, the camera's shoulder switch and lags, and the
aiming zoom (`camera_aim_zoom`, 0 to 50 nearer than the wheel's distance, 50 by default,
sent in `movement-control.set-camera`'s `aim-zoom`). The game's Aiming camera distance row is
its own again (70 behind, 40 to 170) and shows "Set by a code mod" while the mod sets the
camera. The few game rows the mod overrides stay where they are and say so (Detached
third-person camera and its sneak and weapon-out rows, Lean, the shoulder controls). New
options go in `config.toml` with a label and a category. [design: owner 2026-12-12]

## 13. Tools

- `motion-bake import --profile P --clips C --source DIR --out BANK`: bake the
  clips a list names (built, milestone A).
- `motion-bake report` and `motion-bake preview --skeleton S.json --png`: list a
  bank, and retarget it onto a rest skeleton offline. `preview` reports the scale,
  ankle heights, the slide of planted feet and the blend's choices, and draws a
  contact sheet (built).
- `motion-bake detect`: foot contacts and sync markers into the sidecars.
- `motion-bake build`: mirror, extract features, normalise, write the database and bank
  with the schema hash.
- In game with `--codemod-dev`: the F9 tab shows per actor the trajectory, the chosen clip
  and frame, the cost per feature group, the physical state and the time spent; record and
  replay (T§6.8) to compare weights on the same input.

**As built: the debug overlay** (2026-12-12). The setting `debug_overlay` (Tools, off by
default) draws over the world through `motion-debug` (T§6.8), which shows only in
development mode (`--codemod-dev` or `NVF_CODEMOD_DEV=1`) with Mod drawings ticked on the
F9 Gizmos tab (ticked at the start). For each person the mod poses at full detail and the
player:

- the path the matching asks for (cyan): the capsule now and a third, two thirds and
  one second ahead from the simulation's prediction (§6.1), with a tick (blue) at each
  showing the heading then;
- the visible body's facing (a yellow arrow at the feet) and the simulated velocity (green,
  a second's travel);
- a label over the head: the clip with the largest weight and its weight, the level of
  detail (player, full, reduced), the style (ready or relaxed), the speed and the
  report's notes (crouching, the play rate, the arms left to the game).

People at reduced detail get the arrow, velocity and label but no path (they do not match).
Over the player, in orange: the share of the motion budget the mod used last frame and how
many people have full detail against the setting (the governor, §10). With the setting on
outside development mode the log says the overlay is on but not drawn. Nothing is drawn or
built while it is off; with it on, about 10 lines and a label a person. [design]

## 14. Milestones (follow the tier's phases)

| Mod milestone | Needs tier phase | Result |
|---|---|---|
| A. Retarget and play | M1 | Player walks with retargeted glTF clips through the fallback graph, root motion and foot IK. **Built** without root-motion clips: standing and crouched loops in 8 directions, idle to sprint, foot IK (heights), arms left to the game with a weapon drawn. Unreal's glTF exports lost the root's track; FBX exports converted with Blender keep it, which milestone B uses [observed, 2026-12-10] |
| B. Motion matching, player | M1 (+ M2 measurement) | Player locomotion by motion matching with inertialization. **Built**: 326 GASP-style root-motion clips (starts, stops, pivots, turns, sprints, crouch, jumps), a character simulation, play-rate matching and speed-mixed root motion (§6.2, §7.4); played in game 2026-12-10 |
| C. Weapons and aim | M3 events | The game's own weapon clips (owner 2026-12-12), aim offset, hand IK, timings matched. **Built**: the hands follow the game's own weapon clips by arm IK from the matched shoulders, the spine taking a share of the aim; the head looks where the camera looks, by GASP's authored look poses; shots kick the upper body and hits throw it; breathing; the holstered weapon in a sling (§8 as built) |
| D. NPCs | M3 | NPCs within budget with LOD. **Built**: people near the player posed by motion matching (6 by default, up to 20), moved by its displacement where the game's AI sends them; furniture and special idles left to the game; the nearest in full detail, the others by the clip graph without foot IK, and past 1700 units the game's own pose eased back in (§10 as built) |
| E. Physical reactions | M4 | Hit routing, stumbling, falling, getting up. **Built**: a hit looses the struck limb in the actor's physical rig, pushes it and stiffens it back into the pose (§9.5); hits play reaction clips and shove the player's step; a hit crippling a leg fells a person, who gets up by the get-up whose first pose lies as the body does (§9.6); a heavy hit staggers a person standing by GASPALS' stumbles (§9.7) |
| F. Co-op | M5 | Co-op peers agree. **Built**: a guest's copy plays the host's clips and mirrors its fallen bodies, run with two games (§10 as built) |

## 15. Risks

- **Data volume**: a good locomotion database is hundreds of clips. Licensed humanoid
  locomotion sets of that size are the bottleneck, not the code.
- **Proportions**: New Vegas bodies differ from the mannequin; foot IK, foot locking and
  validation (§4.2) decide whether retargeted clips look right.
- **Balance controller quality**: the simple controller (§9.3) stumbles convincingly but
  will not match dedicated middleware; it is tunable and replaceable.
- **Budget**: 20 actors at LOD 0 is an estimate until the M2 measurement.

## 16. References

- Daniel Holden: "Code vs Data Driven Displacement", "Spring-It-On", "Dead Blending";
  example code `orangeduck/Motion-Matching` (MIT). theorangeduck.com.
- `GuilhermeGSousa/godot-motion-matching` (MIT): feature baking, schema hash, query
  scheduling, collision-tested trajectory, root-motion synchronizers. Read 2026-12-09; see
  T§12 for what was taken from it.
- `voxell-tech/bevy_motion_matching` (MIT OR Apache-2.0): Rust data layout reference.
- Simon Clavet, "Motion Matching and The Road to Next-Gen Animation" (GDC 2016).
