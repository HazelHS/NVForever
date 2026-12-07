//! Room acoustics measured from the physics world (docs/design/baked-room-reverb.md).
//!
//! All of it is NVForever's own design [design]: the original game plays no reverb on PC as
//! shipped (docs/spec-notes/audio.md §14.6), so nothing here is a parity claim. Stage 1 of
//! the design: the air a player can reach, points [`SPACING`] apart ([`grid`]), what rays
//! from each point meet ([`measure`]), and a whole space's reverb estimate from them
//! ([`estimate`]). Stage 2: regions from the cell's room markers ([`rooms`], [`region`]),
//! each one's reverb parameters ([`params`]), one bake for tool and engine ([`bake`]) and
//! the cache ([`cache`]). Stage 3: regions grown where markers leave air ([`region`]).
//! Stage 4: outdoors, a probe grid at head height over each square ([`outdoor`]). Stage 5:
//! hand-written files that win over the bake ([`overrides`]). Stage 6: the way round
//! through the openings between regions, for sounds behind walls ([`portals`]).
//! `fnvtool acoustics probe`, `survey` and `outdoor` print them.
//!
//! Rays meet what a sound meets ([`sound_filter`]), and each hit's Havok material gives its
//! absorption ([`material`]).

pub mod bake;
pub mod cache;
pub mod estimate;
pub mod grid;
pub mod material;
pub mod measure;
pub mod outdoor;
pub mod overrides;
pub mod params;
pub mod portals;
pub mod region;
pub mod rooms;

use fnv_phys::layers::{self, LayerSet};
use fnv_phys::Filter;

/// Between the air grid's points, game units [design].
pub const SPACING: f32 = 64.0;
/// Rays cast from each point [design].
pub const RAYS: usize = 64;
/// How far a ray looks, game units [design]: past it a ray escapes.
pub const REACH: f32 = 4096.0;
/// Game units per metre [hypothesis: 70, the physics world's scale, `PhysParams`].
pub const UNITS_PER_METRE: f32 = 70.0;
/// The speed of sound in air at 20 °C, metres per second [documented: textbook acoustics].
pub const SPEED_OF_SOUND: f32 = 343.0;

/// What acoustic rays meet [design]: the layers the sound occlusion rays of #6029 meet
/// (`nvf_play::occlusion::sound_filter`, the same list): walls, floors, terrain, doors
/// and other static or animated objects, and glass. Not actors, loose objects that physics
/// moves, clutter, weapons, projectiles, debris, shell casings, trees, small transparent
/// objects, bodies, water, triggers, zones or invisible walls.
pub fn sound_filter() -> Filter {
    let mut skip: LayerSet = layers::melee_ignores();
    for l in [
        layers::CLUTTER,
        layers::WEAPON,
        layers::PROJECTILE,
        layers::TREES,
        layers::DEBRIS_SMALL,
        layers::DEBRIS_LARGE,
        layers::SHELL_CASING,
        layers::TRANSPARENT_SMALL,
        layers::TRANSPARENT_SMALL_ANIM,
        layers::BIPED,
        layers::DEAD_BIP,
        layers::CHAR_CONTROLLER,
    ] {
        skip.insert(l);
    }
    Filter { no_actors: true, no_dynamic: true, exclude_layers: skip, ..Default::default() }
}

/// `n` unit directions spread evenly over the sphere (a Fibonacci sphere) [design].
pub fn directions(n: usize) -> Vec<[f32; 3]> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - (2 * i + 1) as f32 / n as f32;
            let r = (1.0 - z * z).max(0.0).sqrt();
            let a = golden * i as f32;
            [r * a.cos(), r * a.sin(), z]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod test_world {
    //! Worlds the tests build: closed rooms of triangle meshes, wound to face in.
    use fnv_collide::{CollisionObject, Iso, Motion, Shape};
    use fnv_phys::{PhysParams, PhysWorld, RefPose};

    fn object(shape: Shape, layer: u8) -> CollisionObject {
        CollisionObject {
            node: None,
            node_block: 0,
            node_transform: Iso::IDENTITY,
            body_transform: Iso::IDENTITY,
            motion: Motion::Static,
            layer,
            mass: 0.0,
            friction: 0.5,
            restitution: 0.0,
            shape: shape.into(),
            shell: 0.0,
            material: None,
            wind: false,
        }
    }

    fn pose(form_id: u32) -> RefPose {
        RefPose { form_id, position: [0.0; 3], rotation: [1., 0., 0., 0., 1., 0., 0., 0., 1.], scale: 1.0 }
    }

    /// The six walls of the box `lo`..`hi`, wound to face into it (as a building's
    /// collision faces the rooms), every triangle of `material`.
    pub fn room(lo: [f32; 3], hi: [f32; 3], material: u32) -> Shape {
        let v: Vec<[f32; 3]> = (0..8)
            .map(|i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }])
            .collect();
        // Each wall counter-clockwise seen from outside; reversed, it faces in.
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let triangles = quads.iter().flat_map(|q| [[q[0], q[2], q[1]], [q[0], q[3], q[2]]]).collect();
        Shape::TriMesh { vertices: v, triangles, materials: vec![material; 12] }
    }

    /// A world of these shapes, each its own static reference on the Static layer.
    pub fn world(shapes: Vec<Shape>) -> PhysWorld {
        world_on(shapes.into_iter().map(|s| (s, fnv_phys::layers::STATIC)).collect())
    }

    /// [`world`] with each shape's layer.
    pub fn world_on(shapes: Vec<(Shape, u8)>) -> PhysWorld {
        let mut w = PhysWorld::new(PhysParams::default());
        for (i, (s, layer)) in shapes.into_iter().enumerate() {
            w.add_ref(&pose(i as u32 + 1), &[object(s, layer)]);
        }
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_cover_the_sphere_evenly() {
        let d = directions(RAYS);
        assert_eq!(d.len(), RAYS);
        for v in &d {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-5);
        }
        // Their mean is near the centre, and every axis has rays both ways.
        let mean: [f32; 3] = std::array::from_fn(|k| d.iter().map(|v| v[k]).sum::<f32>() / RAYS as f32);
        assert!(mean.iter().all(|m| m.abs() < 0.02), "{mean:?}");
        for k in 0..3 {
            assert!(d.iter().any(|v| v[k] > 0.8) && d.iter().any(|v| v[k] < -0.8));
        }
    }

    #[test]
    fn the_sound_filter_passes_clutter_and_stops_on_walls_and_glass() {
        let f = sound_filter();
        assert!(f.no_actors && f.no_dynamic);
        for l in [layers::CLUTTER, layers::TREES, layers::WATER, layers::TRIGGER, layers::INVISIBLE_WALL, layers::DEBRIS_SMALL] {
            assert!(f.exclude_layers.contains(l), "{l}");
        }
        for l in [layers::STATIC, layers::ANIM_STATIC, layers::TERRAIN, layers::GROUND, layers::PROPS, layers::TRANSPARENT] {
            assert!(!f.exclude_layers.contains(l), "{l}");
        }
    }
}
