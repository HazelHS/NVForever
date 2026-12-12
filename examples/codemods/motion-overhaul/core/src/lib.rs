// SPDX-License-Identifier: MIT OR Apache-2.0
//! Motion overhaul core: shared by the mod (in Wasm) and `motion-bake` (native).
//! See docs/codemods/anim-overhaul-mod.md.

pub mod air;
pub mod balance;
pub mod bank;
pub mod breath;
pub mod death;
pub mod fall;
pub mod follow;
pub mod graph;
pub mod kick;
pub mod lock;
pub mod lod;
pub mod look;
pub mod math;
pub mod mm;
pub mod react;
pub mod retarget;
pub mod sim;
pub mod stick;
pub mod stumble;
pub mod traverse;
