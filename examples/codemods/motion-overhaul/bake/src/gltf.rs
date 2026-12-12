// SPDX-License-Identifier: MIT OR Apache-2.0
//! Just enough glTF 2.0 for skeleton animation: nodes with their rest TRS, and
//! animation channels on node rotation, translation and scale. Reads `.gltf`
//! with external buffers and `.glb`. Written from the glTF 2.0 specification
//! (Khronos), not from any other reader.

use std::path::Path;

use motion_core::math::{Q, V3};
use serde::Deserialize;

#[derive(Deserialize)]
struct Doc {
    #[serde(default)]
    nodes: Vec<RawNode>,
    #[serde(default)]
    animations: Vec<RawAnimation>,
    #[serde(default)]
    accessors: Vec<RawAccessor>,
    #[serde(default, rename = "bufferViews")]
    buffer_views: Vec<RawView>,
    #[serde(default)]
    buffers: Vec<RawBuffer>,
}

#[derive(Deserialize)]
struct RawNode {
    name: Option<String>,
    #[serde(default)]
    children: Vec<usize>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
    matrix: Option<[f32; 16]>,
}

#[derive(Deserialize)]
struct RawAnimation {
    channels: Vec<RawChannel>,
    samplers: Vec<RawSampler>,
}

#[derive(Deserialize)]
struct RawChannel {
    sampler: usize,
    target: RawTarget,
}

#[derive(Deserialize)]
struct RawTarget {
    node: Option<usize>,
    path: String,
}

#[derive(Deserialize)]
struct RawSampler {
    input: usize,
    output: usize,
    #[serde(default = "linear")]
    interpolation: String,
}

fn linear() -> String {
    "LINEAR".into()
}

#[derive(Deserialize)]
struct RawAccessor {
    #[serde(rename = "bufferView")]
    buffer_view: Option<usize>,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
    #[serde(default)]
    normalized: bool,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct RawView {
    buffer: usize,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "byteLength")]
    byte_length: usize,
    #[serde(rename = "byteStride")]
    byte_stride: Option<usize>,
}

#[derive(Deserialize)]
struct RawBuffer {
    uri: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub rot: Q,
    pub pos: V3,
    pub scale: V3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path3 {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interp {
    Step,
    Linear,
    Cubic,
}

#[derive(Clone, Debug)]
pub struct Channel {
    pub node: usize,
    pub path: Path3,
    pub interp: Interp,
    pub times: Vec<f32>,
    /// Values, 3 or 4 floats each (cubic: in-tangent, value, out-tangent).
    pub values: Vec<Vec<f32>>,
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub channels: Vec<Channel>,
}

#[derive(Clone, Debug)]
pub struct Gltf {
    pub nodes: Vec<Node>,
    pub animations: Vec<Animation>,
}

fn components(kind: &str) -> Result<usize, String> {
    Ok(match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        other => return Err(format!("accessor type {other} is not read")),
    })
}

fn read_accessor(doc: &Doc, buffers: &[Vec<u8>], index: usize) -> Result<Vec<Vec<f32>>, String> {
    let a = doc.accessors.get(index).ok_or("accessor out of range")?;
    let n = components(&a.kind)?;
    let Some(view) = a.buffer_view else {
        return Ok(vec![vec![0.0; n]; a.count]);
    };
    let v = doc
        .buffer_views
        .get(view)
        .ok_or("buffer view out of range")?;
    let buf = buffers.get(v.buffer).ok_or("buffer out of range")?;
    let size = match a.component_type {
        5126 => 4,
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        other => return Err(format!("component type {other} is not read")),
    };
    let stride = v.byte_stride.unwrap_or(size * n);
    let start = v.byte_offset + a.byte_offset;
    let end = v.byte_offset + v.byte_length;
    let mut out = Vec::with_capacity(a.count);
    for i in 0..a.count {
        let mut item = Vec::with_capacity(n);
        for c in 0..n {
            let at = start + i * stride + c * size;
            if at + size > end || at + size > buf.len() {
                return Err("accessor runs past its buffer".into());
            }
            let b = &buf[at..at + size];
            let value = match a.component_type {
                5126 => f32::from_le_bytes(b.try_into().unwrap()),
                5120 => (b[0] as i8) as f32 / if a.normalized { 127.0 } else { 1.0 },
                5121 => b[0] as f32 / if a.normalized { 255.0 } else { 1.0 },
                5122 => {
                    i16::from_le_bytes(b.try_into().unwrap()) as f32
                        / if a.normalized { 32767.0 } else { 1.0 }
                }
                _ => {
                    u16::from_le_bytes(b.try_into().unwrap()) as f32
                        / if a.normalized { 65535.0 } else { 1.0 }
                }
            };
            item.push(if a.normalized && matches!(a.component_type, 5120 | 5122) {
                value.max(-1.0)
            } else {
                value
            });
        }
        out.push(item);
    }
    Ok(out)
}

/// Decomposes a column-major 4×4 matrix (no shear) into TRS.
fn decompose(m: [f32; 16]) -> (Q, V3, V3) {
    let col = |c: usize| V3 {
        x: m[c * 4],
        y: m[c * 4 + 1],
        z: m[c * 4 + 2],
    };
    let (x, y, z) = (col(0), col(1), col(2));
    let scale = V3 {
        x: x.length(),
        y: y.length(),
        z: z.length(),
    };
    let rot = Q::from_basis(
        x * (1.0 / scale.x.max(1e-9)),
        y * (1.0 / scale.y.max(1e-9)),
        z * (1.0 / scale.z.max(1e-9)),
    );
    (rot, col(3), scale)
}

pub fn load(path: &Path) -> Result<Gltf, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (json, bin) = if bytes.starts_with(b"glTF") {
        let mut at = 12;
        let mut json = None;
        let mut bin = None;
        while at + 8 <= bytes.len() {
            let len = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            let kind = &bytes[at + 4..at + 8];
            let body = bytes
                .get(at + 8..at + 8 + len)
                .ok_or("GLB chunk runs past the file")?;
            match kind {
                b"JSON" => json = Some(body.to_vec()),
                b"BIN\0" => bin = Some(body.to_vec()),
                _ => {}
            }
            at += 8 + len;
        }
        (json.ok_or("GLB has no JSON chunk")?, bin)
    } else {
        (bytes, None)
    };
    let doc: Doc = serde_json::from_slice(&json).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut buffers = Vec::new();
    for (i, b) in doc.buffers.iter().enumerate() {
        match &b.uri {
            Some(uri) if uri.starts_with("data:") => {
                return Err(
                    "embedded data URIs are not read; export with a separate .bin or as .glb"
                        .into(),
                )
            }
            Some(uri) => {
                // A URI reference (glTF 2.0 §2.8: RFC 3986): `+` is sent as
                // `%2B` [observed: Blender's export of GASP's `X+135` clips].
                let uri = &percent_decode(uri)?;
                if uri.contains("..") || uri.contains(':') || uri.starts_with(['/', '\\']) {
                    return Err(format!("buffer URI {uri} leaves the clip's folder"));
                }
                let file = dir.join(uri);
                buffers.push(std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?);
            }
            None if i == 0 => buffers.push(bin.clone().ok_or("buffer 0 has no data")?),
            None => return Err("only the first buffer may be the GLB's own".into()),
        }
    }

