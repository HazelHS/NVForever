//! Code Mods 0.4's motion over co-op (docs/design/code-mods-0.4-animation.md §10, §20):
//! the host sends its motion mods' NPC motion to each guest at [`SEND_HZ`]; a guest hands
//! what it hears to its own motion tier, which then poses those NPCs with the host's mod
//! state and leaves their movement to the host's actor stream. Nothing is sent while no
//! motion mod drives an NPC.

use super::*;
use nvf_coop::motion_net::MotionEntry;
use nvf_play::codemod_p4a::{CoopRole, MotionFrame};

/// Rounds a second to each guest [design: §10 asks 10 to 20 Hz].
pub const SEND_HZ: f32 = 15.0;

#[derive(Default)]
pub(super) struct MotionSync {
    /// The host's rounds heard since the last frame (guests only).
    pub inbound: Vec<(String, Vec<MotionEntry>)>,
    /// When the last round went (host only), game seconds.
    last_sent: f32,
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
            let Some(link) = coop.link.as_ref() else {
                return;
            };
            for &id in &guests {
                for (mod_id, entries) in &frame.coop.outgoing {
                    if link.send_motion(id, mod_id, entries) {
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
