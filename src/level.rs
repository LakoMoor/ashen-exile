//! Shape of an area: a long, winding clifftop path made of capsules of varying
//! width, widening into clearings and ending in the boss's arena. The camp is a
//! single round clearing. Everything that needs the shape (movement, projectiles,
//! terrain, maps, spawning) asks this module, and the shape depends only on
//! (area, seed), so every party member builds the same one.
use crate::mesh::hash;
use crate::sim::TOWN;
use macroquad::prelude::*;

/// All areas fit in a square of this size, with margin for scenery.
pub const WORLD: f32 = 200.0;
pub const TOWN_CENTRE: Vec2 = Vec2::new(18.0, 18.0);
pub const TOWN_RADIUS: f32 = 17.0;

#[derive(Clone)]
pub struct Level {
    /// Centre line and half-width at each point.
    pub points: Vec<Vec2>,
    pub widths: Vec<f32>,
    pub town: bool,
    pub area: u32,
}

impl Level {
    pub fn new(area: u32, seed: u32) -> Level {
        if area == TOWN {
            // The camp clearing, with a road leading out east toward the first area.
            let c = TOWN_CENTRE;
            return Level {
                points: vec![c, c + vec2(16.0, -1.6), c + vec2(26.0, -2.6), c + vec2(31.0, -3.0)],
                widths: vec![TOWN_RADIUS, 3.6, 3.0, 2.4],
                town: true,
                area,
            };
        }
        let r = |k: u32| hash(seed.wrapping_mul(31).wrapping_add(k * 7919 + area));
        // A narrow way in from the previous area, then a straight start.
        let mut points = vec![vec2(5.0, 12.0), vec2(10.0, 10.0), vec2(24.0, 10.0)];
        let mut widths = vec![2.4, 5.0, 5.5];
        let mut heading: f32 = 0.35;
        let segments = 10 + area % 3;
        for i in 0..segments {
            // Wander, but drift south-east so the path never folds back on itself.
            heading += (r(i * 3) - 0.5) * 1.4;
            heading = heading.clamp(-0.55, 1.35);
            let last = *points.last().unwrap();
            if last.y < 24.0 {
                heading = heading.max(0.3);
            }
            let len = 8.5 + r(i * 3 + 1) * 4.5;
            points.push(last + Vec2::from_angle(heading) * len);
            // Narrow passes and wide clearings alternate.
            let w = if i % 4 == 2 { 8.0 + r(i * 3 + 2) * 1.5 } else { 3.8 + r(i * 3 + 2) * 2.6 };
            widths.push(w);
        }
        // A wide arena at the end, then a neck (the gate) and the way out.
        let d = Vec2::from_angle(heading);
        let arena = *points.last().unwrap() + d * 9.0;
        points.extend([arena, arena + d * 11.5, arena + d * 17.0]);
        widths.extend([10.5, 2.6, 2.4]);
        Level { points, widths, town: false, area }
    }

    /// Where a player arrives in the area: just inside the way in.
    pub fn start(&self) -> Vec2 {
        if self.town {
            return vec2(16.0, 16.0);
        }
        self.at(5.0).0
    }

    /// Where a player arrives when walking back from the next area.
    pub fn back_start(&self) -> Vec2 {
        self.at(self.length() - 4.5).0
    }

    /// The far end of the way in; walking onto it leads to the previous area.
    pub fn entrance(&self) -> Option<Vec2> {
        if self.town { None } else { Some(self.points[0]) }
    }

    /// The far end of the way out; walking onto it leads to the next area.
    pub fn exit(&self) -> Vec2 {
        *self.points.last().unwrap()
    }

    /// Centre of the final clearing, where a boss waits.
    pub fn arena(&self) -> Vec2 {
        self.points[self.points.len() - 3]
    }

    /// The narrow neck between the arena and the way out.
    pub fn gate(&self) -> (Vec2, Vec2) {
        let n = self.points.len();
        let neck = self.points[n - 2];
        (neck, (self.points[n - 1] - self.points[n - 3]).normalize_or_zero())
    }