    let mut nodes: Vec<Node> = doc
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (rot, pos, scale) = match n.matrix {
                Some(m) => decompose(m),
                None => (
                    n.rotation
                        .map(Q::from_array)
                        .unwrap_or(Q::IDENTITY)
                        .normalized(),
                    n.translation.map(V3::from_array).unwrap_or_default(),
                    n.scale.map(V3::from_array).unwrap_or(V3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    }),
                ),
            };
            Node {
                name: n.name.clone().unwrap_or_else(|| format!("node{i}")),
                parent: None,
                rot,
                pos,
                scale,
            }
        })
        .collect();
    for (i, n) in doc.nodes.iter().enumerate() {
        for &c in &n.children {
            let child = nodes.get_mut(c).ok_or("child out of range")?;
            if child.parent.is_some() || c == i {
                return Err(format!("node {c} has two parents"));
            }
            child.parent = Some(i);
        }
    }

    let mut animations = Vec::new();
    for a in &doc.animations {
        let mut channels = Vec::new();
        for c in &a.channels {
            let Some(node) = c.target.node else { continue };
            let path = match c.target.path.as_str() {
                "translation" => Path3::Translation,
                "rotation" => Path3::Rotation,
                "scale" => Path3::Scale,
                _ => continue,
            };
            let s = a.samplers.get(c.sampler).ok_or("sampler out of range")?;
            let interp = match s.interpolation.as_str() {
                "STEP" => Interp::Step,
                "CUBICSPLINE" => Interp::Cubic,
                _ => Interp::Linear,
            };
            let times: Vec<f32> = read_accessor(&doc, &buffers, s.input)?
                .into_iter()
                .map(|v| v[0])
                .collect();
            let values = read_accessor(&doc, &buffers, s.output)?;
            let per = if interp == Interp::Cubic { 3 } else { 1 };
            if values.len() != times.len() * per || times.is_empty() {
                return Err(format!(
                    "channel on node {node}: {} times, {} values",
                    times.len(),
                    values.len()
                ));
            }
            channels.push(Channel {
                node,
                path,
                interp,
                times,
                values,
            });
        }
        animations.push(Animation { channels });
    }
    Ok(Gltf { nodes, animations })
}

impl Channel {
    pub fn end(&self) -> f32 {
        *self.times.last().unwrap()
    }

