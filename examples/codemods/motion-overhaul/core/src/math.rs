// SPDX-License-Identifier: MIT OR Apache-2.0
//! Small vector and quaternion math (no dependencies, so the mod stays small).

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Unit length, or `None` for a (near) zero vector.
    pub fn normalized(self) -> Option<V3> {
        let l = self.length();
        (l > 1e-6).then(|| self * (1.0 / l))
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn from_array(a: [f32; 3]) -> V3 {
        v3(a[0], a[1], a[2])
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

/// A unit quaternion, Hamilton product: `a * b` turns by `b` first, then `a`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for Q {
    fn default() -> Self {
        Q::IDENTITY
    }
}

impl Q {
    pub const IDENTITY: Q = Q {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Q {
        Q { x, y, z, w }
    }
    pub fn from_axis_angle(axis: V3, angle: f32) -> Q {
        let a = axis.normalized().unwrap_or(v3(0.0, 0.0, 1.0));
        let (s, c) = (angle * 0.5).sin_cos();
        Q::new(a.x * s, a.y * s, a.z * s, c)
    }
    /// From a 3×3 rotation matrix given by rows (`v' = M v`).
    pub fn from_rows(m: [[f32; 3]; 3]) -> Q {
        let trace = m[0][0] + m[1][1] + m[2][2];
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Q::new(
                (m[2][1] - m[1][2]) / s,
                (m[0][2] - m[2][0]) / s,
                (m[1][0] - m[0][1]) / s,
                0.25 * s,
            )
        } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
            let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
            Q::new(
                0.25 * s,
                (m[0][1] + m[1][0]) / s,
                (m[0][2] + m[2][0]) / s,
                (m[2][1] - m[1][2]) / s,
            )
        } else if m[1][1] > m[2][2] {
            let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
            Q::new(
                (m[0][1] + m[1][0]) / s,
                0.25 * s,
                (m[1][2] + m[2][1]) / s,
                (m[0][2] - m[2][0]) / s,
            )
        } else {
            let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
            Q::new(
                (m[0][2] + m[2][0]) / s,
                (m[1][2] + m[2][1]) / s,
                0.25 * s,
                (m[1][0] - m[0][1]) / s,
            )
        };
        q.normalized()
    }
    /// The rotation whose columns are the images of X, Y and Z.
    pub fn from_basis(x: V3, y: V3, z: V3) -> Q {
        Q::from_rows([[x.x, y.x, z.x], [x.y, y.y, z.y], [x.z, y.z, z.z]])
    }
    /// The smallest turn taking direction `from` onto `to` (both unit).
    pub fn between(from: V3, to: V3) -> Q {
        let d = from.dot(to);
        if d < -0.999_999 {
            let mut axis = v3(1.0, 0.0, 0.0).cross(from);
            if axis.length() < 1e-4 {
                axis = v3(0.0, 1.0, 0.0).cross(from);
            }
            return Q::from_axis_angle(axis, std::f32::consts::PI);
        }
        let c = from.cross(to);
        Q::new(c.x, c.y, c.z, 1.0 + d).normalized()
    }
    pub fn dot(self, o: Q) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn normalized(self) -> Q {
        let l = self.dot(self).sqrt();
        if l < 1e-9 {
            return Q::IDENTITY;
        }
        Q::new(self.x / l, self.y / l, self.z / l, self.w / l)
    }
    pub fn conj(self) -> Q {
        Q::new(-self.x, -self.y, -self.z, self.w)
    }
    pub fn rotate(self, v: V3) -> V3 {
        let u = v3(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
    /// Normalised linear blend along the short way.
    pub fn nlerp(self, o: Q, t: f32) -> Q {
        let o = if self.dot(o) < 0.0 { -o } else { o };
        Q::new(
            self.x + (o.x - self.x) * t,
            self.y + (o.y - self.y) * t,
            self.z + (o.z - self.z) * t,
            self.w + (o.w - self.w) * t,
        )
        .normalized()
    }
    /// The size of the turn, radians (0..=π).
    pub fn angle(self) -> f32 {
        2.0 * self.w.clamp(-1.0, 1.0).abs().acos()
    }
    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
    pub fn from_array(a: [f32; 4]) -> Q {
        Q::new(a[0], a[1], a[2], a[3])
    }
}

impl Neg for Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q::new(-self.x, -self.y, -self.z, -self.w)
    }
}

impl Mul for Q {
    type Output = Q;
    fn mul(self, b: Q) -> Q {
        let a = self;
        Q::new(
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        )
    }
}

/// A weighted average of rotations (sign-aligned to the first, then normalised).
#[derive(Clone, Copy, Debug, Default)]
pub struct QAccum {
    sum: [f32; 4],
    first: Option<Q>,
}

impl QAccum {
    pub fn add(&mut self, q: Q, w: f32) {
        if w <= 0.0 {
            return;
        }
        let reference = *self.first.get_or_insert(q);
        let q = if reference.dot(q) < 0.0 { -q } else { q };
        self.sum[0] += q.x * w;
        self.sum[1] += q.y * w;
        self.sum[2] += q.z * w;
        self.sum[3] += q.w * w;
    }
    pub fn get(&self) -> Q {
        Q::from_array(self.sum).normalized()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V3, b: V3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn rotations_compose_and_invert() {
        let a = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.7);
        let b = Q::from_axis_angle(v3(1.0, 0.0, 0.0), -0.4);
        let v = v3(0.3, -1.2, 2.0);
        assert!(close((a * b).rotate(v), a.rotate(b.rotate(v))));
        assert!(close((a * a.conj()).rotate(v), v));
    }

    #[test]
    fn rows_and_basis_agree_with_axis_angle() {
        let q = Q::from_axis_angle(v3(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
        let m = Q::from_rows([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        assert!(q.dot(m).abs() > 0.9999);
        let b = Q::from_basis(v3(0.0, 1.0, 0.0), v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0));
        assert!(q.dot(b).abs() > 0.9999);
    }

    #[test]
    fn between_takes_one_direction_onto_another() {
        for (a, b) in [
            (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0)),
            (v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0)),
            (v3(0.6, 0.8, 0.0), v3(0.6, 0.8, 0.0)),
        ] {
            assert!(close(Q::between(a, b).rotate(a), b));
        }
    }

    #[test]
    fn accumulated_blend_handles_the_double_cover() {
        let a = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.2);
        let b = -Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.6);
        let mut acc = QAccum::default();
        acc.add(a, 0.5);
        acc.add(b, 0.5);
        let mid = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.4);
        assert!(acc.get().dot(mid).abs() > 0.9999);
    }
}
