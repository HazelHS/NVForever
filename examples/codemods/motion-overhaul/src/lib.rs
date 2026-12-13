// SPDX-License-Identifier: MIT OR Apache-2.0
//! Motion overhaul, milestone A (docs/codemods/anim-overhaul-mod.md §14): the
//! player's body is posed from the baked clip bank through the fallback
//! locomotion graph (standing and crouched), retargeted at run time onto
//! whatever skeleton the engine reports, and the player's movement is driven by
//! the mod through a character simulation (`motion_core::sim`): the capsule
//! speeds up, slows down and turns with inertia, the visible body trails the
//! heading and leans with the acceleration, and standing and crouching blend.
//! With motion matching, a jump plays its take-off, the fall loop and a landing
//! fitted to the pace and the drop, each blended in from the pose shown. In
//! water, in first person and while the engine holds the pose (dialogue, death,
//! ragdoll), and in the air without the jump clips, the game's own pose and
//! movement show; with a weapon drawn the hands go where the game's weapon clips
//! hold them, the arms reaching by IK from the matched shoulders and the spine
//! bending part way into the aim.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use motion_core::air;
use motion_core::balance;
use motion_core::death;
use motion_core::fall;
use motion_core::follow::{self, Follow, Playback};
use motion_core::bank::{Bank, Clip, Gait, Stance};
use motion_core::breath::Breath;
use motion_core::graph::{Blend, LocoState, Locomotion};
use motion_core::kick::{self, Kick};
use motion_core::lock::FootLock;
use motion_core::lod;
use motion_core::look::{self as look_mod, Look, LookLimits, LookSet, Offsets};
use motion_core::math::{QAccum, Q, V3};
use motion_core::mm::{self, Ahead, Database, Player, Style, AHEAD_SECONDS};
use motion_core::react::{self, Reaction};
use motion_core::retarget::{Adjust, AimSet, Rig, Skeleton};
use motion_core::sim::{self, Sim};
use motion_core::stick::Curve;
use motion_core::stumble::{self, Path};
use motion_core::traverse::{self, Beyond, Crossing, Kind, Sight, Timing};
use nvforever_codemod::config;
use nvforever_codemod::v02::spatial_query;
use nvforever_codemod::{actors, events, refs, Event};
use nvforever_codemod::export_codemod_v04;
use nvforever_codemod::log::{self, Level};
use nvforever_codemod::types::{Quat, Vec3};
use nvforever_codemod::v04::{
    anim_assets, motion_debug, motion_types, movement_control, physical_rig, pose_control, spatial_batch, ActionFlags, BodyMode, MotorTarget, Rgba,
    ActorFrameIn, ActorPost, AnimEvent, BonePose, ClaimBones, ClaimSpec, CodeModV04, FrameFlags, MotionOut,
    HolsterSpec, MovementClaim, SlingAnchor, PoseOut, QueryMask, Ray, CameraSpec, ShoulderButton, RootMotionMode, SkeletonInfo, SpeedClass, SprintMode, Stance as GameStance,
    TurnMode, HitInfo, ViewOffset,
};

/// The player's reference.
const PLAYER: u32 = 0x14;
/// The bank inside the mod's package (baked by motion-bake; README.md).
const BANK: &str = "package/clips/locomotion.nvmb";
/// Seconds a report must stand before the log says the next one.
const REPORT_EVERY: f32 = 2.0;
/// Foot IK: how far a foot may be moved to meet the ground, game units, and
/// how fast its offset follows the ground found under it, per second.
const MAX_FOOT_LIFT: f32 = 24.0;
const FOOT_FOLLOW: f32 = 12.0;
/// Ground rays start this far above the body's feet and end this far below.
const RAY_ABOVE: f32 = 40.0;
const RAY_BELOW: f32 = 60.0;
/// With motion matching the clips carry their own leaning: the simulation's lean
/// is scaled down by this.
const MM_LEAN: f32 = 0.5;
/// Game units a metre before a skeleton is known (the male skeleton's, about).
const DEFAULT_SCALE: f32 = 75.0;
/// A turn is watched from this many degrees of body lag until under the last.
const TURN_FROM: f32 = 15.0;
const TURN_UNTIL: f32 = 3.0;
/// A speed change is watched from this gap to the wanted speed (units/s) until
/// under the second.
const SPEED_FROM: f32 = 40.0;
const SPEED_UNTIL: f32 = 6.0;
/// The capsule counts as stopped (a wall, a rock) when it covered less than this
/// share of a move of at least `BLOCKED_FROM` units.
const BLOCKED_SHARE: f32 = 0.7;
const BLOCKED_FROM: f32 = 0.5;
/// Frames longer than this (a hitch) are not judged.
const BLOCKED_DT: f32 = 0.1;
/// Under `ROOT_UNTIL` units/s the playing clip's root carries up to
/// `ROOT_SHARE` of the capsule's move, less the faster (all of it the
/// simulation's from there) [design: slow moves follow the feet, fast ones the
/// simulation's response].
const ROOT_SHARE: f32 = 0.8;
const ROOT_UNTIL: f32 = 220.0;

/// Seconds between reads of the mod's settings (config.toml).
const SETTINGS_EVERY: f32 = 1.0;
/// With a weapon drawn, the spine bones that bend a share of the way into the
/// game's aim (lowest first; the last found is the chest the hands hang from),
/// and each arm's upper arm, forearm and hand, reaching by IK for where the
/// game's weapon clips hold the hands [design: docs/codemods/anim-overhaul-mod.md §8].
const AIM_SPINE_BONES: [&str; 3] = ["Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2"];
const AIM_ARMS: [[&str; 3]; 2] = [
    ["Bip01 R UpperArm", "Bip01 R Forearm", "Bip01 R Hand"],
    ["Bip01 L UpperArm", "Bip01 L Forearm", "Bip01 L Hand"],
];
/// Seconds between two lines on full detail shed under the motion budget.
const SHED_TELL_EVERY: f32 = 2.0;
/// The settings' lines logged in one motion call, at most (the call's whole
/// budget is 16 lines).
const SAID_EACH: usize = 6;
/// Seconds to ease the aim in on a draw and out on a holster.
const AIM_EASE: f32 = 0.25;
/// Weapon types held in one hand whose left arm swings with the body while
/// the gun is neither aimed nor reloaded [design: owner 2026-12-13, "the arm
/// should swing and move more with the motion matching animations except for
/// aiming and reloading"].
const ONE_HANDED_GUNS: [&str; 1] = ["1hp"];

/// A weapon held in both hands: the two-handed stances (`2hr` rifles, `2ha`
/// automatics, `2hh` heavy weapons, `2hl` launchers, `2hm` melee).
fn two_handed(weapon_type: &str) -> bool {
    weapon_type.starts_with("2h")
}
/// A reload the engine told without a time holds the left arm this long (s).
const RELOAD_DEFAULT: f32 = 2.0;
/// The default share of the game's aim bend the spine takes (config
/// `aim_spine`): 0 keeps the gait's spine, 1 is the game's chest; and while
/// aiming (`aim_spine_aiming`), when the chest turns into the camera's way.
const AIM_SPINE: f32 = 0.5;
const AIM_SPINE_AIMING: f32 = 0.85;
/// How far the hands are moved out ahead of the body at a sprint (config
/// `aim_ahead`, game units), from nothing at [`AHEAD_FROM`] units/s to all of
/// it at [`AHEAD_FULL`], so a body leaning into a run does not swallow the
/// weapon [design: owner 2026-12-10, a handgun looked behind the chest at a
/// sprint].
const AIM_AHEAD: f32 = 8.0;
/// More out ahead in a turn (config `aim_turn_ahead`, units), by how far the
/// body trails or leads the capsule's heading, all of it from [`TURN_FULL`]
/// radians [design: owner 2026-12-10, the gun hand went behind the shoulder
/// turning right at a run].
const AIM_TURN_AHEAD: f32 = 6.0;
/// A right turn moves them this many times as far: the body trails to the
/// left of the capsule's heading and its turn draws the right hand, the
/// weapon's, back across the chest [design: owner 2026-12-13, "the right
/// hand IK during sharp and fast right turns needs to be moved forward again
/// a bit more"].
const AIM_RIGHT_TURN: f32 = 1.75;
/// The head look's bones from the neck up and the share of the turn each takes
/// (made to sum to 1 over those found), measured in the chest's frame.
const LOOK_CHAIN: [(&str, f32); 3] = [("Bip01 Neck", 0.2), ("Bip01 Neck1", 0.3), ("Bip01 Head", 0.5)];
const LOOK_CHEST: [&str; 2] = ["Bip01 Spine2", "Bip01 Spine1"];
/// The share of a look's chest turn the upper arms do not follow: they hang
/// from the shoulders the look turns, but swing as the walk swings them, not
/// out from the hips [design: owner's play 2026-12-12, the arms swung out
/// with the chest as people turned to look; by eye].
const LOOK_ARMS_KEEP: f32 = 0.85;
const LOOK_ARMS: [&str; 2] = ["Bip01 L UpperArm", "Bip01 R UpperArm"];
/// The clavicles, which hang from the neck in the game's skeleton
/// [observed: "Bip01 L Clavicle"'s parent is "Bip01 Neck", crowd smoke
/// 2026-12-12]: a look turns them with the chest, not the neck (the neck's
/// turn rocked one shoulder down by up to 4 units in a 30 degree look; the
/// owner's play 2026-12-12, the shoulders tilted up and down).
const LOOK_CLAVICLES: [&str; 2] = ["Bip01 L Clavicle", "Bip01 R Clavicle"];
/// The bones GASP's look offsets turn: the spine's, then the neck and head.
const OFFSET_SPINE: [&str; 3] = ["Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2"];
const OFFSET_HEAD: [&str; 3] = ["Bip01 Neck", "Bip01 Neck1", "Bip01 Head"];
/// The bones the breathing moves, and which of them are the clavicles
/// (left alone while the hands hold a weapon).
const BREATH_BONES: [(&str, bool); 7] = [
    ("Bip01 Spine", false),
    ("Bip01 Spine1", false),
    ("Bip01 Spine2", false),
    ("Bip01 Neck", false),
    ("Bip01 Head", false),
    ("Bip01 L Clavicle", true),
    ("Bip01 R Clavicle", true),
];
/// Exertion past which a body is logged out of breath, and under which it
/// has caught it again.
const BREATH_OUT: f32 = 0.7;
const BREATH_BACK: f32 = 0.2;
/// Where in each held look-offset clip its pose is read (seconds).
const OFFSET_AT: f32 = 0.2;
/// The spine bones a shot's kick tips back, lowest first, with their shares.
const KICK_SPINE: [(&str, f32); 3] = [("Bip01 Spine", 0.2), ("Bip01 Spine1", 0.3), ("Bip01 Spine2", 0.5)];
/// A shot's sideways kick against its upward one, at most (either way).
const KICK_SIDE: f32 = 0.3;
const TURN_FULL: f32 = 0.5;
const AHEAD_FROM: f32 = 150.0;
const AHEAD_FULL: f32 = 550.0;

/// Airborne: a rise faster than this (units/s) is a jump, not a step off a ledge.
const JUMP_RISE: f32 = 60.0;
/// Off the ground without a jump this long, or falling faster than
/// `FALL_FROM`, is a fall; shorter is a bump in the ground.
const AIR_GRACE: f32 = 0.15;
/// Past the grace a fall also needs the capsule sinking this fast (units/s),
/// or to stay off the ground `AIR_LONG`: people standing still by a wall or on
/// a slope were told off the ground for 0.3 s at 0 units/s down and played a
/// fall and a landing [observed: the owner's play, 2026-12-12, 8 times].
const AIR_SINK: f32 = 40.0;
const AIR_LONG: f32 = 0.5;
/// A jump pressed this many seconds before leaving the ground counts as one.
const JUMP_RECENT: f32 = 0.3;
/// Ground speeds (units/s) at which the jump and landing clips go from the
/// standing ones to the walk's, the run's and the sprint's.
const AIR_GAITS: [f32; 3] = [60.0, 230.0, 400.0];
/// A landing this fast downwards (units/s) is a heavy one.
const HEAVY_LANDING: f32 = 650.0;
/// Landing this fast downwards (units/s) carried at a walk or more, the body
/// stumbles forward to catch itself (GASPALS' `Jump_F_Land_Stumble`), played
/// out, its root carrying the capsule: about the height the game's falls
/// start to hurt from [design: values by eye].
const HARD_LANDING: f32 = 850.0;
/// Seconds of a landing stumble held before matching takes over: GASPALS'
/// run on 3.3 s and 14 m; the first steps catch the fall [design: by eye].
const LAND_STUMBLE_HOLD: f32 = 1.4;
/// A fall this long (seconds in the air) and this fast downwards (units/s)
/// flails (GASPALS' `M_Neutral_Flail`): past any jump's [design: by eye; a
/// sprint jump lands within 0.9 s, observed smoke air].
const FLAIL_AFTER: f32 = 0.9;
const FLAIL_FROM: f32 = 700.0;
/// Seconds a landing holds the body after it touches down, before motion
/// matching goes on (standing, moving): a standing one plays its whole
/// settling, a moving one hands back to the stride.
const LAND_HOLD: [f32; 2] = [0.7, 0.3];
/// A take-off starts this long before the clip leaves the ground (its push),
/// and shows for at most `RISE_HOLD` before the fall loop, or until the
/// capsule falls faster than `FALL_FROM` (units/s).
const TAKEOFF_LEAD: f32 = 0.08;
const RISE_HOLD: f32 = 0.45;
const FALL_FROM: f32 = 150.0;
/// A landing starts this long before the clip touches down.
const TOUCHDOWN_LEAD: f32 = 0.03;

/// A jump clip and the second it starts from.
type AirClip = Option<(u32, f32)>;

/// Slides: crouching while moving at a sprint's pace slides on, the speed
/// carried and worn down by friction, steered a little by the stick, then gets
/// up into a crouch or a stand, still or moving [design: owner 2026-12-10, a
/// slide to dash into cover].
/// The least speed that slides (units/s; a run is under it) [design].
const SLIDE_FROM: f32 = 400.0;
/// Friction, units/s², and the speed at which the slide ends (units/s).
const SLIDE_FRICTION: f32 = 260.0;
const SLIDE_UNTIL: f32 = 170.0;
/// The longest a slide lasts, seconds.
const SLIDE_MOST: f32 = 1.6;
/// How fast the stick turns a slide, radians a second.
const SLIDE_STEER: f32 = 0.8;
/// Where the way in starts (seconds: its running steps cut, the drop kept) and
/// how long it plays before the loop [observed: the clip's hips drop from
/// 0.7 s to 1.0 s, motion-bake report --frames, 2026-12-10].
const SLIDE_INTO_FROM: f32 = 0.65;
const SLIDE_INTO_FOR: f32 = 0.4;
/// How long each way out holds before matching takes over: to a crouch still,
/// to a crouch moving, to a stand still, to a run (the hips are up by then)
/// [observed: as above].
const SLIDE_OUT_HOLD: [f32; 4] = [0.6, 0.45, 1.0, 0.65];
/// A hit's push against a shot's: the engine's `force` (the struck part's
/// change of speed, units/s: a shot 140, a melee blow 220, a power attack
/// 352 [observed: engine combat.rs SHOT_PUSH, MELEE_PUSH, POWER_PUSH]) over a
/// shot's, kept within 0.5 to 3; 1 when the engine sends none (the player's
/// hits) [design].
const HIT_FORCE_SHOT: f32 = 140.0;
fn hit_share(force: f32) -> f32 {
    if force.is_finite() && force > 0.0 {
        (force / HIT_FORCE_SHOT).clamp(0.5, 3.0)
    } else {
        1.0
    }
}

/// After a hit the body reacts to, seconds before another hit moves it again
/// (unless it cripples) [design: owner 2026-12-13, "able to be triggered
/// multiple times as the player takes repeated hits, there should be a cool
/// down for it"].
const FLINCH_REST: f32 = 1.0;

/// How long a chosen get-up may wait to start before the log says why.
const RISE_WAIT_TOLD: f32 = 0.5;

/// The flinch's and the hit push's defaults (config `flinch`, `hit_push`):
/// 1 and 6000 looked too strong [observed: the owner's play, 2026-12-13].
const FLINCH_DEFAULT: f32 = 0.6;
const HIT_PUSH_DEFAULT: f32 = 3500.0;
/// Finalize calls a loosened rig may miss (its person not posed: in a
/// conversation, held by a script, out of range) before it is made
/// kinematic again: else its limbs stay loose [observed: the owner's play,
/// 2026-12-13, "the flinch doesn't disable"].
const REACT_MISSED_MAX: u32 = 5;

/// Foot locking's holds counted before an actor's are logged.
const LOCK_TOLD_AT: u32 = 20;

/// How long a slide may be off the ground (a bump, a dip at speed) before the
/// air takes it, seconds [design; observed: a first-person slide downhill in
/// Goodsprings left the ground for a frame at 220 units/s, smoke 2026-12-12].
const SLIDE_AIR_GRACE: f32 = 0.2;
/// A push below this (units/s) gets up still.
const SLIDE_OUT_MOVING: f32 = 40.0;
/// The slide's sound in the mod's folder (yours to add: a .wav or .ogg; none
/// there, the slide is silent), its volume by default (config
/// `slide_sound_volume`), its distances (units: full to `min`, silent past
/// `max`), and the fade when the slide ends before it does, seconds [design:
/// owner 2026-12-13, a sound of their own for the slide].
const SLIDE_SOUND: &str = "assets/audio/slide.wav";
// 0.8 until 2026-12-13 (the owner: "slightly too loud compared to foot steps").
const SLIDE_SOUND_VOLUME: f32 = 0.5;
const SLIDE_SOUND_REACH: [f32; 2] = [150.0, 2500.0];
const SLIDE_SOUND_FADE: f32 = 0.25;

/// The player's slide sound: its volume (config `slide_sound_volume`, 0 for
/// none), the sound playing and, once the slide is over, the seconds its fade
/// has left, and whether a failure to play it was logged.
#[derive(Default)]
struct SlideSound {
    volume: f32,
    playing: Option<(nvforever_codemod::v02::modifier_types::OwnedHandle, Option<f32>)>,
    warned: bool,
}

impl SlideSound {
    /// The player's slide begins: its sound from the start (one still
    /// fading stops).
    fn start(&mut self) {
        use nvforever_codemod::v02::audio_3d;
        if let Some((old, _)) = self.playing.take() {
            let _ = audio_3d::stop_sound(old);
        }
        if self.volume <= 0.0 {
            return;
        }
        let source = audio_3d::SoundSource::Asset(SLIDE_SOUND.into());
        let [near, far] = SLIDE_SOUND_REACH;
        match audio_3d::attach_sound_to_ref(&source, PLAYER, self.volume, 1.0, near, far, false) {
            Ok(handle) => {
                info(&format!("motion-overhaul: slide sound {SLIDE_SOUND} at {:.0}%", self.volume * 100.0));
                self.playing = Some((handle, None));
            }
            Err(e) => {
                if !self.warned {
                    self.warned = true;
                    warn(&format!("motion-overhaul: the slide is silent: {}", e.message));
                }
            }
        }
    }

    /// Each of the player's frames: once the slide is over its sound fades
    /// out and stops.
    fn step(&mut self, sliding: bool, dt: f32) {
        use nvforever_codemod::v02::audio_3d;
        let Some((handle, fade)) = self.playing.as_mut() else { return };
        if sliding && fade.is_none() {
            return;
        }
        let left = fade.get_or_insert(SLIDE_SOUND_FADE);
        *left -= dt;
        if *left <= 0.0 {
            let (handle, _) = self.playing.take().unwrap();
            let _ = audio_3d::stop_sound(handle);
        } else {
            let share = *left / SLIDE_SOUND_FADE;
            let _ = audio_3d::update_sound(*handle, self.volume * share, 1.0, None);
        }
    }
}

/// A first-person slide's dip of the view below the crouch's eye (units), its
/// roll (radians, to the right) and how fast it comes and goes (seconds to
/// about two thirds) [design: GASP's slide lowers and tilts the camera with
/// the body; values to be judged by eye].
const SLIDE_VIEW_DROP: f32 = 14.0;
const SLIDE_VIEW_ROLL: f32 = 0.07;
const SLIDE_VIEW_EASE: f32 = 0.12;

/// The first-person slide's view share this frame (0 to 1), easing toward 1
/// while it slides and back to 0 after.
fn slide_view_share(share: f32, sliding: bool, dt: f32) -> f32 {
    let target = if sliding { 1.0 } else { 0.0 };
    let k = 1.0 - (-dt / SLIDE_VIEW_EASE).exp();
    let s = share + (target - share) * k;
    if s < 1e-3 { 0.0 } else { s }
}

#[derive(Default)]
struct SlideClips {
    into: Option<u32>,
    looped: Option<u32>,
    /// To a crouch still, to a crouch moving, to a stand still, to a run.
    out: [Option<u32>; 4],
}

impl SlideClips {
    fn new(bank: &Bank) -> SlideClips {
        let find = |part: &str| {
            bank.clips
                .iter()
                .position(|c| c.gait == Gait::Air && c.name.contains(part))
                .map(|i| i as u32)
        };
        SlideClips {
            into: find("Slide_KneesOut_Into_Lfoot"),
            looped: find("Slide_KneesOut_Loop"),
            out: [
                "Slide_KneesOut_Out_Idle_Crouch",
                "Slide_KneesOut_Out_Moving_Crouch",
                "Slide_KneesOut_Out_Idle_Stand",
                "Slide_KneesOut_Out_Moving_Run",
            ]
            .map(find),
        }
    }