    /// Nearest centre-line point, the half-width there and the distance along the path.
    pub fn nearest(&self, p: Vec2) -> (Vec2, f32, f32) {
        let mut best = (self.points[0], self.widths[0], 0.0, f32::MAX);
        let mut along = 0.0;
        for i in 0..self.points.len() - 1 {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let ab = b - a;
            let len = ab.length().max(0.0001);
            let t = ((p - a).dot(ab) / (len * len)).clamp(0.0, 1.0);
            let q = a + ab * t;
            let w = self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t;
            let d = p.distance(q) - w;
            if d < best.3 {
                best = (q, w, along + len * t, d);
            }
            along += len;
        }
        (best.0, best.1, best.2)
    }

    /// Signed distance to the edge: negative inside.
    pub fn dist(&self, p: Vec2) -> f32 {
        let mut d = f32::MAX;
        for i in 0..self.points.len() - 1 {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(0.0001)).clamp(0.0, 1.0);
            let w = self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t;
            d = d.min(p.distance(a + ab * t) - w);
        }
        d
    }

    /// Keeps a body of radius `r` on the walkable ground.
    pub fn clamp(&self, p: Vec2, r: f32) -> Vec2 {
        if self.dist(p) <= -r {
            return p;
        }
        // Pull toward the nearest centre line until inside.
        let (q, w, _) = self.nearest(p);
        let inside = q + (p - q).clamp_length_max((w - r).max(0.0));
        if self.dist(inside) <= -r + 0.01 { inside } else { q }
    }

    pub fn length(&self) -> f32 {
        self.points.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// Point and half-width at a distance along the path, with the path direction.
    pub fn at(&self, s: f32) -> (Vec2, f32, Vec2) {
        let mut s = s.max(0.0);
        for i in 0..self.points.len() - 1 {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let len = a.distance(b);
            if s <= len || i == self.points.len() - 2 {
                let t = (s / len.max(0.0001)).min(1.0);
                return (a.lerp(b, t), self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t, (b - a).normalize_or_zero());
            }
            s -= len;
        }
        (self.exit(), *self.widths.last().unwrap(), Vec2::X)
    }

    /// Bounding box of the walkable ground.
    pub fn bounds(&self) -> Rect {
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for (p, w) in self.points.iter().zip(&self.widths) {
            lo = lo.min(*p - Vec2::splat(*w));
            hi = hi.max(*p + Vec2::splat(*w));
        }
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }

    /// Points along both edges, every `step` units, skipping folds inside the ground.
    pub fn edge(&self, step: f32, out: f32) -> Vec<Vec<Vec2>> {
        let mut runs: Vec<Vec<Vec2>> = vec![];
        // Walk the outline: for each sample on the centre line take both sides,
        // plus a cap around the start and the end.
        let total = self.length();
        let n = (total / step) as usize;
        for side in [-1.0f32, 1.0] {
            let mut run = vec![];
            for i in 0..=n {
                let (c, w, d) = self.at(i as f32 * step);
                let p = c + d.perp() * side * (w + out);
                if (self.dist(p) - out).abs() < step * 0.6 {
                    run.push(p);
                } else if run.len() > 1 {
                    runs.push(std::mem::take(&mut run));
                } else {
                    run.clear();
                }
            }
            if run.len() > 1 {
                runs.push(run);
            }
        }
        for (c, w) in [(self.points[0], self.widths[0]), (self.exit(), *self.widths.last().unwrap())] {
            let k = ((w + out) * std::f32::consts::TAU / step) as usize;
            let mut run = vec![];
            for i in 0..=k {
                let p = c + Vec2::from_angle(i as f32 / k as f32 * std::f32::consts::TAU) * (w + out);
                if (self.dist(p) - out).abs() < step * 0.6 {
                    run.push(p);
                } else if run.len() > 1 {
                    runs.push(std::mem::take(&mut run));
                } else {
                    run.clear();
                }
            }
            if run.len() > 1 {
                runs.push(run);
            }
        }
        runs
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Prop {
    /// Bare, twisted tree.
    Tree,
    /// Broken column of a ruined colonnade.
    Pillar,
    /// Leaning grave marker.
    Grave,
    /// Iron brazier with live coals: a light source.
    Brazier,
}

impl Prop {
    /// Radius that blocks movement, if any.
    pub fn solid(self) -> Option<f32> {
        match self {
            Prop::Tree => Some(0.35),
            Prop::Pillar => Some(0.55),
            Prop::Grave => None,
            Prop::Brazier => Some(0.35),
        }
    }
}

impl Level {
    /// Scenery standing on the ground near the edges, placed only from the shape.
    pub fn props(&self, seed: u32) -> Vec<(Vec2, Prop, f32)> {
        let mut out = vec![];
        if self.town {
            return out;
        }
        let total = self.length();
        let mut s = 6.0;
        let mut k = 0u32;
        while s < total - 4.0 {
            k += 1;
            let r = |n: u32| hash(seed.wrapping_add(k * 131 + n));
            let (c, w, d) = self.at(s);
            let side = if r(1) < 0.5 { -1.0 } else { 1.0 };
            let p = c + d.perp() * side * (w - 0.9 - r(2) * 1.2);
            if self.dist(p) < -0.6 && s > 8.0 && p.distance(self.arena()) > 7.5 && s < total - 20.0 {
                // Each area of an act leans toward its own scenery, out of ten.
                let [tree, pillar, grave] = match (self.area.max(1) - 1) % 8 {
                    1 => [2, 6, 8],  // Ashen Hollow: ruined colonnades
                    2 => [5, 6, 8],  // Saltmarsh: dead trees
                    4 => [1, 4, 9],  // Bone Garden: graves
                    5 => [8, 8, 9],  // Weeping Woods: trees
                    6 => [1, 7, 8],  // Drowned Steps: columns
                    7 => [4, 6, 8],  // Vashra's Maw
                    _ => [3, 6, 8],
                };
                let roll = (r(3) * 10.0) as u32;
                let kind = if roll < tree {
                    Prop::Tree
                } else if roll < pillar {
                    Prop::Pillar
                } else if roll < grave {
                    Prop::Grave
                } else {
                    Prop::Brazier
                };
                out.push((p, kind, 0.8 + r(4) * 0.5));
            }
            // The woods are dense; elsewhere the scenery is sparse.
            let gap = if (self.area.max(1) - 1) % 8 == 5 { 1.5 + r(5) * 1.8 } else { 2.6 + r(5) * 3.5 };
            s += gap;
        }
        // Braziers flank the entrance to the boss's arena.
        let (c, w, d) = self.at(total - 17.0 - 10.5);
        for side in [-1.0f32, 1.0] {
            let p = c + d.perp() * side * (w - 1.0);
            if self.dist(p) < -0.6 {
                out.push((p, Prop::Brazier, 1.2));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_are_long_bounded_and_deterministic() {
        for area in 1..30 {
            for seed in [1u32, 77, 4_000_000_000] {
                let l = Level::new(area, seed);
                assert!(l.length() > 100.0, "area {area} too short");
                let b = l.bounds();
                assert!(b.x > 0.0 && b.y > 0.0 && b.x + b.w < WORLD - 12.0 && b.y + b.h < WORLD - 12.0, "area {area} out of bounds {b:?}");
                assert!(l.dist(l.start()) < -1.0 && l.dist(l.arena()) < -5.0 && l.dist(l.back_start()) < -1.0);
                assert!(l.start().distance(l.entrance().unwrap()) > 3.0 && l.back_start().distance(l.exit()) > 3.0);
                assert_eq!(l.points, Level::new(area, seed).points);
                // Clamping always lands on the ground.
                for k in 0..50 {
                    let p = vec2(hash(k) * WORLD, hash(k + 999) * WORLD);
                    assert!(l.dist(l.clamp(p, 0.4)) <= -0.39);
                }
            }
        }
    }
}
