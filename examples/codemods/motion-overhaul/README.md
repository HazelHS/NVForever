# Motion Overhaul (milestone A)

An API 0.4 code mod that replaces how the player moves in third person. The
player stands, walks, runs, sprints and sneaks with motion clips you provide,
blended by speed and direction. The clips are retargeted onto the game's
skeleton while the game runs. The design is in
[docs/codemods/anim-overhaul-mod.md](../../../docs/codemods/anim-overhaul-mod.md);
this is its milestone A (§15).

**No animation ships with this folder.** You bake a clip bank from glTF clips
on your own machine, and the bank stays on that machine. `.gitignore` keeps
`source/`, `package/clips/` and all build outputs out of git. Use clips you are
allowed to use in a mod: see the doc's §3 for which sources are fine.

## Parts

| Folder | What |
|---|---|
| `core/` | `motion-core`: the math, the clip-bank format, the run-time retarget and the locomotion blend. It has no dependencies, and both the mod and the bake tool use it. |
| `bake/` | `motion-bake`: reads glTF 2.0 clips through a profile and writes the bank. It also reports on a bank and previews it on a skeleton. |
| `src/` | The mod itself. |
| `profiles/` | Retarget profiles. `ue5-mannequin.toml` maps the Unreal Engine 5 mannequin skeleton onto the New Vegas human skeleton. |
| `clips-locomotion.toml` | Which clips go in the bank and what each one is for. It holds names only; the clips themselves are not here. |

## How it works

- **Bake (`motion-bake import`).** Each clip is sampled at 30 Hz and stored as
  world-space rotation changes from the source skeleton's rest pose, in a
  frame where +Y is forward and +Z is up.
  - The bank also keeps:
    - the pelvis offset;
    - the mean ground velocity, measured from the planted feet, since clips
      without root motion still work;
    - the step cycles, one per heel strike of the left foot;
    - each bone's rest direction;
    - a stance (standing or crouched) for each clip;
    - a body region (body, left arm or right arm) for each bone.
  - Nothing of any target skeleton goes into the bank.
- **Retarget (in the mod).** The engine sends the skeleton's names, parents and
  rest pose when the mod claims the player.
  - From these the mod works out:
    - which way the skeleton faces, from where its toes point;
    - its size, from the ratio of its leg length to the source's;
    - for each bone, a correction that lays its rest shape onto the source's.
      This is what puts an A-pose arm onto a T-pose arm.
  - A posed bone's world rotation is `A · D(t) · A⁻¹ · S · R_rest`, where:
    - `D(t)` is the bank's rotation change for that moment;
    - `A` turns the bank's frame into the skeleton's;
    - `S` is the rest-shape correction;
    - `R_rest` is the bone's own rest rotation.
  - The pose is written only to the mapped bones and the bones above them,
    never to the skeleton's root, which the engine places in the world.
- **Blend.** One shared step phase keeps all loops in step. The loops in use are:
  - the idle;
  - walk, run and sprint loops in up to 8 directions, or the crouched set while
    sneaking.
  - The direction picks the two nearest loops, and the speed blends between
    gaits. A slow walk plays the walk loop slower rather than mixing in the
    idle.
- **Movement.** The mod holds the player's movement and moves the capsule at
  the speed the player asks for. The loops' playback rate follows that speed,
  so the feet keep up with the ground.
- **Foot IK.** Each frame, one ray goes down under each ankle from where the
  clip puts it, and finds the ground there.
  - Each ankle is moved by the height of that ground against the ground under
    the body, up to 24 units either way. The offset is smoothed over time and
    kept in the actor's state.
  - When a foot must reach lower, the pelvis comes down by that much first.
  - Each leg then bends to reach its ankle's target: a two-bone IK on the
    thigh, calf and foot. The foot keeps its own turn.
- **What stays the game's.** The game keeps its own pose:
  - in first person;
  - in the air and in water;
  - in dialogue and scripted scenes;
  - on death and ragdoll.
  
  With a weapon drawn, the arms are left to the game's weapon clips while the
  mod poses the legs and spine.

## Bake a bank

```
cd examples/codemods/motion-overhaul
cargo build --release -p motion-bake
./target/release/motion-bake import --profile profiles/ue5-mannequin.toml \
    --clips clips-locomotion.toml --source <folder of clips> \
    --out package/clips/locomotion.nvmb
```

- **Where the tool looks for a clip.** For each `file` it tries, in order:
  `<source>/<file>/<file>.gltf`, `<source>/<file>/<file>.glb`,
  `<source>/<file>.gltf` and `<source>/<file>.glb`.
- **What it prints.** One line per clip: the measured speed, the direction of
  travel, the step cycles and the planted frames. It warns when a clip travels
  more than 30° away from the angle the list gives it.
- **FBX clips.** Convert them to glTF first, for example with Blender's
  exporter, and include the armature.
- **Other skeletons.** A skeleton other than the UE5 mannequin needs its own
  profile; copy `ue5-mannequin.toml` and change the bone names.

### Checking a bank

- `motion-bake report --bank B` lists the tracks, their regions and the clips.
- `motion-bake preview --bank B --skeleton S.json --png out.png` retargets the
  bank onto a rest skeleton and checks it:
  - It prints the scale, the forward direction and any missing bones.
  - For each clip it prints the ankle heights, and how fast the planted feet
    slide compared with the clip's own speed.
  - It prints which clips the blend picks at a few speeds.
  - It draws a contact sheet: each clip in side and front view.
  - `S.json` is `{"names": [...], "parents": [...], "rest": [{"rot": [x,y,z,w],
    "pos": [x,y,z]}, ...]}`, holding the rest pose local to each bone's parent,
    in game axes. That is the same as the engine's `skeleton-info`.

## Build and run

```
fnvtool codemod build examples/codemods/motion-overhaul
nvforever --play --codemod examples/codemods/motion-overhaul
```

The smoke scenario `codemod-motion-overhaul` covers it. It needs a baked bank
and `NVF_SMOKE_CODEMOD_MOTION_OVERHAUL=1`, and it saves screenshots to
`target/smoke/motion-overhaul-*.png`.

## Limits (milestone A)

- **Player only.** NPCs are milestone D.
- **No starts, stops, turns in place or pivots.** The loops blend in and out.
  Those clips need root motion in the bake. The glTF exports used so far lost it:
  their root is still in both position and yaw. A turn clip's planted foot never
  turns, and its pivot foot ends where it began [observed: `M_Neutral_Stand_Turn_090_L`,
  2026-12-10]. Start and stop clips slide their feet in place, so their travel could
  be rebuilt from the planted feet, but their heading change cannot. Exports that
  keep the root's track are needed before these clips can be used.
- **Foot IK is height only.** The feet do not turn to match a slope's angle.
  It has only been seen on flat ground so far.
- **Weapon handling is the game's.** The arms are the game's while a weapon is
  drawn. The mod's own weapon overlay and aim offset are milestone C.
- **Small bank.** The bank is read once, when the motion instance starts. A
  bank of 30 clips is about 2.7 MB.