    fn ready(&self) -> bool {
        self.into.is_some() && self.looped.is_some() && self.out.iter().all(Option::is_some)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SlidePhase {
    #[default]
    None,
    Into,
    Loop,
}

#[derive(Default)]
struct Slide {
    phase: SlidePhase,
    /// Begun in first person (no clips: the game's view shows it); a change
    /// of view ends it.
    first_person: bool,
    time: f32,
    /// Units/s, and the world direction (x, y) it goes.
    speed: f32,
    dir: [f32; 2],
    /// Crouched last frame (a slide starts on the crouch).
    was_sneak: bool,
    /// Seconds off the ground so far.
    air: f32,
}

/// A frame of the slide (`sneaking` the game's crouch, `vel` the body's
/// velocity, `wanted` the push): the velocity the capsule slides at while it
/// slides, and the lines to log. In third person each part is a clip
/// `player` holds (`shown`); in first person (`shown` None) the slide only
/// carries the capsule, the game's view showing it.
#[allow(clippy::too_many_arguments)]
fn slide_step(
    slide: &mut Slide,
    shown: Option<&mut Player>,
    bank: &Bank,
    clips: &SlideClips,
    sneaking: bool,
    vel: [f32; 2],
    wanted: [f32; 2],
    grounded: bool,
    dt: f32,
) -> (Option<[f32; 2]>, Option<String>) {
    let crouched = sneaking && !slide.was_sneak;
    slide.was_sneak = sneaking;
    let first_person = shown.is_none();
    let name = |c: u32| bank.clips[c as usize].name.clone();
    let mut player = shown;
    if slide.phase != SlidePhase::None && slide.first_person != first_person {
        // The view changed: the slide's clips are not (or no longer) shown.
        slide.phase = SlidePhase::None;
        return (None, Some("slide: over, the view changed".into()));
    }
    match slide.phase {
        SlidePhase::None => {
            let speed = length(vel);
            let into = match (clips.into, clips.ready()) {
                (Some(into), true) => Some(into),
                _ if first_person => None,
                _ => return (None, None),
            };
            if !(crouched && grounded && speed >= SLIDE_FROM) {
                return (None, None);
            }
            *slide = Slide {
                phase: SlidePhase::Into,
                first_person,
                time: 0.0,
                speed,
                dir: [vel[0] / speed, vel[1] / speed],
                was_sneak: true,
                air: 0.0,
            };
            let line = match (player.as_deref_mut(), into) {
                (Some(p), Some(into)) => {
                    p.play(bank, into, SLIDE_INTO_FROM, f32::MAX);
                    format!("slide at {speed:.0} units/s: {}", name(into))
                }
                _ => format!("slide at {speed:.0} units/s (first person)"),
            };
            (Some(vel), Some(line))
        }
        SlidePhase::Into | SlidePhase::Loop => {
            slide.time += dt;
            slide.air = if grounded { 0.0 } else { slide.air + dt };
            if slide.air > SLIDE_AIR_GRACE {
                // Off an edge: the air takes it from here.
                slide.phase = SlidePhase::None;
                return (None, Some("slide: off the ground".into()));
            }
            slide.speed = (slide.speed - SLIDE_FRICTION * dt).max(0.0);
            // The stick turns it a little.
            let push = length(wanted);
            if push > 1.0 {
                let (from, to) = (slide.dir[1].atan2(slide.dir[0]), wanted[1].atan2(wanted[0]));
                let most = SLIDE_STEER * dt;
                let turn = sim::wrap(to - from).clamp(-most, most);
                let a = from + turn;
                slide.dir = [a.cos(), a.sin()];
            }
            if slide.phase == SlidePhase::Into && slide.time >= SLIDE_INTO_FOR {
                if let (Some(p), Some(l)) = (player.as_deref_mut(), clips.looped) {
                    p.play(bank, l, 0.0, f32::MAX);
                }
                slide.phase = SlidePhase::Loop;
            }
            // In the air the game's stance is not a crouch: only a stand on
            // the ground ends it.
            let stood = !sneaking && grounded;
            if slide.speed <= SLIDE_UNTIL || slide.time >= SLIDE_MOST || stood {
                let way = usize::from(push > SLIDE_OUT_MOVING) + 2 * usize::from(stood);
                slide.phase = SlidePhase::None;
                let over = format!("slide over after {:.2} s at {:.0} units/s", slide.time, slide.speed);
                let line = match (player, clips.out[way]) {
                    (Some(p), Some(c)) => {
                        p.play(bank, c, 0.0, SLIDE_OUT_HOLD[way]);
                        Some(format!("{over}: {}", name(c)))
                    }
                    (Some(_), None) => None,
                    (None, _) => Some(format!("{over} (first person)")),
                };
                return (None, line);
            }
            (Some([slide.dir[0] * slide.speed, slide.dir[1] * slide.speed]), None)
        }
    }
}

/// Traversal (core `traverse`): jumping at an obstacle crosses it (a hurdle, a
/// vault, a mantle onto a ledge), and a sprint hurdles or vaults one by itself
/// [design: owner 2026-12-10].
/// A sprint this fast (units/s) crosses with no jump [design].
const CROSS_AUTO_FROM: f32 = 430.0;
/// Walking from this pace, running from this (units/s): the clip's gait.
const CROSS_GAIT: [f32; 2] = [40.0, 250.0];
/// A jump crosses a face this much (source metres) farther than the clip's
/// whole run-up, the run-up stretched.
const CROSS_EXTRA: f32 = 0.6;
/// How long the clip holds once over (hurdle, vault, mantle), seconds.
const CROSS_HOLD: [f32; 3] = [0.25, 0.2, 0.35];
/// After a crossing, a sprint crosses nothing for this long (seconds).
const CROSS_REST: f32 = 0.15;
const KINDS: [Kind; 3] = [Kind::Hurdle, Kind::Vault, Kind::Mantle];

/// The hit reactions: by the side the hit came from (front, back, left,
/// right) and its weight (light, medium, heavy), each a list of variants.
#[derive(Default)]
struct HitReacts {
    clips: [[Vec<u32>; 3]; 4],
    /// The stumbles by the side the hit comes from (GASPALS'
    /// `M_relaxed_ragdoll_shove_stand_{F,B,L,R}_V`, the one shoved): a heavy
    /// hit on someone standing staggers them a step or two.
    stumbles: [Option<u32>; 4],
}

/// The stumble clips' side letters, in [`HIT_SIDES`]' order.
const STUMBLE_SIDES: [&str; 4] = ["F", "B", "L", "R"];

const HIT_SIDES: [&str; 4] = ["Front", "Back", "Left", "Right"];
const HIT_WEIGHTS: [&str; 3] = ["Lgt", "Med", "Hvy"];
/// Under this ground speed (units/s) a hit plays a reaction clip; faster,
/// the step is shoved instead (`stumble`). A reaction lets a move take over
/// after `HIT_REACT_MIN` seconds, and leaves its last `IDLE_BREAK_TAIL` to
/// matching [design; by eye].
const HIT_REACT_UNDER: f32 = 150.0;
const HIT_REACT_MIN: f32 = 0.35;
/// While a hit's reaction clip plays with a weapon drawn, the aim's share:
/// the arms and the weapon ride the clip's flinch part way, then the aim eases
/// back [design: owner 2026-12-12, "during flinching the arms need some
/// additional blend"].
const HIT_AIM: f32 = 0.5;
/// The flinch spring's share while a reaction clip plays (the clip flinches
/// too; the two at full looked overdone) [design: owner 2026-12-12].
const HIT_FLINCH_WITH_CLIP: f32 = 0.5;
/// The flinch spring's share while aiming: the aimed gun moves with the
/// chest, so a full flinch throws the sights far off [design: owner
/// 2026-12-13, a flinch while aiming a two-handed gun "looks very
/// irregular"].
const HIT_FLINCH_AIMING: f32 = 0.5;
/// The flinch spring's share for an actor holding a two-handed weapon, which
/// the physical push leaves alone: the spring is the whole flinch of its torso
/// and head, so it is larger [design: owner 2026-12-13, the flinch "should
/// mostly if not entirely ignore the arms"]. With the push, the arms' bodies
/// were thrown off the grip (a left hand 123 degrees off the pose, the rifle
/// pointing at the sky a tenth of a second on); left out of the push, the
/// arms' bodies, posed from their bones a frame late, dragged the loose spine
/// 52 units [observed: smoke `codemod-motion-overhaul-flinch-two-handed`,
/// 2026-12-13].
const HIT_FLINCH_TWO_HANDED: f32 = 3.0;

impl HitReacts {
    fn new(bank: &Bank) -> HitReacts {
        let mut r = HitReacts::default();
        for (i, c) in bank.clips.iter().enumerate() {
            if c.gait == Gait::Air && c.name.contains("shove_stand_") {
                if let Some(s) = STUMBLE_SIDES.iter().position(|s| c.name.ends_with(&format!("_{s}_V"))) {
                    r.stumbles[s] = Some(i as u32);
                }
                continue;
            }
            if c.gait != Gait::Air || !c.name.contains("HitReact_") {
                continue;
            }
            let side = HIT_SIDES.iter().position(|s| c.name.contains(&format!("_{s}_")));
            let weight = HIT_WEIGHTS.iter().position(|w| c.name.contains(&format!("_{w}_")));
            if let (Some(s), Some(w)) = (side, weight) {
                r.clips[s][w].push(i as u32);
            }
        }
        r
    }

    fn count(&self) -> usize {
        self.clips.iter().flatten().map(Vec::len).sum()
    }

    /// A clip for a hit from `side` of `weight`, the nearest lighter weight
    /// when the side has none of it, the `n`th variant.
    fn pick(&self, side: usize, weight: usize, n: usize) -> Option<u32> {
        (0..=weight).rev().find_map(|w| {
            let v = &self.clips[side][w];
            (!v.is_empty()).then(|| v[n % v.len()])
        })
    }
}

/// The side a hit came from, from the way it travels in the body's frame
/// (right, forward): travelling back, it came from the front.
fn hit_side(travel: [f32; 2]) -> usize {
    let [right, forward] = travel;
    if forward.abs() >= right.abs() {
        if forward <= 0.0 { 0 } else { 1 }
    } else if right >= 0.0 {
        2
    } else {
        3
    }
}

/// How a stumble began ([`start_stumble`]).
enum Stumbled {
    /// The step plays; the line to log.
    Steps(String),
    /// A wall is already there: no step.
    Blocked,
    /// No ground on the way: the body goes over it as a fall.
    Ledge,
    /// No stumble clip for the side.
    NoClip,
}

/// Heights a stumble's way is checked at (units above the feet), how many
/// points along it look for the ground, and how far below the feet they look.
const STUMBLE_PROBE_UP: f32 = 40.0;
const STUMBLE_PROBE_POINTS: usize = 3;

/// Starts a stumble (§9.7): the clips of the two sides nearest the way the
/// push goes, mixed (`stumble::side_mix`); the step's reach and pace by the
/// push's `share` (1 a shot's ordinary push); and the ground along the way
/// looked at first: a wall shortens the step or leaves none, no ground falls.
/// `travel` is the push's way in the body's frame, `way` the same in the
/// world, `at` the feet.
#[allow(clippy::too_many_arguments)]
fn start_stumble(
    player: &mut Player,
    bank: &Bank,
    reacts: &HitReacts,
    actor: u32,
    travel: [f32; 2],
    way: [f32; 2],
    share: f32,
    at: Vec3,
    scale: f32,
) -> Stumbled {
    let (main, other, w) = stumble::side_mix(travel);
    let Some(c) = reacts.stumbles[main] else { return Stumbled::NoClip };
    let mix = reacts.stumbles[other].filter(|_| w > 0.02).map(|o| (o, w));
    let (reach, rate) = stumble::reach_and_rate(share);
    // How far the step goes, from the clips' roots (source metres).
    let travel_of = |clip: u32| {
        let k = &bank.clips[clip as usize];
        let (a, b) = (mm::place_at_time(k, 0.0), mm::place_at_time(k, (k.length() - IDLE_BREAK_TAIL).max(0.0)));
        (b.x - a.x).hypot(b.y - a.y)
    };
    let metres = match mix {
        Some((o, w)) => travel_of(c) + (travel_of(o) - travel_of(c)) * w,
        None => travel_of(c),
    };
    let length = metres * reach * scale;
    let n = way[0].hypot(way[1]);
    let path = if n > 1e-4 && length > 1.0 {
        let d = [way[0] / n, way[1] / n];
        let up = at.z + STUMBLE_PROBE_UP;
        let point = |t: f32, z: f32| Vec3 { x: at.x + d[0] * t, y: at.y + d[1] * t, z };
        let ray = |from: Vec3, to: Vec3| Ray { from, to, mask: QueryMask::STATICS | QueryMask::TERRAIN, ignore_actor: actor };
        let mut rays = vec![ray(point(0.0, up), point(length + stumble::WALL_MARGIN, up))];
        for i in 0..STUMBLE_PROBE_POINTS {
            let t = (i as f32 + 1.0) / STUMBLE_PROBE_POINTS as f32 * length;
            rays.push(ray(point(t, up), point(t, at.z - stumble::LEDGE_DROP - 10.0)));
        }
        let hits = spatial_batch::raycast_batch(&rays);
        let wall = hits.first().copied().flatten().map(|h| h.distance);
        let drops: Vec<Option<f32>> = hits.iter().skip(1).map(|h| h.map(|h| at.z - h.point.z)).collect();
        stumble::path(length, wall, &drops)
    } else {
        Path::Clear
    };
    let (reach, cut) = match path {
        Path::Clear => (reach, None),
        Path::Short(s) => (reach * s, Some(s)),
        Path::Blocked => return Stumbled::Blocked,
        Path::Ledge => return Stumbled::Ledge,
    };
    let clip = &bank.clips[c as usize];
    player.play_shaped(bank, c, 0.0, (clip.length() - IDLE_BREAK_TAIL).max(0.0), mm::Shape { mix, rate, reach });
    player.pace = None;
    let mixed = mix.map_or(String::new(), |(o, w)| format!(" and {:.0}% of {}", w * 100.0, bank.clips[o as usize].name));
    let units = length * cut.unwrap_or(1.0);
    let cut = cut.map_or(String::new(), |s| format!(", cut to {:.0}% by a wall", s * 100.0));
    Stumbled::Steps(format!("{}{mixed}, {units:.0} units at {rate:.2} times its pace{cut}", clip.name))
}

/// A hit's weight: a crippling hit heavy, the head, torso and legs medium,
/// an arm light.
fn hit_weight(part: &str, crippled: bool) -> usize {
    let p = part.to_ascii_lowercase();
    if crippled {
        2
    } else if p.contains("arm") {
        0
    } else {
        1
    }
}

/// The idle breaks: standing clips played after a while still, held (never
/// searched), matching taking over at their end.
#[derive(Default)]
struct IdleBreaks {
    /// The Neutral breaks and the Relaxed ones (for people at ease).
    clips: Vec<u32>,
    relaxed: Vec<u32>,
}

impl IdleBreaks {
    fn new(bank: &Bank) -> IdleBreaks {
        let of = |style: Style| {
            bank.clips
                .iter()
                .enumerate()
                .filter(|(_, c)| c.gait == Gait::Air && c.name.contains("Stand_Idle_Break") && Style::of(c) == style)
                .map(|(i, _)| i as u32)
                .collect()
        };
        IdleBreaks {
            clips: of(Style::Neutral),
            relaxed: of(Style::Relaxed),
        }
    }

    /// The breaks for a style (the Neutral ones when it has none).
    fn of(&self, style: Style) -> &[u32] {
        if style == Style::Relaxed && !self.relaxed.is_empty() {
            &self.relaxed
        } else {
            &self.clips
        }
    }
}

/// One actor's idle: seconds standing still, whether a break plays, and
/// which break comes next.
#[derive(Default)]
struct Idle {
    still: f32,
    playing: bool,
    next: usize,
}

/// Seconds standing still before an idle break, plus up to `IDLE_SPREAD` by
/// actor so a crowd does not break together; the last seconds of a break
/// are left to matching, which blends back into the idle [design; by eye].
const IDLE_BREAK_AFTER: f32 = 8.0;
const IDLE_SPREAD: f32 = 4.0;
const IDLE_BREAK_TAIL: f32 = 0.3;

/// Seconds a fall may take to get up after it lies still, past which it is
/// dropped (something kept the actor from posing) [design].
const FALL_RISE_MOST: f32 = 6.0;

/// Seconds a get-up plays on after it is up before matching takes over
/// [design; by eye].
const RISE_SETTLE: f32 = 0.25;

/// Starts, plays out or lets go of an idle break; a line to log when one
/// starts.
fn idle_step(idle: &mut Idle, player: &mut Player, bank: &Bank, breaks: &IdleBreaks, actor: u32, still: bool, dt: f32) -> Option<String> {
    if !still {
        if idle.playing && player.is_locked() {
            // A move lets go at once: matching finds the start.
            player.play(bank, player.clip, player.time, 1e-3);
        }
        idle.playing = false;
        idle.still = 0.0;
        return None;
    }
    idle.still += dt;
    if idle.playing {
        if !player.is_locked() {
            idle.playing = false;
            idle.still = 0.0;
        }
        return None;
    }
    let after = IDLE_BREAK_AFTER + (actor % 97) as f32 / 96.0 * IDLE_SPREAD;
    let clips = breaks.of(player.style);
    if idle.still < after || player.is_locked() || clips.is_empty() {
        return None;
    }
    let clip = clips[(idle.next + actor as usize) % clips.len()];
    idle.next += 1;
    let length = bank.clips[clip as usize].length();
    player.play(bank, clip, 0.0, (length - IDLE_BREAK_TAIL).max(0.0));
    idle.playing = true;
    Some(format!("an idle break, {} ({length:.1} s)", bank.clips[clip as usize].name))
}

/// The traversal clips: by kind (hurdle, vault, mantle), by gait (standing,
/// walking, running).
#[derive(Default)]
struct CrossClips {
    clips: [[Option<(u32, Timing)>; 3]; 3],
}

impl CrossClips {
    fn new(bank: &Bank) -> CrossClips {
        let find = |kind: Kind, gait: &str| {
            let part = format!(
                "Traversal_{}_1_0_{gait}",
                match kind {
                    Kind::Hurdle => "Hurdle",
                    Kind::Vault => "Vault",
                    Kind::Mantle => "Mantle",
                }
            );
            bank.clips
                .iter()
                .position(|c| c.gait == Gait::Air && c.name.contains(&part))
                .and_then(|i| traverse::timing(&bank.clips[i], kind).map(|t| (i as u32, t)))
        };
        CrossClips {
            clips: KINDS.map(|k| ["stand", "walk", "run"].map(|g| find(k, g))),
        }
    }

    fn count(&self) -> usize {
        self.clips.iter().flatten().flatten().count()
    }

    /// The clip for `kind` at `gait`, else the nearest gait's.
    fn get(&self, kind: Kind, gait: usize) -> Option<(u32, Timing)> {
        let by = &self.clips[kind as usize];
        by[gait]
            .or(by[gait.saturating_sub(1)])
            .or(by[(gait + 1).min(2)])
            .or(by[0])
    }
}

/// A crossing under way.
struct Cross {
    clip: u32,
    x: Crossing,
    /// The world direction (x, y) it goes.
    dir: [f32; 2],
    started: f32,
}

/// What a probe found ahead: the crossing, the top's height over the feet, the
/// face's distance and the landing's height (source metres).
struct Found {
    kind: Kind,
    top: f32,
    face: f32,
    land: f32,
}

/// Casts the rays ahead of `frame`'s feet along `dir` (`reach` source metres)
/// and sorts what they find (`mantles`: a ledge is climbed), or says why
/// nothing is crossed (none: no face ahead at all).
fn probe(
    frame: &ActorFrameIn,
    dir: [f32; 2],
    scale: f32,
    reach: f32,
    clips: &CrossClips,
    gait: usize,
    mantles: bool,
) -> Result<Found, Option<String>> {
    let o = frame.root.pos;
    // Ahead, to the right (clockwise of ahead), up.
    let at = |ahead: f32, side: f32, up: f32| Vec3 {
        x: o.x + (dir[0] * ahead + dir[1] * side) * scale,
        y: o.y + (dir[1] * ahead - dir[0] * side) * scale,
        z: o.z + up * scale,
    };
    let ray = |from: Vec3, to: Vec3| Ray {
        from,
        to,
        mask: QueryMask::STATICS | QueryMask::TERRAIN,
        ignore_actor: frame.actor,
    };
    let ahead_of = |p: Vec3| ((p.x - o.x) * dir[0] + (p.y - o.y) * dir[1]) / scale;
    let height_of = |p: Vec3| (p.z - o.z) / scale;
    // The face, across a body's width, and a wall over a head.
    let mut rays: Vec<Ray> = Vec::new();
    for &side in &traverse::SIDE_AT {
        for &h in &traverse::FACE_AT {
            rays.push(ray(at(0.0, side, h), at(reach, side, h)));
        }
    }
    let faces = rays.len();
    let tall = traverse::TALL_AT;
    rays.push(ray(at(0.0, 0.0, tall), at(reach + 1.0, 0.0, tall)));
    let hits = spatial_batch::raycast_batch(&rays);
    let mut sight = Sight::default();
    for hit in hits.iter().take(faces).flatten() {
        let d = ahead_of(hit.point);
        if sight.face.is_none_or(|f| d < f) {
            let n = length([hit.normal.x, hit.normal.y]).max(1e-4);
            sight.face = Some(d);
            sight.square = -(hit.normal.x * dir[0] + hit.normal.y * dir[1]) / n;
        }
    }
    sight.tall = hits.get(faces).copied().flatten().map(|h| ahead_of(h.point));
    let Some(face) = sight.face else {
        return Err(None);
    };
    let d = sight.face().ok_or_else(|| {
        Some(format!(
            "a face {face:.2} m ahead met at {:.0} degrees, or a wall over it",
            sight.square.clamp(-1.0, 1.0).acos().to_degrees()
        ))
    })?;
    // The top (the highest found at the edge, across the body's width), how
    // deep it goes, and the ground where a hurdle comes down.
    let land_at = clips.get(Kind::Hurdle, gait).map_or(1.2, |(_, t)| t.beyond());
    let mut downs: Vec<(usize, f32, f32)> = Vec::new();
    for &side in &traverse::SIDE_AT {
        for &a in &traverse::TOP_AT {
            downs.push((0, a, side));
        }
        downs.push((1, traverse::DEEP_AT[0], side));
        downs.push((2, traverse::DEEP_AT[1], side));
    }
    downs.push((3, land_at, 0.0));
    let rays: Vec<Ray> = downs
        .iter()
        .map(|&(_, a, side)| ray(at(d + a, side, traverse::DOWN_FROM), at(d + a, side, -traverse::DOWN_TO)))
        .collect();
    let mut found: [Option<f32>; 4] = [None; 4];
    for (&(group, _, _), hit) in downs.iter().zip(spatial_batch::raycast_batch(&rays)) {
        if let Some(h) = hit.map(|h| height_of(h.point)) {
            let f = &mut found[group];
            *f = Some(f.map_or(h, |g| g.max(h)));
        }
    }
    let beyond = Beyond {
        top: found[0],
        deep: [found[1], found[2]],
        land: found[3],
    };
    let (kind, top) = traverse::shape(&beyond, mantles).map_err(|why| {
        Some(format!(
            "{why}: the top {} m, {d:.2} m ahead",
            beyond.top.map_or("-".into(), |t| format!("{t:.2}"))
        ))
    })?;
    // Room: to stand on top, or to go over and land (a hurdle on the ground
    // it found, a vault at the start's height, to fall on from there).
    let land = match kind {
        Kind::Hurdle => beyond.land.unwrap_or(0.0),
        _ => 0.0,
    };
    let rays = match kind {
        Kind::Mantle => {
            let on = d + traverse::DEEP_AT[0];
            vec![
                ray(at(on, 0.0, top + 0.05), at(on, 0.0, top + traverse::STAND_ROOM)),
                ray(at(0.0, 0.0, top + 0.9), at(on, 0.0, top + 0.9)),
            ]
        }
        Kind::Hurdle | Kind::Vault => {
            let past = d + clips.get(kind, gait).map_or(land_at, |(_, t)| t.beyond());
            let over = top + traverse::OVER_ROOM;
            vec![
                ray(at(0.0, 0.0, over), at(past, 0.0, over)),
                ray(at(past, 0.0, land + 0.05), at(past, 0.0, land + traverse::STAND_ROOM)),
            ]
        }
    };
    let room = spatial_batch::raycast_batch(&rays);
    if let Some(i) = room.iter().position(Option::is_some) {
        return Err(Some(format!(
            "a {} over {top:.2} m, {d:.2} m ahead, has no room {}",
            kind.name(),
            match (kind, i) {
                (Kind::Mantle, 0) => "to stand on top",
                (Kind::Mantle, _) => "to climb in",
                (_, 0) => "over the top",
                _ => "to land",
            }
        )));
    }
    Ok(Found {
        kind,
        top,
        face: d,
        land,
    })
}

/// The jump clips the bank has, found by name (README.md, "Jumps").
#[derive(Default)]
struct AirClips {
    /// Take-offs from just before they leave the ground: standing, walking,
    /// running, sprinting.
    start: [AirClip; 4],
    fall: AirClip,
    /// Landings from just before they touch down: light then heavy, each
    /// standing, walking, running, sprinting.
    land: [[AirClip; 4]; 2],
    /// A hard landing's stumble forward, from the left foot and the right.
    stumble: [AirClip; 2],
    /// A long fall's flailing loop.
    flail: AirClip,
}

impl AirClips {
    fn new(bank: &Bank) -> AirClips {
        let find = |part: &str, from: fn(&Clip) -> f32| {
            bank.clips
                .iter()
                .position(|c| c.gait == Gait::Air && c.name.contains(part))
                .map(|i| (i as u32, from(&bank.clips[i])))
        };
        let gaits = ["Stand", "Walk", "Run", "Sprint"];
        AirClips {
            start: gaits.map(|g| {
                find(&format!("Jump_F_Start_{g}"), |c| {
                    (air::takeoff(c) - TAKEOFF_LEAD).max(0.0)
                })
            }),
            fall: find("Jump_Loop_Fall", |_| 0.0),
            flail: find("Neutral_Flail", |_| 0.0),
            stumble: ["Lfoot", "Rfoot"].map(|f| {
                find(&format!("Jump_F_Land_Stumble_{f}"), |c| {
                    (air::touchdown(c) - TOUCHDOWN_LEAD).max(0.0)
                })
            }),
            land: ["Light", "Heavy"].map(|w| {
                gaits.map(|g| {
                    find(&format!("Jump_F_Land_{g}_{w}"), |c| {
                        (air::touchdown(c) - TOUCHDOWN_LEAD).max(0.0)
                    })
                })
            }),
        }
    }

    fn ready(&self) -> bool {
        self.fall.is_some()
    }

    /// The clip for `gait` (0 standing to 3 sprinting), or the nearest slower one.
    fn pick(row: &[AirClip; 4], gait: usize) -> AirClip {
        (0..=gait.min(3))
            .rev()
            .find_map(|g| row[g])
            .or_else(|| row.iter().flatten().next().copied())
    }
}

/// The gait (0 standing to 3 sprinting) of a ground speed.
fn air_gait(speed: f32) -> usize {
    AIR_GAITS.iter().filter(|&&s| speed >= s).count()
}

/// Where an actor is in a jump.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum AirPhase {
    #[default]
    Ground,
    /// Off the ground without a jump, not yet for `AIR_GRACE` (a bump, a step
    /// down): the stride plays on.
    Leaving,
    Rising,
    Falling,
}

#[derive(Clone, Copy, Debug, Default)]
struct Air {
    phase: AirPhase,
    /// The fastest fall so far (units/s, positive down).
    fall_speed: f32,
    /// Seconds since a jump was asked for.
    since_jump: f32,
    /// Seconds in the air.
    time: f32,
    /// The ground speed carried through the air (units/s): the landing's pace.
    /// The capsule's on the frame it touches down is not (the game stops or
    /// jolts it there) [observed: 0 to 499 units/s at touchdown for the same
    /// sprint jump, play log of 2026-12-10].
    carried: f32,
    /// Hard landings stumbled so far (the foot it starts from takes turns).
    stumbles: usize,
    /// Flailing in a long fall.
    flailing: bool,
}

/// What a frame decided for the pose step.
struct Pending {
    rot: Vec<Q>,
    pelvis: V3,
    /// Leave the arms to the game (a weapon is drawn).
    arms_to_game: bool,
    /// A hit's reaction clip (or a stumble) plays: the aim loosens
    /// ([`HIT_AIM`]) and the flinch spring is softer ([`HIT_FLINCH_WITH_CLIP`]).
    reacting: bool,
    /// Crouched (the look's crouched poses), and sprinting (breathing).
    crouched: bool,
    sprint: bool,
    /// Foot IK: the ground under each foot against the body's (left, right).
    ground: [f32; 2],
    /// Planted feet may be held (on the ground, walking or standing, in
    /// full detail; not crossing, sliding, falling or in the air).
    lock_feet: bool,
    /// The simulation's yaw lag and lean.
    adjust: Adjust,
    /// The capsule move asked for this frame (world x, y).
    planned: [f32; 2],
    /// The ground speed (units/s), for the hands' reach out from the body.
    speed: f32,
    /// Aiming (the intent's aim point).
    aiming: bool,
    /// A one-handed gun neither aimed nor reloaded: the left arm swings with
    /// the body's clip rather than the game's ([`ONE_HANDED_GUNS`]).
    left_free: bool,
    /// Where the head looks, in the model (the intent's look point).
    look: Option<V3>,
    /// Shots fired since the last frame, and the weapon type.
    shots: u32,
    weapon_type: String,
    /// Hits taken since the last frame: the body part, the kick's pitch and yaw.
    flinches: Vec<(String, f32, f32)>,
    /// The same hits in the world: where they struck and the way they went,
    /// its length the push's size ([`hit_share`]).
    hits: Vec<(String, V3, V3)>,
}

/// A frame's asked and real capsule moves (world x, y) and its seconds.
struct Moved {
    planned: [f32; 2],
    actual: [f32; 2],
    dt: f32,
}

fn length(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// The actor's state blob: the locomotion state, the two foot offsets, then
/// the character simulation.
const SIM_AT: usize = LocoState::BYTES + 8;

fn read_sim(state: &[u8]) -> Sim {
    Sim::from_bytes(state.get(SIM_AT..).unwrap_or(&[]))
}

/// The motion-matching playback after the simulation (co-op, [`follow`]).
const PLAY_AT: usize = SIM_AT + Sim::BYTES;

fn read_play(state: &[u8]) -> Option<Playback> {
    Playback::from_bytes(state.get(PLAY_AT..)?)
}

fn read_feet(state: &[u8]) -> [f32; 2] {
    let f = |i: usize| {
        state
            .get(LocoState::BYTES + i * 4..LocoState::BYTES + i * 4 + 4)
            .map_or(0.0, |b| f32::from_le_bytes(b.try_into().unwrap()))
    };
    [f(0), f(1)].map(|v| {
        if v.is_finite() {
            v.clamp(-MAX_FOOT_LIFT, MAX_FOOT_LIFT)
        } else {
            0.0
        }
    })
}

/// The actor's state blob from its parts.
fn write_state(state: &LocoState, feet: [f32; 2], sim: &Sim, play: Option<Playback>) -> Vec<u8> {
    let mut blob = state.to_bytes();
    for v in feet {
        blob.extend_from_slice(&v.to_le_bytes());
    }
    blob.extend_from_slice(&sim.to_bytes());
    if let Some(p) = play {
        blob.extend_from_slice(&p.to_bytes());
    }
    blob
}

/// What the log sums up once it ends: a turn, a speed change, a stance change.
#[derive(Default)]
struct Watch {
    /// Turn: heading change so far is not known; (largest lag deg, seconds,
    /// largest side lean deg, heading at the start).
    turn: Option<(f32, f32, f32, f32)>,
    /// Speed change: (speed at the start, seconds, largest lean forward or back).
    speed: Option<(f32, f32, f32)>,
    /// Stance change: (seconds, frames, towards crouched).
    stance: Option<(f32, u32, bool)>,
    /// The capsule is being stopped by something (said once until it moves freely).
    blocked: bool,
    /// Sprint clips are playing (said when they start).
    sprinting: bool,
}

impl Watch {
    /// Feeds one frame; returns the lines to log.
    /// `body_yaw` is the visible body's yaw.
    fn feed(
        &mut self,
        dt: f32,
        sim: &Sim,
        body_yaw: f32,
        heading: f32,
        wanted_speed: f32,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let lag = sim::wrap(heading - body_yaw).to_degrees();
        match &mut self.turn {
            None if lag.abs() > TURN_FROM => {
                self.turn = Some((lag.abs(), dt, sim.lean[1].abs(), body_yaw));
            }
            Some((most, secs, lean, from)) => {
                *most = most.max(lag.abs());
                *secs += dt;
                *lean = lean.max(sim.lean[1].abs());
                if lag.abs() < TURN_UNTIL {
                    lines.push(format!(
                        "turn of {:.0} degrees: the body trailed the heading by up to {:.0} degrees and caught up in {:.2} s, leaning up to {:.1} degrees to the side",
                        sim::wrap(body_yaw - *from).to_degrees().abs(),
                        most,
                        secs,
                        lean
                    ));
                    self.turn = None;
                }
            }
            None => {}
        }
        let speed = sim.speed();
        match &mut self.speed {
            None if (wanted_speed - speed).abs() > SPEED_FROM => {
                self.speed = Some((speed, dt, sim.lean[0]));
            }
            Some((from, secs, lean)) => {
                *secs += dt;
                if sim.lean[0].abs() > lean.abs() {
                    *lean = sim.lean[0];
                }
                if (wanted_speed - speed).abs() < SPEED_UNTIL {
                    lines.push(format!(
                        "speed {:.0} to {:.0} units/s over {:.2} s, leaning up to {:.1} degrees {}",
                        from,
                        speed,
                        secs,
                        lean.abs(),
                        if *lean >= 0.0 { "forward" } else { "back" }
                    ));
                    self.speed = None;
                }
            }
            None => {}
        }
        let mid = sim.crouch > 0.0 && sim.crouch < 1.0;
        match &mut self.stance {
            None if mid => self.stance = Some((dt, 1, false)),
            Some((secs, frames, _)) if mid => {
                *secs += dt;
                *frames += 1;
            }
            Some((secs, frames, _)) => {
                lines.push(format!(
                    "stance blended to {} over {} frames ({:.2} s)",
                    if sim.crouch >= 1.0 {
                        "crouched"
                    } else {
                        "standing"
                    },
                    frames,
                    secs
                ));
                self.stance = None;
            }
            None => {}
        }
        lines
    }
}

/// A skeleton the bank retargets onto, and the bones each mask writes.
#[derive(Clone)]
struct Target {
    rig: Rig,
    /// The skeleton's bone names (the physical rig's bodies are named by them).
    names: Vec<String>,
    all: Vec<u32>,
    body: Vec<u32>,
    /// The weapon aim's bones, and the bones written with a weapon drawn:
    /// all but those under the hands (the fingers' grip and the weapon stay
    /// the game's).
    aim: Option<(AimSet, Vec<u32>)>,
    /// The head look's bones ([`LOOK_CHAIN`]), and GASP's authored look
    /// poses for this skeleton when the bank has them ([`look_offsets`]).
    look: Option<LookSet>,
    offsets: Option<Offsets>,
    /// What to build next after the skeleton's own frame: 0 and 1 the look
    /// offsets' stances, 2 the breathing, 3 the get-ups, 4 done.
    offsets_next: u8,
    /// The breathing's turns for this skeleton ([`breath_poses`]).
    breath: Option<BreathPoses>,
    /// The get-up clips measured on this skeleton ([`getup_measures`]).
    getups: Vec<fall::GetUp>,
    /// The spine a shot's kick tips ([`KICK_SPINE`]).
    kick: Option<LookSet>,
}

/// Motion-instance memory.
#[derive(Default)]
struct Motion {
    bank: Option<Bank>,
    /// Locomotion graphs: standing, crouched.
    graphs: [Locomotion; 2],
    bank_failed: bool,
    /// By skeleton id (`None`: the skeleton cannot be retargeted).
    targets: HashMap<u32, Option<Target>>,
    /// Targets by the skeleton's shape (names, parents, rest), so actors of one
    /// skeleton file share a rig built once ([`shape_key`]).
    shapes: HashMap<u64, Option<Target>>,
    /// Skeletons sent and not learned yet: one new rig is built a frame
    /// (a build took tens of milliseconds [observed: 2026-12-11, smoke
    /// codemod-motion-overhaul-crowd]); one already built is shared at once.
    waiting: Vec<(u32, SkeletonInfo)>,
    pending: HashMap<u32, Pending>,
    /// What the last report said, per actor, and how long it has stood.
    last_report: HashMap<u32, (String, f32)>,
    /// The foot IK's first rays have been reported.
    said_feet: bool,
    /// Turns, speed and stance changes being summed up, per actor.
    watches: HashMap<u32, Watch>,
    /// The last posed frame's capsule moves, per actor (from the pose step).
    moved: HashMap<u32, Moved>,
    /// Motion matching, when the bank's clips carry root motion.
    db: Option<Database>,
    players: HashMap<u32, Player>,
    air_clips: AirClips,
    air: HashMap<u32, Air>,
    slide_clips: SlideClips,
    slides: HashMap<u32, Slide>,
    cross_clips: CrossClips,
    idle_breaks: IdleBreaks,
    idles: HashMap<u32, Idle>,
    hit_reacts: HitReacts,
    /// Falls under way (config `fall`, `fall_player`) and the get-up clips,
    /// face up and face down.
    falls: HashMap<u32, Fall>,
    fall_on: bool,
    fall_player: bool,
    /// The bank's get-up clips.
    getups: Vec<u32>,
    /// The reaching clips while falling, by [`fall::REACH_WAYS`].
    reaches: [Option<u32>; 4],
    /// GASPALS' lying pose (`M_ragdoll_poses_OnGround`), and whether a body
    /// down is held to it (config `fall_down_pose`) or goes limp.
    down_clip: Option<u32>,
    down_on: bool,
    /// Deaths played on the rig (§9.9, config `death_animation`,
    /// `death_hold`): the bank's death clips by [`death::SIDES`], the hold
    /// asked of the engine (0 off), the hold each rig was last sent, the
    /// deaths under way and the count played (the next variant).
    death_clips: [Vec<u32>; 4],
    death_hold: f32,
    death_sent: HashMap<u32, (f32, f32)>,
    deaths: HashMap<u32, Dying>,
    death_count: usize,
    /// Each actor's reaction clip playing, its age (seconds), and the count of
    /// reactions played (the next variant).
    hit_playing: HashMap<u32, f32>,
    /// People stumbling from a heavy hit (the clip's root carries them).
    stumbling: HashSet<u32>,
    /// Balance watched after a hit (§9.10, config `balance`): each person's
    /// capture point against its feet, its steps.
    balances: HashMap<u32, balance::Watch>,
    balance_on: bool,
    anim_center: HashMap<u32, AnimCenter>,
    /// Actors with a weapon drawn whose whole body follows a clip (a crossing,
    /// a fall, a get-up): the aim is eased out.
    whole_body: HashSet<u32>,
    hit_count: usize,
    crossings: HashMap<u32, Cross>,
    /// Seconds left before a sprint crosses again, per actor.
    cross_rest: HashMap<u32, f32>,
    /// The stick's pace curve (config.toml), and the seconds since it was read.
    curve: Curve,
    curve_age: Option<f32>,
    /// The settings' lines waiting to be logged ([`SAID_EACH`] a call).
    said: std::collections::VecDeque<String>,
    /// The share of the game's aim bend the spine takes (config): with the
    /// weapon out, and aiming.
    aim_spine: f32,
    aim_spine_aiming: f32,
    /// The hands' reach out ahead at a sprint, and more in a turn (config,
    /// units).
    aim_ahead: f32,
    aim_turn_ahead: f32,
    /// How far the weapon aim has eased in, per actor (0 to 1).
    aim: HashMap<u32, f32>,
    /// Seconds since the aim's reach was reported, per actor.
    aim_said: HashMap<u32, f32>,
    /// The head look as it eases, per actor; whether it is on (config
    /// `look_at`) and its limits (`look_yaw`, `look_up`, `look_down`).
    looks: HashMap<u32, Look>,
    look_on: bool,
    /// The look by GASP's authored poses (config `look_poses`).
    look_poses: bool,
    /// The actors whose authored look was measured (logged once).
    offsets_told: HashSet<u32>,
    /// Breathing: its strength (config `breathing`, 0 none), each actor's
    /// breath and whether it was last logged out of breath.
    breathing: f32,
    breaths: HashMap<u32, Breath>,
    breath_told: HashMap<u32, bool>,
    look_limits: LookLimits,
    /// Each actor's shot kick, the share of the kick shown (config `recoil`)
    /// and the shots so far (each shot's sideways kick from it).
    kicks: HashMap<u32, Kick>,
    /// The flinch of an actor holding a two-handed weapon, a spring of its own:
    /// it turns the torso while the hands keep their hold ([`two_handed`]).
    flinch_kicks: HashMap<u32, Kick>,
    /// Actors told their flinch keeps the hands on a two-handed weapon (the log).
    flinch_hold_told: HashSet<u32>,
    recoil: f32,
    /// The share of a hit's flinch shown (config `flinch`).
    flinch: f32,
    shots: u32,
    /// The weapon type each actor's kick was last logged for.
    kick_told: HashMap<u32, String>,
    /// The actors whose head has turned toward a look point (logged once).
    look_told: HashMap<u32, ()>,
    /// Physical hit reactions (config `hit_push`: the push, mass times game
    /// units a second; 0 none): each rig's bodies by skeleton bone, and each
    /// actor's reaction under way.
    hit_push: f32,
    /// How far a hit shoves the player's step (config `stumble`, 0 none).
    stumble: f32,
    /// A hard landing on the move stumbles forward (config `landing_stumble`).
    landing_stumble: bool,
    /// Whether people at ease move in the Relaxed style (config `relaxed`),
    /// and the player too (`relaxed_player`); each actor's style last told.
    relaxed: bool,
    relaxed_player: bool,
    style_told: HashMap<u32, Style>,
    rigs: HashMap<u32, RigMap>,
    reacts: HashMap<u32, Reaction>,
    /// The people posed with full detail (motion matching, foot IK); the
    /// others get the clip graph ([`lod`]). Each actor's level last frame,
    /// its last pose, and the fade from that pose after a change of level.
    full: HashSet<u32>,
    /// How many of them get full detail (config `npc_full_detail`).
    full_count: usize,
    /// Full detail shed while the motion budget runs short ([`lod::Shed`]),
    /// and when that was last logged.
    shed: lod::Shed,
    shed_told: Option<(usize, f32)>,
    reduced: HashMap<u32, bool>,
    /// Each person's level as last logged, and the seconds since each was
    /// last sent (the levels' memory of one gone [`LOD_FORGET`] is dropped).
    level_told: HashMap<u32, bool>,
    unseen: HashMap<u32, f32>,
    last_blend: HashMap<u32, Blend>,
    fades: HashMap<u32, (Blend, f32)>,
    /// The `debug_overlay` setting, and whether its shapes are drawn now
    /// (the setting on and the game in development mode), read with the
    /// settings each second.
    debug_overlay: bool,
    /// Slides on, and in first person too (config `slide`,
    /// `slide_first_person`).
    slide_on: bool,
    slide_first_person: bool,
    /// The player's slide sound.
    slide_sound: SlideSound,
    /// Each actor's seconds left of the flinch's rest ([`FLINCH_REST`]), and
    /// the actors whose first rest was told.
    flinch_rest: HashMap<u32, f32>,
    flinch_rest_told: HashSet<u32>,
    /// Foot locking (config `foot_lock`), each actor's two feet, and the
    /// actors whose first hold was logged.
    foot_lock: bool,
    locks: HashMap<u32, [FootLock; 2]>,
    /// The player's feet at its last frame (the third level's distance), and
    /// the people whose hand-back was logged.
    player_at: Option<V3>,
    hand_back_told: HashSet<u32>,
    /// Seconds left of each actor's reload, the left arm's swing share with a
    /// one-handed gun (0 the game's clip, 1 the body's), and what was logged.
    reloading: HashMap<u32, f32>,
    left_swing: HashMap<u32, f32>,
    left_told: HashMap<u32, bool>,
    /// Finalize calls each loosened rig was not posed in a row
    /// ([`REACT_MISSED_MAX`]).
    react_missed: HashMap<u32, u32>,
    /// The first-person slide's view share ([`slide_view_share`]), and
    /// whether its dip was logged.
    slide_view: f32,
    slide_view_told: bool,
    /// Each actor's holds so far (count, seconds, the most off), logged once
    /// at [`LOCK_TOLD_AT`].
    lock_told: HashMap<u32, (u32, f32, f32)>,
    debug_shown: bool,
    /// Co-op ([`follow`]): the playback written for each actor last, the
    /// host's followed last, and the actors whose following was logged.
    wrote: HashMap<u32, Playback>,
    followed: HashMap<u32, Playback>,
    follow_told: HashSet<u32>,
    /// Actors whose arms' keeping under a look was logged.
    arms_told: HashSet<u32>,
    /// Co-op: the look each actor turned last (written in its state), and on a
    /// guest the host's for the actors it sends.
    last_look: HashMap<u32, [f32; 2]>,
    host_look: HashMap<u32, [f32; 2]>,
    /// Guests' actors told following a host's look past 10 degrees (once).
    host_look_told: HashSet<u32>,
}

/// The debug overlay's colours: the path ahead, its headings, the body's
/// facing, its velocity, the labels.
const DEBUG_PATH: Rgba = Rgba { r: 0.2, g: 0.9, b: 1.0, a: 1.0 };
const DEBUG_YAW: Rgba = Rgba { r: 0.2, g: 0.5, b: 1.0, a: 1.0 };
const DEBUG_FACING: Rgba = Rgba { r: 1.0, g: 0.85, b: 0.2, a: 1.0 };
const DEBUG_VELOCITY: Rgba = Rgba { r: 0.4, g: 1.0, b: 0.4, a: 1.0 };
const DEBUG_TEXT: Rgba = Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.9 };
const DEBUG_BUDGET: Rgba = Rgba { r: 1.0, g: 0.7, b: 0.4, a: 1.0 };
/// Heights over the feet: the drawn path (off the ground), a person's label
/// (over the head), the budget's (over the player's label).
const DEBUG_LIFT: f32 = 4.0;
const DEBUG_LABEL_AT: f32 = 140.0;
const DEBUG_BUDGET_AT: f32 = 155.0;

fn at(v: Vec3, dx: f32, dy: f32, dz: f32) -> Vec3 {
    Vec3 { x: v.x + dx, y: v.y + dy, z: v.z + dz }
}

/// The path the matching asks for: the capsule now and at each of
/// `AHEAD_SECONDS`, a tick at each showing the heading then.
fn draw_ahead(root: Vec3, ahead: &Ahead) {
    let mut prev = at(root, 0.0, 0.0, DEBUG_LIFT);
    for k in 0..AHEAD_SECONDS.len() {
        let [dx, dy] = ahead.moved[k];
        let p = at(root, dx, dy, DEBUG_LIFT);
        motion_debug::line(prev, p, DEBUG_PATH);
        let (s, c) = ahead.yaw[k].sin_cos();
        motion_debug::line(p, at(p, s * 14.0, c * 14.0, 0.0), DEBUG_YAW);
        prev = p;
    }
}

/// The visible body's facing (an arrow at the feet), its simulated velocity
/// (a second's travel) and a label over the head.
fn draw_body(root: Vec3, body_yaw: f32, vel: [f32; 2], text: &str) {
    let (s, c) = body_yaw.sin_cos();
    let base = at(root, 0.0, 0.0, DEBUG_LIFT);
    let tip = at(base, s * 40.0, c * 40.0, 0.0);
    motion_debug::line(base, tip, DEBUG_FACING);
    // The arrow's head, 30 degrees either side, back from the tip.
    for side in [-0.5f32, 0.5] {
        let (hs, hc) = (body_yaw + std::f32::consts::PI + side).sin_cos();
        motion_debug::line(tip, at(tip, hs * 10.0, hc * 10.0, 0.0), DEBUG_FACING);
    }
    if vel[0].hypot(vel[1]) > 1.0 {
        motion_debug::line(base, at(base, vel[0], vel[1], 2.0), DEBUG_VELOCITY);
    }
    motion_debug::label(at(root, 0.0, 0.0, DEBUG_LABEL_AT), text, DEBUG_TEXT);
}

/// One stance of GASP's look offsets for a skeleton (0 standing, 1
/// crouched): each `M_Neutral_AO_*` cell's pose retargeted, and each offset
/// bone's turn in its own frame from the straight-ahead cell (`X0_Y0`) to
/// it; with the bones (the spine's first, and how many). `None` without the
/// clips or the bones. 21 poses: built a stance a frame after the skeleton's
/// own frame, which is full already ([`Motion::step_offsets`]).
fn look_offsets(bank: &Bank, rig: &Rig, names: &[String], stance: usize) -> Option<(Vec<usize>, usize, Vec<Vec<Q>>)> {
    let find = |n: &str| names.iter().position(|b| b == n);
    let spine: Vec<usize> = OFFSET_SPINE.iter().filter_map(|n| find(n)).collect();
    let head: Vec<usize> = OFFSET_HEAD.iter().filter_map(|n| find(n)).collect();
    if head.is_empty() {
        return None;
    }
    let bones: Vec<usize> = spine.iter().chain(&head).copied().collect();
    let stance = ["Stand", "Crouch"][stance.min(1)];
    let clip = |x: f32, y: f32| {
        let sign = |v: f32| if v == 0.0 { "0".to_string() } else { format!("{v:+}") };
        let name = format!("M_Neutral_AO_{stance}_X{}_Y{}", sign(x), sign(y));
        bank.clips.iter().position(|c| c.name == name).map(|i| i as u32)
    };
    let pose = |c: u32| {
        let (rot, pel) = mm::pose_at(bank, c, OFFSET_AT);
        rig.pose(&rot, pel).0
    };
    let base = pose(clip(0.0, 0.0)?);
    let mut grid = Vec::new();
    for y in look_mod::OFFSET_PITCHES {
        for x in look_mod::OFFSET_YAWS {
            let p = pose(clip(x, y)?);
            grid.push(bones.iter().map(|&b| (base[b].0.conj() * p[b].0).normalized()).collect());
        }
    }
    let n = spine.len();
    Some((bones, n, grid))
}

/// GASP's breathing for a skeleton: per frame of the clip, each breathing
/// bone's turn in its own frame from its mean over the cycle.
#[derive(Clone)]
struct BreathPoses {
    bones: Vec<(usize, bool)>,
    frames: Vec<Vec<Q>>,
    rate: f32,
    length: f32,
}

/// The get-up clips measured on a skeleton: how each first pose lies (the
/// chest's roll about the body, the way it lies, its pelvis) and when it is
/// up, so a fall picks the one that starts as the body lies.
fn getup_measures(bank: &Bank, rig: &Rig, names: &[String], clips: &[u32]) -> Vec<fall::GetUp> {
    let find = |list: &[&str]| list.iter().find_map(|n| names.iter().position(|b| b == n));
    let (Some(pelvis), Some(chest), Some(head)) = (
        find(&["Bip01 Pelvis"]),
        find(&["Bip01 Spine2", "Bip01 Spine1", "Bip01 Spine"]),
        find(&["Bip01 Head", "Bip01 Neck"]),
    ) else {
        return Vec::new();
    };
    // The chest's forward in its own frame, from the rest pose facing +Y.
    let (_, rest) = rig.pose(&vec![Q::IDENTITY; bank.tracks.len()], V3::ZERO);
    let Some(chest_rest) = rest.get(chest) else { return Vec::new() };
    let forward = chest_rest.0.conj().rotate(V3 { x: 0.0, y: 1.0, z: 0.0 });
    clips
        .iter()
        .filter_map(|&c| {
            let clip = bank.clips.get(c as usize)?;
            let end = fall::RiseEnd::of_name(&clip.name)?;
            let (rot, pel) = mm::pose_at(bank, c, 0.0);
            let (_, model) = rig.pose(&rot, pel);
            let (p, h, ch) = (model.get(pelvis)?, model.get(head)?, model.get(chest)?);
            let heights: Vec<f32> = clip.pelvis.iter().map(|v| v.z).collect();
            Some(fall::GetUp {
                clip: c,
                end,
                roll: fall::chest_roll(ch.0.rotate(forward), p.1, h.1),
                way: fall::lying_way(p.1, h.1),
                pelvis: [p.1.x, p.1.y],
                up_at: fall::up_at(&heights, clip.rate),
            })
        })
        .collect()
}

fn breath_poses(bank: &Bank, rig: &Rig, names: &[String]) -> Option<BreathPoses> {
    let c = bank.clips.iter().position(|c| c.name == "M_Additive_Stand_Breath")? as u32;
    let clip = &bank.clips[c as usize];
    let bones: Vec<(usize, bool)> = BREATH_BONES
        .iter()
        .filter_map(|&(n, clav)| names.iter().position(|b| b == n).map(|i| (i, clav)))
        .collect();
    if bones.is_empty() || clip.frames < 2 {
        return None;
    }
    let pose = |f: u32| {
        let (rot, pel) = mm::pose_at(bank, c, f as f32 / clip.rate);
        rig.pose(&rot, pel).0
    };
    // Each bone's turns against its mean over the cycle, so the breath
    // swings about the standing pose rather than from wherever it starts.
    let poses: Vec<Vec<Q>> = (0..clip.frames).map(|f| {
        let p = pose(f);
        bones.iter().map(|&(b, _)| p[b].0).collect()
    }).collect();
    let mean: Vec<Q> = (0..bones.len())
        .map(|k| {
            let mut acc = QAccum::default();
            for p in &poses {
                acc.add(p[k], 1.0);
            }
            acc.get()
        })
        .collect();
    let frames = poses
        .iter()
        .map(|p| p.iter().zip(&mean).map(|(q, m)| (m.conj() * *q).normalized()).collect())
        .collect();
    Some(BreathPoses { bones, frames, rate: clip.rate, length: clip.length() })
}

/// Breathing laid on a pose: the clip's turns at the actor's phase, by
/// its depth (the clavicles left while the hands hold a weapon).
#[allow(clippy::too_many_arguments)]
fn breathe(breaths: &mut HashMap<u32, Breath>, told: &mut HashMap<u32, bool>, strength: f32, actor: u32, target: &Target, local: &mut [(Q, V3)], dt: f32, speed: f32, sprint: bool, arms_to_game: bool) {
    let Some(bp) = &target.breath else { return };
    if strength <= 0.0 {
        return;
    }
    let b = breaths.entry(actor).or_default();
    let depth = (b.step(dt, speed, sprint, bp.length) * strength).min(2.0);
    let out = told.get(&actor).copied().unwrap_or(false);
    if !out && b.exertion > BREATH_OUT {
        told.insert(actor, true);
        info(&format!("motion-overhaul: {actor:08X}: out of breath (exertion {:.2})", b.exertion));
    } else if out && b.exertion < BREATH_BACK {
        told.insert(actor, false);
        info(&format!("motion-overhaul: {actor:08X}: has caught its breath"));
    }
    if depth < 1e-3 {
        return;
    }
    let n = bp.frames.len();
    let at = b.phase * bp.rate;
    let (i, w) = ((at.floor() as usize) % n, at.fract());
    for (k, &(bone, clav)) in bp.bones.iter().enumerate() {
        if clav && arms_to_game {
            continue;
        }
        let d = bp.frames[i][k].nlerp(bp.frames[(i + 1) % n][k], w);
        if let Some(p) = local.get_mut(bone) {
            p.0 = (p.0 * Q::IDENTITY.nlerp(d, depth)).normalized();
        }
    }
}

/// A physical rig's bodies: each one's skeleton bone and joint parent body.
struct RigMap {
    bones: Vec<Option<usize>>,
    parents: Vec<i32>,
    names: Vec<String>,
    /// Each body's mass as physics has it (empty from an engine that does
    /// not tell).
    masses: Vec<f32>,
}

static MOTION: Mutex<Option<Motion>> = Mutex::new(None);

/// The player's movement claim, held by the instance that took it (`init`): the camera,
/// the sprint and the holster are sent again on it when their settings change.
static MOVEMENT: Mutex<Option<MovementClaim>> = Mutex::new(None);

/// NPCs within this many units of the player are posed by the mod, nearest
/// first, up to config `npc_count` (milestone D, anim-overhaul-mod.md §10);
/// past [`NPC_LET_GO`] they go back to the game [design; values hypothesis:
/// inside the engine's every-frame range, `LOD_NEAR` 1024, to its every-second].
const NPC_REACH: f32 = 1500.0;
const NPC_LET_GO: f32 = 2000.0;
/// Seconds between looks for NPCs to take or let go.
const NPC_LOOK_EVERY: f32 = 1.0;
const NPC_COUNT: f32 = 6.0;
/// At most this many people are newly claimed in one look, the next look
/// coming sooner (`NPC_LOOK_SOON`) while more wait: each new one costs its
/// first motion-matching search, and five in one frame took the motion call
/// past its budget [observed: 2026-12-11, smoke codemod-motion-overhaul-crowd,
/// a 64 ms frame; the engine stopped the motion tier].
const NPC_NEW_EACH: usize = 2;
const NPC_LOOK_SOON: f32 = 0.3;
/// Motion-matching searches a frame beyond the player's: each walks the
/// whole database (about 30,000 entries), and six people claimed together
/// searched in the same frames and took the motion call past its budget
/// [observed: 2026-12-11, smoke codemod-motion-overhaul-crowd]. A search
/// only due by its timer waits for a later frame.
const NPC_SEARCHES: usize = 1;
/// A hit's point farther than this from the struck body is not on it (units):
/// the push goes to the body's middle.
const PUSH_ON_BODY: f32 = 40.0;
/// Search boxes built a frame (`mm::Database::bound_some`): 16 entries each.
const BOXES_EACH: usize = 128;
/// Seconds an actor goes unsent before its levels' memory is dropped.
const LOD_FORGET: f32 = 5.0;

/// The gameplay instance's NPC pose claims and the time since it last looked.
#[derive(Default)]
struct Npcs {
    claims: HashMap<u32, pose_control::PoseClaim>,
    /// Their movement (config `npc_root_motion`): the mod's displacement moves
    /// them, so a get-up or a stumble carries them (one standing is given a
    /// character for it by the engine).
    moves: HashMap<u32, MovementClaim>,
    /// Physical rigs, the player's and those of the people posed (`hit_push`
    /// above 0; at most 16 a mod).
    rigs: HashMap<u32, physical_rig::Rig>,
    since: f32,
    count: usize,
    /// Seconds since the mod started, and when each person posed was first
    /// seen dead: kept through its death's hold (§9.9), then let go.
    clock: f32,
    dead_since: HashMap<u32, f32>,
}

static NPCS: Mutex<Option<Npcs>> = Mutex::new(None);

/// Takes the pose of the people (actors with a race: not creatures) near the
/// player, nearest first, up to `npc_count`, and lets go of those gone far,
/// dead or over the count. Their movement stays the game's.
/// A hit's physical reaction (core `react`): the bodies around where it struck
/// are powered and pushed the way it went, their motors pulling them back to
/// `world` (this frame's pose, the model's) until they recover and follow the
/// pose again.
#[allow(clippy::too_many_arguments)]
fn react_step(
    actor: u32,
    target: &Target,
    world: &[(Q, V3)],
    hits: &[(String, V3, V3)],
    push: f32,
    dt: f32,
    rigs: &mut HashMap<u32, RigMap>,
    reacts: &mut HashMap<u32, Reaction>,
) {
    let Some(map) = rig_map(actor, target, rigs) else { return };
    if !hits.is_empty() {
        if let Ok(states) = physical_rig::body_states(actor) {
            let mut pos = vec![V3 { x: f32::MAX, y: f32::MAX, z: f32::MAX }; map.parents.len()];
            for b in &states {
                if let Some(p) = pos.get_mut(usize::from(b.body)) {
                    *p = V3 { x: b.pos.x, y: b.pos.y, z: b.pos.z };
                }
            }
            for (part, point, way) in hits {
                let Some(struck) = react::struck(&map.names, &pos, part, *point) else { continue };
                let bodies = react::region(&map.parents, struck);
                // The push goes to the struck body (its child when it is the
                // root, which stays kinematic), at the hit's point when that
                // lies on it, else at the body (a hit with no point of its own
                // is sent where the actor stands).
                let Some(near) = u16::try_from(struck).ok().filter(|b| bodies.contains(b)).or(bodies.first().copied()) else {
                    continue;
                };
                let at = pos[usize::from(near)];
                let point = if (*point - at).length() <= PUSH_ON_BODY { *point } else { at };
                let share = way.length();
                let way = way.normalized().unwrap_or(V3 { x: 0.0, y: 0.0, z: 0.0 });
                let push = push * share;
                let modes: Vec<(u16, BodyMode)> = bodies.iter().map(|&b| (b, BodyMode::Powered)).collect();
                let _ = physical_rig::set_modes(actor, &modes);
                let _ = physical_rig::impulse_at(
                    actor,
                    near,
                    Vec3 { x: point.x, y: point.y, z: point.z },
                    Vec3 { x: way.x * push, y: way.y * push, z: way.z * push },
                );
                let r = reacts.entry(actor).or_default();
                r.hit(&bodies);
                if let Some(root) = map.parents.iter().position(|&p| p < 0) {
                    r.watch = Some((near, root as u16, at - pos[root]));
                    r.most = 0.0;
                }
                info(&format!(
                    "motion-overhaul: {actor:08X}: a hit to the {} loosens {} and pushes {}, {}",
                    if part.is_empty() { "body" } else { part.as_str() },
                    bodies.iter().map(|&b| map.names[usize::from(b)].as_str()).collect::<Vec<_>>().join(", "),
                    map.names[usize::from(near)],
                    if share > 0.0 { format!("{share:.1} times a shot's push") } else { "no way told, so not at all".to_string() }
                ));
            }
        }
    }
    let Some(r) = reacts.get_mut(&actor) else { return };
    match r.stiffness() {
        Some(stiffness) => {
            let wants: Vec<(u16, u16, Q)> = r
                .bodies
                .iter()
                .filter_map(|&b| {
                    let bone = map.bones.get(usize::from(b)).copied().flatten()?;
                    let parent = usize::try_from(*map.parents.get(usize::from(b))?).ok()?;
                    let up = map.bones.get(parent).copied().flatten()?;
                    Some((b, u16::try_from(parent).ok()?, react::relative(world.get(up)?.0, world.get(bone)?.0)))
                })
                .collect();
            let targets: Vec<MotorTarget> = wants
                .iter()
                .map(|&(body, _, rel)| MotorTarget {
                    body,
                    rot: quat(rel),
                    stiffness,
                    damping: react::damping(stiffness),
                    max_torque: 1.0e9,
                })
                .collect();
            let _ = physical_rig::set_targets(actor, &targets);
            if let (Some((body, root, from)), Ok(states)) = (r.watch, physical_rig::body_states(actor)) {
                let at = |i: u16| states.iter().find(|s| s.body == i).map(|s| V3 { x: s.pos.x, y: s.pos.y, z: s.pos.z });
                if let (Some(b), Some(o)) = (at(body), at(root)) {
                    r.most = r.most.max((b - o - from).length());
                }
                let turn = |i: u16| states.iter().find(|s| s.body == i).map(|s| Q::new(s.rot.x, s.rot.y, s.rot.z, s.rot.w));
                // How far each joint is from the pose it is sent (bodies'
                // states are their bones' poses).
                r.off = wants
                    .iter()
                    .filter_map(|&(b, up, want)| Some((b, (want.conj() * react::relative(turn(up)?, turn(b)?)).angle())))
                    .fold((0, 0.0), |worst, (b, off)| if off > worst.1 { (b, off) } else { worst });
            }
            r.step(dt);
        }
        None => {
            if let Some((body, _, _)) = r.watch {
                info(&format!(
                    "motion-overhaul: {actor:08X}: the push moved {} {:.1} units at most; the pose holds it again, its joints {:.0} degrees off the pose at most as it takes them back ({})",
                    map.names[usize::from(body)],
                    r.most,
                    r.off.1.to_degrees(),
                    map.names.get(usize::from(r.off.0)).map_or("", String::as_str)
                ));
            }
            let modes: Vec<(u16, BodyMode)> = r.bodies.iter().map(|&b| (b, BodyMode::Kinematic)).collect();
            let _ = physical_rig::set_modes(actor, &modes);
            reacts.remove(&actor);
        }
    }
}

/// An actor's physical rig's bodies, read once the engine has built it.
fn rig_map<'a>(actor: u32, target: &Target, rigs: &'a mut HashMap<u32, RigMap>) -> Option<&'a RigMap> {
    if let std::collections::hash_map::Entry::Vacant(slot) = rigs.entry(actor) {
        let layout = physical_rig::layout(actor).ok()?;
        let bones = layout.bodies.iter().map(|b| target.names.iter().position(|n| n == b)).collect();
        info(&format!(
            "motion-overhaul: {actor:08X}: a physical rig of {} bodies; hits loosen and push them, the game's staggers off",
            layout.bodies.len()
        ));
        let _ = physical_rig::set_hit_reactions(actor, false);
        slot.insert(RigMap { bones, parents: layout.parents, names: layout.bodies, masses: layout.masses });
    }
    rigs.get(&actor)
}

