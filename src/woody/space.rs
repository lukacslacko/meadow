// Narrow-phase tests use settled world coordinates, including the relief and
// flattening of rotting logs. The broad phase is shared by every growing tip.
use super::{
    debris::Litter, debris_contacts::ground_height, unit, Axis, PatchSize, Point, WoodyPlant,
};

#[derive(Clone, Copy)]
struct Solid {
    owner: u32,
    ends: [Point; 2],
    radius: f32,
    tip: f32,
    depth: f32,
}

pub(super) struct WoodSpace {
    side: usize,
    half: f32,
    buckets: Vec<Vec<usize>>,
    solids: Vec<Solid>,
}

impl WoodSpace {
    pub const EMPTY: Self = Self {
        side: 0,
        half: 0.,
        buckets: Vec::new(),
        solids: Vec::new(),
    };

    fn coord(&self, v: f32) -> usize {
        (((v + self.half) * self.side as f32 / (2. * self.half)) as usize).min(self.side - 1)
    }

    fn insert(&mut self, solid: Solid) {
        let [a, b] = solid.ends;
        let r = solid.radius.max(solid.tip);
        let i = self.solids.len();
        for z in self.coord(a.z.min(b.z) - r)..=self.coord(a.z.max(b.z) + r) {
            for x in self.coord(a.x.min(b.x) - r)..=self.coord(a.x.max(b.x) + r) {
                self.buckets[z * self.side + x].push(i);
            }
        }
        self.solids.push(solid);
    }

    pub fn rebuild(&mut self, patch: PatchSize, trees: &[WoodyPlant], litter: &Litter) {
        self.half = patch.half_width();
        self.side = patch.grid().div_ceil(4);
        self.buckets.resize_with(self.side * self.side, Vec::new);
        for b in &mut self.buckets {
            b.clear();
        }
        self.solids.clear();
        for line in litter.solids() {
            self.insert(Solid {
                owner: 0,
                ends: line.ends,
                radius: line.radius,
                tip: line.radius * 0.68,
                depth: line.depth,
            });
        }
        for tree in trees {
            for axis in tree
                .twigs
                .iter()
                .filter(|a| a.attached() && (a.dead || a.parent.is_none() && a.radius() > 0.018))
            {
                let r = axis.radius();
                let sections = if axis.length * axis.arch.abs() > 0.045 {
                    3
                } else {
                    1
                };
                for j in 0..sections {
                    let t = j as f32 / sections as f32;
                    let u = (j + 1) as f32 / sections as f32;
                    let ends = [axis.at(t), axis.at(u)].map(|mut p| {
                        p.y += ground_height(p, self.half);
                        p
                    });
                    let base = axis.surface_radius(t, r);
                    self.insert(Solid {
                        owner: tree.id,
                        ends,
                        radius: base,
                        tip: axis.surface_radius(u, r),
                        depth: base,
                    });
                }
            }
        }
    }

    pub fn hits_stem(&self, owner: u32, a: &Axis) -> bool {
        let sections = if a.arch.abs() * a.length > 0.055 {
            3
        } else {
            1
        };
        (0..sections).any(|i| {
            let t = i as f32 / sections as f32;
            self.blocked(
                owner,
                a.at(t),
                a.at((i + 1) as f32 / sections as f32),
                a.surface_radius(t, a.radius()),
            )
        })
    }

    pub fn blocked(&self, owner: u32, a: Point, b: Point, radius: f32) -> bool {
        if self.solids.is_empty() {
            return false;
        }
        let mut world = None;
        for z in self.coord(a.z.min(b.z) - radius)..=self.coord(a.z.max(b.z) + radius) {
            for x in self.coord(a.x.min(b.x) - radius)..=self.coord(a.x.max(b.x) + radius) {
                for &i in &self.buckets[z * self.side + x] {
                    let s = self.solids[i];
                    if s.owner != 0 && s.owner == owner {
                        continue;
                    }
                    let [left, right] = s.ends;
                    let reach = s.radius.max(s.tip) + radius;
                    // Conservative vertical rejection before sampling the terrain
                    // at both ends. Within the patch relief is below 8 cm.
                    if a.y.min(b.y) > left.y.max(right.y) + s.depth + radius + 0.08
                        && a.x.abs().max(a.z.abs()).max(b.x.abs()).max(b.z.abs()) <= self.half
                        || a.x.min(b.x) > left.x.max(right.x) + reach
                        || a.x.max(b.x) < left.x.min(right.x) - reach
                        || a.z.min(b.z) > left.z.max(right.z) + reach
                        || a.z.max(b.z) < left.z.min(right.z) - reach
                    {
                        continue;
                    }
                    let (a, b) = *world.get_or_insert_with(|| {
                        let lift = |mut p: Point| {
                            p.y += ground_height(p, self.half);
                            p
                        };
                        (lift(a), lift(b))
                    });
                    if a.y.min(b.y) > left.y.max(right.y) + s.depth + radius
                        || a.y.max(b.y) < left.y.min(right.y) - s.depth - radius
                    {
                        continue;
                    }
                    if s.intersects(a, b, radius) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

impl Solid {
    fn intersects(self, a: Point, b: Point, r: f32) -> bool {
        let [c, d] = self.ends;
        // Transform the ellipsoidal cross-section into a circular one.
        let vertical = (self.radius + r) / (self.depth + r).max(0.0001);
        let dot = |u: Point, v: Point| u.x * v.x + u.y * v.y * vertical * vertical + u.z * v.z;
        let delta = |p: Point, q: Point| Point::new(p.x - q.x, p.y - q.y, p.z - q.z);
        let u = delta(b, a);
        let v = delta(d, c);
        let w = delta(a, c);
        // Minimize squared clearance to a linearly tapered capsule on [0,1]².
        // The minimum is on an edge or at a stationary point in the interior.
        let rr = self.radius + r;
        let taper = self.tip - self.radius;
        let aa = dot(u, u);
        let bb = dot(u, v);
        let cc = dot(v, v) - taper * taper;
        let dd = dot(u, w);
        let ee = dot(v, w) + rr * taper;
        let hit = |s: f32, t: f32| {
            let gap = delta(a.offset(u, s), c.offset(v, t));
            dot(gap, gap) <= (rr + taper * t).powi(2)
        };
        for s in [0., 1.] {
            let t = if cc > 1e-10 {
                unit((ee + bb * s) / cc)
            } else if hit(s, 1.) {
                return true;
            } else {
                0.
            };
            if hit(s, t) {
                return true;
            }
        }
        for t in [0., 1.] {
            if hit(unit((bb * t - dd) / aa.max(1e-10)), t) {
                return true;
            }
        }
        let det = aa * cc - bb * bb;
        if det <= 1e-14 {
            return false;
        }
        let s = (bb * ee - cc * dd) / det;
        let t = (aa * ee - bb * dd) / det;
        (0.0..=1.).contains(&s) && (0.0..=1.).contains(&t) && hit(s, t)
    }
}