    /// The value at `t`, held at the ends.
    pub fn sample(&self, t: f32) -> Vec<f32> {
        let times = &self.times;
        let value = |i: usize| -> &Vec<f32> {
            if self.interp == Interp::Cubic {
                &self.values[i * 3 + 1]
            } else {
                &self.values[i]
            }
        };
        if t <= times[0] {
            return value(0).clone();
        }
        let last = times.len() - 1;
        if t >= times[last] {
            return value(last).clone();
        }
        let i = times
            .partition_point(|&x| x <= t)
            .saturating_sub(1)
            .min(last - 1);
        let (t0, t1) = (times[i], times[i + 1]);
        let dt = (t1 - t0).max(1e-9);
        let u = ((t - t0) / dt).clamp(0.0, 1.0);
        let (a, b) = (value(i), value(i + 1));
        match self.interp {
            Interp::Step => a.clone(),
            Interp::Linear if self.path == Path3::Rotation => {
                let qa = Q::from_array([a[0], a[1], a[2], a[3]]);
                let qb = Q::from_array([b[0], b[1], b[2], b[3]]);
                slerp(qa, qb, u).to_array().to_vec()
            }
            Interp::Linear => a.iter().zip(b).map(|(x, y)| x + (y - x) * u).collect(),
            Interp::Cubic => {
                let out_a = &self.values[i * 3 + 2];
                let in_b = &self.values[(i + 1) * 3];
                let (u2, u3) = (u * u, u * u * u);
                let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                let h10 = u3 - 2.0 * u2 + u;
                let h01 = -2.0 * u3 + 3.0 * u2;
                let h11 = u3 - u2;
                let mut v: Vec<f32> = (0..a.len())
                    .map(|k| h00 * a[k] + h10 * dt * out_a[k] + h01 * b[k] + h11 * dt * in_b[k])
                    .collect();
                if self.path == Path3::Rotation {
                    let q = Q::from_array([v[0], v[1], v[2], v[3]]).normalized();
                    v = q.to_array().to_vec();
                }
                v
            }
        }
    }
}

fn slerp(a: Q, b: Q, t: f32) -> Q {
    let mut d = a.dot(b);
    let b = if d < 0.0 {
        d = -d;
        -b
    } else {
        b
    };
    if d > 0.9995 {
        return a.nlerp(b, t);
    }
    let theta = d.clamp(-1.0, 1.0).acos();
    let s = theta.sin();
    let wa = ((1.0 - t) * theta).sin() / s;
    let wb = (t * theta).sin() / s;
    Q::new(
        a.x * wa + b.x * wb,
        a.y * wa + b.y * wb,
        a.z * wa + b.z * wb,
        a.w * wa + b.w * wb,
    )
    .normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_rotation_channels_slerp_and_hold_at_the_ends() {
        let c = Channel {
            node: 0,
            path: Path3::Rotation,
            interp: Interp::Linear,
            times: vec![0.0, 1.0],
            values: vec![
                Q::IDENTITY.to_array().to_vec(),
                Q::from_axis_angle(
                    V3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    1.0,
                )
                .to_array()
                .to_vec(),
            ],
        };
        let mid = Q::from_array(c.sample(0.5).try_into().unwrap());
        assert!((mid.angle() - 0.5).abs() < 1e-4);
        assert_eq!(c.sample(-1.0), c.values[0]);
        assert_eq!(c.sample(5.0), c.values[1]);
    }

    #[test]
    fn a_matrix_decomposes_into_its_parts() {
        // 90 degrees about Z, scaled 2, moved (1,2,3); column-major.
        let m = [
            0.0, 2.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 1.0, 2.0, 3.0, 1.0,
        ];
        let (r, p, s) = decompose(m);
        assert!((s.x - 2.0).abs() < 1e-5 && (s.z - 2.0).abs() < 1e-5);
        assert_eq!(
            p,
            V3 {
                x: 1.0,
                y: 2.0,
                z: 3.0
            }
        );
        let x = r.rotate(V3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        });
        assert!((x.y - 1.0).abs() < 1e-5);
    }
}

/// A URI's percent escapes decoded (`%2B` to `+`).
fn percent_decode(uri: &str) -> Result<String, String> {
    let b = uri.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = uri.get(i + 1..i + 3).ok_or_else(|| format!("buffer URI {uri}: a % with no two hex digits"))?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| format!("buffer URI {uri}: bad escape %{hex}"))?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("buffer URI {uri} is not UTF-8 once decoded"))
}

#[cfg(test)]
mod uri_tests {
    #[test]
    fn escapes_decode_and_bad_ones_are_refused() {
        assert_eq!(super::percent_decode("M_AO_X%2B135_Y%2B90.bin").unwrap(), "M_AO_X+135_Y+90.bin");
        assert_eq!(super::percent_decode("plain.bin").unwrap(), "plain.bin");
        assert!(super::percent_decode("a%2").is_err() && super::percent_decode("a%zz").is_err());
    }
}
