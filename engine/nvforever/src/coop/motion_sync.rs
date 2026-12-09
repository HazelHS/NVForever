//! Code Mods 0.4's motion over co-op (docs/design/code-mods-0.4-animation.md §10, §20):
//! the host sends its motion mods' NPC motion to each guest at [`SEND_HZ`]; a guest hands
//! what it hears to its own motion tier, which then poses those NPCs with the host's mod
//! state and leaves their movement to the host's actor stream. Nothing is sent while no
//! motion mod drives an NPC.
//!
//! Each guest gets an NPC as often as its distance from that guest's feet asks, in the
//! motion tier's own bands (§5.3, §26): every round within `LOD_NEAR`, every 2nd within
//! `LOD_MID`, every 4th within `MOTION_RANGE`, never farther; staggered by reference. A
//! guest not yet heard from gets every NPC every round.

use super::*;
use nvf_coop::motion_net::MotionEntry;
use nvf_play::codemod_p4a::{CoopRole, MotionFrame, LOD_MID, LOD_NEAR, MOTION_RANGE};

/// Every how many rounds an NPC `distance` units from a guest goes to it; `None`: not
/// sent (design §26).
pub fn rounds_between(distance: f32) -> Option<u64> {
    if distance < LOD_NEAR {
        Some(1)
    } else if distance < LOD_MID {
        Some(2)
    } else if distance < MOTION_RANGE {
        Some(4)
    } else {
        None
    }
}

/// Whether `entry` goes to a guest standing at `feet` (none: not heard yet) in round
/// `round`.
pub fn goes_to(entry: &MotionEntry, feet: Option<[f32; 3]>, round: u64) -> bool {
    let Some(f) = feet else { return true };
    let d = (entry.pos[0] - f[0]).hypot(entry.pos[1] - f[1]);
    rounds_between(d).is_some_and(|every| (round + u64::from(entry.reference)).is_multiple_of(every))
}

/// Rounds a second to each guest [design: §10 asks 10 to 20 Hz].
pub const SEND_HZ: f32 = 15.0;

#[derive(Default)]
pub(super) struct MotionSync {
    /// The host's rounds heard since the last frame (guests only).
    pub inbound: Vec<(String, Vec<MotionEntry>)>,
    /// When the last round went (host only), game seconds.
    last_sent: f32,
    /// Rounds gone, for the distance bands.
    round: u64,
    /// Entries left out by distance, for the log.
    thinned: u64,
    /// Rounds sent and refused by a spent budget, for the log.
    sent: u64,
    over_budget: u64,
}

pub(super) fn pump(time: Res<Time>, mut coop: ResMut<Coop>, frame: Option<ResMut<MotionFrame>>) {
    let coop = &mut *coop;
    let inbound = std::mem::take(&mut coop.motion.inbound);
    let Some(mut frame) = frame else { return };
    let now = time.elapsed_secs();
    let guests: Vec<u8> = coop.peers.keys().copied().filter(|&id| id != 0).collect();
    let role = match &coop.link {
        None => CoopRole::Off,
        Some(_) if coop.is_host() => {
            if guests.is_empty() {
                CoopRole::Off
            } else {
                CoopRole::Host
            }
        }
        Some(_) => CoopRole::Guest,
    };
    if frame.coop.role != role {
        info!("co-op: motion channel {role:?}");
        frame.coop.role = role;
        frame.coop.heard.clear();
    }
    match role {
        CoopRole::Off => {}
        CoopRole::Guest => {
            for (mod_id, entries) in inbound {
                for e in entries {
                    frame
                        .coop
                        .heard
                        .insert((mod_id.clone(), e.reference), (now, e));
                }
            }
        }
        CoopRole::Host => {
            if frame.coop.outgoing.is_empty() || now - coop.motion.last_sent < 1.0 / SEND_HZ {
                return;
            }
            coop.motion.last_sent = now;
            coop.motion.round = coop.motion.round.wrapping_add(1);
            let round = coop.motion.round;
            let Some(link) = coop.link.as_ref() else {
                return;
            };
            for &id in &guests {
                let feet = coop.peers.get(&id).and_then(|p| p.samples.back()).map(|(_, s)| s.feet);
                for (mod_id, entries) in &frame.coop.outgoing {
                    let near: Vec<MotionEntry> = entries.iter().filter(|e| goes_to(e, feet, round)).cloned().collect();
                    let left = (entries.len() - near.len()) as u64;
                    if left > 0 {
                        let before = coop.motion.thinned;
                        coop.motion.thinned += left;
                        if (before + 1).is_power_of_two() || before == 0 {
                            debug!("co-op: motion entries left out by distance: {}", coop.motion.thinned);
                        }
                    }
                    if near.is_empty() {
                        continue;
                    }
                    if link.send_motion(id, mod_id, &near) {
                        coop.motion.sent += 1;
                    } else {
                        coop.motion.over_budget += 1;
                        if coop.motion.over_budget.is_power_of_two() {
                            info!(
                                "co-op: motion rounds over player {}'s budget: {} (of {})",
                                id + 1,
                                coop.motion.over_budget,
                                coop.motion.sent + coop.motion.over_budget
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(reference: u32, x: f32) -> MotionEntry {
        MotionEntry { reference, pos: [x, 0.0, 0.0], yaw: 0.0, velocity: [0.0; 3], mode: 0, state: None, bodies: Vec::new() }
    }

    #[test]
    fn far_npcs_go_to_a_guest_less_often() {
        assert_eq!(rounds_between(100.0), Some(1));
        assert_eq!(rounds_between(1500.0), Some(2));
        assert_eq!(rounds_between(3000.0), Some(4));
        assert_eq!(rounds_between(5000.0), None);
        let count = |e: &MotionEntry, feet| (0..8).filter(|&r| goes_to(e, feet, r)).count();
        let feet = Some([0.0; 3]);
        assert_eq!(count(&entry(7, 500.0), feet), 8);
        assert_eq!(count(&entry(7, 1500.0), feet), 4);
        assert_eq!(count(&entry(7, 3000.0), feet), 2);
        assert_eq!(count(&entry(7, 9000.0), feet), 0);
        assert_eq!(count(&entry(7, 9000.0), None), 8, "a guest not heard from gets all");
        // Staggered: two far NPCs are not sent in the same rounds.
        let rounds = |r: u32| (0..4).filter(|&n| goes_to(&entry(r, 3000.0), feet, n)).collect::<Vec<_>>();
        assert_ne!(rounds(1), rounds(2));
    }
}