/// A fall under way (§9.6): the whole rig limp until the body lies still,
/// then a get-up clip.
struct Fall {
    age: f32,
    /// The chest's forward in its own frame (from the pose it fell from), and
    /// the chest, head and pelvis bodies.
    forward: V3,
    chest: u16,
    head: u16,
    pelvis: u16,
    bodies: u16,
    /// The way the body faced as it fell (game heading) and the push's way
    /// in that frame (right, forward); whether the body has gone limp, and
    /// the way it last reached (logged when it changes).
    facing: f32,
    push: [f32; 2],
    /// The head's place over the pelvis as it fell (world x, y): a tip is
    /// counted from it, a standing body's lean being no tip.
    lean: [f32; 2],
    limp: bool,
    reached: Option<usize>,
    rise: Option<Rise>,
    /// Told once that the game took the pose back while it got up.
    held_told: bool,
    /// Seconds a chosen get-up has waited to start, and whether the wait
    /// was told (with why: the frame's flags and stance).
    rise_wait: f32,
    wait_told: bool,
}

/// Getting up: the clip, the heading it plays at, the capsule's move that
/// puts the clip's pelvis on the fallen one, and whether it has started.
#[derive(Clone, Copy)]
struct Rise {
    clip: u32,
    heading: f32,
    shift: [f32; 2],
    /// Seconds the clip holds the body before matching takes over: until it
    /// is up ([`fall::GetUp::up_at`]) and a moment more.
    until: f32,
    started: bool,
}

