//! The Code Mods 0.4 motion channel (docs/design/code-mods-0.4-animation.md §10, §20):
//! from the host to each guest, for the actors a motion mod drives in the host's game,
//! what the guest's copy of the mod needs to pose them as the host's does. Each actor's
//! root and velocity, the mod's compact state, the rig's mode and, while it is physical,
//! a few of its bodies. Unreliable, newest round wins, with its own budget (not the 0.3
//! `coop-net` limits, which are too small for it). The host's transforms still reach the
//! guest through [`crate::net::Msg::Actors`]; this channel carries the motion beside
//! them. A game with no motion mod sends none of it.

use crate::repl::Reader;
use std::time::Instant;

/// Bytes of one actor's mod state the channel carries; a larger state goes without it
/// (the guest's copy keeps its own) [design: "compact state", §10].
pub const MOTION_STATE_MAX: usize = 512;
/// Rig bodies sent per actor at most (the root and a few of its children).
pub const MOTION_BODIES_MAX: usize = 4;
/// Bytes of entries in one packet (fits the 1200-byte budget with its header and the
/// mod's id).
pub const MOTION_PACKET_BYTES: usize = 1000;
/// Entries one packet holds at most.
pub const MOTION_ENTRIES_MAX: usize = 64;
/// Bytes a second the host sends each guest on this channel at most, and its burst
/// [design: 20 actors at 20 Hz with 64-byte states take about 45 KB/s].
pub const MOTION_BYTES_PER_SEC: f32 = 96.0 * 1024.0;
pub const MOTION_BURST_BYTES: f32 = 32.0 * 1024.0;

/// The rig's mode, as the host's game has it.
pub mod mode {
    /// Animated (no rig, or its root body kinematic).
    pub const ANIMATED: u8 = 0;
    /// Its root body out of the animation's hands (powered or limp): stunned.
    pub const PHYSICAL: u8 = 1;
}

/// One rig body after the host's physics step, game units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionBody {
    pub body: u16,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
}

/// One actor of one motion mod, as the host's game has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionEntry {
    /// The placed reference (the same in every game).
    pub reference: u32,
    /// Root position, game units, and facing, radians.
    pub pos: [f32; 3],
    pub yaw: f32,
    /// Its velocity, game units a second.
    pub velocity: [f32; 3],
    /// [`mode`].
    pub mode: u8,
    /// The mod's state for it; `None`: too large to send.
    pub state: Option<Vec<u8>>,
    /// While physical, a few of its rig's bodies.
    pub bodies: Vec<MotionBody>,
}

const HAS_STATE: u8 = 1;

impl MotionEntry {
    /// Bytes [`MotionEntry::write`] writes.
    pub fn size(&self) -> usize {
        4 + 12
            + 4
            + 12
            + 1
            + 1
            + self.state.as_ref().map_or(0, |s| 2 + s.len())
            + 1
            + self.bodies.len() * 30
    }

    pub fn write(&self, b: &mut Vec<u8>) {
        b.extend_from_slice(&self.reference.to_le_bytes());
        for v in self.pos.into_iter().chain([self.yaw]).chain(self.velocity) {
            b.extend_from_slice(&finite_or_zero(v).to_le_bytes());
        }
        b.push(self.mode);
        let state = self.state.as_ref().filter(|s| s.len() <= MOTION_STATE_MAX);
        b.push(if state.is_some() { HAS_STATE } else { 0 });
        if let Some(s) = state {
            b.extend_from_slice(&(s.len() as u16).to_le_bytes());
            b.extend_from_slice(s);
        }
        let bodies = &self.bodies[..self.bodies.len().min(MOTION_BODIES_MAX)];
        b.push(bodies.len() as u8);
        for body in bodies {
            b.extend_from_slice(&body.body.to_le_bytes());
            for v in body.pos.into_iter().chain(body.rot) {
                b.extend_from_slice(&finite_or_zero(v).to_le_bytes());
            }
        }
    }

