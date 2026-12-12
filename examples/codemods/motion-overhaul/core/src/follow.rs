// SPDX-License-Identifier: MIT OR Apache-2.0
//! Co-op: a guest's copy of the mod plays the host's clips
//! (docs/codemods/anim-overhaul-mod.md §10, as built).
//!
//! The mod's state for an actor carries its motion-matching playback (the
//! clip, the time in it and the body's facing). On the host the state the
//! engine sends back is always the one the mod wrote the frame before. On a
//! guest, for half a second after each of the host's rounds, the engine sends
//! the host's state in place of the guest's own (code-mods-0.4-animation.md
//! §20), the same round's again each frame until the next. So a playback that
//! is neither the one the mod wrote nor one it already followed is a new
//! round of the host's: the guest plays the host's clip from the host's time
//! and holds it a moment, so its own search does not pick another before the
//! next round.

/// The playback a state carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    pub clip: u32,
    pub time: f32,
    /// The visible body's yaw (game heading, radians, clockwise).
    pub body_yaw: f32,
    /// The head look's yaw and pitch last turned (radians, weighted): where the
    /// host's AI has the actor look, which a guest's game does not know.
    pub look: [f32; 2],
}

/// Seconds apart within the same clip that are close enough: the guest keeps
/// its own time (a round is at most a quarter second old, the host's NPCs
/// farther off are sent less often).
pub const NEAR: f32 = 0.3;
/// Seconds a guest holds the host's clip with no search of its own: past
/// the slowest round (every 4th of 15 a second, 0.27 s) [design].
pub const HOLD: f32 = 0.3;

impl Playback {
    pub const BYTES: usize = 20;

    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut b = [0; Self::BYTES];
        b[0..4].copy_from_slice(&self.clip.to_le_bytes());
        b[4..8].copy_from_slice(&self.time.to_le_bytes());
        b[8..12].copy_from_slice(&self.body_yaw.to_le_bytes());
        b[12..16].copy_from_slice(&self.look[0].to_le_bytes());
        b[16..20].copy_from_slice(&self.look[1].to_le_bytes());
        b
    }

    /// `None` when short or not finite (a state from before playback was kept).
    pub fn from_bytes(b: &[u8]) -> Option<Playback> {
        let word = |i: usize| -> Option<[u8; 4]> { b.get(i..i + 4)?.try_into().ok() };
        let p = Playback {
            clip: u32::from_le_bytes(word(0)?),
            time: f32::from_le_bytes(word(4)?),
            body_yaw: f32::from_le_bytes(word(8)?),
            look: [f32::from_le_bytes(word(12)?), f32::from_le_bytes(word(16)?)],
        };
        let finite = p.time.is_finite() && p.body_yaw.is_finite() && p.look.iter().all(|v| v.is_finite());
        (finite && p.time >= 0.0).then_some(p)
    }
}

/// What to do with the playback a frame's state carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    /// None, the mod's own, or a round already followed: play on.
    Own,
    /// The host's new round, close to what plays: keep it, note it seen,
    /// and hold it [`HOLD`] more (the host still plays it).
    Near,
    /// The host's new round: play its clip from its time.
    Adopt(Playback),
}

/// `sent`: the state's playback; `wrote`: the one the mod wrote for the actor
/// last; `followed`: the host's it followed last; `playing`: the clip and time
/// playing now.
pub fn follow(
    sent: Option<Playback>,
    wrote: Option<Playback>,
    followed: Option<Playback>,
    playing: Option<(u32, f32)>,
) -> Follow {
    let Some(sent) = sent else {
        return Follow::Own;
    };
    if Some(sent) == wrote || Some(sent) == followed {
        return Follow::Own;
    }
    match playing {
        Some((clip, time)) if clip == sent.clip && (time - sent.time).abs() < NEAR => Follow::Near,
        _ => Follow::Adopt(sent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(clip: u32, time: f32) -> Playback {
        Playback { clip, time, body_yaw: 0.5, look: [0.2, -0.1] }
    }

    #[test]
    fn playback_round_trips_and_rejects_short_or_bad_bytes() {
        let a = p(7, 1.25);
        assert_eq!(Playback::from_bytes(&a.to_bytes()), Some(a));
        assert_eq!(Playback::from_bytes(&a.to_bytes()[..19]), None);
        assert_eq!(Playback::from_bytes(&p(1, f32::NAN).to_bytes()), None);
        assert_eq!(Playback::from_bytes(&[]), None);
    }

    #[test]
    fn the_host_s_own_state_changes_nothing() {
        // The host: the state is always what it wrote.
        assert_eq!(follow(Some(p(3, 1.0)), Some(p(3, 1.0)), None, Some((3, 1.02))), Follow::Own);
        assert_eq!(follow(None, None, None, Some((3, 1.0))), Follow::Own);
    }

    #[test]
    fn a_guest_follows_each_new_round_once() {
        let host = p(9, 0.4);
        // A new round with another clip: adopt it.
        assert_eq!(follow(Some(host), Some(p(3, 1.0)), None, Some((3, 1.0))), Follow::Adopt(host));
        // The same round again next frame (the engine resends it): play on.
        assert_eq!(follow(Some(host), Some(p(9, 0.42)), Some(host), Some((9, 0.44))), Follow::Own);
        // The next round, the same clip a little ahead: near enough.
        assert_eq!(follow(Some(p(9, 0.5)), Some(p(9, 0.47)), Some(host), Some((9, 0.48))), Follow::Near);
        // The same clip, far apart: adopt the time.
        assert_eq!(follow(Some(p(9, 2.0)), Some(p(9, 0.5)), Some(host), Some((9, 0.5))), Follow::Adopt(p(9, 2.0)));
        // Nothing plays yet (a reduced actor, or before the first search).
        assert_eq!(follow(Some(host), None, None, None), Follow::Adopt(host));
    }
}