/// The body named first of `names` in a rig.
fn body_named(map: &RigMap, names: &[&str]) -> Option<u16> {
    names.iter().find_map(|n| map.names.iter().position(|b| b == n)).and_then(|i| u16::try_from(i).ok())
}

/// Every body of a rig in one mode.
fn set_all(actor: u32, bodies: u16, mode: BodyMode) {
    let modes: Vec<(u16, BodyMode)> = (0..bodies).map(|b| (b, mode)).collect();
    let _ = physical_rig::set_modes(actor, &modes);
}

/// Fells an actor: its whole rig goes limp, pushed at the struck body the
/// way the hit went (backwards from `heading` when it went no way).
#[allow(clippy::too_many_arguments)]
fn start_fall(actor: u32, target: &Target, rigs: &mut HashMap<u32, RigMap>, heading: f32, part: &str, way: V3, push: f32) -> Option<Fall> {
    let map = rig_map(actor, target, rigs)?;
    let states = physical_rig::body_states(actor).ok()?;
    let root = u16::try_from(map.parents.iter().position(|&p| p < 0)?).ok()?;
    let pelvis = body_named(map, &["Bip01 Pelvis"]).unwrap_or(root);
    let chest = body_named(map, &["Bip01 Spine2", "Bip01 Spine1", "Bip01 Spine"]).unwrap_or(pelvis);
    let head = body_named(map, &["Bip01 Head", "Bip01 Neck"]).unwrap_or(chest);
    let state = |b: u16| states.iter().find(|s| s.body == b);
    let forward = fall::chest_forward(q(state(chest)?.rot), heading);
    let bodies = u16::try_from(map.parents.len()).ok()?;
    // Powered: the arms reach and the head is held while it falls
    // ([`fall_reach`]), limp once it is down.
    set_all(actor, bodies, BodyMode::Powered);
    let mut pos = vec![V3 { x: f32::MAX, y: f32::MAX, z: f32::MAX }; map.parents.len()];
    for b in &states {
        if let Some(p) = pos.get_mut(usize::from(b.body)) {
            *p = v3(b.pos);
        }
    }
    let way = way.normalized().unwrap_or_else(|| {
        let (s, c) = heading.sin_cos();
        V3 { x: -s, y: -c, z: 0.0 }
    });
    if let Some(b) = react::struck(&map.names, &pos, part, V3 { x: 0.0, y: 0.0, z: 0.0 }).and_then(|b| u16::try_from(b).ok()) {
        let at = pos[usize::from(b)];
        let _ = physical_rig::impulse_at(
            actor,
            b,
            Vec3 { x: at.x, y: at.y, z: at.z },
            Vec3 { x: way.x * push, y: way.y * push, z: way.z * push },
        );
    }
    let (s, c) = heading.sin_cos();
    let push = [way.x * c - way.y * s, way.x * s + way.y * c];
    let lean = match (state(head), state(pelvis)) {
        (Some(h), Some(p)) => [h.pos.x - p.pos.x, h.pos.y - p.pos.y],
        _ => [0.0; 2],
    };
    Some(Fall { age: 0.0, forward, chest, head, pelvis, bodies, facing: heading, push, lean, limp: false, reached: None, rise: None, held_told: false, rise_wait: 0.0, wait_told: false })
}

/// Where the animated pose put the rig's bodies' centre of mass (world,
/// units) in the last frame, for balance (§9.10).
#[derive(Clone, Copy)]
struct AnimCenter {
    now: V3,
}

/// The mass-weighted middle of the rig's bodies' bones in a model-space
/// pose, put in the world by the root (its +X the actor's right, +Y its
/// heading); none without masses.
fn anim_center(map: &RigMap, world: &[(Q, V3)], root: V3, yaw: f32) -> Option<V3> {
    let (s, c) = yaw.sin_cos();
    let (mut at, mut m) = (V3 { x: 0.0, y: 0.0, z: 0.0 }, 0.0);
    for (i, bone) in map.bones.iter().enumerate() {
        let (Some(b), Some(&w)) = (bone, map.masses.get(i)) else { continue };
        let Some(p) = world.get(*b).map(|p| p.1) else { continue };
        at = at + V3 { x: root.x + p.x * c + p.y * s, y: root.y - p.x * s + p.y * c, z: root.z + p.z } * w;
        m += w;
    }
    (m > 0.0).then(|| at * (1.0 / m))
}

/// How far the rig's physical centre of mass is from where the animated
/// pose puts it (world x, y, units; §9.10), over the same bodies and masses,
/// and the animated centre's height over `root_z` (the feet): a clip's lean,
/// a step or a carry moves both alike; a push moves the physical one alone.
fn balance_offset(actor: u32, map: &RigMap, anim: Option<&AnimCenter>, root_z: f32) -> Option<([f32; 2], f32)> {
    let anim = anim?;
    let states = physical_rig::body_states(actor).ok()?;
    let (mut at, mut m) = (V3 { x: 0.0, y: 0.0, z: 0.0 }, 0.0);
    for s in &states {
        let i = usize::from(s.body);
        let (Some(Some(_)), Some(&w)) = (map.bones.get(i), map.masses.get(i)) else { continue };
        at = at + v3(s.pos) * w;
        m += w;
    }
    (m > 0.0).then(|| {
        let at = at * (1.0 / m);
        ([at.x - anim.now.x, at.y - anim.now.y], anim.now.z - root_z)
    })
}

/// The bodies held up from below (a contact's normal pointing up), each once.
fn held_up(touches: &[physical_rig::Contact]) -> usize {
    let mut bodies: Vec<u16> = touches.iter().filter(|t| t.normal.z > fall::HELD_UP).map(|t| t.body).collect();
    bodies.sort_unstable();
    bodies.dedup();
    bodies.len()
}

/// How far the rig's centre of mass is past where its feet are held up
/// (world x, y), when the engine tells them and a foot is on the ground.
fn past_feet(actor: u32, map: &RigMap) -> Option<[f32; 2]> {
    let center = physical_rig::center_of_mass(actor).ok()?;
    let touches = physical_rig::contacts(actor).ok()?;
    let foot = |b: u16| {
        let n = map.names.get(usize::from(b)).map_or(String::new(), |n| n.to_ascii_lowercase());
        n.contains("foot") || n.contains("calf") || n.contains("toe")
    };
    let points: Vec<[f32; 2]> = touches.iter().filter(|t| t.normal.z > fall::HELD_UP && foot(t.body)).map(|t| [t.point.x, t.point.y]).collect();
    let s = fall::support(&points)?;
    Some([center.pos.x - s[0], center.pos.y - s[1]])
}

/// A falling body's frame: its bodies held, softly, to a reaching pose for
/// the way it tips (the two nearest reach clips mixed, played on from the
/// fall's start), the arms out to break the fall and the head held. A line
/// to log when the way it reaches most changes.
fn fall_reach(f: &mut Fall, actor: u32, bank: &Bank, target: &Target, map: &RigMap, reaches: [Option<u32>; 4]) -> Option<String> {
    let states = physical_rig::body_states(actor).ok()?;
    let at = |b: u16| states.iter().find(|s| s.body == b).map(|s| v3(s.pos));
    let (pelvis, head) = (at(f.pelvis)?, at(f.head)?);
    let (s, c) = f.facing.sin_cos();
    // The tip: the centre of mass past the feet while a foot is on the ground
    // (the balance it lost), else the head past the pelvis from how it leaned.
    let feet = past_feet(actor, map);
    let (dx, dy) = feet.map_or((head.x - pelvis.x - f.lean[0], head.y - pelvis.y - f.lean[1]), |d| (d[0], d[1]));
    let tip = [dx * c - dy * s, dx * s + dy * c];
    let ways = fall::reach_weights(tip, f.push);
    let clip_of = |w: usize| reaches[w].or(reaches[0]);
    let (a, b) = (clip_of(ways[0].0)?, clip_of(ways[1].0)?);
    let (ra, pa) = mm::pose_at(bank, a, f.age);
    let (rb, pb) = mm::pose_at(bank, b, f.age);
    let w = ways[1].1;
    let rot: Vec<Q> = ra.iter().zip(&rb).map(|(x, y)| x.nlerp(*y, w)).collect();
    let (_, world) = target.rig.pose(&rot, pa + (pb - pa) * w);
    let targets: Vec<MotorTarget> = (0..map.parents.len())
        .filter_map(|b| {
            let up = usize::try_from(map.parents[b]).ok()?;
            let (bone, up_bone) = (map.bones[b]?, map.bones[up]?);
            let rel = react::relative(world.get(up_bone)?.0, world.get(bone)?.0);
            let k = fall::reach_stiffness(&map.names[b]);
            Some(MotorTarget { body: u16::try_from(b).ok()?, rot: quat(rel), stiffness: k, damping: react::damping(k), max_torque: 1.0e9 })
        })
        .collect();
    let _ = physical_rig::set_targets(actor, &targets);
    let most = if ways[0].1 >= ways[1].1 { ways[0].0 } else { ways[1].0 };
    (f.reached != Some(most)).then(|| {
        f.reached = Some(most);
        format!(
            "falling, it reaches {} to break the fall ({}){}",
            fall::REACH_WAYS[most],
            bank.clips[clip_of(most).unwrap_or(a) as usize].name,
            feet.map_or(String::new(), |d| format!(", its centre of mass {:.0} units past its feet", d[0].hypot(d[1])))
        )
    })
}

/// Down: the bodies stay powered, held softly ([`fall::rest_stiffness`]) to
/// GASPALS' lying pose (`M_ragdoll_poses_OnGround`), so the body lies as a
/// person bracing on the ground rather than a corpse's heap; the pelvis, the
/// root, has no motor and lies where it falls.
fn fall_rest(actor: u32, bank: &Bank, target: &Target, map: &RigMap, clip: u32) -> usize {
    let (rot, pelvis) = mm::pose_at(bank, clip, 0.0);
    let (_, world) = target.rig.pose(&rot, pelvis);
    let targets: Vec<MotorTarget> = (0..map.parents.len())
        .filter_map(|b| {
            let up = usize::try_from(map.parents[b]).ok()?;
            let (bone, up_bone) = (map.bones[b]?, map.bones[up]?);
            let rel = react::relative(world.get(up_bone)?.0, world.get(bone)?.0);
            let k = fall::rest_stiffness(&map.names[b]);
            Some(MotorTarget { body: u16::try_from(b).ok()?, rot: quat(rel), stiffness: k, damping: react::damping(k), max_torque: 1.0e9 })
        })
        .collect();
    let n = targets.len();
    let _ = physical_rig::set_targets(actor, &targets);
    n
}

/// Seconds after which a rig's death hold is asked again: a rig the engine
/// built again (the actor let go and posed again) starts with none.
const DEATH_HOLD_AGAIN: f32 = 2.0;

/// A death under way (§9.9): the clip the rig follows and for how long the
/// engine holds it.
struct Dying {
    age: f32,
    clip: u32,
    hold: f32,
}

/// Starts a death: the whole rig powered, its pelvis free (the root has no
/// motor), pushed the way the killing hit went at the body it struck.
fn start_death(actor: u32, target: &Target, rigs: &mut HashMap<u32, RigMap>, clip: u32, hold: f32, hit: Option<&HitInfo>, push: f32) -> Option<Dying> {
    let map = rig_map(actor, target, rigs)?;
    let bodies = u16::try_from(map.parents.len()).ok()?;
    set_all(actor, bodies, BodyMode::Powered);
    if let (Some(h), Ok(states)) = (hit.filter(|h| h.force > 0.0), physical_rig::body_states(actor)) {
        let mut pos = vec![V3 { x: f32::MAX, y: f32::MAX, z: f32::MAX }; map.parents.len()];
        for b in &states {
            if let Some(p) = pos.get_mut(usize::from(b.body)) {
                *p = v3(b.pos);
            }
        }
        let point = V3 { x: h.point.x, y: h.point.y, z: h.point.z };
        let way = V3 { x: h.direction.x, y: h.direction.y, z: h.direction.z };
        if let Some(b) = react::struck(&map.names, &pos, &h.body_part, point).and_then(|b| u16::try_from(b).ok()) {
            let at = pos[usize::from(b)];
            let _ = physical_rig::impulse_at(actor, b, Vec3 { x: at.x, y: at.y, z: at.z }, Vec3 { x: way.x * push, y: way.y * push, z: way.z * push });
        }
    }
    Some(Dying { age: 0.0, clip, hold })
}

/// A dying body's frame: its bodies held to the death clip's pose at its
/// age, ever more weakly ([`death::stiffness`]).
fn death_step(d: &Dying, actor: u32, bank: &Bank, target: &Target, map: &RigMap) {
    let (rot, pelvis) = mm::pose_at(bank, d.clip, d.age);
    let (_, world) = target.rig.pose(&rot, pelvis);
    let targets: Vec<MotorTarget> = (0..map.parents.len())
        .filter_map(|b| {
            let up = usize::try_from(map.parents[b]).ok()?;
            let (bone, up_bone) = (map.bones[b]?, map.bones[up]?);
            let rel = react::relative(world.get(up_bone)?.0, world.get(bone)?.0);
            let k = death::stiffness(&map.names[b], d.age, d.hold);
            Some(MotorTarget { body: u16::try_from(b).ok()?, rot: quat(rel), stiffness: k, damping: react::damping(k), max_torque: 1.0e9 })
        })
        .collect();
    let _ = physical_rig::set_targets(actor, &targets);
}

/// A fallen body's frame: once it lies still, the get-up clip for the way
/// its chest faces, turned to the way it lies, and the rig back to the
/// pose. A line to log when it starts to get up.
fn fall_down(f: &mut Fall, actor: u32, bank: &Bank, target: &Target, end: fall::RiseEnd) -> Option<String> {
    let states = physical_rig::body_states(actor).ok()?;
    // Settled by the centre of mass, lying on the ground, where the engine
    // tells them; else by the fastest body.
    let lying = match (physical_rig::center_of_mass(actor), physical_rig::contacts(actor)) {
        (Ok(c), Ok(touches)) => {
            let held = held_up(&touches);
            if !fall::settled_on_ground(f.age, v3(c.vel).length(), held) {
                return None;
            }
            format!(", lying on {held} bodies")
        }
        _ => {
            let fastest = states.iter().map(|s| v3(s.lin_vel).length()).fold(0.0, f32::max);
            if !fall::settled(f.age, fastest) {
                return None;
            }
            String::new()
        }
    };
    let state = |b: u16| states.iter().find(|s| s.body == b);
    let (chest, head, pelvis) = (state(f.chest)?, state(f.head)?, state(f.pelvis)?);
    let roll = fall::chest_roll(q(chest.rot).rotate(f.forward), v3(pelvis.pos), v3(head.pos));
    set_all(actor, f.bodies, BodyMode::Kinematic);
    let world_way = fall::lying_way(v3(pelvis.pos), v3(head.pos));
    let Some(g) = fall::pick_getup(roll, end, &target.getups) else {
        f.rise = Some(Rise { clip: u32::MAX, heading: world_way, shift: [0.0; 2], until: 0.0, started: true });
        return Some(format!("lay still after {:.1} s; no get-up clip", f.age));
    };
    // The clip's first pose lies the way the body does: turned to it, its
    // pelvis put on the fallen one's.
    let heading = fall::rise_heading(world_way, g.way);
    let off = fall::to_world(g.pelvis, heading);
    let clip = &bank.clips[g.clip as usize];
    let until = (g.up_at + RISE_SETTLE).min((clip.length() - IDLE_BREAK_TAIL).max(0.0));
    f.rise = Some(Rise { clip: g.clip, heading, shift: [-off[0], -off[1]], until, started: false });
    Some(format!(
        "lay still after {:.1} s, {} (roll {:.0}°); gets up {} by {} (its first pose {:.0}° off, up at {:.1} s){lying}",
        f.age,
        fall::roll_word(roll),
        roll.to_degrees(),
        g.end.word(),
        clip.name,
        motion_core::sim::wrap(g.roll - roll).abs().to_degrees(),
        g.up_at
    ))
}

/// A skeleton's shape: its file, bone names and parents, and with no file
/// (the player's) its rest poses too (to 1/1000). Actors of one skeleton
/// file were sent rest poses a little apart [observed: 2026-12-11, five
/// Goodsprings people of `_male\skeleton.nif`].
fn shape_key(sent: &SkeletonInfo) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    sent.skeleton_path.hash(&mut h);
    sent.names.hash(&mut h);
    sent.parents.hash(&mut h);
    if !sent.skeleton_path.is_empty() {
        return h.finish();
    }
    for b in &sent.rest {
        for v in [b.rot.x, b.rot.y, b.rot.z, b.rot.w, b.pos.x, b.pos.y, b.pos.z] {
            ((v * 1000.0).round() as i64).hash(&mut h);
        }
    }
    h.finish()
}

/// A physical rig for `actor`, for hit reactions (none with `hit_push` 0).
fn make_rig(npcs: &mut Npcs, actor: u32) {
    if config::get_float("hit_push").unwrap_or(f64::from(HIT_PUSH_DEFAULT)) <= 0.0 || npcs.rigs.contains_key(&actor) {
        return;
    }
    match physical_rig::create_rig(actor) {
        Ok(rig) => {
            npcs.rigs.insert(actor, rig);
        }
        Err(e) => warn(&format!("motion-overhaul: {actor:08X}: no physical rig: {}", e.message)),
    }
}

/// Seconds a person posed is kept after its death's hold [design: a margin
/// for the corpse to take the body].
const DEAD_KEEP: f32 = 1.0;

/// Whether a dead person is still kept: claimed, and first seen dead less
/// than `keep` seconds ago.
fn dying_kept(npcs: &mut Npcs, actor: u32, keep: f32) -> bool {
    if keep <= 0.0 || !npcs.claims.contains_key(&actor) {
        return false;
    }
    let since = *npcs.dead_since.entry(actor).or_insert(npcs.clock);
    npcs.clock - since < keep
}

fn look_for_npcs(dt: f32) {
    let mut guard = NPCS.lock().unwrap();
    let npcs = guard.get_or_insert_with(Npcs::default);
    npcs.since += dt;
    npcs.clock += dt;
    if npcs.since < NPC_LOOK_EVERY {
        return;
    }
    npcs.since = 0.0;
    let count = config::get_float("npc_count").map_or(NPC_COUNT, |v| v as f32).clamp(0.0, lod::MOST as f32) as usize;
    if count != npcs.count {
        info(&format!("motion-overhaul: up to {count} people near the player are posed by motion matching"));
        npcs.count = count;
    }
    let Ok(at) = refs::position(PLAYER) else { return };
    // A death played on the rig (§9.9) needs the claim and the rig until the
    // corpse takes the body: the hold and a look's wait more.
    let keep_dead = if config::get_bool("death_animation").unwrap_or(true) {
        config::get_float("death_hold").map_or(death::HOLD, |v| v as f32).clamp(0.5, death::HOLD_MOST) + DEAD_KEEP
    } else {
        0.0
    };
    let mut near: Vec<(f32, u32)> = spatial_query::actors_in_radius(at, NPC_LET_GO, 64)
        .unwrap_or_default()
        .into_iter()
        .filter(|&a| a != PLAYER && !actors::is_dead(a) && actors::race(a).is_ok())
        .filter_map(|a| Some((refs::distance(PLAYER, a).ok()?, a)))
        .collect();
    let clock = npcs.clock;
    npcs.dead_since.retain(|a, at| npcs.claims.contains_key(a) && clock - *at < keep_dead + NPC_LOOK_EVERY);
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Kept: those still within reach of letting go, nearest first, to the count.
    let keep: Vec<u32> = near
        .iter()
        .filter(|(d, a)| *d <= NPC_REACH || (npcs.claims.contains_key(a) && *d <= NPC_LET_GO))
        .take(count)
        .map(|&(_, a)| a)
        .collect();
    let gone: Vec<u32> = npcs.claims.keys().copied().filter(|a| !keep.contains(a)).collect();
    for actor in gone {
        // Dead (the nearby search finds no dead), kept through its death.
        if actors::is_dead(actor) && dying_kept(npcs, actor, keep_dead) {
            continue;
        }
        if let Some(claim) = npcs.claims.remove(&actor) {
            let _ = pose_control::release_pose(claim);
            if let Some(m) = npcs.moves.remove(&actor) {
                let _ = movement_control::release_movement(m);
            }
            if let Some(rig) = npcs.rigs.remove(&actor) {
                let _ = physical_rig::destroy_rig(rig);
            }
            info(&format!("motion-overhaul: {actor:08X} goes back to the game's pose"));
        }
    }
    let mut new = 0;
    for actor in keep {
        if npcs.claims.contains_key(&actor) {
            continue;
        }
        if new == NPC_NEW_EACH {
            npcs.since = NPC_LOOK_EVERY - NPC_LOOK_SOON;
            break;
        }
        new += 1;
        let spec = ClaimSpec {
            bones: ClaimBones::All,
            extra: Vec::new(),
            priority: 60,
            // The game's own pose comes along for the weapon aim.
            vanilla_as_input: true,
        };
        match pose_control::claim_pose(actor, &spec) {
            Ok(claim) => {
                info(&format!("motion-overhaul: {actor:08X} is posed by motion matching"));
                npcs.claims.insert(actor, claim);
                if config::get_bool("npc_root_motion").unwrap_or(true) {
                    match movement_control::claim_movement(actor, RootMotionMode::ModDisplacement) {
                        Ok(m) => {
                            npcs.moves.insert(actor, m);
                        }
                        Err(e) => warn(&format!("motion-overhaul: {actor:08X}: its movement stays the game's: {}", e.message)),
                    }
                }
                make_rig(npcs, actor);
            }
            Err(e) => warn(&format!("motion-overhaul: {actor:08X} not claimed: {}", e.message)),
        }
    }
}

/// Sends the camera (config `camera_*`, the aiming zoom too), the controller's sprint (`pad_sprint_toggle`)
/// and the holster (`holster_*`) on the player's movement claim.
fn send_movement_settings(movement: MovementClaim) {
    // The third-person camera: the shoulder switch (a press of the chosen button) and a
    // spring arm's lag.
    // Camera lag off: none; the turn's lag while aiming only if asked.
    let lag_on = config::get_bool("camera_lag").unwrap_or(true);
    let lag = |key: &str, default: f32| {
        if lag_on { config::get_float(key).map_or(default, |v| v as f32).clamp(0.0, 1.0) } else { 0.0 }
    };
    let turn_lag = lag("camera_turn_lag", 0.06);
    let (shoulder_button, button_name) = match config::get_text("camera_shoulder_button").as_deref() {
        Some("D-pad right") => (ShoulderButton::DpadRight, "D-pad right"),
        Some("D-pad up") => (ShoulderButton::DpadUp, "D-pad up"),
        Some("D-pad down") => (ShoulderButton::DpadDown, "D-pad down"),
        _ => (ShoulderButton::DpadLeft, "D-pad left"),
    };
    let camera = CameraSpec {
        shoulder_switch: config::get_bool("camera_shoulder_switch").unwrap_or(true),
        shoulder_button,
        follow_lag: lag("camera_follow_lag", 0.12),
        turn_lag,
        aim_turn_lag: if config::get_bool("camera_lag_aiming").unwrap_or(false) { turn_lag } else { 0.0 },
        aim_zoom: config::get_float("camera_aim_zoom").map_or(50.0, |v| v as f32).clamp(0.0, 50.0),
        crosshair_dot: if config::get_bool("crosshair_dot").unwrap_or(true) {
            config::get_float("crosshair_dot_size").map_or(3.0, |v| v as f32).clamp(2.0, 5.0)
        } else {
            0.0
        },
    };
    match movement_control::set_camera(movement, camera) {
        Ok(()) => info(&format!(
            "motion-overhaul: the camera: shoulder switch {}, follow lag {:.2} s, turn lag {:.2} s ({:.2} s aiming), aim zoom {:.0}, crosshair dot {:.0}, shoulder button {}",
            if camera.shoulder_switch { "on" } else { "off" },
            camera.follow_lag,
            camera.turn_lag,
            camera.aim_turn_lag,
            camera.aim_zoom,
            camera.crosshair_dot,
            button_name
        )),
        Err(e) => warn(&format!("motion-overhaul: the camera stays the engine's: {}", e.message)),
    }
    // The controller's Sprint button toggles.
    let toggle = config::get_bool("pad_sprint_toggle").unwrap_or(true);
    let mode = if toggle { SprintMode::PadToggle } else { SprintMode::Settings };
    match movement_control::set_sprint(movement, mode) {
        Ok(()) if toggle => info("motion-overhaul: the controller's Sprint button toggles a sprint"),
        Ok(()) => info("motion-overhaul: the controller's Sprint button is held to sprint"),
        Err(e) => warn(&format!("motion-overhaul: the controller's Sprint button stays held: {}", e.message)),
    }
    let holster = holster_spec();
    match movement_control::set_holster(movement, holster) {
        Ok(()) if holster.sling => info(&format!(
            "motion-overhaul: weapons carried on the back hang in a sling at the left ribs, sway {:.2}",
            holster.sway
        )),
        Ok(()) => info("motion-overhaul: weapons carried on the back stay on the back"),
        Err(e) => warn(&format!("motion-overhaul: the holster stays the game's: {}", e.message)),
    }
}

