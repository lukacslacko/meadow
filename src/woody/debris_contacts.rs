use super::{unit, PatchSize, Point};

const TIP_RADIUS: f32 = 0.68;
const CONTACT_GAP: f32 = 0.001;
const CELLS_PER_BUCKET: usize = 4;

#[derive(Clone, Copy)]
pub(super) struct WoodLine {
    pub ends: [Point; 2],
    pub radius: f32,
    pub depth: f32,
}

impl WoodLine {
    fn at(self, t: f32) -> Point {
        let [a, b] = self.ends;
        Point::new(lerp(a.x, b.x, t), lerp(a.y, b.y, t), lerp(a.z, b.z, t))
    }

    fn projection(self, p: Point) -> f32 {
        let [a, b] = self.ends;
        let dx = b.x - a.x;
        let dz = b.z - a.z;
        let length_squared = dx * dx + dz * dz;
        if length_squared <= 0.000_000_1 {
            return 0.0;
        }
        ((p.x - a.x) * dx + (p.z - a.z) * dz) / length_squared
    }

    fn projected(self, p: Point) -> f32 {
        unit(self.projection(p))
    }

    fn radius_at(self, t: f32) -> f32 {
        self.radius * lerp(1.0, TIP_RADIUS, t)
    }

    fn depth_at(self, t: f32) -> f32 {
        self.depth * lerp(1.0, TIP_RADIUS, t)
    }
}

pub(super) struct WoodContacts {
    buckets: Vec<Vec<usize>>,
    disturbed: Vec<bool>,
    placed: Vec<WoodLine>,
    seen: Vec<usize>,
    constraints: Vec<Support>,
    hull: Vec<Support>,
    stamp: usize,
    side: usize,
    half: f32,
}

#[derive(Clone, Copy)]
struct Support {
    t: f32,
    height: f32,
}

impl WoodContacts {
    pub const EMPTY: Self = Self {
        buckets: Vec::new(),
        disturbed: Vec::new(),
        placed: Vec::new(),
        seen: Vec::new(),
        constraints: Vec::new(),
        hull: Vec::new(),
        stamp: 0,
        side: 0,
        half: 0.0,
    };

    pub fn begin(&mut self, patch: PatchSize) {
        self.side = patch.grid().div_ceil(CELLS_PER_BUCKET);
        self.half = patch.half_width();
        self.buckets.resize_with(self.side * self.side, Vec::new);
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        self.disturbed.resize(self.side * self.side, false);
        self.disturbed.fill(false);
        self.placed.clear();
        self.seen.clear();
    }

    pub fn disturb(&mut self, line: WoodLine) {
        for index in bucket_cells(line, self.side, self.half) {
            self.disturbed[index] = true;
        }
    }

    pub fn is_disturbed(&self, line: WoodLine) -> bool {
        bucket_cells(line, self.side, self.half).any(|index| self.disturbed[index])
    }

    #[cfg(test)]
    pub fn place(&mut self, line: WoodLine) -> [Point; 2] {
        let ends = self.rest(line);
        self.register(WoodLine { ends, ..line });
        ends
    }

    pub fn rest(&mut self, line: WoodLine) -> [Point; 2] {
        let [a, b] = line.ends;
        let length = (b.x - a.x).hypot(b.z - a.z);
        let samples = ((length / 0.12).ceil() as usize).max(2);
        self.constraints.clear();
        for i in 0..=samples {
            let t = i as f32 / samples as f32;
            let p = line.at(t);
            self.constraints.push(Support {
                t,
                height: ground_height(p, self.half) + line.depth_at(t) + CONTACT_GAP,
            });
        }

        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(usize::MAX);
        }
        let stamp = self.stamp;
        for cell in bucket_cells(line, self.side, self.half) {
            for &index in &self.buckets[cell] {
                if self.seen[index] == stamp {
                    continue;
                }
                self.seen[index] = stamp;
                support_from_wood(
                    &mut self.constraints,
                    line,
                    self.placed[index],
                    length,
                    samples,
                );
            }
        }

        let [left, right] = rest_heights(&mut self.constraints, &mut self.hull);
        [Point::new(a.x, left, a.z), Point::new(b.x, right, b.z)]
    }

    pub fn register(&mut self, line: WoodLine) {
        let placed = self.placed.len();
        self.placed.push(line);
        self.seen.push(usize::MAX);
        for index in bucket_cells(line, self.side, self.half) {
            self.buckets[index].push(placed);
        }
    }
}

