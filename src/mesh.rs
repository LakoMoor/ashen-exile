//! Procedural low-poly geometry. World axes: x and z are the game plane, y is up.
use macroquad::models::{Mesh, Vertex};
use macroquad::prelude::*;

/// Surface kind read by the shader (stored in `normal.w`).
pub const PLAIN: f32 = 0.0;
pub const GROUND: f32 = 1.0;
pub const ROCK: f32 = 2.0;
pub const WATER: f32 = 3.0;
pub const GLOW: f32 = 4.0;

/// Must stay below the draw call capacity set in `main.rs`.
const MAX_VERTS: usize = 18_000;

#[derive(Default)]
pub struct Builder {
    pub meshes: Vec<Mesh>,
    verts: Vec<Vertex>,
    indices: Vec<u16>,
    /// Rotation applied to the next blobs.
    pub tilt: Quat,
}

fn bytes(c: Color) -> [u8; 4] {
    [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, (c.a * 255.0) as u8]
}

impl Builder {
    fn push(&mut self, points: &[(Vec3, Vec3, Vec2)], tris: &[u16], color: Color, kind: f32) {
        if self.verts.len() + points.len() > MAX_VERTS {
            self.flush();
        }
        let base = self.verts.len() as u16;
        let c = bytes(color);
        for &(position, n, uv) in points {
            self.verts.push(Vertex { position, uv, color: c, normal: n.extend(kind) });
        }
        self.indices.extend(tris.iter().map(|i| base + i));
    }

    fn flush(&mut self) {
        if !self.indices.is_empty() {
            self.meshes.push(Mesh {
                vertices: std::mem::take(&mut self.verts),
                indices: std::mem::take(&mut self.indices),
                texture: None,
            });
        }
    }

    pub fn finish(mut self) -> Vec<Mesh> {
        self.flush();
        self.meshes
    }

    /// Flat shaded triangle; the normal is turned away from `inside`.
    /// Appends everything built in `other`, rotated by `q` about `pivot`.
    pub fn append_rotated(&mut self, other: Builder, q: Quat, pivot: Vec3) {
        for m in other.finish() {
            if self.verts.len() + m.vertices.len() > MAX_VERTS {
                self.flush();
            }
            let base = self.verts.len() as u16;
            for mut v in m.vertices {
                v.position = pivot + q * (v.position - pivot);
                let n = q * v.normal.truncate();
                v.normal = n.extend(v.normal.w);
                self.verts.push(v);
            }
            self.indices.extend(m.indices.iter().map(|i| base + i));
        }
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3, color: Color, kind: f32) {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if n.dot((a + b + c) / 3.0 - inside) < 0.0 {
            n = -n;
        }
        self.push(&[(a, n, Vec2::ZERO), (b, n, Vec2::ZERO), (c, n, Vec2::ZERO)], &[0, 1, 2], color, kind);
    }

    pub fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], n: Vec3, color: Color, kind: f32) {
        let v = [(p[0], n, uv[0]), (p[1], n, uv[1]), (p[2], n, uv[2]), (p[3], n, uv[3])];
        self.push(&v, &[0, 1, 2, 0, 2, 3], color, kind);
    }

    /// Tapered prism between two points: limbs, weapons, bones, columns.
    pub fn limb(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, color: Color, kind: f32) {
        let axis = (b - a).normalize_or_zero();
        let helper = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = axis.cross(helper).normalize_or_zero();
        let v = axis.cross(u);
        let ring = |i: usize| {
            let t = i as f32 / sides as f32 * std::f32::consts::TAU;
            u * t.cos() + v * t.sin()
        };
        for i in 0..sides {
            let (d0, d1) = (ring(i), ring(i + 1));
            let n = ((d0 + d1) * 0.5).normalize_or_zero();
            let p = [a + d0 * ra, a + d1 * ra, b + d1 * rb, b + d0 * rb];
            self.quad(p, [Vec2::ZERO; 4], n, color, kind);
            self.tri(a, a + d0 * ra, a + d1 * ra, b, color, kind);
            self.tri(b, b + d0 * rb, b + d1 * rb, a, color, kind);
        }
    }

    /// Faceted blob (a jittered icosahedron). `jitter` 0 gives a clean ball.
    pub fn blob(&mut self, c: Vec3, radius: Vec3, jitter: f32, seed: u32, color: Color, kind: f32) {
        const T: f32 = 1.618_034;
        const P: [[f32; 3]; 12] = [
            [-1.0, T, 0.0], [1.0, T, 0.0], [-1.0, -T, 0.0], [1.0, -T, 0.0],
            [0.0, -1.0, T], [0.0, 1.0, T], [0.0, -1.0, -T], [0.0, 1.0, -T],
            [T, 0.0, -1.0], [T, 0.0, 1.0], [-T, 0.0, -1.0], [-T, 0.0, 1.0],
        ];
        const F: [[usize; 3]; 20] = [
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        let turn = Quat::from_rotation_y(hash(seed) * 6.28);
        let pts: Vec<Vec3> = (0..12)
            .map(|i| {
                let d = turn * Vec3::from(P[i]).normalize();
                c + self.tilt * (d * radius) * (1.0 + (hash(seed.wrapping_add(i as u32 * 31 + 7)) - 0.5) * 2.0 * jitter)
            })
            .collect();
        // Large boulders get one subdivision with dents, so they read as broken stone.
        let detailed = kind == ROCK && radius.max_element() > 0.75;
        for (n, f) in F.into_iter().enumerate() {
            let [a, b, d] = f.map(|i| pts[i]);
            if !detailed {
                self.tri(a, b, d, c, color, kind);
                continue;
            }
            // The offset depends only on the edge, so neighbouring faces stay joined.
            let mid = |i: usize, j: usize| {
                let m = (pts[f[i]] + pts[f[j]]) * 0.5;
                let key = (f[i].min(f[j]) * 12 + f[i].max(f[j])) as u32;
                c + (m - c) * (1.02 + hash(seed.wrapping_add(key * 53)) * 0.34)
            };
            let (ab, bd, da) = (mid(0, 1), mid(1, 2), mid(2, 0));
            let tone = 0.9 + hash(seed.wrapping_add(n as u32 * 17)) * 0.2;
            let col = Color::new(color.r * tone, color.g * tone, color.b * tone, color.a);
            for t in [[a, ab, da], [ab, b, bd], [da, bd, d], [ab, bd, da]] {
                self.tri(t[0], t[1], t[2], c, col, kind);
            }
        }
    }

    /// Flat ring or disc (inner = 0) lying on the ground.
    pub fn ring(&mut self, c: Vec3, inner: f32, outer: f32, color: Color) {
        const N: usize = 40;
        for i in 0..N {
            let d = |k: usize| {
                let t = k as f32 / N as f32 * std::f32::consts::TAU;
                vec3(t.cos(), 0.0, t.sin())
            };
            let p = [c + d(i) * inner, c + d(i) * outer, c + d(i + 1) * outer, c + d(i + 1) * inner];
            self.quad(p, [Vec2::ZERO; 4], Vec3::Y, color, PLAIN);
        }
    }

    /// Soft round sprite facing the camera; `right` and `up` are the camera axes.
    pub fn sprite(&mut self, c: Vec3, size: f32, right: Vec3, up: Vec3, color: Color) {
        let (r, u) = (right * size, up * size);
        self.quad(
            [c - r - u, c + r - u, c + r + u, c - r + u],
            [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)],
            Vec3::Y,
            color,
            PLAIN,
        );
    }
}

/// Repeatable pseudo-random value in 0..1.
pub fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x27d4_eb2d) ^ 0x1656_67b1;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}