/// The sling (config `holster_*`), as Metal Gear Solid V carries a rifle [design: the
/// owner's reference picture, 2026-12-10]: hung from the chest, the grip just below the
/// left shoulder at the lower ribs, the barrel down and back past the hip and out from the
/// body. The hip first tried looked wrong; a rough rifle sling from the ribs was asked for
/// [observed: owner, 2026-12-10]. The angles and the pivot are measured from the owner's
/// front and side views of a rifle slung so (2026-12-11): from the pivot, the muzzle 200
/// down, 185 back and 105 out (43° below level, 30° out), the pivot about 11.5 units left
/// of the body's middle, 1 forward of it and 8 below `Bip01 Spine2`; then 7° more down
/// [observed: owner, 2026-12-11, "an extra 5-10 degrees"]. The engine hangs each weapon
/// from its middle (its model's measured bounds).
fn holster_spec() -> HolsterSpec {
    let get = |key: &str, default: f32, least: f32, most: f32| {
        config::get_float(key).map_or(default, |v| v as f32).clamp(least, most)
    };
    let down = get("holster_angle", 50.0, 0.0, 85.0).to_radians();
    let out = get("holster_flare", 30.0, 0.0, 60.0).to_radians();
    let level = down.cos();
    HolsterSpec {
        sling: config::get_bool("holster_sling").unwrap_or(true),
        anchor: SlingAnchor::Chest,
        // x right, y forward, z up, units from the chest bone (`Bip01 Spine2`): the left
        // side, down at the lower ribs; the weapon's middle hangs here.
        place: Vec3 {
            x: -get("holster_out", 11.0, 0.0, 40.0),
            y: -get("holster_back", -8.0, -20.0, 20.0),
            z: -get("holster_down", 15.0, -20.0, 40.0),
        },
        barrel: Vec3 { x: -level * out.sin(), y: -level * out.cos(), z: -down.sin() },
        // The top as near up as the barrel lets it (the engine squares it): the trigger
        // toward the floor [design: owner 2026-12-11].
        top: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        sway: get("holster_sway", 1.0, 0.0, 1.0),
        // A tenth of its length behind its middle, toward the stock [design: owner
        // 2026-12-11, "10% more towards the stock/handle"].
        pivot: -get("holster_pivot", 10.0, -50.0, 50.0) / 100.0,
    }
}

fn info(message: &str) {
    log::write(Level::Info, message);
}

fn warn(message: &str) {
    log::write(Level::Warn, message);
}

fn q(v: Quat) -> Q {
    Q::new(v.x, v.y, v.z, v.w)
}

fn quat(v: Q) -> Quat {
    Quat {
        x: v.x,
        y: v.y,
        z: v.z,
        w: v.w,
    }
}