fn bucket_cells(line: WoodLine, side: usize, half: f32) -> impl Iterator<Item = usize> {
    let [mut a, mut b] = line.ends;
    if a.z > b.z {
        std::mem::swap(&mut a, &mut b);
    }
    let margin = line.radius + CONTACT_GAP;
    let width = 2.0 * half / side as f32;
    let cell = move |m| (((m + half) / width) as usize).min(side - 1);
    let dz = b.z - a.z;
    (cell(a.z - margin)..=cell(b.z + margin)).flat_map(move |row| {
        // Clip to the current row before expanding horizontally by the radius.
        let (x0, x1) = if dz > 0.0 {
            let lo = row as f32 * width - half;
            let t0 = unit((lo - margin - a.z) / dz);
            let t1 = unit((lo + width + margin - a.z) / dz);
            (lerp(a.x, b.x, t0), lerp(a.x, b.x, t1))
        } else {
            (a.x, b.x)
        };
        (cell(x0.min(x1) - margin)..=cell(x0.max(x1) + margin)).map(move |col| row * side + col)
    })
}

fn support_from_wood(
    constraints: &mut Vec<Support>,
    line: WoodLine,
    lower: WoodLine,
    length: f32,
    samples: usize,
) {
    let [a, b] = line.ends;
    let [c, d] = lower.ends;
    let maximum_radius = line.radius + lower.radius + CONTACT_GAP;
    let dx = interval_gap(a.x, b.x, c.x, d.x);
    let dz = interval_gap(a.z, b.z, c.z, d.z);
    if dx * dx + dz * dz >= maximum_radius * maximum_radius {
        return;
    }

    // Scan the actual cut faces of two nearly aligned logs. Capsule end
    // caps would stack consecutive trunk sections even when they only abut.
    let (ux, uz) = (b.x - a.x, b.z - a.z);
    let (vx, vz) = (d.x - c.x, d.z - c.z);
    let other_length = vx.hypot(vz);
    if length > 0.001 && other_length > 0.001 {
        let cross = (ux * vz - uz * vx).abs() / (length * other_length);
        if cross < 0.25 {
            let t0 = line.projection(c);
            let t1 = line.projection(d);
            let near = |p: Point, q: Point| (p.x - q.x).abs() + (p.z - q.z).abs() < 0.002;
            if (near(a, c) || near(a, d)) && t0.max(t1) < 0.002
                || (near(b, c) || near(b, d)) && t0.min(t1) > 0.998
            {
                return;
            }
            let reach = lower.radius * cross / length;
            if t0.min(t1) >= 1. + reach - 0.0001 || t0.max(t1) <= 0.0001 - reach {
                return;
            }
        }
    }
    let mut add_contact = |t| {
        let p = line.at(t);
        let u = lower.projected(p);
        let q = lower.at(u);
        let radius = line.radius_at(t) + lower.radius_at(u) + CONTACT_GAP;
        let dx = p.x - q.x;
        let dz = p.z - q.z;
        let contact = 1.0 - (dx * dx + dz * dz) / (radius * radius);
        if contact > 0.0 {
            let thickness = line.depth_at(t) + lower.depth_at(u) + CONTACT_GAP;
            constraints.push(Support {
                t,
                height: q.y + thickness * contact.sqrt(),
            });
        }
    };

    // Crossings and projected ends catch thin supports between the regular samples.
    let ab = (b.x - a.x, b.z - a.z);
    let cd = (d.x - c.x, d.z - c.z);
    let det = ab.0 * cd.1 - ab.1 * cd.0;
    if det.abs() > 0.000_000_1 {
        let t = ((c.x - a.x) * cd.1 - (c.z - a.z) * cd.0) / det;
        if (0.0..=1.0).contains(&t) {
            add_contact(t);
        }
    }
    let c = line.projection(c);
    let d = line.projection(d);
    add_contact(unit(c));
    add_contact(unit(d));
    let reach = maximum_radius / length.max(0.001);
    let first = (unit(c.min(d) - reach) * samples as f32).ceil() as usize;
    let last = (unit(c.max(d) + reach) * samples as f32).floor() as usize;
    for i in first..=last {
        add_contact(i as f32 / samples as f32);
    }
}

fn interval_gap(a: f32, b: f32, c: f32, d: f32) -> f32 {
    (a.min(b) - c.max(d)).max(c.min(d) - a.max(b)).max(0.0)
}