    /// An entry as [`MotionEntry::write`] wrote it; None past a bound or for a value
    /// that is not finite.
    pub fn read(r: &mut Reader) -> Option<MotionEntry> {
        let reference = r.u32()?;
        let pos = r.finite3()?;
        let yaw = r.finite()?;
        let velocity = r.finite3()?;
        let mode = r.u8()?;
        let state = match r.u8()? {
            0 => None,
            HAS_STATE => {
                let n = usize::from(r.u16()?);
                if n > MOTION_STATE_MAX {
                    return None;
                }
                Some(r.take(n)?.to_vec())
            }
            _ => return None,
        };
        let n = usize::from(r.u8()?);
        if n > MOTION_BODIES_MAX {
            return None;
        }
        let mut bodies = Vec::with_capacity(n);
        for _ in 0..n {
            let body = r.u16()?;
            let pos = r.finite3()?;
            let rot = [r.finite()?, r.finite()?, r.finite()?, r.finite()?];
            bodies.push(MotionBody { body, pos, rot });
        }
        Some(MotionEntry {
            reference,
            pos,
            yaw,
            velocity,
            mode,
            state,
            bodies,
        })
    }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// One round's entries in packets of at most [`MOTION_PACKET_BYTES`] and
/// [`MOTION_ENTRIES_MAX`] each, in order. A state too large for the channel goes as
/// `None`.
pub fn pack(entries: &[MotionEntry]) -> Vec<Vec<MotionEntry>> {
    let mut packets: Vec<Vec<MotionEntry>> = Vec::new();
    let mut bytes = 0;
    for e in entries {
        let mut e = e.clone();
        if e.state.as_ref().is_some_and(|s| s.len() > MOTION_STATE_MAX) {
            e.state = None;
        }
        e.bodies.truncate(MOTION_BODIES_MAX);
        let size = e.size();
        match packets.last_mut() {
            Some(p) if bytes + size <= MOTION_PACKET_BYTES && p.len() < MOTION_ENTRIES_MAX => {
                bytes += size;
                p.push(e);
            }
            _ => {
                bytes = size;
                packets.push(vec![e]);
            }
        }
    }
    packets
}

/// The host's byte budget for one guest's motion channel: a token bucket.
#[derive(Clone, Debug)]
pub struct MotionBudget {
    tokens: f32,
    at: Option<Instant>,
}

impl Default for MotionBudget {
    fn default() -> Self {
        Self {
            tokens: MOTION_BURST_BYTES,
            at: None,
        }
    }
}

impl MotionBudget {
    /// Take `bytes` now if the budget has them (a round goes whole or not at all).
    pub fn take(&mut self, bytes: usize, now: Instant) -> bool {
        if let Some(at) = self.at {
            let secs = now.saturating_duration_since(at).as_secs_f32();
            self.tokens = (self.tokens + secs * MOTION_BYTES_PER_SEC).min(MOTION_BURST_BYTES);
        }
        self.at = Some(now);
        let bytes = bytes as f32;
        if bytes > self.tokens {
            return false;
        }
        self.tokens -= bytes;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn entry(reference: u32, state: usize, bodies: usize) -> MotionEntry {
        MotionEntry {
            reference,
            pos: [1.0, -2.0, 3.5],
            yaw: 0.25,
            velocity: [10.0, 0.0, -1.0],
            mode: mode::PHYSICAL,
            state: Some(vec![7; state]),
            bodies: (0..bodies as u16)
                .map(|body| MotionBody {
                    body,
                    pos: [1.0, 2.0, 3.0],
                    rot: [0.0, 0.0, 0.0, 1.0],
                })
                .collect(),
        }
    }

    #[test]
    fn entries_round_trip_and_keep_their_bounds() {
        let e = entry(0x1234, 40, 3);
        let mut b = Vec::new();
        e.write(&mut b);
        assert_eq!(b.len(), e.size());
        let mut r = Reader(&b);
        assert_eq!(MotionEntry::read(&mut r), Some(e));
        assert!(r.0.is_empty());

        // A count past a bound is refused, as is a float that is not finite.
        let mut bad = b.clone();
        let bodies_at = b.len() - 3 * 30 - 1;
        bad[bodies_at] = (MOTION_BODIES_MAX + 1) as u8;
        assert_eq!(MotionEntry::read(&mut Reader(&bad)), None);
        let mut nan = b.clone();
        nan[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(MotionEntry::read(&mut Reader(&nan)), None);
        assert_eq!(MotionEntry::read(&mut Reader(&b[..b.len() - 1])), None);
    }

    #[test]
    fn rounds_are_packed_in_order_and_large_states_go_without_them() {
        let entries: Vec<_> = (0..40).map(|i| entry(i, 64, 0)).collect();
        let packets = pack(&entries);
        assert!(packets.len() > 1);
        let mut order = Vec::new();
        for p in &packets {
            let bytes: usize = p.iter().map(MotionEntry::size).sum();
            assert!(bytes <= MOTION_PACKET_BYTES && p.len() <= MOTION_ENTRIES_MAX);
            order.extend(p.iter().map(|e| e.reference));
        }
        assert_eq!(order, (0..40).collect::<Vec<_>>());

        let big = pack(&[entry(9, MOTION_STATE_MAX + 1, 9)]);
        assert_eq!(big[0][0].state, None);
        assert_eq!(big[0][0].bodies.len(), MOTION_BODIES_MAX);
    }

    #[test]
    fn the_budget_refills_at_its_rate() {
        let mut budget = MotionBudget::default();
        let t0 = Instant::now();
        assert!(budget.take(MOTION_BURST_BYTES as usize, t0));
        assert!(!budget.take(1000, t0), "the burst is spent");
        let later = t0 + Duration::from_millis(100);
        assert!(
            budget.take(9000, later),
            "a tenth of a second refills about 9.8 KB"
        );
        assert!(!budget.take(2000, later));
    }
}