fn v3(v: Vec3) -> V3 {
    V3 {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

fn vec3(v: V3) -> Vec3 {
    Vec3 {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

impl Motion {
    /// Reads the stick's settings now and then (a change in the menu shows
    /// within a second).
    fn read_settings(&mut self, dt: f32) {
        // The settings' lines a few a call: a motion call may log 16 lines,
        // and the first one's settings with a skeleton's set-up ran past it
        // (the weapon aim's line was lost) [observed 2026-12-12, smoke].
        for _ in 0..SAID_EACH {
            match self.said.pop_front() {
                Some(line) => info(&line),
                None => break,
            }
        }
        let age = self.curve_age.map_or(SETTINGS_EVERY, |a| a + dt);
        if age < SETTINGS_EVERY {
            self.curve_age = Some(age);
            return;
        }
        let mut told = Vec::new();
        let mut say = |line: &str| told.push(line.to_string());
        let d = Curve::default();
        let get = |key: &str, default: f32| config::get_float(key).map_or(default, |v| v as f32);
        let curve = Curve {
            walk_at: get("stick_walk_at", d.walk_at),
            run_at: get("stick_run_at", d.run_at),
            least: get("stick_least", d.least),
        }
        .checked();
        if self.curve_age.is_none() || curve != self.curve {
            say(&format!(
                "motion-overhaul: stick: a full walk at {:.2} of a push, a run from {:.2}, the least pace {:.2} of the walk's",
                curve.walk_at, curve.run_at, curve.least
            ));
        }
        let aim_spine = get("aim_spine", AIM_SPINE).clamp(0.0, 1.0);
        let aim_spine_aiming = get("aim_spine_aiming", AIM_SPINE_AIMING).clamp(0.0, 1.0);
        let aim_ahead = get("aim_ahead", AIM_AHEAD).clamp(0.0, 30.0);
        let aim_turn_ahead = get("aim_turn_ahead", AIM_TURN_AHEAD).clamp(0.0, 30.0);
        if self.curve_age.is_none()
            || (aim_spine, aim_spine_aiming, aim_ahead, aim_turn_ahead)
                != (self.aim_spine, self.aim_spine_aiming, self.aim_ahead, self.aim_turn_ahead)
        {
            say(&format!(
                "motion-overhaul: with a weapon drawn the hands reach for the game's grip, the spine taking {aim_spine:.2} of the aim's bend ({aim_spine_aiming:.2} aiming), the hands {aim_ahead:.1} units out at a sprint and {aim_turn_ahead:.1} more in a turn"
            ));
        }
        let d = LookLimits::default();
        let deg = |key: &str, default: f32, most: f32| get(key, default.to_degrees()).clamp(0.0, most).to_radians();
        let look_limits = LookLimits {
            yaw: deg("look_yaw", d.yaw, 90.0),
            up: deg("look_up", d.up, 60.0),
            down: deg("look_down", d.down, 60.0),
            ..d
        };
        let full_count = get("npc_full_detail", lod::FULL as f32).clamp(0.0, lod::MOST as f32).round() as usize;
        if self.curve_age.is_none() || full_count != self.full_count {
            say(&format!(
                "motion-overhaul: the nearest {full_count} people within {:.0} units get full detail (motion matching, foot IK)",
                lod::NEAR
            ));
        }
        self.full_count = full_count;
        let look_on = config::get_bool("look_at").unwrap_or(true);
        if self.curve_age.is_none() || (look_on, look_limits) != (self.look_on, self.look_limits) {
            say(&format!(
                "motion-overhaul: head look {}: up to {:.0} degrees either way, {:.0} up and {:.0} down",
                if look_on { "on" } else { "off" },
                look_limits.yaw.to_degrees(),
                look_limits.up.to_degrees(),
                look_limits.down.to_degrees()
            ));
        }
        let recoil = get("recoil", 1.0).clamp(0.0, 3.0);
        if self.curve_age.is_none() || recoil != self.recoil {
            say(&format!("motion-overhaul: a shot kicks the upper body back, {recoil:.2} of the weapon type's kick"));
        }
        self.recoil = recoil;
        let flinch = get("flinch", FLINCH_DEFAULT).clamp(0.0, 3.0);
        if self.curve_age.is_none() || flinch != self.flinch {
            say(&format!("motion-overhaul: a hit throws the upper body the way it travels, {flinch:.2} of the body part's flinch"));
        }
        self.flinch = flinch;
        let hit_push = get("hit_push", HIT_PUSH_DEFAULT).clamp(0.0, 60000.0);
        if self.curve_age.is_none() || hit_push != self.hit_push {
            say(&format!(
                "motion-overhaul: a hit {}",
                if hit_push > 0.0 {
                    format!("looses the bodies where it struck and pushes them ({hit_push:.0})")
                } else {
                    "moves no physical bodies".into()
                }
            ));
        }
        self.hit_push = hit_push;
        let stumble = get("stumble", 1.0).clamp(0.0, 3.0);
        if self.curve_age.is_none() || stumble != self.stumble {
            say(&format!(
                "motion-overhaul: a hit {}",
                if stumble > 0.0 {
                    format!("shoves your step the way it went, a leg's most ({stumble:.2})")
                } else {
                    "shoves no steps".into()
                }
            ));
        }
        self.stumble = stumble;
        let landing_stumble = config::get_bool("landing_stumble").unwrap_or(true);
        if self.curve_age.is_none() || landing_stumble != self.landing_stumble {
            say(&format!(
                "motion-overhaul: a hard landing on the move {}",
                if landing_stumble { "stumbles forward" } else { "lands heavily" }
            ));
        }
        self.landing_stumble = landing_stumble;
        let relaxed = config::get_bool("relaxed").unwrap_or(true);
        let relaxed_player = config::get_bool("relaxed_player").unwrap_or(false);
        if self.curve_age.is_none() || (relaxed, relaxed_player) != (self.relaxed, self.relaxed_player) {
            say(&format!(
                "motion-overhaul: people at ease move {}",
                match (relaxed, relaxed_player) {
                    (false, _) => "as in combat (the Neutral style)",
                    (true, false) => "relaxed, the player as in combat",
                    (true, true) => "relaxed, the player too",
                }
            ));
        }
        self.relaxed = relaxed;
        self.relaxed_player = relaxed_player;
        let debug_overlay = config::get_bool("debug_overlay").unwrap_or(false);
        let debug_shown = debug_overlay && motion_debug::shown();
        if (self.curve_age.is_none() && debug_overlay)
            || (debug_overlay, debug_shown) != (self.debug_overlay, self.debug_shown)
        {
            say(&format!(
                "motion-overhaul: the debug overlay {}",
                match (debug_overlay, debug_shown) {
                    (false, _) => "off",
                    (true, true) => "on: each person's path ahead, facing, velocity and clip, and the budget over the player",
                    (true, false) => "on, but drawn only in development mode (--codemod-dev, Mod drawings ticked on the F9 Gizmos tab)",
                }
            ));
        }
        self.debug_overlay = debug_overlay;
        self.debug_shown = debug_shown;
        let slide_on = config::get_bool("slide").unwrap_or(true);
        let slide_first_person = slide_on && config::get_bool("slide_first_person").unwrap_or(true);
        if self.curve_age.is_none() || (slide_on, slide_first_person) != (self.slide_on, self.slide_first_person) {
            say(&format!(
                "motion-overhaul: {}",
                match (slide_on, slide_first_person) {
                    (false, _) => "no slides: a crouch at a sprint stops as in the game",
                    (true, false) => "a crouch at a sprint slides, in third person",
                    (true, true) => "a crouch at a sprint slides, in third and first person",
                }
            ));
        }
        self.slide_on = slide_on;
        self.slide_first_person = slide_first_person;
        let slide_volume = config::get_float("slide_sound_volume").map_or(SLIDE_SOUND_VOLUME, |v| v as f32).clamp(0.0, 1.0);
        if self.curve_age.is_none() || slide_volume != self.slide_sound.volume {
            say(&format!("motion-overhaul: the slide's sound at {:.0}%", slide_volume * 100.0));
        }
        self.slide_sound.volume = slide_volume;
        let foot_lock = config::get_bool("foot_lock").unwrap_or(true);
        if self.curve_age.is_none() || foot_lock != self.foot_lock {
            say(&format!(
                "motion-overhaul: {}",
                if foot_lock {
                    "planted feet are held where they land until the clip lifts them"
                } else {
                    "no foot locking: the feet go where the clips put them"
                }
            ));
        }
        self.foot_lock = foot_lock;
        let down_on = config::get_bool("fall_down_pose").unwrap_or(true);
        if self.curve_age.is_none() || down_on != self.down_on {
            say(&format!(
                "motion-overhaul: a body down {}",
                if down_on { "is held softly in a lying pose" } else { "goes limp" }
            ));
        }
        self.down_on = down_on;
        let balance_on = config::get_bool("balance").unwrap_or(true);
        if self.curve_age.is_none() || balance_on != self.balance_on {
            say(&format!(
                "motion-overhaul: {}",
                if balance_on {
                    "people hit watch their balance: they step when a push tips them and fall when steps cannot catch it"
                } else {
                    "people hit keep their feet unless a hit cripples a leg"
                }
            ));
        }
        self.balance_on = balance_on;
        let death_hold = if config::get_bool("death_animation").unwrap_or(true) {
            get("death_hold", death::HOLD).clamp(0.5, death::HOLD_MOST)
        } else {
            0.0
        };
        if self.curve_age.is_none() || death_hold != self.death_hold {
            say(&format!(
                "motion-overhaul: {}",
                if death_hold > 0.0 {
                    format!("people killed play a death on their rigs for {death_hold:.1} s before they fall as corpses")
                } else {
                    "people killed fall as the game's corpses at once".into()
                }
            ));
        }
        self.death_hold = death_hold;
        let fall_on = config::get_bool("fall").unwrap_or(true);
        let fall_player = config::get_bool("fall_player").unwrap_or(false);
        if self.curve_age.is_none() || (fall_on, fall_player) != (self.fall_on, self.fall_player) {
            say(&format!(
                "motion-overhaul: a hit that cripples a leg {}",
                match (fall_on, fall_player) {
                    (false, false) => "fells nobody",
                    (true, false) => "fells people (not you), who get up when they lie still",
                    (false, true) => "fells you (not others), and you get up when you lie still",
                    (true, true) => "fells people and you, who get up when they lie still",
                }
            ));
        }
        self.fall_on = fall_on;
        self.fall_player = fall_player;
        self.look_on = look_on;
        let look_poses = config::get_bool("look_poses").unwrap_or(true);
        if self.curve_age.is_none() || look_poses != self.look_poses {
            say(&format!(
                "motion-overhaul: the head look {}",
                if look_poses { "follows GASP's look poses, the spine joining in" } else { "turns the neck and head alone" }
            ));
        }
        self.look_poses = look_poses;
        let breathing = get("breathing", 1.0).clamp(0.0, 2.0);
        if self.curve_age.is_none() || breathing != self.breathing {
            say(&format!(
                "motion-overhaul: {}",
                if breathing > 0.0 {
                    format!("breathing at {breathing:.2}: shallow at rest, deep and fast after running or a sprint")
                } else {
                    "no breathing".into()
                }
            ));
        }
        self.breathing = breathing;
        self.look_limits = look_limits;
        self.aim_turn_ahead = aim_turn_ahead;
        self.aim_spine = aim_spine;
        self.aim_spine_aiming = aim_spine_aiming;
        self.aim_ahead = aim_ahead;
        self.curve = curve;
        self.curve_age = Some(0.0);
        self.said.extend(told);
    }

    /// Builds one stance of one skeleton's look offsets (a frame's share of
    /// the work), logging when a skeleton's are whole.
    fn step_offsets(&mut self) {
        let Some(bank) = &self.bank else { return };
        let Some((id, target)) = self.targets.iter_mut().find_map(|(id, t)| t.as_mut().filter(|t| t.offsets_next < 4).map(|t| (*id, t))) else {
            return;
        };
        if target.offsets_next == 3 {
            target.getups = getup_measures(bank, &target.rig, &target.names, &self.getups);
            target.offsets_next = 4;
            if !target.getups.is_empty() {
                let lies: Vec<String> = target
                    .getups
                    .iter()
                    .map(|g| format!("{} {} {:.0}° up at {:.1} s", bank.clips[g.clip as usize].name, g.end.word(), g.roll.to_degrees(), g.up_at))
                    .collect();
                info(&format!("motion-overhaul: skeleton {id}: get-ups measured: {}", lies.join("; ")));
            }
            return;
        }
        if target.offsets_next == 2 {
            target.breath = breath_poses(bank, &target.rig, &target.names);
            target.offsets_next = 3;
            if let Some(b) = &target.breath {
                info(&format!(
                    "motion-overhaul: skeleton {id}: breathing, {} frames over {}",
                    b.frames.len(),
                    b.bones.iter().map(|&(i, _)| target.names[i].as_str()).collect::<Vec<_>>().join(", ")
                ));
            }
            return;
        }
        let stance = usize::from(target.offsets_next);
        match look_offsets(bank, &target.rig, &target.names, stance) {
            Some((bones, spine, grid)) => {
                let o = target.offsets.get_or_insert_with(|| Offsets { bones, spine, grid: [Vec::new(), Vec::new()] });
                o.grid[stance] = grid;
                target.offsets_next += 1;
                if target.offsets_next == 2 {
                    info(&format!(
                        "motion-overhaul: skeleton {id}: the look follows GASP's look poses ({} cells, standing and crouched) over {}",
                        o.grid[0].len(),
                        o.bones.iter().map(|&b| target.names[b].as_str()).collect::<Vec<_>>().join(", ")
                    ));
                }
            }
            None => {
                target.offsets = None;
                target.offsets_next = 2;
            }
        }
    }

    /// Load the clip bank once; true in the call that loaded it.
    fn load_bank(&mut self) -> bool {
        if self.bank.is_some() || self.bank_failed {
            return false;
        }
        let loaded = anim_assets::read_package_file(BANK)
            .map_err(|e| e.message)
            .and_then(|bytes| Bank::from_bytes(&bytes));
        match loaded {
            Ok(bank) => {
                self.graphs = [
                    Locomotion::new(&bank, Stance::Stand),
                    Locomotion::new(&bank, Stance::Crouch),
                ];
                let ready = |g: &Locomotion| if g.ready() { "ready" } else { "none" };
                info(&format!(
                    "motion-overhaul: bank of {} clips, {} tracks, locomotion graph {}, crouched {}",
                    bank.clips.len(),
                    bank.tracks.len(),
                    ready(&self.graphs[0]),
                    ready(&self.graphs[1]),
                ));
                if bank.matching.is_empty() {
                    info(if mm::usable(&bank) {
                        "motion-overhaul: the bank has no matching database (bake it again with motion-bake): the locomotion graph poses the body"
                    } else {
                        "motion-overhaul: the clips have no root motion: the locomotion graph poses the body"
                    });
                } else {
                    match Database::from_bytes(&bank.matching, &bank) {
                        Ok(db) => {
                            info(&format!(
                                "motion-overhaul: motion matching: {} frames from {} clips",
                                db.len(),
                                db.clips()
                            ));
                            if db.has_style(Style::Relaxed) {
                                let n = (0..bank.clips.len() as u32)
                                    .filter(|&c| db.style_of(c) == Style::Relaxed)
                                    .count();
                                info(&format!("motion-overhaul: relaxed style: {n} clips"));
                            }
                            self.db = Some(db);
                            self.air_clips = AirClips::new(&bank);
                            self.slide_clips = SlideClips::new(&bank);
                            self.cross_clips = CrossClips::new(&bank);
                            self.idle_breaks = IdleBreaks::new(&bank);
                            self.hit_reacts = HitReacts::new(&bank);
                            self.getups = (0..bank.clips.len() as u32)
                                .filter(|&i| {
                                    let c = &bank.clips[i as usize];
                                    c.gait == Gait::Air && fall::RiseEnd::of_name(&c.name).is_some()
                                })
                                .collect();
                            self.down_clip = bank.clips.iter().position(|c| c.gait == Gait::Air && c.name.ends_with("_poses_OnGround")).map(|i| i as u32);
                            self.reaches = fall::REACH_WAYS.map(|w| {
                                bank.clips.iter().position(|c| c.gait == Gait::Air && c.name.ends_with(&format!("_reach_{w}"))).map(|i| i as u32)
                            });
                            if !self.getups.is_empty() {
                                let ends = [fall::RiseEnd::Stand, fall::RiseEnd::Walk, fall::RiseEnd::Run, fall::RiseEnd::Crouch]
                                    .map(|e| self.getups.iter().filter(|&&c| fall::RiseEnd::of_name(&bank.clips[c as usize].name) == Some(e)).count());
                                info(&format!(
                                    "motion-overhaul: getting up: {} clips ({} standing, {} walking, {} running, {} crouched); reaching to break a fall: {} ways",
                                    self.getups.len(),
                                    ends[0],
                                    ends[1],
                                    ends[2],
                                    ends[3],
                                    self.reaches.iter().flatten().count()
                                ));
                            }
                            for (i, c) in bank.clips.iter().enumerate() {
                                if let Some(s) = death::side_of(&c.name).filter(|_| c.gait == Gait::Air) {
                                    self.death_clips[s].push(i as u32);
                                }
                            }
                            if self.death_clips.iter().any(|v| !v.is_empty()) {
                                info(&format!(
                                    "motion-overhaul: deaths: {} clips ({})",
                                    self.death_clips.iter().map(Vec::len).sum::<usize>(),
                                    death::SIDES.iter().zip(&self.death_clips).map(|(s, v)| format!("{} {s}", v.len())).collect::<Vec<_>>().join(", ")
                                ));
                            }
                            if self.hit_reacts.count() > 0 {
                                info(&format!(
                                    "motion-overhaul: hit reactions: {} clips; stumbles from {} sides",
                                    self.hit_reacts.count(),
                                    self.hit_reacts.stumbles.iter().flatten().count()
                                ));
                            }
                            if !self.idle_breaks.clips.is_empty() {
                                info(&format!(
                                    "motion-overhaul: idle breaks: {} clips, {} relaxed",
                                    self.idle_breaks.clips.len(),
                                    self.idle_breaks.relaxed.len()
                                ));
                            }
                            if self.cross_clips.count() > 0 {
                                info(&format!(
                                    "motion-overhaul: traversal: {} hurdle, vault and mantle clips",
                                    self.cross_clips.count()
                                ));
                            }
                            if self.slide_clips.ready() {
                                info("motion-overhaul: slides: a way in, a loop and 4 ways out");
                            }
                            if self.air_clips.ready() {
                                let n = self.air_clips.start.iter().flatten().count()
                                    + self.air_clips.land.iter().flatten().flatten().count();
                                info(&format!(
                                    "motion-overhaul: jumps: a fall loop and {n} take-off and landing clips"
                                ));
                            }
                        }
                        Err(e) => warn(&format!(
                            "motion-overhaul: the matching database cannot be read ({e}): the locomotion graph poses the body"
                        )),
                    }
                }
                self.bank = Some(bank);
            }
            Err(e) => {
                self.bank_failed = true;
                warn(&format!(
                    "motion-overhaul: no clip bank ({BANK}): {e}; bake it first (README.md)"
                ));
            }
        }
        true
    }

    fn learn_skeleton(&mut self, actor: u32, sent: &SkeletonInfo) {
        let Some(bank) = &self.bank else { return };
        let key = shape_key(sent);
        if let Some(target) = self.shapes.get(&key).cloned() {
            if let Some(t) = &target {
                info(&format!(
                    "motion-overhaul: {actor:08X}: skeleton {:?} of {} bones: {} of {} tracks, scale {:.1} units/m, the rig of an earlier actor",
                    sent.skeleton_path,
                    sent.names.len(),
                    t.rig.tracks_found,
                    bank.tracks.len(),
                    t.rig.scale
                ));
            }
            self.targets.insert(sent.skeleton_id, target);
            return;
        }
        let skeleton = Skeleton {
            names: sent.names.clone(),
            parents: sent.parents.clone(),
            rest: sent
                .rest
                .iter()
                .map(|b| (q(b.rot).normalized(), v3(b.pos)))
                .collect(),
        };
        let target = match Rig::new(&skeleton, bank) {
            Ok(rig) => {
                let forward = rig.frame.rotate(V3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                });
                let missing: Vec<&str> = bank
                    .tracks
                    .iter()
                    .filter(|t| !skeleton.names.contains(&t.target))
                    .map(|t| t.target.as_str())
                    .collect();
                info(&format!(
                    "motion-overhaul: {actor:08X}: skeleton {:?} of {} bones: {} of {} tracks, scale {:.1} units/m, forward ({:.2}, {:.2}){}",
                    sent.skeleton_path,
                    skeleton.names.len(),
                    rig.tracks_found,
                    bank.tracks.len(),
                    rig.scale,
                    forward.x,
                    forward.y,
                    if missing.is_empty() {
                        String::new()
                    } else {
                        format!(", missing {}", missing.join(", "))
                    }
                ));
                let all = rig.written(|_| true);
                let body = rig.written(|k| !bank.tracks[k].region.is_arm());
                let find = |name: &str| skeleton.names.iter().position(|n| n == name);
                let spine: Vec<usize> = AIM_SPINE_BONES.iter().filter_map(|n| find(n)).collect();
                let arms: Vec<[usize; 3]> = AIM_ARMS
                    .iter()
                    .filter_map(|[u, f, h]| Some([find(u)?, find(f)?, find(h)?]))
                    .collect();
                let aim = match (spine.last(), arms.is_empty()) {
                    (Some(&chest), false) => {
                        let mut under = vec![false; skeleton.names.len()];
                        for &[_, _, hand] in &arms {
                            for b in rig.subtree(hand) {
                                under[b] = b != hand;
                            }
                        }
                        let drawn: Vec<u32> = all.iter().copied().filter(|&b| !under[b as usize]).collect();
                        info(&format!(
                            "motion-overhaul: {actor:08X}: with a weapon drawn {} arms reach for the game's grip, {} spine bones share the aim, chest {:?}",
                            arms.len(),
                            spine.len(),
                            skeleton.names[chest]
                        ));
                        Some((AimSet { spine, chest, arms }, drawn))
                    }
                    _ => {
                        warn(&format!(
                            "motion-overhaul: {actor:08X}: no spine and arm bones for the weapon aim; the arms alone are left to the game"
                        ));
                        None
                    }
                };
                let look = LookSet::new(
                    &skeleton.parents,
                    LOOK_CHEST.iter().find_map(|n| find(n)),
                    &LOOK_CHAIN.map(|(n, share)| (find(n), share)),
                    forward,
                    rig.frame.rotate(V3 { x: 0.0, y: 0.0, z: 1.0 }),
                );
                match &look {
                    Some(set) => info(&format!(
                        "motion-overhaul: {actor:08X}: the head looks by {}",
                        set.chain.iter().map(|&(b, s)| format!("{} {s:.2}", skeleton.names[b])).collect::<Vec<_>>().join(", ")
                    )),
                    None => warn(&format!("motion-overhaul: {actor:08X}: no chest, neck or head bones: no head look")),
                }
                let kick = LookSet::new(
                    &skeleton.parents,
                    LOOK_CHEST.iter().find_map(|n| find(n)),
                    &KICK_SPINE.map(|(n, share)| (find(n), share)),
                    forward,
                    rig.frame.rotate(V3 { x: 0.0, y: 0.0, z: 1.0 }),
                );
                Some(Target {
                    rig,
                    names: skeleton.names.clone(),
                    all,
                    body,
                    aim,
                    look,
                    offsets: None,
                    offsets_next: 0,
                    getups: Vec::new(),
                    breath: None,
                    kick,
                })
            }
            Err(e) => {
                warn(&format!(
                    "motion-overhaul: {actor:08X}: skeleton {:?} cannot be retargeted: {e}",
                    sent.skeleton_path
                ));
                None
            }
        };
        self.shapes.insert(key, target.clone());
        self.targets.insert(sent.skeleton_id, target);
    }

    /// Writes a line when the leading clip changes, at most every few seconds.
    fn report(&mut self, actor: u32, dt: f32, speed: f32, used: &[(usize, f32)], notes: &str) {
        let Some(bank) = &self.bank else { return };
        let mut used = used.to_vec();
        used.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top = used
            .first()
            .map_or(String::new(), |&(c, _)| bank.clips[c].name.clone());
        let report = self
            .last_report
            .entry(actor)
            .or_insert((String::new(), REPORT_EVERY));
        report.1 += dt;
        if report.0 == top || report.1 < REPORT_EVERY {
            return;
        }
        let parts: Vec<String> = used
            .iter()
            .map(|&(c, w)| format!("{} {:.2}", bank.clips[c].name, w))
            .collect();
        info(&format!(
            "motion-overhaul: {actor:08X} at {speed:.0} units/s: {}{notes}",
            parts.join(", "),
        ));
        *report = (top, 0.0);
    }
}

/// Frames whose pose the game keeps (`jumps`: the mod has jump clips, so the
/// air is its own).
fn game_pose(frame: &ActorFrameIn, jumps: bool) -> bool {
    frame.flags.intersects(
        FrameFlags::FIRST_PERSON | FrameFlags::SUSPENDED | FrameFlags::RAGDOLLED | FrameFlags::DEAD,
    ) || frame.intent.stance == GameStance::Swim
        || (frame.intent.stance == GameStance::Airborne && !jumps)
}

/// A frame of the airborne states: a take-off or the fall when the actor
/// leaves the ground, the fall once the take-off ends, a landing when it is
/// back; each played by `player` with no search until it has shown. Returns
/// the lines to log.
#[allow(clippy::too_many_arguments)]
fn air_step(
    air: &mut Air,
    player: &mut Player,
    bank: &Bank,
    clips: &AirClips,
    frame: &ActorFrameIn,
    dt: f32,
    jumped: bool,
    stumbles: bool,
) -> (Vec<String>, bool) {
    let mut stumbled = false;
    let mut lines = Vec::new();
    let name = |c: u32| bank.clips[c as usize].name.clone();
    air.since_jump = if jumped { 0.0 } else { air.since_jump + dt };
    let airborne = frame.intent.stance == GameStance::Airborne;
    let ground_speed = frame.velocity.x.hypot(frame.velocity.y);
    let rise = frame.velocity.z;
    match (air.phase, airborne) {
        (AirPhase::Ground, true) => {
            air.time = 0.0;
            air.fall_speed = (-rise).max(0.0);
            air.carried = ground_speed;
            let gait = air_gait(ground_speed);
            let start = AirClips::pick(&clips.start, gait);
            let jump = rise > JUMP_RISE || air.since_jump < JUMP_RECENT;
            if let (true, Some((c, from))) = (jump, start) {
                player.play(bank, c, from, f32::MAX);
                air.phase = AirPhase::Rising;
                lines.push(format!(
                    "jump at {ground_speed:.0} units/s: {} from {from:.2} s",
                    name(c)
                ));
            } else {
                air.phase = AirPhase::Leaving;
            }
        }
        (AirPhase::Leaving, true) => {
            air.time += dt;
            air.fall_speed = air.fall_speed.max(-rise);
            air.carried = ground_speed;
            let sinking = air.time >= AIR_GRACE && air.fall_speed > AIR_SINK;
            if sinking || air.time >= AIR_LONG || rise < -FALL_FROM {
                if let Some((c, from)) = clips.fall {
                    player.play(bank, c, from, f32::MAX);
                    air.phase = AirPhase::Falling;
                    lines.push(format!(
                        "off the ground at {ground_speed:.0} units/s: {}",
                        name(c)
                    ));
                }
            }
        }
        (AirPhase::Leaving, false) => air.phase = AirPhase::Ground,
        (AirPhase::Rising, true) => {
            air.time += dt;
            air.fall_speed = air.fall_speed.max(-rise);
            air.carried = ground_speed;
            if player.at_end(bank) || air.time >= RISE_HOLD || rise < -FALL_FROM {
                if let Some((c, from)) = clips.fall {
                    player.play(bank, c, from, f32::MAX);
                    air.phase = AirPhase::Falling;
                }
            }
        }
        (AirPhase::Falling, true) => {
            air.time += dt;
            air.fall_speed = air.fall_speed.max(-rise);
            air.carried = ground_speed;
            if let (false, Some((c, from))) = (air.flailing, clips.flail) {
                if air.time >= FLAIL_AFTER && -rise > FLAIL_FROM {
                    air.flailing = true;
                    player.play(bank, c, from, f32::MAX);
                    lines.push(format!(
                        "a long fall ({:.1} s, {:.0} units/s down): it flails ({})",
                        air.time,
                        -rise,
                        name(c)
                    ));
                }
            }
        }
        (AirPhase::Rising | AirPhase::Falling, false) => {
            air.flailing = false;
            let heavy = usize::from(air.fall_speed > HEAVY_LANDING);
            let gait = air_gait(air.carried);
            // A hard landing on the move: a stumble forward, the feet taking
            // turns from one to the next.
            let hard = stumbles && air.fall_speed > HARD_LANDING && gait > 0;
            let stumble = clips.stumble[air.stumbles % 2].or(clips.stumble[(air.stumbles + 1) % 2]).filter(|_| hard);
            if let Some((c, from)) = stumble {
                air.stumbles += 1;
                let clip = &bank.clips[c as usize];
                player.play(bank, c, from, LAND_STUMBLE_HOLD.min((clip.length() - IDLE_BREAK_TAIL - from).max(0.0)));
                player.pace = None;
                stumbled = true;
                lines.push(format!(
                    "landed hard after {:.2} s falling at {:.0} units/s, carried at {:.0}: it stumbles ({})",
                    air.time,
                    air.fall_speed,
                    air.carried,
                    name(c)
                ));
            } else if let Some((c, from)) = AirClips::pick(&clips.land[heavy], gait) {
                let left = bank.clips[c as usize].length() - from;
                let hold = (LAND_HOLD[usize::from(gait > 0)] + TOUCHDOWN_LEAD).min(left);
                player.play(bank, c, from, hold);
                lines.push(format!(
                    "landed after {:.2} s falling at {:.0} units/s, carried at {:.0}: {}",
                    air.time,
                    air.fall_speed,
                    air.carried,
                    name(c)
                ));
            } else {
                // No landing: matching takes over from the fall at once.
                player.play(bank, player.clip, player.time, 1e-3);
            }
            air.phase = AirPhase::Ground;
        }
        (AirPhase::Ground, false) => {}
    }
    (lines, stumbled)
}

struct MotionOverhaul;

impl CodeModV04 for MotionOverhaul {
    fn init() -> Result<(), String> {
        if motion_types::in_motion_tier() {
            // Read the bank here, outside the per-frame budget.
            MOTION
                .lock()
                .unwrap()
                .get_or_insert_with(Motion::default)
                .load_bank();
            return Ok(());
        }
        pose_control::claim_pose(
            PLAYER,
            &ClaimSpec {
                bones: ClaimBones::All,
                extra: Vec::new(),
                priority: 60,
                // The game's own pose comes along for the weapon aim.
                vanilla_as_input: true,
            },
        )
        .map_err(|e| e.message)?;
        let movement = movement_control::claim_movement(PLAYER, RootMotionMode::ModDisplacement)
            .map_err(|e| e.message)?;
        info("motion-overhaul: claimed the player's pose and movement");
        // The camera turns freely about the body in third person, the weapon
        // out too; the body faces where it looks only to aim (the aim then
        // laid on by IK).
        match movement_control::set_turn(movement, TurnMode::FreeAim) {
            Ok(()) => info("motion-overhaul: the camera is free of the body's turn; aiming faces it"),
            Err(e) => warn(&format!("motion-overhaul: the camera's turn stays the settings': {}", e.message)),
        }
        // The camera, the controller's sprint and the holster, sent again when their
        // settings change in the menu (`on_config_changed`).
        send_movement_settings(movement);
        *MOVEMENT.lock().unwrap() = Some(movement);
        make_rig(NPCS.lock().unwrap().get_or_insert_with(Npcs::default), PLAYER);
        // People near the player: looked for each second.
        if let Err(e) = events::subscribe(events::Filter {
            kind: events::Kind::Tick,
            subject: None,
            form: None,
        }) {
            warn(&format!("motion-overhaul: no NPCs posed: {}", e.message));
        }
        Ok(())
    }

    fn on_event(event: Event) {
        if let Event::Tick(dt) = event {
            look_for_npcs(dt);
        }
    }

    fn on_config_changed(key: &str) {
        let settings = key.starts_with("camera_") || key.starts_with("crosshair_") || key.starts_with("holster_") || key == "pad_sprint_toggle";
        if let Some(movement) = MOVEMENT.lock().unwrap().filter(|_| settings) {
            send_movement_settings(movement);
        }
    }

    fn on_motion_prepare(dt: f32, frames: Vec<ActorFrameIn>) -> Vec<MotionOut> {
        let mut guard = MOTION.lock().unwrap();
        let motion = guard.get_or_insert_with(Motion::default);
        // Loading the bank is the call's whole work: with the posing on top,
        // the first call ran past the budget on a busy machine (three games
        // at once) and the tier was stopped [observed: 2026-12-11, smoke].
        if motion.load_bank() {
            return Vec::new();
        }
        motion.read_settings(dt);
        let mut out = Vec::with_capacity(frames.len());
        // Foot IK rays: (out index, foot, ray), and each posed frame's feet height.
        let mut rays: Vec<(usize, usize, Ray)> = Vec::new();
        let mut feet_z: HashMap<usize, f32> = HashMap::new();
        // The search boxes, a slice a frame until all are built (about a
        // tenth of a millisecond each).
        if let Some(db) = motion.db.as_mut() {
            db.bound_some(BOXES_EACH);
        }
        // New skeletons: those of a shape already built at once, at most one
        // new build a frame.
        let mut built = false;
        for (actor, skeleton) in std::mem::take(&mut motion.waiting) {
            let known = motion.shapes.contains_key(&shape_key(&skeleton));
            if built && !known {
                motion.waiting.push((actor, skeleton));
                continue;
            }
            built |= !known;
            motion.learn_skeleton(actor, &skeleton);
        }
        // The look offsets, a stance a frame, not in a frame with a new
        // skeleton's own work.
        if !built && frames.iter().all(|f| f.skeleton.is_none()) {
            motion.step_offsets();
        }
        // Levels of detail: the nearest few people get full detail.
        if let Some(p) = frames.iter().find(|f| f.actor == PLAYER).map(|f| f.root.pos) {
            let people: Vec<(u32, f32)> = frames
                .iter()
                .filter(|f| f.actor != PLAYER)
                .map(|f| (f.actor, (f.root.pos.x - p.x).hypot(f.root.pos.y - p.y)))
                .collect();
            // Fewer at full detail while the calls take too much of the
            // budget (an interrupted call stops the instance).
            let load = motion_types::motion_load();
            let allowed = motion.shed.step(load, motion.full_count, dt);
            let told = motion.shed_told.map(|(n, age)| (n, age + dt));
            motion.shed_told = told;
            if told.map_or(allowed < motion.full_count, |(n, age)| n != allowed && age >= SHED_TELL_EVERY) {
                motion.shed_told = Some((allowed, 0.0));
                info(&format!(
                    "motion-overhaul: the motion budget {:.0}% used: full detail for at most {allowed} people (setting {})",
                    load * 100.0,
                    motion.full_count
                ));
            }
            if motion.debug_shown {
                motion_debug::label(
                    at(p, 0.0, 0.0, DEBUG_BUDGET_AT),
                    &format!(
                        "motion budget {:.0}% | full detail {} of {allowed} (setting {})",
                        load * 100.0,
                        people.len().min(allowed),
                        motion.full_count
                    ),
                    DEBUG_BUDGET,
                );
            }
            let mut full = lod::full_detail(&people, &motion.full, allowed);
            // Someone falling, down, getting up or stumbling keeps full
            // detail until back on their feet: only the matching plays a
            // get-up (the clip graph left one lying there [observed: the
            // owner's play 2026-12-12, a settler fled 860 units off]).
            for &(actor, _) in &people {
                if motion.falls.contains_key(&actor) || motion.stumbling.contains(&actor) {
                    full.insert(actor);
                }
            }
            for &(actor, d) in &people {
                let reduced = !full.contains(&actor);
                if motion.level_told.insert(actor, reduced) != Some(reduced) {
                    info(&format!(
                        "motion-overhaul: {actor:08X}: {} at {d:.0} units",
                        if reduced { "reduced detail (the clip graph, no foot IK)" } else { "full detail (motion matching, foot IK)" }
                    ));
                }
            }
            motion.full = full;
        }
        // Those not sent for a while (let go) leave the levels' memory; an
        // actor is not sent in every call.
        for t in motion.unseen.values_mut() {
            *t += dt;
        }
        for f in &frames {
            motion.unseen.insert(f.actor, 0.0);
        }
        motion.unseen.retain(|_, t| *t < LOD_FORGET);
        let kept: HashSet<u32> = motion.unseen.keys().copied().collect();
        motion.reduced.retain(|a, _| kept.contains(a));
        motion.level_told.retain(|a, _| kept.contains(a));
        motion.last_blend.retain(|a, _| kept.contains(a));
        motion.fades.retain(|a, _| kept.contains(a));
        motion.death_sent.retain(|a, _| kept.contains(a));
        motion.deaths.retain(|a, _| kept.contains(a));
        motion.balances.retain(|a, _| kept.contains(a));
        motion.anim_center.retain(|a, _| kept.contains(a));
        motion.locks.retain(|a, _| kept.contains(a));
        motion.flinch_rest.retain(|a, _| kept.contains(a));
        let mut searches = 0;
        for mut frame in frames {
            if frame.actor == PLAYER {
                motion.player_at = Some(V3 { x: frame.root.pos.x, y: frame.root.pos.y, z: frame.root.pos.z });
            }
            let reduced = frame.actor != PLAYER && !motion.full.contains(&frame.actor);
            // A new skeleton is the frame's whole work (the budget is per
            // frame); posing starts with the next one.
            let learned = frame.skeleton.is_some();
            if let Some(skeleton) = &frame.skeleton {
                let known = motion.shapes.contains_key(&shape_key(skeleton));
                if built && !known {
                    motion.waiting.retain(|(a, _)| *a != frame.actor);
                    motion.waiting.push((frame.actor, skeleton.clone()));
                } else {
                    built |= !known;
                    motion.learn_skeleton(frame.actor, skeleton);
                }
            }
            let wanted = frame.intent.desired_velocity;
            let mut wanted = [wanted.x, wanted.y];
            // A stick pushed part way: the pace from the mod's curve, not the
            // game's switch from a walk to a run (a sprint keeps its own).
            if let Some(a) = &frame.intent.analog {
                let len = length(wanted);
                if len > 1e-3 && frame.intent.speed_class != SpeedClass::Sprint {
                    let pace = motion.curve.pace(a.push, a.walk_speed, a.full_speed);
                    wanted = [wanted[0] / len * pace, wanted[1] / len * pace];
                }
            }
            let heading = frame.intent.desired_facing;
            let mut state = LocoState::from_bytes(&frame.state);
            let feet = read_feet(&frame.state);
            let mut sim = read_sim(&frame.state);
            let sneaking = frame.intent.stance == GameStance::Sneak && motion.graphs[1].ready();
            let target = motion
                .targets
                .get(&frame.skeleton_id)
                .and_then(Option::as_ref);
            let jumps = motion.db.is_some() && motion.air_clips.ready();
            // A fallen body's capsule may stand on what the body lies across
            // (a garden's clutter, a step): the air is no reason to give the
            // pose back while it lies or gets up [observed: owner, 2026-12-13,
            // a settler knocked down in a Goodsprings garden never got up].
            let fallen = motion.falls.contains_key(&frame.actor);
            let posing = match (&motion.bank, target) {
                (Some(_), Some(_)) => {
                    motion.graphs[0].ready() && !learned && !game_pose(&frame, jumps || fallen)
                }
                _ => false,
            };
            // The physical rig read as soon as the engine has built it, which
            // turns the engine's own staggers off before the first hit
            // (read on that hit, the engine's stagger played for it too).
            if posing && motion.hit_push > 0.0 && !motion.rigs.contains_key(&frame.actor) {
                if let Some(t) = target {
                    rig_map(frame.actor, t, &mut motion.rigs);
                }
            }
            // A fall: down until the body lies still, then up by a get-up
            // clip, the actor wishing nothing and facing the way it rises.
            if frame.flags.contains(FrameFlags::DEAD) {
                motion.falls.remove(&frame.actor);
                motion.balances.remove(&frame.actor);
            }
            // A death the engine holds for the mod (§9.9): the hold asked on
            // each rig (again now and then: a rig built again starts with none),
            // and while the actor is sent dead but not suspended, the rig
            // following a death clip for the side the killing hit came from.
            if frame.actor != PLAYER && !frame.flags.contains(FrameFlags::DEAD) && motion.rigs.contains_key(&frame.actor) {
                let want = if motion.death_clips.iter().any(|v| !v.is_empty()) { motion.death_hold } else { 0.0 };
                let sent = motion.death_sent.entry(frame.actor).or_insert((-1.0, 0.0));
                sent.1 += dt;
                if sent.0 != want || sent.1 >= DEATH_HOLD_AGAIN {
                    *sent = (want, 0.0);
                    let _ = physical_rig::set_death_hold(frame.actor, want);
                }
            }
            let dying = frame.flags.contains(FrameFlags::DEAD) && !frame.flags.contains(FrameFlags::SUSPENDED);
            if !dying {
                if let Some(d) = motion.deaths.remove(&frame.actor) {
                    info(&format!("motion-overhaul: {:08X}: its corpse falls {:.1} s into its death", frame.actor, d.age));
                }
            } else if let (false, Some(bank), Some(target)) = (motion.deaths.contains_key(&frame.actor), &motion.bank, target) {
                let hit = frame.events.iter().find_map(|e| match e {
                    AnimEvent::HitTaken(hit) => Some(hit),
                    _ => None,
                });
                let facing = motion.players.get(&frame.actor).map_or(frame.root.yaw, |p| p.body_yaw);
                let (s, c) = facing.sin_cos();
                let side = hit.map_or(0, |h| hit_side([h.direction.x * c - h.direction.y * s, h.direction.x * s + h.direction.y * c]));
                let hold = motion.death_sent.get(&frame.actor).map_or(motion.death_hold, |s| s.0);
                if let Some(clip) = death::pick(&motion.death_clips, side, motion.death_count) {
                    if let Some(d) = start_death(frame.actor, target, &mut motion.rigs, clip, hold, hit, motion.hit_push) {
                        motion.death_count += 1;
                        motion.reacts.remove(&frame.actor);
                        info(&format!(
                            "motion-overhaul: {:08X}: killed by a hit {}, it dies by {} over {hold:.1} s",
                            frame.actor,
                            hit.map_or("from nowhere known".to_string(), |h| format!("to the {} from the {}", if h.body_part.is_empty() { "body" } else { h.body_part.as_str() }, death::SIDES[side].to_ascii_lowercase())),
                            bank.clips[clip as usize].name
                        ));
                        motion.deaths.insert(frame.actor, d);
                    }
                }
            }
            if let (Some(d), Some(bank), Some(target), Some(map)) = (motion.deaths.get_mut(&frame.actor), &motion.bank, target, motion.rigs.get(&frame.actor)) {
                d.age += dt;
                death_step(d, frame.actor, bank, target, map);
            }
            if let (Some(f), Some(bank), Some(target)) = (motion.falls.get_mut(&frame.actor), &motion.bank, target) {
                f.age += dt;
                if f.rise.is_some_and(|r| !r.started) {
                    f.rise_wait += dt;
                    if f.rise_wait > RISE_WAIT_TOLD && !f.wait_told {
                        f.wait_told = true;
                        info(&format!(
                            "motion-overhaul: {:08X}: its get-up waits {:.1} s: {} ({:?}, stance {:?}{})",
                            frame.actor,
                            f.rise_wait,
                            if posing { "posed" } else { "the game holds its pose" },
                            frame.flags,
                            frame.intent.stance,
                            if reduced { ", reduced detail" } else { "" }
                        ));
                    }
                }
                if !posing && f.rise.is_some_and(|r| r.started) && !f.held_told {
                    f.held_told = true;
                    info(&format!(
                        "motion-overhaul: {:08X}: the game holds the pose while it gets up ({:?}, {:.1} s after the fall)",
                        frame.actor, frame.flags, f.age
                    ));
                }
                if !f.limp {
                    if f.age >= fall::FALL_POWERED {
                        f.limp = true;
                        let rest = motion.down_clip.filter(|_| motion.down_on).zip(motion.rigs.get(&frame.actor)).map(|(c, map)| (c, fall_rest(frame.actor, bank, target, map, c)));
                        match rest {
                            Some((c, n)) if n > 0 => info(&format!(
                                "motion-overhaul: {:08X}: down after {:.1} s: {n} bodies held softly to {}",
                                frame.actor, f.age, bank.clips[c as usize].name
                            )),
                            _ => {
                                set_all(frame.actor, f.bodies, BodyMode::Limp);
                                info(&format!("motion-overhaul: {:08X}: down after {:.1} s: the body goes limp", frame.actor, f.age));
                            }
                        }
                    } else if let Some(map) = motion.rigs.get(&frame.actor) {
                        if let Some(line) = fall_reach(f, frame.actor, bank, target, map, motion.reaches) {
                            info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                        }
                    }
                } else if f.rise.is_none() {
                    if let Some(line) = fall_down(f, frame.actor, bank, target, fall::rise_end(sneaking, length(wanted))) {
                        info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                    }
                }
                if f.age > fall::FALL_MOST + FALL_RISE_MOST {
                    let state = match (f.rise, motion.players.get(&frame.actor)) {
                        (None, _) => "it never lay still".to_string(),
                        (Some(r), _) if !r.started => "its get-up never started".to_string(),
                        (Some(_), Some(p)) => format!(
                            "its get-up held: {} at {:.2} s, {:.2} s locked",
                            bank.clips.get(p.clip as usize).map_or("no clip", |c| c.name.as_str()),
                            p.time,
                            p.lock_left()
                        ),
                        (Some(_), None) => "its get-up lost its player".to_string(),
                    };
                    info(&format!(
                        "motion-overhaul: {:08X}: the fall is dropped after {:.1} s: {state}",
                        frame.actor, f.age
                    ));
                    set_all(frame.actor, f.bodies, BodyMode::Kinematic);
                    motion.falls.remove(&frame.actor);
                }
            }
            // The flinch's rest: after a hit the body reacts to (a flinch, a
            // reaction clip, a shove, the push), the next within
            // `FLINCH_REST` seconds does nothing to the pose unless it
            // cripples (a fall); a killing hit was taken above.
            let rest = motion.flinch_rest.entry(frame.actor).or_insert(0.0);
            *rest = (*rest - dt).max(0.0);
            let hits = frame.events.iter().filter(|e| matches!(e, AnimEvent::HitTaken(_))).count();
            if hits > 0 {
                let crippling = frame.events.iter().any(|e| matches!(e, AnimEvent::HitTaken(h) if h.crippled));
                if *rest > 0.0 && !crippling {
                    frame.events.retain(|e| !matches!(e, AnimEvent::HitTaken(_)));
                    if !motion.flinch_rest_told.contains(&frame.actor) {
                        motion.flinch_rest_told.insert(frame.actor);
                        info(&format!(
                            "motion-overhaul: {:08X}: a hit {:.2} s after the last flinch: no flinch (rests {FLINCH_REST:.1} s)",
                            frame.actor,
                            FLINCH_REST - *rest
                        ));
                    }
                } else {
                    *rest = FLINCH_REST;
                }
            }
            let rising = motion.falls.get(&frame.actor).and_then(|f| f.rise).map(|r| r.heading);
            let down = motion.falls.get(&frame.actor).is_some_and(|f| f.rise.is_none());
            let heading = rising.unwrap_or(heading);
            if rising.is_some() {
                wanted = [0.0; 2];
            }
            // Stood back under its pelvis, the capsule may drop a little:
            // no take-off or landing over the get-up.
            let airborne = frame.intent.stance == GameStance::Airborne && rising.is_none();
            let mut feet = feet;
            if rising.is_some() {
                feet = [0.0; 2];
            }
            // A slide carries the capsule at its own speed.
            let mut sliding = None;
            let mut slide_began = false;
            let mut rise_shift: Option<[f32; 2]> = None;
            let was_crossing = motion.crossings.contains_key(&frame.actor);
            // First person: the player's capsule slides, the game's view
            // showing it (nothing the engine holds, not swimming).
            let first_person_slide = frame.actor == PLAYER
                && motion.slide_first_person
                && frame.flags.contains(FrameFlags::FIRST_PERSON)
                && !frame.flags.intersects(FrameFlags::SUSPENDED | FrameFlags::RAGDOLLED | FrameFlags::DEAD)
                && frame.intent.stance != GameStance::Swim;
            if !motion.slide_on || !(posing || first_person_slide) {
                motion.slides.remove(&frame.actor);
            } else if let (false, Some(bank), Some(_)) = (was_crossing, &motion.bank, &motion.db) {
                let player = motion.players.entry(frame.actor).or_default();
                let slide = motion.slides.entry(frame.actor).or_default();
                let (v, line) = slide_step(
                    slide,
                    posing.then_some(player),
                    bank,
                    &motion.slide_clips,
                    sneaking,
                    sim.vel,
                    wanted,
                    !airborne,
                    dt,
                );
                let started = slide.phase != SlidePhase::None && slide.time == 0.0;
                if let Some(line) = line {
                    info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                }
                slide_began = frame.actor == PLAYER && started;
                sliding = v;
            }
            if slide_began {
                motion.slide_sound.start();
            }
            if frame.actor == PLAYER {
                let on = motion.slides.get(&PLAYER).is_some_and(|s| s.phase != SlidePhase::None);
                motion.slide_sound.step(on, dt);
            }
            // A crossing carries the capsule through the obstacle (up, over),
            // the engine's jump and gravity held off while it does.
            let mut crossing: Option<[f32; 3]> = None;
            if let (true, Some(bank), Some(_), Some(target)) =
                (posing, &motion.bank, &motion.db, target)
            {
                let scale = target.rig.scale;
                let rest = motion.cross_rest.entry(frame.actor).or_insert(0.0);
                *rest = (*rest - dt).max(0.0);
                let resting = *rest > 0.0;
                let jumped = frame.intent.actions.contains(ActionFlags::JUMP);
                let speed = sim.speed();
                let auto = frame.intent.speed_class == SpeedClass::Sprint
                    && speed >= CROSS_AUTO_FROM
                    && !resting;
                let slide_idle = motion
                    .slides
                    .get(&frame.actor)
                    .is_none_or(|s| s.phase == SlidePhase::None);
                if !was_crossing
                    && frame.actor == PLAYER
                    && (jumped || auto)
                    && !airborne
                    && !sneaking
                    && sliding.is_none()
                    && slide_idle
                    && motion.cross_clips.count() > 0
                {
                    let gait = CROSS_GAIT.iter().filter(|&&g| speed >= g).count();
                    // Along the way it moves, else the way it faces.
                    let dir = if speed > CROSS_GAIT[0] {
                        [sim.vel[0] / speed, sim.vel[1] / speed]
                    } else {
                        let (s, c) = heading.sin_cos();
                        [s, c]
                    };
                    // How far ahead to look: a jump reaches a little past the
                    // clips' whole run-ups; a sprint, its latest start's.
                    let kinds: &[Kind] = if jumped { &KINDS } else { &KINDS[..2] };
                    let reach = kinds
                        .iter()
                        .filter_map(|&k| motion.cross_clips.get(k, gait))
                        .map(|(c, t)| {
                            let clip = &bank.clips[c as usize];
                            let from = if jumped { 0.0 } else { t.latest };
                            t.face - traverse::forward_at(clip, from)
                                + if jumped { CROSS_EXTRA } else { 0.0 }
                        })
                        .fold(0.0, f32::max);
                    let found = probe(&frame, dir, scale, reach, &motion.cross_clips, gait, jumped);
                    // A jump that crosses nothing says why (a sprint passes
                    // too many faces to say).
                    if let (Err(Some(why)), true) = (&found, jumped) {
                        info(&format!(
                            "motion-overhaul: {:08X}: a jump crosses nothing: {why}",
                            frame.actor
                        ));
                    }
                    if let Ok(f) = found {
                        if let Some((c, timing)) = motion.cross_clips.get(f.kind, gait) {
                            let clip = &bank.clips[c as usize];
                            let (from, warp) = timing.start(clip, f.face);
                            let whole = timing.face - traverse::forward_at(clip, 0.0);
                            let fits = if jumped {
                                f.face <= whole + CROSS_EXTRA
                            } else {
                                warp <= 1.0 + 1e-3
                            };
                            if !fits && jumped {
                                info(&format!(
                                    "motion-overhaul: {:08X}: a jump crosses nothing: a {} {:.2} m ahead is farther than its run-up",
                                    frame.actor,
                                    f.kind.name(),
                                    f.face
                                ));
                            }
                            if fits {
                                let player = motion.players.entry(frame.actor).or_default();
                                player.play(bank, c, from, f32::MAX);
                                motion.crossings.insert(
                                    frame.actor,
                                    Cross {
                                        clip: c,
                                        x: Crossing::new(timing, from, warp, f.top, f.land),
                                        dir,
                                        started: from,
                                    },
                                );
                                info(&format!(
                                    "motion-overhaul: {:08X}: {} over {:.2} m, {:.2} m ahead{}: {} from {from:.2} s (run-up x{warp:.2})",
                                    frame.actor,
                                    f.kind.name(),
                                    f.top,
                                    f.face,
                                    if jumped { "" } else { " (at a sprint)" },
                                    clip.name
                                ));
                            }
                        }
                    }
                }
                if let Some(c) = motion.crossings.get_mut(&frame.actor) {
                    let clip = &bank.clips[c.clip as usize];
                    let ([ahead, up], done) = c.x.step(clip, dt);
                    crossing = Some([
                        c.dir[0] * ahead * scale,
                        c.dir[1] * ahead * scale,
                        up * scale,
                    ]);
                    if done {
                        let kind = c.x.timing.kind;
                        let took = c.x.time - c.started;
                        if let Some(p) = motion.players.get_mut(&frame.actor) {
                            p.hold(CROSS_HOLD[kind as usize]);
                        }
                        motion.crossings.remove(&frame.actor);
                        motion.cross_rest.insert(frame.actor, CROSS_REST);
                        info(&format!(
                            "motion-overhaul: {:08X}: {} over after {took:.2} s",
                            frame.actor,
                            kind.name()
                        ));
                    }
                }
            }
            // The capsule moves as the simulation says while the mod poses the
            // body, else as the player asks (the game's own movement).
            // A hit shoves the player's step the way it went: the velocity
            // springs back to the wish, the capsule moving a step, and motion
            // matching finds the steps that catch it.
            // Standing or walking, a hit plays a reaction clip (in full
            // detail) instead of the shove.
            let hits: Vec<&HitInfo> = frame
                .events
                .iter()
                .filter_map(|e| match e {
                    AnimEvent::HitTaken(hit) => Some(hit),
                    _ => None,
                })
                .collect();
            let may_fall = if frame.actor == PLAYER { motion.fall_player } else { motion.fall_on };
            if posing
                && may_fall
                && motion.hit_push > 0.0
                && !reduced
                && motion.db.is_some()
                && rising.is_none()
                && !down
                && crossing.is_none()
                && !airborne
                && sliding.is_none()
            {
                if let (Some(hit), Some(target)) = (hits.iter().find(|h| fall::fells(&h.body_part, h.crippled)), target) {
                    let facing = motion.players.get(&frame.actor).map_or(frame.root.yaw, |p| p.body_yaw);
                    let way = V3 { x: hit.direction.x, y: hit.direction.y, z: hit.direction.z };
                    if let Some(f) = start_fall(frame.actor, target, &mut motion.rigs, facing, &hit.body_part, way, motion.hit_push) {
                        info(&format!(
                            "motion-overhaul: {:08X}: a hit crippling the {} fells it",
                            frame.actor,
                            hit.body_part
                        ));
                        motion.reacts.remove(&frame.actor);
                        motion.falls.insert(frame.actor, f);
                    }
                }
            }
            let down = down || motion.falls.get(&frame.actor).is_some_and(|f| f.rise.is_none());
            // A hit that pushes someone standing: its balance is watched
            // (§9.10), from where its capture point lies before the push
            // moves it. A hit with no way pushes no body: none to watch (the
            // upper body lagging a reaction clip is no loss of balance).
            let pushing = hits.iter().rev().find(|h| h.direction.x.hypot(h.direction.y) > 1e-3).map(|h| [h.direction.x, h.direction.y]);
            if posing
                && motion.balance_on
                && frame.actor != PLAYER
                && pushing.is_some()
                && !reduced
                && !down
                && rising.is_none()
                && crossing.is_none()
                && !airborne
                && sliding.is_none()
            {
                if let Some(map) = motion.rigs.get(&frame.actor).filter(|_| target.is_some()) {
                    if let Some((off, _)) = balance_offset(frame.actor, map, motion.anim_center.get(&frame.actor), frame.root.pos.z) {
                        let w = motion.balances.entry(frame.actor).or_insert_with(|| balance::Watch { rest: Some(off), ..Default::default() });
                        w.age = 0.0;
                        w.way = pushing;
                    }
                }
            }
            let react_clip = posing
                && !down
                && rising.is_none()
                && !hits.is_empty()
                && !reduced
                && motion.db.is_some()
                && motion.hit_reacts.count() > 0
                && sim.speed() < HIT_REACT_UNDER
                && crossing.is_none()
                && !airborne
                && sliding.is_none()
                && !sneaking;
            if posing && !down && rising.is_none() && frame.actor == PLAYER && motion.stumble > 0.0 && crossing.is_none() && !airborne && sliding.is_none() && !react_clip {
                for hit in frame.events.iter().filter_map(|e| match e {
                    AnimEvent::HitTaken(hit) => Some(hit),
                    _ => None,
                }) {
                    let way = [hit.direction.x, hit.direction.y];
                    let len = way[0].hypot(way[1]);
                    let shove = react::stumble(&hit.body_part, hit.crippled) * motion.stumble;
                    if len < 1e-3 || shove <= 0.0 {
                        continue;
                    }
                    sim.vel[0] += way[0] / len * shove;
                    sim.vel[1] += way[1] / len * shove;
                    info(&format!(
                        "motion-overhaul: {:08X}: a hit to the {} shoves the step {shove:.0} units/s{}",
                        frame.actor,
                        if hit.body_part.is_empty() { "body" } else { hit.body_part.as_str() },
                        if hit.crippled { ", the leg crippled" } else { "" }
                    ));
                }
            }
            let last_move = motion.moved.remove(&frame.actor);
            let mut moved = if posing {
                // Something stopped the capsule last frame: the body slows with
                // it (and slides along a wall as the capsule did).
                if let Some(m) = last_move
                    .filter(|m| m.dt > 0.0 && m.dt <= BLOCKED_DT)
                    .filter(|_| crossing.is_none() && !was_crossing)
                {
                    let (asked, got) = (length(m.planned), length(m.actual));
                    let watch = motion.watches.entry(frame.actor).or_default();
                    if asked > BLOCKED_FROM && got < asked * BLOCKED_SHARE {
                        sim.vel = [m.actual[0] / m.dt, m.actual[1] / m.dt];
                        sim.acc = [0.0, 0.0];
                        if !watch.blocked {
                            watch.blocked = true;
                            info(&format!(
                                "motion-overhaul: {:08X}: the capsule was held back (moved {got:.1} of {asked:.1} units); the body slows with it",
                                frame.actor
                            ));
                        }
                    } else if asked > BLOCKED_FROM {
                        watch.blocked = false;
                    }
                }
                let scale = target.map_or(DEFAULT_SCALE, |t| t.rig.scale);
                if let Some(m) = crossing {
                    // The body faces the way it crosses, at the pace it does.
                    let v = [m[0] / dt.max(1e-4), m[1] / dt.max(1e-4)];
                    let (s, c) = (v[0], v[1]);
                    let yaw = if s.hypot(c) > 1.0 { s.atan2(c) } else { sim.yaw };
                    sim.step(dt, v, yaw, false, scale);
                    sim.vel = v;
                    sim.acc = [0.0, 0.0];
                    let fade = (FOOT_FOLLOW * dt).min(1.0);
                    feet = feet.map(|f| f * (1.0 - fade));
                    [m[0], m[1]]
                } else if airborne {
                    // The game carries the capsule through the air; the body
                    // keeps its momentum and turns with the heading.
                    let flying = [frame.velocity.x, frame.velocity.y];
                    sim.step(dt, flying, heading, false, scale);
                    sim.vel = flying;
                    sim.acc = [0.0, 0.0];
                    let fade = (FOOT_FOLLOW * dt).min(1.0);
                    feet = feet.map(|f| f * (1.0 - fade));
                    [flying[0] * dt, flying[1] * dt]
                } else if let Some(v) = sliding {
                    // The body faces the way it slides.
                    sim.step(dt, v, v[0].atan2(v[1]), true, scale);
                    sim.vel = v;
                    sim.acc = [0.0, 0.0];
                    [v[0] * dt, v[1] * dt]
                } else {
                    sim.step(dt, wanted, heading, sneaking, scale)
                }
            } else if let Some(v) = sliding {
                // First person: the capsule slides, at the game's crouch.
                sim.hold(v, heading, sneaking);
                [v[0] * dt, v[1] * dt]
            } else {
                sim.hold(wanted, heading, sneaking);
                [wanted[0] * dt, wanted[1] * dt]
            };
            match (&motion.bank, target) {
                (Some(bank), Some(target)) if posing => {
                    // The locomotion reads the simulated velocity in the
                    // visible body's frame.
                    let [right, forward] = sim.to_body(sim.vel);
                    let crouch = sim.crouch_weight();
                    let scale = target.rig.scale;
                    let mut body_yaw = sim.yaw;
                    let mut lean_share = 1.0;
                    let blend = if let Some(db) = motion.db.as_ref().filter(|_| !reduced) {
                        // Motion matching: the wish ahead, from the simulation.
                        let mut ahead = Ahead {
                            crouch: sneaking,
                            sprint: frame.intent.speed_class == SpeedClass::Sprint,
                            ..Ahead::default()
                        };
                        for (k, t) in AHEAD_SECONDS.iter().enumerate() {
                            let (moved_ahead, yaw) = sim.predict(wanted, heading, *t);
                            ahead.moved[k] = moved_ahead;
                            ahead.yaw[k] = yaw;
                        }
                        if motion.debug_shown {
                            draw_ahead(frame.root.pos, &ahead);
                        }
                        let player = motion.players.entry(frame.actor).or_default();
                        let air = motion.air.entry(frame.actor).or_default();
                        let jumped = frame.intent.actions.contains(ActionFlags::JUMP);
                        // A crossing's clip is its own, and a get-up's: no
                        // jump, no fall.
                        let lines = if crossing.is_some() || rising.is_some() {
                            Vec::new()
                        } else {
                            let (lines, stumbled) = air_step(air, player, bank, &motion.air_clips, &frame, dt, jumped, motion.landing_stumble);
                            if stumbled {
                                // Played out as a hit's stumble is, its root carrying it.
                                motion.stumbling.insert(frame.actor);
                            }
                            lines
                        };
                        for line in lines {
                            info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                        }
                        // The clip plays at the capsule's pace (its stride meets
                        // the ground it covers); in the air at its own.
                        let body_before = player.body_yaw;
                        // A get-up plays at its own rate, its root carrying
                        // the capsule.
                        let stumbling = motion.stumbling.contains(&frame.actor);
                        // A reaction clip too: its root steps the body back
                        // (the hit's knock-back); warped to the still capsule's
                        // pace it played slowed down.
                        let reacting = motion.hit_playing.contains_key(&frame.actor);
                        player.pace = (!airborne && crossing.is_none() && rising.is_none() && !stumbling && !reacting)
                            .then(|| sim.speed() / scale.max(1e-3));
                        // At ease (standing, no weapon out, out of combat): the
                        // Relaxed set; otherwise the Neutral one.
                        let at_ease = !sneaking
                            && !frame.intent.weapon_drawn
                            && !frame.flags.contains(FrameFlags::IN_COMBAT);
                        let style_on = if frame.actor == PLAYER { motion.relaxed && motion.relaxed_player } else { motion.relaxed };
                        player.style = if style_on && at_ease { Style::Relaxed } else { Style::Neutral };
                        if db.has_style(Style::Relaxed) && motion.style_told.insert(frame.actor, player.style) != Some(player.style) {
                            info(&format!(
                                "motion-overhaul: {:08X}: moves {}",
                                frame.actor,
                                if player.style == Style::Relaxed { "relaxed" } else { "ready (the Neutral style)" }
                            ));
                        }
                        // The player searches when due; others share what is
                        // left of the frame's searches.
                        // Standing still a while: an idle break.
                        let hit = frame.events.iter().any(|e| matches!(e, AnimEvent::HitTaken(_)));
                        let still = length(wanted) < 1.0
                            && sim.speed() < 5.0
                            && !airborne
                            && crossing.is_none()
                            && sliding.is_none()
                            && !sneaking
                            && !frame.intent.weapon_drawn
                            && rising.is_none()
                            && !hit;
                        // Getting up: the clip from its start, the body turned
                        // to the way it lay; then matching takes over.
                        if let Some(f) = motion.falls.get_mut(&frame.actor) {
                            if let Some(r) = f.rise.as_mut() {
                                if !r.started {
                                    r.started = true;
                                    player.cut_to(bank, r.clip, 0.0, r.until);
                                    player.body_yaw = r.heading;
                                    sim.yaw = r.heading;
                                    rise_shift = Some(r.shift);
                                } else if !player.is_locked() {
                                    info(&format!(
                                        "motion-overhaul: {:08X}: up again {:.1} s after the fall",
                                        frame.actor, f.age
                                    ));
                                    motion.falls.remove(&frame.actor);
                                }
                            }
                        }
                        let idle = motion.idles.entry(frame.actor).or_default();
                        if let Some(line) = idle_step(idle, player, bank, &motion.idle_breaks, frame.actor, still, dt) {
                            info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                        }
                        // A hit's reaction clip; a move takes over after a moment.
                        if react_clip {
                            let hit = hits[0];
                            let travel = sim.to_body([hit.direction.x, hit.direction.y]);
                            let (side, weight) = (hit_side(travel), hit_weight(&hit.body_part, hit.crippled));
                            let way = [hit.direction.x, hit.direction.y];
                            let part = if hit.body_part.is_empty() { "body" } else { hit.body_part.as_str() };
                            // A heavy hit on someone standing stumbles them; a hit
                            // with a way while they stumble starts it again from
                            // the new way. Played out, its root carrying the capsule.
                            let again = stumbling && way[0].hypot(way[1]) > 1e-4;
                            // Each restart is a balance step; with the steps spent
                            // the hit fells the body the way it went.
                            let spent = again && motion.fall_on && motion.balances.get_mut(&frame.actor).is_some_and(balance::Watch::restep);
                            let tried = (frame.actor != PLAYER && !spent && (weight == 2 || again)).then(|| {
                                start_stumble(player, bank, &motion.hit_reacts, frame.actor, travel, way, hit_share(hit.force), frame.root.pos, scale)
                            });
                            let what = if again { "a hit while it stumbles" } else { "a heavy hit" };
                            let side_name = HIT_SIDES[side].to_ascii_lowercase();
                            let ledge = matches!(tried, Some(Stumbled::Ledge)) && motion.fall_on;
                            let fell = if spent || ledge {
                                let fall_way = V3 { x: way[0], y: way[1], z: 0.0 };
                                let f = start_fall(frame.actor, target, &mut motion.rigs, player.body_yaw, &hit.body_part, fall_way, motion.hit_push);
                                if let Some(f) = f {
                                    let how = if ledge { "stumbles it over an edge" } else { "finds its steps spent" };
                                    info(&format!(
                                        "motion-overhaul: {:08X}: {what} from the {side_name} ({part}) {how}: it falls",
                                        frame.actor
                                    ));
                                    motion.balances.remove(&frame.actor);
                                    motion.reacts.remove(&frame.actor);
                                    motion.stumbling.remove(&frame.actor);
                                    motion.hit_playing.remove(&frame.actor);
                                    motion.falls.insert(frame.actor, f);
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            };
                            if fell {
                                // The fall has the body now.
                            } else if let Some(Stumbled::Steps(line)) = tried {
                                motion.stumbling.insert(frame.actor);
                                motion.hit_playing.remove(&frame.actor);
                                info(&format!(
                                    "motion-overhaul: {:08X}: {what} from the {side_name} ({part}) stumbles it: {line}",
                                    frame.actor
                                ));
                            } else if let Some(c) = motion.hit_reacts.pick(side, weight, motion.hit_count) {
                                if let Some(Stumbled::Blocked) = tried {
                                    info(&format!(
                                        "motion-overhaul: {:08X}: {what} from the {side_name} ({part}) would stumble it, but a wall is there",
                                        frame.actor
                                    ));
                                }
                                motion.stumbling.remove(&frame.actor);
                                motion.hit_count += 1;
                                let clip = &bank.clips[c as usize];
                                player.play(bank, c, 0.0, (clip.length() - IDLE_BREAK_TAIL).max(0.0));
                                player.pace = None;
                                motion.hit_playing.insert(frame.actor, 0.0);
                                info(&format!(
                                    "motion-overhaul: {:08X}: a hit from the {} ({}) plays {}",
                                    frame.actor,
                                    HIT_SIDES[side].to_ascii_lowercase(),
                                    if hit.body_part.is_empty() { "body" } else { hit.body_part.as_str() },
                                    clip.name
                                ));
                            }
                        } else if stumbling && !player.is_locked() {
                            motion.stumbling.remove(&frame.actor);
                            info(&format!("motion-overhaul: {:08X}: the stumble is over; matching takes over", frame.actor));
                        } else if let Some(age) = motion.hit_playing.get_mut(&frame.actor) {
                            *age += dt;
                            if !player.is_locked() {
                                motion.hit_playing.remove(&frame.actor);
                            } else if *age >= HIT_REACT_MIN && length(wanted) > 1.0 {
                                player.play(bank, player.clip, player.time, 1e-3);
                                motion.hit_playing.remove(&frame.actor);
                            }
                        }
                        if let Some(w) = motion.balances.get_mut(&frame.actor).filter(|_| !react_clip) {
                            // Balance after a hit (§9.10): a capture point off
                            // the feet steps; the steps spent, or far off, falls.
                            let stepping = motion.stumbling.contains(&frame.actor) && player.is_locked();
                            let map = motion.rigs.get(&frame.actor);
                            match map.and_then(|m| balance_offset(frame.actor, m, motion.anim_center.get(&frame.actor), frame.root.pos.z)) {
                                None => {
                                    motion.balances.remove(&frame.actor);
                                }
                                Some((offset, height)) => {
                                    let (verdict, off) = w.judge(offset, height, scale, stepping, dt);
                                    let past = off[0].hypot(off[1]);
                                    let way = w.way.unwrap_or(off);
                                    let side = hit_side(sim.to_body(way));
                                    let fall_way = V3 { x: way[0], y: way[1], z: 0.0 };
                                    let over = w.over(stepping);
                                    let (steps, most) = (w.steps, w.most);
                                    match verdict {
                                        balance::Verdict::Falls if motion.fall_on => {
                                            motion.balances.remove(&frame.actor);
                                            let facing = player.body_yaw;
                                            if let Some(f) = start_fall(frame.actor, target, &mut motion.rigs, facing, "", fall_way, motion.hit_push) {
                                                info(&format!(
                                                    "motion-overhaul: {:08X}: it loses its balance, its capture point {past:.0} units off its feet after {steps} steps: it falls",
                                                    frame.actor
                                                ));
                                                motion.reacts.remove(&frame.actor);
                                                motion.stumbling.remove(&frame.actor);
                                                motion.falls.insert(frame.actor, f);
                                            }
                                        }
                                        balance::Verdict::Steps | balance::Verdict::Falls => {
                                            // The step goes the way the body tips, mixed
                                            // between two sides; a ledge there falls.
                                            let travel = sim.to_body(way);
                                            match start_stumble(player, bank, &motion.hit_reacts, frame.actor, travel, way, 1.0, frame.root.pos, scale) {
                                                Stumbled::Steps(line) => {
                                                    motion.stumbling.insert(frame.actor);
                                                    motion.hit_playing.remove(&frame.actor);
                                                    info(&format!(
                                                        "motion-overhaul: {:08X}: it loses its balance, its capture point {past:.0} units off its feet: a step to the {} ({line}, step {steps})",
                                                        frame.actor,
                                                        ["back", "front", "right", "left"][side],
                                                    ));
                                                }
                                                Stumbled::Ledge if motion.fall_on => {
                                                    motion.balances.remove(&frame.actor);
                                                    if let Some(f) = start_fall(frame.actor, target, &mut motion.rigs, player.body_yaw, "", fall_way, motion.hit_push) {
                                                        info(&format!(
                                                            "motion-overhaul: {:08X}: it loses its balance at an edge: it falls",
                                                            frame.actor
                                                        ));
                                                        motion.reacts.remove(&frame.actor);
                                                        motion.stumbling.remove(&frame.actor);
                                                        motion.falls.insert(frame.actor, f);
                                                    }
                                                }
                                                Stumbled::Blocked | Stumbled::Ledge | Stumbled::NoClip => {}
                                            }
                                        }
                                        balance::Verdict::Holds if over => {
                                            motion.balances.remove(&frame.actor);
                                            info(&format!(
                                                "motion-overhaul: {:08X}: it keeps its balance (its capture point {most:.0} units off its feet at most, {steps} steps)",
                                                frame.actor
                                            ));
                                        }
                                        balance::Verdict::Holds => {}
                                    }
                                }
                            }
                        }
                        // Co-op: a guest plays the host's clip (§10).
                        if frame.actor != PLAYER {
                            let sent = read_play(&frame.state);
                            // The host's state (not what this copy wrote): its look too.
                            match sent.filter(|s| Some(*s) != motion.wrote.get(&frame.actor).copied()) {
                                Some(s) => {
                                    if s.look[0].abs() > 0.17 && motion.host_look_told.insert(frame.actor) {
                                        info(&format!(
                                            "motion-overhaul: {:08X}: looks where the host's looks (co-op): {:.0} degrees to the {}",
                                            frame.actor,
                                            s.look[0].abs().to_degrees(),
                                            if s.look[0] >= 0.0 { "left" } else { "right" }
                                        ));
                                    }
                                    motion.host_look.insert(frame.actor, s.look);
                                }
                                None => {
                                    motion.host_look.remove(&frame.actor);
                                }
                            }
                            match follow::follow(
                                sent,
                                motion.wrote.get(&frame.actor).copied(),
                                motion.followed.get(&frame.actor).copied(),
                                Some((player.clip, player.time)),
                            ) {
                                Follow::Own => {}
                                Follow::Near => {
                                    // The host still plays it: hold it until
                                    // the next round, no search of our own.
                                    motion.followed.extend(sent.map(|s| (frame.actor, s)));
                                    player.hold(follow::HOLD.max(player.lock_left()));
                                }
                                Follow::Adopt(host) if (host.clip as usize) < bank.clips.len() => {
                                    motion.followed.insert(frame.actor, host);
                                    let switched = host.clip != player.clip;
                                    player.play(bank, host.clip, host.time, follow::HOLD);
                                    player.body_yaw = host.body_yaw;
                                    if motion.follow_told.insert(frame.actor) {
                                        info(&format!(
                                            "motion-overhaul: {:08X}: plays the host's clips (co-op): {} at {:.2} s",
                                            frame.actor, bank.clips[host.clip as usize].name, host.time
                                        ));
                                    } else if switched {
                                        info(&format!(
                                            "motion-overhaul: {:08X}: the host's clip: {} at {:.2} s",
                                            frame.actor, bank.clips[host.clip as usize].name, host.time
                                        ));
                                    }
                                }
                                Follow::Adopt(_) => {}
                            }
                        }
                        player.hold_search = frame.actor != PLAYER && searches >= NPC_SEARCHES;
                        let (mut blend, _) = player.update(bank, db, dt, &ahead, sim.yaw, scale);
                        player.hold_search = false;
                        searches += usize::from(player.searched());
                        if (rising.is_some() && motion.falls.contains_key(&frame.actor))
                            || motion.stumbling.contains(&frame.actor)
                            || motion.hit_playing.contains_key(&frame.actor)
                        {
                            // Getting up: the clip's root carries the capsule
                            // (a get-up that ends walking walks it off), and
                            // the simulation keeps that pace for matching.
                            let [r, f] = player.root_step.map(|v| v * scale);
                            let (sn, cs) = body_before.sin_cos();
                            moved = [r * cs + f * sn, -r * sn + f * cs];
                            if dt > 0.0 {
                                sim.vel = [moved[0] / dt, moved[1] / dt];
                                sim.acc = [0.0, 0.0];
                            }
                        } else if !airborne && sliding.is_none() && crossing.is_none() {
                            // Slow, the clip's own root carries part of the
                            // capsule: a start's first moments, a slow walk, a
                            // tight turn, so the capsule does not move ahead of
                            // the feet.
                            let share =
                                ROOT_SHARE * (1.0 - sim.speed() / ROOT_UNTIL).clamp(0.0, 1.0);
                            if share > 0.0 {
                                let [r, f] = player.root_step.map(|v| v * scale);
                                let (sn, cs) = body_before.sin_cos();
                                let root = [r * cs + f * sn, -r * sn + f * cs];
                                moved = [
                                    moved[0] + (root[0] - moved[0]) * share,
                                    moved[1] + (root[1] - moved[1]) * share,
                                ];
                            }
                        }
                        if airborne {
                            // The capsule rises by itself: a clip's own rise of
                            // the hips would lift the body twice.
                            blend.pelvis.z = blend.pelvis.z.min(0.0);
                        }
                        body_yaw = player.body_yaw;
                        lean_share = MM_LEAN;
                        let clip = &bank.clips[player.clip as usize];
                        let sprint_clip = mm::is_sprint(clip);
                        let watch = motion.watches.entry(frame.actor).or_default();
                        if sprint_clip && !watch.sprinting {
                            info(&format!(
                                "motion-overhaul: {:08X}: sprint clips from {} at {:.0} units/s",
                                frame.actor,
                                clip.name,
                                sim.speed()
                            ));
                        }
                        watch.sprinting = sprint_clip;
                        blend
                    } else if crouch <= 0.0 {
                        motion.graphs[0].update(bank, &mut state, dt, right, forward, scale)
                    } else if crouch >= 1.0 {
                        motion.graphs[1].update(bank, &mut state, dt, right, forward, scale)
                    } else {
                        // Both stances sampled at the same step phase, mixed.
                        let lead = usize::from(crouch >= 0.5);
                        let mut other_state = state;
                        let led =
                            motion.graphs[lead].update(bank, &mut state, dt, right, forward, scale);
                        let other = motion.graphs[1 - lead].update(
                            bank,
                            &mut other_state,
                            dt,
                            right,
                            forward,
                            scale,
                        );
                        let (stand, crouched): (&Blend, &Blend) = if lead == 0 {
                            (&led, &other)
                        } else {
                            (&other, &led)
                        };
                        stand.mix(crouched, crouch)
                    };
                    // A change of level fades from the pose before it.
                    if motion.reduced.insert(frame.actor, reduced).is_some_and(|was| was != reduced) {
                        if let Some(last) = motion.last_blend.get(&frame.actor) {
                            motion.fades.insert(frame.actor, (last.clone(), lod::FADE));
                        }
                    }
                    let blend = match motion.fades.get_mut(&frame.actor) {
                        Some((from, left)) => {
                            let faded = blend.mix(from, lod::fade_weight(*left));
                            *left -= dt;
                            if *left <= 0.0 {
                                motion.fades.remove(&frame.actor);
                            }
                            faded
                        }
                        None => blend,
                    };
                    motion.last_blend.insert(frame.actor, blend.clone());
                    let adjust = Adjust {
                        // The body's yaw against the capsule's, counter-clockwise.
                        yaw: -sim::wrap(body_yaw - frame.root.yaw),
                        lean: Q::IDENTITY.nlerp(sim.lean_q(), lean_share),
                    };
                    // Where the clip puts the ankles in the world: the model's +X
                    // is the actor's right, +Y its heading (clockwise from north).
                    let (s, c) = frame.root.yaw.sin_cos();
                    if frame.ground.grounded && crossing.is_none() && !reduced && rising.is_none() {
                        let (_, world) =
                            target.rig.pose_adjusted(&blend.rot, blend.pelvis, &adjust);
                        let z = frame.root.pos.z;
                        for (side, ankle) in target.rig.ankles(&world).into_iter().enumerate() {
                            let Some(p) = ankle else { continue };
                            let x = frame.root.pos.x + p.x * c + p.y * s;
                            let y = frame.root.pos.y - p.x * s + p.y * c;
                            rays.push((
                                out.len(),
                                side,
                                Ray {
                                    from: Vec3 {
                                        x,
                                        y,
                                        z: z + RAY_ABOVE,
                                    },
                                    to: Vec3 {
                                        x,
                                        y,
                                        z: z - RAY_BELOW,
                                    },
                                    mask: QueryMask::STATICS | QueryMask::TERRAIN,
                                    ignore_actor: frame.actor,
                                },
                            ));
                        }
                        feet_z.insert(out.len(), z);
                    }
                    // A vault or mantle, a fall and a get-up are the clip's whole
                    // body, the weapon carried in its hands: the aim and the arms'
                    // reach for the game's grip ease out as it starts and back in
                    // once it is over (AIM_EASE) [design: owner 2026-12-12].
                    let whole_body = crossing.is_some() || rising.is_some() || down;
                    let arms_to_game = frame.intent.weapon_drawn && !whole_body;
                    if frame.intent.weapon_drawn && whole_body != motion.whole_body.contains(&frame.actor) {
                        if whole_body {
                            motion.whole_body.insert(frame.actor);
                        } else {
                            motion.whole_body.remove(&frame.actor);
                        }
                        info(&format!(
                            "motion-overhaul: {:08X}: weapon drawn: {}",
                            frame.actor,
                            if whole_body {
                                "the whole body follows the clip; the aim eases out"
                            } else {
                                "the aim and the arms' reach ease back in"
                            }
                        ));
                    }
                    // A reload holds the left arm to the game's clip for the
                    // engine's reload time.
                    let reload = frame.events.iter().find_map(|e| match e {
                        AnimEvent::ReloadStart(t) => Some(*t),
                        _ => None,
                    });
                    match reload {
                        Some(t) => {
                            motion.reloading.insert(frame.actor, if t > 0.0 { t } else { RELOAD_DEFAULT });
                        }
                        None => {
                            if let Some(r) = motion.reloading.get_mut(&frame.actor) {
                                *r -= dt;
                                if *r <= 0.0 {
                                    motion.reloading.remove(&frame.actor);
                                }
                            }
                        }
                    }
                    let left_free = ONE_HANDED_GUNS.contains(&frame.intent.weapon_type.as_str())
                        && frame.intent.aim_target.is_none()
                        && !motion.reloading.contains_key(&frame.actor);
                    if arms_to_game && ONE_HANDED_GUNS.contains(&frame.intent.weapon_type.as_str()) && motion.left_told.insert(frame.actor, left_free) != Some(left_free) {
                        info(&format!(
                            "motion-overhaul: {:08X}: a one-handed gun: the left arm {}",
                            frame.actor,
                            if left_free { "swings with the body" } else { "follows the gun's clip (aiming or reloading)" }
                        ));
                    }
                    let used = blend.used.clone();
                    motion.pending.insert(
                        frame.actor,
                        Pending {
                            rot: blend.rot,
                            pelvis: blend.pelvis,
                            arms_to_game,
                            reacting: motion.hit_playing.contains_key(&frame.actor) || motion.stumbling.contains(&frame.actor),
                            crouched: sneaking,
                            sprint: frame.intent.speed_class == SpeedClass::Sprint,
                            ground: feet,
                            lock_feet: frame.ground.grounded
                                && !reduced
                                && !airborne
                                && crossing.is_none()
                                && sliding.is_none()
                                && rising.is_none()
                                && !down,
                            adjust,
                            planned: moved,
                            speed: sim.speed(),
                            aiming: frame.intent.aim_target.is_some(),
                            look: frame.intent.look_target.filter(|_| motion.look_on).map(|t| {
                                // The model's +X is the actor's right, +Y its heading.
                                let (s, c) = frame.root.yaw.sin_cos();
                                let (dx, dy) = (t.x - frame.root.pos.x, t.y - frame.root.pos.y);
                                V3 { x: dx * c - dy * s, y: dx * s + dy * c, z: t.z - frame.root.pos.z }
                            }),
                            left_free,
                            shots: frame.events.iter().filter(|e| matches!(e, AnimEvent::Fire)).count() as u32,
                            weapon_type: frame.intent.weapon_type.clone(),
                            flinches: frame
                                .events
                                .iter()
                                .filter_map(|e| match e {
                                    AnimEvent::HitTaken(hit) => Some(hit),
                                    _ => None,
                                })
                                .map(|hit| {
                                    // Into the model: +X the actor's right, +Y its heading.
                                    let (s, c) = frame.root.yaw.sin_cos();
                                    let turn = |x: f32, y: f32| (x * c - y * s, x * s + y * c);
                                    let (dx, dy) = turn(hit.direction.x, hit.direction.y);
                                    let (px, py) = turn(hit.point.x - frame.root.pos.x, hit.point.y - frame.root.pos.y);
                                    let (pitch, yaw) = kick::flinch(
                                        kick::flinch_size(&hit.body_part),
                                        V3 { x: dx, y: dy, z: hit.direction.z },
                                        V3 { x: px, y: py, z: 0.0 },
                                    );
                                    (hit.body_part.clone(), pitch, yaw)
                                })
                                .collect(),
                            hits: frame
                                .events
                                .iter()
                                .filter(|_| !down)
                                .filter_map(|e| match e {
                                    AnimEvent::HitTaken(hit) => {
                                        let share = hit_share(hit.force);
                                        Some((
                                            hit.body_part.clone(),
                                            V3 { x: hit.point.x, y: hit.point.y, z: hit.point.z },
                                            V3 { x: hit.direction.x * share, y: hit.direction.y * share, z: hit.direction.z * share },
                                        ))
                                    }
                                    _ => None,
                                })
                                .collect(),
                        },
                    );
                    let crouch_note = if motion.db.is_some() {
                        if airborne {
                            " (airborne)".to_string()
                        } else if sneaking {
                            " (crouched)".to_string()
                        } else {
                            String::new()
                        }
                    } else if crouch > 0.0 && crouch < 1.0 {
                        format!(" (crouching {crouch:.2})")
                    } else if crouch >= 1.0 {
                        " (crouched)".to_string()
                    } else {
                        String::new()
                    };
                    let rate_note = motion
                        .players
                        .get(&frame.actor)
                        .filter(|p| motion.db.is_some() && (p.rate - 1.0).abs() > 0.02)
                        .map_or(String::new(), |p| format!(" (played at {:.2})", p.rate));
                    let notes = format!(
                        "{rate_note}{crouch_note}{}",
                        if arms_to_game {
                            " (arms to the game)"
                        } else {
                            ""
                        }
                    );
                    if motion.debug_shown {
                        let top = used
                            .iter()
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                            .and_then(|&(c, w)| Some((motion.bank.as_ref()?.clips.get(c)?.name.as_str(), w)));
                        let style = match motion.players.get(&frame.actor).map(|p| p.style) {
                            Some(Style::Relaxed) => "relaxed",
                            _ => "ready",
                        };
                        let level = if frame.actor == PLAYER {
                            "player"
                        } else if reduced {
                            "reduced"
                        } else {
                            "full"
                        };
                        let clip = top.map_or(String::from("no clip"), |(n, w)| format!("{n} {w:.2}"));
                        draw_body(
                            frame.root.pos,
                            body_yaw,
                            sim.vel,
                            &format!("{clip} | {level} | {style} | {:.0} u/s{notes}", sim.speed()),
                        );
                    }
                    motion.report(frame.actor, dt, sim.speed(), &used, &notes);
                    let wanted_speed = (wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt();
                    let watch = motion.watches.entry(frame.actor).or_default();
                    if airborne {
                        // In the air the keys do not steer: nothing to sum up.
                        *watch = Watch::default();
                    }
                    let lines = watch.feed(dt, &sim, body_yaw, heading, wanted_speed);
                    for line in lines {
                        info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                    }
                }
                _ => {
                    motion.pending.remove(&frame.actor);
                    motion.watches.remove(&frame.actor);
                    motion.players.remove(&frame.actor);
                    motion.air.remove(&frame.actor);
                    motion.crossings.remove(&frame.actor);
                    motion.stumbling.remove(&frame.actor);
                    motion.whole_body.remove(&frame.actor);
                }
            }
            if let Some([x, y]) = rise_shift {
                moved = [moved[0] + x, moved[1] + y];
            }
            let displacement = Vec3 {
                x: moved[0],
                y: moved[1],
                z: crossing.map_or(0.0, |m| m[2]),
            };
            let look = motion.last_look.get(&frame.actor).copied().unwrap_or([0.0; 2]);
            let play = motion.players.get(&frame.actor).map(|p| Playback {
                clip: p.clip,
                time: p.time,
                body_yaw: p.body_yaw,
                look,
            });
            match play {
                Some(p) => {
                    motion.wrote.insert(frame.actor, p);
                }
                None => {
                    motion.wrote.remove(&frame.actor);
                    motion.followed.remove(&frame.actor);
                }
            }
            // A first-person slide lowers and rolls the view.
            let mut view = None;
            if frame.actor == PLAYER {
                let fp_slide = motion
                    .slides
                    .get(&frame.actor)
                    .is_some_and(|s| s.phase != SlidePhase::None && s.first_person);
                motion.slide_view = slide_view_share(motion.slide_view, fp_slide, dt);
                if motion.slide_view > 0.0 {
                    let s = motion.slide_view;
                    view = Some(ViewOffset { drop: SLIDE_VIEW_DROP * s, roll: SLIDE_VIEW_ROLL * s });
                    if s > 0.99 && !motion.slide_view_told {
                        motion.slide_view_told = true;
                        info(&format!(
                            "motion-overhaul: {:08X}: first-person slide dips the view {SLIDE_VIEW_DROP:.0} units and rolls it {:.1} degrees",
                            frame.actor,
                            SLIDE_VIEW_ROLL.to_degrees()
                        ));
                    }
                }
            }
            out.push(MotionOut {
                actor: frame.actor,
                state: write_state(&state, feet, &sim, play),
                displacement,
                facing: None,
                pass_through: crossing.is_some(),
                view,
            });
        }

        // Foot IK: each foot's offset follows the ground found under it.
        if !rays.is_empty() {
            let list: Vec<Ray> = rays.iter().map(|r| r.2).collect();
            let hits = spatial_batch::raycast_batch(&list);
            if !motion.said_feet {
                motion.said_feet = true;
                info(&format!(
                    "motion-overhaul: foot IK: ground under {} of {} feet",
                    hits.iter().flatten().count(),
                    hits.len()
                ));
            }
            let mut found: HashMap<usize, [f32; 2]> = HashMap::new();
            for ((index, side, _), hit) in rays.iter().zip(hits) {
                let base = feet_z.get(index).copied().unwrap_or(0.0);
                let lift = hit.map_or(0.0, |h| {
                    (h.point.z - base).clamp(-MAX_FOOT_LIFT, MAX_FOOT_LIFT)
                });
                found.entry(*index).or_insert([0.0; 2])[*side] = lift;
            }
            let follow = (FOOT_FOLLOW * dt).min(1.0);
            for (index, wanted) in found {
                let item = &mut out[index];
                let mut feet = read_feet(&item.state);
                for (f, w) in feet.iter_mut().zip(wanted) {
                    *f += (w - *f) * follow;
                }
                let state = LocoState::from_bytes(&item.state);
                let sim = read_sim(&item.state);
                let play = read_play(&item.state);
                item.state = write_state(&state, feet, &sim, play);
                if let Some(p) = motion.pending.get_mut(&item.actor) {
                    p.ground = feet;
                }
            }
        }
        out
    }

    fn on_pose_finalize(dt: f32, posts: Vec<ActorPost>) -> Vec<PoseOut> {
        let mut guard = MOTION.lock().unwrap();
        let Some(motion) = guard.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // Loosened rigs whose people are not posed now stiffen back.
        let posted: HashSet<u32> = posts.iter().map(|p| p.actor).collect();
        let missing: Vec<u32> = motion.reacts.keys().filter(|a| !posted.contains(a)).copied().collect();
        motion.react_missed.retain(|a, _| motion.reacts.contains_key(a) && !posted.contains(a));
        for actor in missing {
            let n = motion.react_missed.entry(actor).or_insert(0);
            *n += 1;
            if *n < REACT_MISSED_MAX {
                continue;
            }
            motion.react_missed.remove(&actor);
            if let Some(r) = motion.reacts.remove(&actor) {
                let modes: Vec<(u16, BodyMode)> = r.bodies.iter().map(|&b| (b, BodyMode::Kinematic)).collect();
                let _ = physical_rig::set_modes(actor, &modes);
                info(&format!("motion-overhaul: {actor:08X}: not posed now, its loosened bodies are held by the pose again"));
            }
        }
        for post in posts {
            let Some(pending) = motion.pending.remove(&post.actor) else {
                continue;
            };
            motion.moved.insert(
                post.actor,
                Moved {
                    planned: pending.planned,
                    actual: [post.actual_displacement.x, post.actual_displacement.y],
                    dt,
                },
            );
            let Some(Some(target)) = motion.targets.get(&post.skeleton_id) else {
                continue;
            };
            let (mut local, grounded) = target.rig.pose_grounded(
                &pending.rot,
                pending.pelvis,
                pending.ground,
                &pending.adjust,
            );
            // Foot locking: a planted foot held where it landed (core `lock`).
            if motion.foot_lock && pending.lock_feet {
                let (s, c) = post.root.yaw.sin_cos();
                let [rx, ry, rz] = [post.root.pos.x, post.root.pos.y, post.root.pos.z];
                let locks = motion.locks.entry(post.actor).or_default();
                let mut targets = [None; 2];
                for (side, ankle) in target.rig.ankles(&grounded).into_iter().enumerate() {
                    let Some(p) = ankle else { continue };
                    // The model's +X is the actor's right, +Y its heading.
                    let w = V3 { x: rx + p.x * c + p.y * s, y: ry - p.x * s + p.y * c, z: rz + p.z };
                    let (at, released) = locks[side].step(w, dt);
                    if locks[side].holds() {
                        let (dx, dy) = (at.x - rx, at.y - ry);
                        targets[side] = Some(V3 { x: dx * c - dy * s, y: dx * s + dy * c, z: p.z });
                    }
                    if let Some(r) = released {
                        let told = motion.lock_told.entry(post.actor).or_default();
                        told.0 += 1;
                        told.1 += r.secs;
                        told.2 = told.2.max(r.most);
                        if told.0 == LOCK_TOLD_AT {
                            info(&format!(
                                "motion-overhaul: {:08X}: {} planted feet held where they landed, {:.2} s each on average, at most {:.1} units from where the clips had them",
                                post.actor,
                                told.0,
                                told.1 / told.0 as f32,
                                told.2
                            ));
                        }
                    }
                }
                target.rig.place_ankles(&mut local, targets, target.rig.right(pending.adjust.yaw));
            } else {
                motion.locks.remove(&post.actor);
            }
            // The weapon aim eases in on a draw and out on a holster.
            let share = motion.aim.entry(post.actor).or_insert(0.0);
            let step = dt / AIM_EASE;
            // Aiming, the hands stay on the gun through a hit's clip: half
            // on the game's grip and half on the clip's arms looked broken
            // with a two-handed gun [observed: owner, 2026-12-13].
            // A two-handed weapon's hands keep the game's grip through a hit's
            // clip whether aiming or not: the flinch is the torso's
            // [design: owner 2026-12-13, "the gun/hand IK should remain for the
            // most part in the same place"].
            let holds = pending.arms_to_game && two_handed(&pending.weapon_type);
            let goal = match (pending.arms_to_game, pending.reacting && !pending.aiming && !holds) {
                (false, _) => 0.0,
                (true, true) => HIT_AIM,
                (true, false) => 1.0,
            };
            *share = if *share < goal {
                (*share + step).min(goal)
            } else {
                (*share - step).max(goal)
            };
            let share = *share;
            let game = post
                .vanilla_pose
                .as_ref()
                .filter(|p| p.len() == local.len())
                .map(|p| p.iter().map(|b| (q(b.rot).normalized(), v3(b.pos))).collect::<Vec<_>>());
            let mut bones = if pending.arms_to_game {
                &target.body
            } else {
                &target.all
            };
            // A one-handed gun's free left arm: the body's clip, eased.
            let left = motion.left_swing.entry(post.actor).or_insert(0.0);
            let want = if pending.left_free && pending.arms_to_game { 1.0 } else { 0.0 };
            *left = if *left < want { (*left + step).min(want) } else { (*left - step).max(want) };
            let left = *left;
            let before_aim = (left > 0.0).then(|| local.clone());
            if let (Some((set, drawn)), Some(game), true) = (&target.aim, &game, share > 0.0) {
                // The spine bends part way into the game's aim; the hands go
                // where the game's weapon clips hold them, the arms reaching
                // by IK from our shoulders.
                let mut aimed = local.clone();
                let spine = if pending.aiming {
                    motion.aim_spine_aiming
                } else {
                    motion.aim_spine
                };
                // Out ahead with the pace, along the body's heading.
                let pace = ((pending.speed - AHEAD_FROM) / (AHEAD_FULL - AHEAD_FROM)).clamp(0.0, 1.0);
                let pace = pace * pace * (3.0 - 2.0 * pace);
                let up = V3 { x: 0.0, y: 0.0, z: 1.0 };
                let yaw = pending.adjust.yaw;
                // The body's lag counter-clockwise: the capsule turns right.
                let turning = (yaw.abs() / TURN_FULL).min(1.0) * if yaw > 0.0 { AIM_RIGHT_TURN } else { 1.0 };
                let ahead = Q::from_axis_angle(up, yaw)
                    .rotate(target.rig.frame.rotate(V3 { x: 0.0, y: 1.0, z: 0.0 }))
                    * (motion.aim_ahead * pace + motion.aim_turn_ahead * turning);
                // The hands turn with the body where it trails or leads the
                // game's facing (what the spine does not take of it); aiming,
                // they hold the game's aim.
                let follow = if pending.aiming {
                    Q::IDENTITY
                } else {
                    Q::from_axis_angle(up, yaw * (1.0 - spine))
                };
                if let Some(done) = target.rig.aim(&mut aimed, game, set, spine, ahead, follow) {
                    let reach = done.reach;
                    for (mine, theirs) in local.iter_mut().zip(&aimed) {
                        if mine.0 != theirs.0 {
                            mine.0 = mine.0.nlerp(theirs.0, share);
                        }
                    }
                    bones = drawn;
                    let said = motion.aim_said.entry(post.actor).or_insert(f32::MAX);
                    *said += dt;
                    if share >= 1.0 && *said >= REPORT_EVERY {
                        *said = 0.0;
                        let reach: Vec<String> = reach.iter().map(|r| format!("{r:.2}")).collect();
                        info(&format!(
                            "motion-overhaul: {:08X}: weapon drawn{}: the hands reach for the game's grip, reach {} of the arms{}, {:.1} units out",
                            post.actor,
                            if pending.aiming { ", aiming" } else { "" },
                            reach.join(", "),
                            if done.moved > 0.0 {
                                format!(" (the grip moved {:.1} units for both hands to hold it)", done.moved)
                            } else {
                                String::new()
                            },
                            ahead.length()
                        ));
                    }
                }
            }
            if let Some(before) = before_aim {
                for name in AIM_ARMS[1] {
                    if let Some(b) = target.names.iter().position(|n| n == name) {
                        local[b].0 = local[b].0.nlerp(before[b].0, left);
                    }
                }
            }
            // A shot kicks the upper body back (and a little aside), a spring
            // that settles; the arms and the weapon ride the chest.
            let up = kick::recoil(&pending.weapon_type).filter(|_| pending.arms_to_game).map_or(0.0, |r| r * motion.recoil);
            if pending.shots > 0 && up > 0.0 && motion.kick_told.get(&post.actor) != Some(&pending.weapon_type) {
                info(&format!(
                    "motion-overhaul: {:08X}: a {} shot kicks the upper body {:.1} degrees back",
                    post.actor,
                    pending.weapon_type,
                    up.to_degrees()
                ));
                motion.kick_told.insert(post.actor, pending.weapon_type.clone());
            }
            for _ in 0..pending.shots {
                motion.shots = motion.shots.wrapping_add(1);
                let side = (motion.shots.wrapping_mul(2_654_435_761) >> 16 & 0xff) as f32 / 127.5 - 1.0;
                motion.kicks.entry(post.actor).or_default().hit(up, up * KICK_SIDE * side);
            }
            for (part, pitch, yaw) in &pending.flinches {
                // With the hands held on a two-handed weapon the aimed gun no
                // longer moves with the chest, so the flinch is not softened
                // for the aim.
                let soft = if pending.reacting { HIT_FLINCH_WITH_CLIP } else { 1.0 }
                    * if pending.aiming && !holds { HIT_FLINCH_AIMING } else { 1.0 }
                    * if holds { HIT_FLINCH_TWO_HANDED } else { 1.0 };
                let (pitch, yaw) = (pitch * motion.flinch * soft, yaw * motion.flinch * soft);
                info(&format!(
                    "motion-overhaul: {:08X}: a hit to the {} throws the upper body {:.1} degrees back and {:.1} aside",
                    post.actor,
                    if part.is_empty() { "body" } else { part.as_str() },
                    pitch.to_degrees(),
                    yaw.to_degrees()
                ));
                if holds {
                    motion.flinch_kicks.entry(post.actor).or_default().hit(pitch, yaw);
                    if motion.flinch_hold_told.insert(post.actor) {
                        info(&format!(
                            "motion-overhaul: {:08X}: a flinch with a two-handed weapon ({}): the torso and head flinch, the hands keep their hold, no physical push",
                            post.actor, pending.weapon_type
                        ));
                    }
                } else {
                    motion.kicks.entry(post.actor).or_default().hit(pitch, yaw);
                }
            }
            if let Some(k) = motion.kicks.get_mut(&post.actor) {
                k.step(dt);
                if let (Some(set), false) = (&target.kick, k.still()) {
                    target.rig.look(&mut local, set, k.angle[1], k.angle[0]);
                }
            }
            // A two-handed weapon's flinch: the torso turns, then the arms reach
            // by IK back to where the hands held the weapon before it (carried
            // only with the chest's place), so the gun keeps its place and aim.
            if let Some(k) = motion.flinch_kicks.get_mut(&post.actor) {
                k.step(dt);
                if let (Some(set), false) = (&target.kick, k.still()) {
                    let held = local.clone();
                    target.rig.look(&mut local, set, k.angle[1], k.angle[0]);
                    if let (Some((aim_set, _)), true) = (&target.aim, holds) {
                        target.rig.aim(&mut local, &held, aim_set, 0.0, V3::ZERO, Q::IDENTITY);
                    }
                }
            }
            // Breathing, under the look (the head keeps its eyes on the point).
            breathe(&mut motion.breaths, &mut motion.breath_told, motion.breathing, post.actor, target, &mut local, dt, pending.speed, pending.sprint, pending.arms_to_game);
            // The head turns toward where the actor looks (for the player, where
            // the camera looks), on top of the pose.
            if let Some(set) = &target.look {
                let want = pending.look.and_then(|t| target.rig.look_angles(&local, set, t));
                let state = motion.looks.entry(post.actor).or_default();
                let (yaw, pitch) = match motion.host_look.get(&post.actor) {
                    // Co-op, a guest: where the host's AI has it look, eased.
                    Some(&[hy, hp]) => {
                        let k = (dt * 10.0).min(1.0);
                        state.yaw += (hy - state.yaw) * k;
                        state.pitch += (hp - state.pitch) * k;
                        state.weight = 1.0;
                        (state.yaw, state.pitch)
                    }
                    None => state.step(want, &motion.look_limits, dt),
                };
                motion.last_look.insert(post.actor, [yaw, pitch]);
                if let Some((y, p)) = want.filter(|_| !motion.look_told.contains_key(&post.actor)) {
                    motion.look_told.insert(post.actor, ());
                    info(&format!(
                        "motion-overhaul: {:08X}: the head turns toward where it looks, {:.0} degrees to the {} and {:.0} {}",
                        post.actor,
                        y.abs().to_degrees(),
                        if y >= 0.0 { "left" } else { "right" },
                        p.abs().to_degrees(),
                        if p >= 0.0 { "up" } else { "down" }
                    ));
                }
                if yaw.abs() > 1e-4 || pitch.abs() > 1e-4 {
                    // GASP's authored look poses (the spine joining in, but
                    // not while the hands hold a weapon), else the neck and
                    // head turned by shares.
                    let before = (!motion.offsets_told.contains(&post.actor)).then(|| local.clone());
                    // The arms' world turn before the look (their own, not
                    // the game's with a weapon drawn).
                    let arms: Vec<usize> = if pending.arms_to_game {
                        Vec::new()
                    } else {
                        LOOK_ARMS.iter().filter_map(|n| target.names.iter().position(|b| b == n)).collect()
                    };
                    let clavicles: Vec<usize> = LOOK_CLAVICLES.iter().filter_map(|n| target.names.iter().position(|b| b == n)).collect();
                    let chest = LOOK_CHEST.iter().find_map(|n| target.names.iter().position(|b| b == n));
                    let arms_before = (!arms.is_empty() || (chest.is_some() && !clavicles.is_empty())).then(|| target.rig.world_pose(&local));
                    let authored = motion.look_poses
                        && target.offsets.as_ref().is_some_and(|o| {
                            look_mod::apply_offsets(&mut local, o, pending.crouched, yaw, pitch, !pending.arms_to_game)
                        });
                    // Once an actor: the authored turn against the
                    // neck-and-head one for the same look (the two must turn
                    // the head the same way).
                    if let (true, Some(mut by_shares)) = (authored && yaw.abs() > 0.2 && pitch.abs() > 0.1, before) {
                        let r = &target.rig;
                        let base = (r.head_yaw(&by_shares, set), r.head_pitch(&by_shares, set));
                        r.look(&mut by_shares, set, yaw, pitch);
                        let shares = (r.head_yaw(&by_shares, set), r.head_pitch(&by_shares, set));
                        let poses = (r.head_yaw(&local, set), r.head_pitch(&local, set));
                        if let ((Some(by), Some(bp)), (Some(sy), Some(sp)), (Some(py), Some(pp))) = (base, shares, poses) {
                            motion.offsets_told.insert(post.actor);
                            let d = |a: f32, b: f32| sim::wrap(a - b).to_degrees();
                            let (sy, py, sp, pp) = (d(sy, by), d(py, by), d(sp, bp), d(pp, bp));
                            let agree = |a: f32, b: f32| if a * b > 0.0 { "the same way" } else { "opposite ways" };
                            info(&format!(
                                "motion-overhaul: {:08X}: a look {:.0} degrees {} and {:.0} {}: the look poses turn the head {py:.0} and {pp:.0}, the neck and head alone {sy:.0} and {sp:.0} (across {}, up and down {})",
                                post.actor,
                                yaw.abs().to_degrees(),
                                if yaw > 0.0 { "left" } else { "right" },
                                pitch.abs().to_degrees(),
                                if pitch > 0.0 { "up" } else { "down" },
                                agree(sy, py),
                                agree(sp, pp)
                            ));
                        }
                    }
                    if !authored {
                        target.rig.look(&mut local, set, yaw, pitch);
                    }
                    if let Some(world) = &arms_before {
                        let swung = (yaw.abs() > 0.35 && !motion.arms_told.contains(&post.actor)).then(|| local.clone());
                        if let Some(chest) = chest {
                            target.rig.turn_with(&mut local, world, &clavicles, chest);
                        }
                        target.rig.keep_world(&mut local, world, &arms, LOOK_ARMS_KEEP);
                        // Once an actor, a look well to the side: how far the
                        // hands stay from where the chest would swing them.
                        if let Some(swung) = swung {
                            motion.arms_told.insert(post.actor);
                            let hands: Vec<usize> = ["Bip01 L Hand", "Bip01 R Hand"]
                                .iter()
                                .filter_map(|n| target.names.iter().position(|b| b == n))
                                .collect();
                            let (a, b) = (target.rig.world_pose(&swung), target.rig.world_pose(&local));
                            let moved: Vec<String> = hands.iter().map(|&h| format!("{:.1}", (a[h].1 - b[h].1).length())).collect();
                            // The shoulders' heights apart (the model's z up)
                            // before the look, after it, and had the
                            // clavicles rocked with the neck.
                            let find = |n: &str| target.names.iter().position(|b| b == n);
                            let level = match (find(LOOK_ARMS[0]), find(LOOK_ARMS[1])) {
                                (Some(l), Some(r)) => {
                                    let apart = |w: &[(Q, V3)]| w[l].1.z - w[r].1.z;
                                    format!(
                                        "; the shoulders' heights apart {:.1} before the look and {:.1} after ({:.1} had they rocked with the neck)",
                                        apart(world),
                                        apart(&b),
                                        apart(&a)
                                    )
                                }
                                _ => String::new(),
                            };
                            info(&format!(
                                "motion-overhaul: {:08X}: a look {:.0} degrees to the side: the arms keep {:.0}% of their swing from the hips, the hands {} units from where the chest would swing them{level}",
                                post.actor,
                                yaw.abs().to_degrees(),
                                LOOK_ARMS_KEEP * 100.0,
                                moved.join(" and ")
                            ));
                        }
                    }
                }
            }
            // The animated centre of mass, for balance (§9.10): kept for
            // everyone posed with a rig, so a hit's watch starts from it
            // (not the player, whose balance is not watched).
            if motion.balance_on && post.actor != PLAYER {
                if let Some(now) = motion.rigs.get(&post.actor).and_then(|m| anim_center(m, &target.rig.world_pose(&local), v3(post.root.pos), post.root.yaw)) {
                    motion.anim_center.insert(post.actor, AnimCenter { now });
                }
            }
            if motion.hit_push > 0.0 && !motion.deaths.contains_key(&post.actor) && (!pending.hits.is_empty() || motion.reacts.contains_key(&post.actor)) {
                react_step(
                    post.actor,
                    target,
                    &target.rig.world_pose(&local),
                    // A two-handed weapon held: no physical push (its flinch is
                    // the torso's spring, the hands held, below).
                    if holds { &[] } else { &pending.hits },
                    motion.hit_push,
                    dt,
                    &mut motion.rigs,
                    &mut motion.reacts,
                );
            }
            // The third level (core `lod::hand_back`): far out, the pose eases
            // into the game's, all of it before the person is let go.
            let back = motion.player_at.map_or(0.0, |p| {
                lod::hand_back((p.x - post.root.pos.x).hypot(p.y - post.root.pos.y))
            });
            if post.actor != PLAYER && back > 0.0 {
                if let Some(game) = post.vanilla_pose.as_ref().filter(|g| g.len() == local.len()) {
                    for (l, g) in local.iter_mut().zip(game) {
                        l.0 = l.0.nlerp(q(g.rot).normalized(), back);
                        l.1 = l.1.lerp(v3(g.pos), back);
                    }
                    if motion.hand_back_told.insert(post.actor) {
                        info(&format!(
                            "motion-overhaul: {:08X}: past {:.0} units its pose eases into the game's, all of it by {:.0}",
                            post.actor,
                            lod::HAND_BACK_FROM,
                            lod::HAND_BACK_TO
                        ));
                    }
                }
            }
            let pose = local
                .into_iter()
                .map(|(r, p)| BonePose {
                    rot: quat(r),
                    pos: vec3(p),
                })
                .collect();
            out.push(PoseOut::masked(post.actor, pose, bones.iter().copied()));
        }
        out
    }
}

export_codemod_v04!(MotionOverhaul);