fn rest_heights(constraints: &mut [Support], hull: &mut Vec<Support>) -> [f32; 2] {
    constraints.sort_unstable_by(|a, b| {
        a.t.total_cmp(&b.t)
            .then_with(|| b.height.total_cmp(&a.height))
    });
    hull.clear();
    for &contact in constraints.iter() {
        if hull.last().is_some_and(|s| s.t == contact.t) {
            continue;
        }
        while hull.len() >= 2 {
            let [a, b] = [hull[hull.len() - 2], hull[hull.len() - 1]];
            if (b.height - a.height) * (contact.t - b.t) > (contact.height - b.height) * (b.t - a.t)
            {
                break;
            }
            hull.pop();
        }
        hull.push(contact);
    }

    // A tapered piece balances slightly closer to the butt than to the tip.
    // The upper hull at that point gives the lowest resting line above its supports.
    let balance = hull.partition_point(|s| s.t < 0.44);
    let [a, b] = [hull[balance - 1], hull[balance]];
    let slope = (b.height - a.height) / (b.t - a.t);
    [a.height - slope * a.t, b.height + slope * (1.0 - b.t)]
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// Match the procedural surface in dist/scene.js, where the relief keeps its
// vertical scale as the patch grows wider.
pub(super) fn ground_height(p: Point, half: f32) -> f32 {
    let scale = half / 1.2;
    let x = p.x / scale;
    let z = p.z / scale;
    0.015 * (x * 7.0 + z * 6.2).sin()
        + 0.014 * (x * 9.3 - z * 7.2).cos()
        + 0.014 * (z * 14.0 - x * 3.0).sin()
        - 0.031 * (x.abs().max(z.abs()) / 1.2).powi(9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(a: (f32, f32), b: (f32, f32), radius: f32) -> WoodLine {
        WoodLine {
            ends: [Point::new(a.0, 0.0, a.1), Point::new(b.0, 0.0, b.1)],
            radius,
            depth: radius,
        }
    }

    #[test]
    fn a_crossing_log_rests_above_the_earlier_log_and_resettles() {
        let lower = log((-1.5, 0.0), (1.5, 0.0), 0.17);
        let upper = log((0.0, -1.5), (0.0, 1.5), 0.13);
        let mut contacts = WoodContacts::EMPTY;
        let settle = |contacts: &mut WoodContacts, radius| {
            contacts.begin(PatchSize::Large);
            let below = WoodLine {
                ends: contacts.place(WoodLine {
                    radius,
                    depth: radius,
                    ..lower
                }),
                radius,
                depth: radius,
            };
            let above = WoodLine {
                ends: contacts.place(upper),
                ..upper
            };
            (below, above)
        };
        let (below, above) = settle(&mut contacts, lower.radius);
        assert!(above.at(0.5).y - below.at(0.5).y >= above.radius_at(0.5) + below.radius_at(0.5));
        let (_, decayed) = settle(&mut contacts, lower.radius * 0.45);
        assert!(decayed.at(0.5).y < above.at(0.5).y - 0.07);
        contacts.begin(PatchSize::Large);
        let bare = WoodLine {
            ends: contacts.place(upper),
            ..upper
        };
        assert!(bare.at(0.5).y < decayed.at(0.5).y - 0.05);
        for t in [0.0, 0.2, 0.5, 0.8, 1.0] {
            let p = bare.at(t);
            assert!(p.y + 0.001 >= ground_height(p, 3.0) + bare.radius_at(t));
        }
    }

    #[test]
    fn nearly_parallel_wood_can_stack_with_a_free_end() {
        let mut contacts = WoodContacts::EMPTY;
        contacts.begin(PatchSize::Large);
        let lower = log((-1.6, 0.0), (0.2, 0.0), 0.14);
        let upper = log((-0.9, 0.04), (1.3, 0.035), 0.11);
        let below = WoodLine {
            ends: contacts.place(lower),
            ..lower
        };
        let above = WoodLine {
            ends: contacts.place(upper),
            ..upper
        };
        assert!(above.ends[0].y > above.ends[1].y + 0.08);
        for t in [0.07, 0.2, 0.4] {
            let p = above.at(t);
            let u = below.projected(p);
            let q = below.at(u);
            let distance = (p.x - q.x).hypot(p.z - q.z).hypot(p.y - q.y);
            assert!(distance + 0.002 >= above.radius_at(t) + below.radius_at(u));
        }
    }

    #[test]
    fn a_diagonal_log_marks_its_path_and_supports_crossing_wood() {
        let diagonal = log((-4.8, -4.8), (4.8, 4.8), 0.16);
        let crossing = log((-1.4, 4.6), (4.6, -1.4), 0.13);
        let distant = log((-3.8, 3.4), (-3.2, 4.4), 0.13);
        let mut contacts = WoodContacts::EMPTY;
        contacts.begin(PatchSize::Woodland);
        contacts.disturb(diagonal);
        assert!(contacts.is_disturbed(crossing));
        assert!(!contacts.is_disturbed(distant));
        let below = WoodLine {
            ends: contacts.place(diagonal),
            ..diagonal
        };
        let above = WoodLine {
            ends: contacts.place(crossing),
            ..crossing
        };
        assert!(
            above.at(0.5).y - below.at(2.0 / 3.0).y
                >= above.radius_at(0.5) + below.radius_at(2.0 / 3.0) - 0.001
        );
    }
}
