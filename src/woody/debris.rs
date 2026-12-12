use super::debris_contacts::{ground_height, WoodContacts, WoodLine};
use super::wood_decay::WoodDecay;
use super::{unit, Axis, Climate, Kind, PatchSize, Point, Rng, Soil};
use crate::ecosystem::REGION_ROWS;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

#[derive(Clone, Copy)]
struct Debris {
    owner: u32,
    species: Kind,
    id: u32,
    start: [Point; 2],
    ground: [Point; 2],
    tile: usize,
    size: f32,
    mass: f32,
    remaining: f32,
    age: u16,
    angle: f32,
}

struct LooseDebris {
    piece: Debris,
    fruit: bool,
}

// A fracture releases a connected subtree. All its axes rotate in the same
// fall plane, and each child lands at its attachment on the fallen parent.
#[derive(Clone, Copy)]
pub(super) struct FallenAxis {
    ends: [Point; 2],
    yaw: f32,
    pitch: f32,
}

impl FallenAxis {
    fn land(axis: &Axis, parent: Option<Self>) -> Self {
        let (start, yaw, pitch) = if let Some(p) = parent {
            (lerp(p.ends[0], p.ends[1], axis.attach), p.yaw, p.pitch)
        } else {
            let d = axis.direction;
            (
                axis.start.offset(
                    Point::new(axis.yaw.cos(), 0., axis.yaw.sin()),
                    axis.start.y.max(0.) * 0.18,
                ),
                axis.yaw,
                d.y.atan2(d.x.hypot(d.z)),
            )
        };
        let (hz, hx) = yaw.sin_cos();
        let (sin, cos) = pitch.sin_cos();
        let d = axis.direction;
        let along = d.x * hx + d.z * hz;
        let rotated = along * cos + d.y * sin;
        let mut dx = d.x + (rotated - along) * hx;
        let mut dz = d.z + (rotated - along) * hz;
        let projected = dx.hypot(dz);
        if projected > 0.0001 {
            dx /= projected;
            dz /= projected;
        } else {
            dx = hx;
            dz = hz;
        }
        let base = Point::new(start.x, 0., start.z);
        let end = base.offset(Point::new(dx, 0., dz), axis.length);
        Self {
            ends: [base, end],
            yaw,
            pitch,
        }
    }
}

#[derive(Clone, Copy)]
struct Timber {
    piece: Debris,
    decay: WoodDecay,
    contact: f32,
    can_split: bool,
    fall_pitch: f32,
}

impl Timber {
    fn load_bearing(&self) -> bool {
        self.piece.size * self.piece.remaining.sqrt() >= 0.045 && self.decay.strength > 0.24
    }
    fn contact_line(&self) -> WoodLine {
        let (radius, depth) = self.decay.dimensions(self.piece.size, self.piece.remaining);
        WoodLine {
            ends: self.piece.ground,
            radius,
            depth,
        }
    }
}

pub(super) struct Litter {
    loose: Vec<LooseDebris>,
    ground_litter: Vec<Vec<LooseDebris>>,
    wood: Vec<Timber>,
    next_id: u32,
    contacts: WoodContacts,
    resettle_after: u8,
    new_wood_from: Option<usize>,
    removed_supports: Vec<WoodLine>,
}

impl Litter {
    pub const EMPTY: Self = Self {
        loose: Vec::new(),
        ground_litter: Vec::new(),
        wood: Vec::new(),
        next_id: 0,
        contacts: WoodContacts::EMPTY,
        resettle_after: 0,
        new_wood_from: None,
        removed_supports: Vec::new(),
    };

    pub fn solids(&self) -> impl Iterator<Item = WoodLine> + '_ {
        self.wood.iter().map(Timber::contact_line)
    }

    pub fn receive(&mut self, other: &mut Self) {
        for mut item in other.loose.drain(..) {
            item.piece.id = self.next_id();
            self.loose.push(item);
        }
        if !other.wood.is_empty() {
            self.new_wood_from.get_or_insert(self.wood.len());
        }
        for mut item in other.wood.drain(..) {
            item.piece.id = self.next_id();
            self.wood.push(item);
        }
        other.new_wood_from = None;
    }

    pub fn leaf(
        &mut self,
        (owner, species): (u32, Kind),
        point: Point,
        size: f32,
        patch: PatchSize,
        wind: f32,
        rng: &mut Rng,
    ) {
        let (dx, dz) = rng.disk(0.11 + point.y * 0.26);
        let drift = point.y * wind * 0.31;
        let ground = on_ground(
            Point::new(point.x + drift + dx, 0.0, point.z + dz - drift * 0.45),
            patch,
        );
        let id = self.next_id();
        self.loose.push(LooseDebris {
            fruit: false,
            piece: Debris {
                owner,
                species,
                id,
                start: [point; 2],
                ground: [ground; 2],
                tile: patch.cell(ground.x, ground.z),
                size: size * species.leaf_size(),
                mass: size
                    * match species {
                        Kind::Rose => 0.019,
                        Kind::Plum => 0.006,
                        Kind::Yew => 0.0012,
                    },
                remaining: 1.0,
                age: 0,
                angle: rng.next() * super::TAU,
            },
        });
    }

    pub fn fruit(
        &mut self,
        owner: u32,
        point: Point,
        fill: f32,
        patch: PatchSize,
        rng: &mut Rng,
    ) -> Point {
        let (dx, dz) = rng.disk(0.28);
        let ground = on_ground(Point::new(point.x + dx, 0.0, point.z + dz), patch);
        let id = self.next_id();
        self.loose.push(LooseDebris {
            fruit: true,
            piece: Debris {
                owner,
                species: Kind::Plum,
                id,
                start: [point; 2],
                ground: [ground; 2],
                tile: patch.cell(ground.x, ground.z),
                size: 0.031 * (0.3 + 0.7 * unit(fill * 3.5)),
                mass: 0.064 * fill,
                remaining: 1.0,
                age: 0,
                angle: fill,
            },
        });
        ground
    }

    #[cfg(test)]
    pub fn branch(&mut self, owner: u32, species: Kind, axis: &Axis, patch: PatchSize) {
        self.drop_axis(owner, species, axis, None, patch);
    }

    pub fn drop_axis(
        &mut self,
        owner: u32,
        species: Kind,
        axis: &Axis,
        parent: Option<FallenAxis>,
        patch: PatchSize,
    ) -> FallenAxis {
        let fall_pose = FallenAxis::land(axis, parent);
        self.new_wood_from.get_or_insert(self.wood.len());
        let size = axis.radius();
        let length = axis.length;
        let fall = (axis.start.y + axis.tip.y) * 0.5;
        let slender = length / size.max(0.001);
        let brittle = if axis.dead {
            unit(0.36 + axis.weathering / 380.0)
        } else {
            0.0
        };
        let impact = slender * (0.24 + fall.max(0.0) + brittle * 0.8);
        let variety = variation(self.next_id ^ owner.wrapping_mul(31337));
        let count = if size < 0.048 && length > 0.39 && impact > 15.0 + 8.0 * variety {
            if length > 0.79 && impact > 34.0 {
                3
            } else {
                2
            }
        } else {
            1
        };
        let mass = wood_mass(length, size);
        let mut from = 0.0;

        for index in 0..count {
            let id = self.next_id();
            let to = if index + 1 == count {
                1.0
            } else {
                (index as f32 + 1.0 + (variation(id ^ 97) - 0.5) * 0.34) / count as f32
            };
            let mut ends = [
                lerp(fall_pose.ends[0], fall_pose.ends[1], from),
                lerp(fall_pose.ends[0], fall_pose.ends[1], to),
            ];
            if count > 1 {
                ends = drift(
                    ends,
                    (variation(id ^ 277) - 0.5) * 0.94,
                    (variation(id) - 0.5) * 0.19,
                );
            }
            // Material that falls outside this simulated ground leaves the patch.
            let Some((lo, hi)) = clip_to_ground(ends, patch) else {
                from = to;
                continue;
            };
            let start_t = from + (to - from) * lo;
            let end_t = from + (to - from) * hi;
            let ends = [lerp(ends[0], ends[1], lo), lerp(ends[0], ends[1], hi)];
            let fragment_size = size * (1.0 - 0.32 * start_t);
            self.wood.push(Timber {
                piece: Debris {
                    owner,
                    species,
                    id,
                    start: [axis.at(start_t), axis.at(end_t)],
                    ground: ends,
                    tile: tile_at(ends, patch),
                    size: fragment_size,
                    mass: mass * mass_fraction(start_t, end_t),
                    remaining: 1.0,
                    age: 0,
                    angle: fall_pose.yaw,
                },
                fall_pitch: fall_pose.pitch,
                decay: WoodDecay::new(brittle),
                contact: 0.55,
                can_split: length * (end_t - start_t) > 0.46 && fragment_size > 0.018,
            });
            from = to;
        }
        fall_pose
    }

    fn next_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = (id + 1) % 0x0100_0000;
        id
    }

    pub fn advance(
        &mut self,
        patch: PatchSize,
        soil: &mut [Soil],
        climate: &Climate,
        parallel: bool,
    ) {
        self.resettle_after = self.resettle_after.saturating_sub(1);
        let temperature = climate.temperature;
        let span = patch.grid() * REGION_ROWS;
        self.ground_litter
            .resize_with(soil.len().div_ceil(span), Vec::new);
        for item in self.loose.drain(..) {
            self.ground_litter[item.piece.tile / span].push(item);
        }
        let update = |(i, (pieces, soil)): (usize, (&mut Vec<LooseDebris>, &mut [Soil]))| {
            let first = i * span;
            pieces.retain_mut(|loose| {
                let piece = &mut loose.piece;
                piece.age = piece.age.saturating_add(1);
                let tile = &mut soil[piece.tile - first];
                let rate = if loose.fruit {
                    0.045
                } else if piece.species == Kind::Yew {
                    0.010
                } else {
                    0.019
                };
                piece.lose_mass(tile, decay_activity(tile, temperature) * rate)
            });
        };
        // Avoid dispatching an almost empty leaf layer to the entire pool.
        let distribute = parallel && self.ground_litter.iter().map(Vec::len).sum::<usize>() >= 4800;
        #[cfg(not(target_arch = "wasm32"))]
        if distribute {
            self.ground_litter
                .par_iter_mut()
                .zip(soil.par_chunks_mut(span))
                .enumerate()
                .for_each(update);
        }
        if !distribute {
            self.ground_litter
                .iter_mut()
                .zip(soil.chunks_mut(span))
                .enumerate()
                .for_each(update);
        }
        self.wood.retain_mut(|wood| {
            let p = &mut wood.piece;
            p.age = p.age.saturating_add(1);
            let tile = &mut soil[p.tile];
            let loss = wood.decay.advance(tile, climate, p.size, wood.contact);
            let present = p.lose_mass(tile, loss);
            tile.obstruction = unit(
                tile.obstruction + 8.0 * p.size * p.remaining * (0.3 + 0.7 * wood.decay.strength),
            );
            if !present {
                self.removed_supports.push(WoodLine {
                    ends: p.ground,
                    radius: p.size * 1.2,
                    depth: 0.0,
                });
            }
            present
        });

        if self.resettle_after == 0 {
            self.fracture_rotted(patch);
        }
    }

    fn fracture_rotted(&mut self, patch: PatchSize) {
        for i in (0..self.wood.len()).rev() {
            let wood = self.wood[i];
            let threshold = 0.20 + 0.16 * variation(wood.piece.id ^ 197);
            if !wood.can_split || wood.decay.strength >= threshold {
                continue;
            }
            let seam = 0.35 + 0.30 * variation(wood.piece.id ^ 137);
            let ends = wood.piece.ground;
            let break_at = lerp(ends[0], ends[1], seam);
            let mut first = wood;
            let mut second = wood;
            first.can_split = false;
            second.can_split = false;
            second.piece.id = self.next_id();
            let open_crack = |ends, turn, shift| {
                let moved = drift(ends, turn, shift);
                if moved.iter().all(|&p| inside_ground(p, patch)) {
                    moved
                } else {
                    ends
                }
            };
            first.piece.ground =
                open_crack([ends[0], lerp(ends[0], break_at, 0.97)], -0.055, -0.029);
            second.piece.ground =
                open_crack([lerp(break_at, ends[1], 0.035), ends[1]], 0.12, 0.051);
            second.piece.size *= 1.0 - 0.32 * seam;
            first.piece.mass *= mass_fraction(0.0, seam);
            second.piece.mass *= mass_fraction(seam, 1.0);
            first.piece.tile = tile_at(first.piece.ground, patch);
            second.piece.tile = tile_at(second.piece.ground, patch);
            // Each daughter keeps some of its substrate and attached colonies.
            first.decay.bark *= 0.83;
            second.decay.bark *= 0.72;
            second.decay.moss *= 0.71;
            second.decay.brackets *= 0.76;
            self.wood[i] = first;
            self.wood.insert(i + 1, second);
        }
    }

    pub fn settle(&mut self, patch: PatchSize) {
        let new_start = self.new_wood_from.take().unwrap_or(self.wood.len());
        if self.wood.is_empty() {
            self.resettle_after = 0;
            self.removed_supports.clear();
            return;
        }

        // A heavy landing displaces light brush. On a rebuild, place sound
        // timber in fall order first, then let loose sticks settle around it.
        let new_load = self.wood[new_start..].iter().any(Timber::load_bearing);
        let periodic = self.resettle_after == 0 || new_load;
        let rebuild = periodic || !self.removed_supports.is_empty();
        if rebuild {
            self.contacts.begin(patch);
            if !periodic {
                for &removed in &self.removed_supports {
                    self.contacts.disturb(removed);
                }
            }
            self.removed_supports.clear();
        }
        if periodic {
            self.resettle_after = 14;
        }
        let start = if rebuild { 0 } else { new_start };
        for structural in [true, false] {
            for (i, wood) in self.wood.iter_mut().enumerate().skip(start) {
                if wood.load_bearing() != structural {
                    continue;
                }
                let line = wood.contact_line();
                let new_piece = i >= new_start;
                if !periodic && !new_piece && !self.contacts.is_disturbed(line) {
                    self.contacts.register(line);
                    continue;
                }
                let p = &mut wood.piece;
                // Static friction holds resting wood. Test rolling on impact,
                // or when the supporting surface has changed under the piece.
                p.ground = tumble(
                    &mut self.contacts,
                    line,
                    patch,
                    p.id,
                    new_piece || !structural,
                );
                p.tile = tile_at(p.ground, patch);
                if !periodic
                    && !new_piece
                    && p.ground.iter().zip(line.ends).any(|(a, b)| {
                        (a.y - b.y).abs() + (a.x - b.x).abs() + (a.z - b.z).abs() > 0.001
                    })
                {
                    self.contacts.disturb(line);
                    self.contacts.disturb(WoodLine {
                        ends: p.ground,
                        ..line
                    });
                }
                wood.contact = ground_contact(p.ground, line.depth, patch);
            }
        }
    }

    #[cfg(test)]
    pub fn append(&self, out: &mut Vec<f32>) {
        self.append_view(out, PatchSize::Woodland, crate::DisplayView::OVERVIEW);
    }
    pub fn fallen_leaf_counts(&self) -> std::collections::HashMap<u32, u32> {
        let mut counts = std::collections::HashMap::new();
        for loose in self.ground_litter.iter().flatten().chain(&self.loose) {
            if !loose.fruit {
                *counts.entry(loose.piece.owner).or_insert(0) += 1;
            }
        }
        counts
    }
    pub fn append_view(&self, out: &mut Vec<f32>, patch: PatchSize, view: crate::DisplayView) {
        let fraction = if patch.grid() > 100 {
            let count = self.loose.len() + self.ground_litter.iter().map(Vec::len).sum::<usize>();
            (45_000. / count.max(1) as f32).min(1.)
        } else {
            1.
        };
        for loose in self.ground_litter.iter().flatten().chain(&self.loose) {
            let pos = loose.piece.ground[0];
            if !loose.fruit && !view.visible(pos.x, pos.z, loose.piece.id, fraction) {
                continue;
            }
            loose.piece.append(out, if loose.fruit { 9.0 } else { 6.0 });
            out.extend_from_slice(&[0.0; 7]);
        }
        for wood in &self.wood {
            let start = out.len();
            wood.piece.append(out, 7.0);
            out[start + 12] = wood.fall_pitch;
            out.extend_from_slice(&wood.decay.pack());
        }
    }
}

impl Debris {
    fn lose_mass(&mut self, tile: &mut Soil, rate: f32) -> bool {
        let next = self.remaining * (1.0 - rate);
        let next = if next < 0.043 { 0.0 } else { next };
        tile.litter += self.mass * (self.remaining - next);
        self.remaining = next;
        next > 0.0
    }

    fn append(&self, out: &mut Vec<f32>, kind: f32) {
        let [a, b] = self.start;
        let [ground, tip] = self.ground;
        out.extend_from_slice(&[
            self.owner as f32,
            kind,
            a.x,
            a.y,
            a.z,
            b.x,
            b.y,
            b.z,
            self.size,
            self.age as f32,
            self.remaining,
            self.angle,
            0.,
            self.id as f32,
            ground.x,
            ground.y,
            ground.z,
            tip.x,
            tip.y,
            tip.z,
            self.species as u8 as f32 + 3.0,
        ]);
    }
}

fn tumble(
    contacts: &mut WoodContacts,
    line: WoodLine,
    patch: PatchSize,
    seed: u32,
    loose: bool,
) -> [Point; 2] {
    let mut best = contacts.rest(line);
    let floor = ground_height(lerp(best[0], best[1], 0.5), patch.half_width());
    let merit = |ends: [Point; 2]| (ends[0].y + ends[1].y) * 0.44 + ends[0].y.max(ends[1].y) * 0.12;
    let mut best_score = merit(best);
    let changed = best
        .iter()
        .zip(line.ends)
        .any(|(a, b)| (a.y - b.y).abs() > 0.009);
    if (loose || changed)
        && best_score - floor > line.depth + if line.radius < 0.049 { 0.016 } else { 0.037 }
    {
        let sign = if variation(seed) < 0.5 { 1.0 } else { -1.0 };
        let step = (line.radius * 1.5).clamp(0.115, 0.23);
        let turn = if line.radius < 0.049 { 0.24 } else { 0.065 };
        for (angle, shift, slide) in [
            (turn, step, 0.),
            (-turn, -step, 0.),
            (-turn, 2. * step, 0.),
            (turn, -2. * step, 0.),
            (turn, step, step),
            (-turn, -step, -step),
            (-turn, 0., 2. * step),
            (turn, 0., -2. * step),
        ] {
            let mut ends = drift(line.ends, angle * sign, shift * sign);
            let dx = ends[1].x - ends[0].x;
            let dz = ends[1].z - ends[0].z;
            let distance = dx.hypot(dz).max(0.001);
            for end in &mut ends {
                end.x += slide * dx / distance;
                end.z += slide * dz / distance;
            }
            if !ends.iter().all(|&p| inside_ground(p, patch)) {
                continue;
            }
            let candidate = contacts.rest(WoodLine { ends, ..line });
            let score = merit(candidate) + shift.hypot(slide) * 0.084;
            if score < best_score {
                best = candidate;
                best_score = score;
            }
        }
    }
    contacts.register(WoodLine { ends: best, ..line });
    best
}

fn drift(ends: [Point; 2], turn: f32, shift: f32) -> [Point; 2] {
    let middle = lerp(ends[0], ends[1], 0.5);
    let dx = ends[1].x - middle.x;
    let dz = ends[1].z - middle.z;
    let length = dx.hypot(dz).max(0.001);
    let (sin, cos) = turn.sin_cos();
    let x = dx * cos - dz * sin;
    let z = dx * sin + dz * cos;
    let cx = middle.x - dz / length * shift;
    let cz = middle.z + dx / length * shift;
    [
        Point::new(cx - x, 0.0, cz - z),
        Point::new(cx + x, 0.0, cz + z),
    ]
}

fn ground_contact(ends: [Point; 2], depth: f32, patch: PatchSize) -> f32 {
    [0.14, 0.44, 0.77]
        .iter()
        .map(|&t| {
            let p = lerp(ends[0], ends[1], t);
            let clearance = p.y - depth * (1.0 - 0.32 * t) - ground_height(p, patch.half_width());
            1.0 - unit(clearance / (0.046 + depth * 0.53))
        })
        .sum::<f32>()
        / 3.0
}

fn tile_at(ends: [Point; 2], patch: PatchSize) -> usize {
    let p = lerp(ends[0], ends[1], 0.5);
    patch.cell(p.x, p.z)
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
    )
}

fn variation(mut id: u32) -> f32 {
    id = (id ^ (id >> 16)).wrapping_mul(0x45d9f3b);
    id = (id ^ (id >> 16)).wrapping_mul(0x45d9f3b);
    ((id ^ (id >> 16)) >> 8) as f32 / 16_777_216.0
}

fn mass_fraction(from: f32, to: f32) -> f32 {
    let volume = |t: f32| t * (1.0 - 0.32 * t + (0.32 * 0.32 / 3.0) * t * t);
    (volume(to) - volume(from)) / volume(1.0)
}

fn inside_ground(p: Point, patch: PatchSize) -> bool {
    patch.inside_margin(p.x, p.z, 0.025)
}

fn clip_to_ground([a, b]: [Point; 2], patch: PatchSize) -> Option<(f32, f32)> {
    let inside = |t| inside_ground(lerp(a, b, t), patch);
    if inside(0.) && inside(1.) {
        return Some((0., 1.));
    }
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let norm = dx * dx + dz * dz;
    if norm < 0.0000001 {
        return None;
    }
    let corner = 0.9 * patch.half_width();
    // The closest point to the rounded rectangle lies on a face or opposite
    // a corner centre. Find an interior point, then bisect the two boundaries.
    let mut candidates = vec![0., 1., 0.5];
    for c in [-corner, corner] {
        if dx.abs() > 0.00001 {
            candidates.push(unit((c - a.x) / dx));
        }
        if dz.abs() > 0.00001 {
            candidates.push(unit((c - a.z) / dz));
        }
        for z in [-corner, corner] {
            candidates.push(unit(((c - a.x) * dx + (z - a.z) * dz) / norm));
        }
    }
    let mid = candidates.into_iter().find(|&t| inside(t))?;
    let boundary = |end: f32| {
        if inside(end) {
            return end;
        }
        let (mut out, mut within) = (end, mid);
        for _ in 0..18 {
            let t = (out + within) * 0.5;
            if inside(t) {
                within = t;
            } else {
                out = t;
            }
        }
        within
    };
    let (lo, hi) = (boundary(0.), boundary(1.));
    ((hi - lo) * norm.sqrt() > 0.005).then_some((lo, hi))
}

fn on_ground(p: Point, patch: PatchSize) -> Point {
    let scale = patch.half_width() / 1.2;
    let limit = 1.08 * scale;
    let radius = 0.12 * scale - 0.025;
    let dx = (p.x.abs() - limit).max(0.0);
    let dz = (p.z.abs() - limit).max(0.0);
    let distance = dx.hypot(dz);
    if distance <= radius {
        return Point::new(p.x, 0.0, p.z);
    }
    Point::new(
        (p.x.abs().min(limit) + dx * radius / distance).copysign(p.x),
        0.0,
        (p.z.abs().min(limit) + dz * radius / distance).copysign(p.z),
    )
}

pub(super) fn wood_mass(length: f32, radius: f32) -> f32 {
    48.0 * length * radius * radius
}

pub(super) fn wood_rate(radius: f32) -> f32 {
    0.011 / (1.0 + radius * 250.0)
}

pub(super) fn decay_activity(tile: &Soil, temperature: f32) -> f32 {
    let warmth = unit((temperature + 2.0) / 25.0);
    let moisture =
        unit((tile.water - 0.07) / 0.35) * (1.0 - 0.65 * unit((tile.water - 0.82) / 0.18));
    warmth * moisture * (0.23 + 0.68 * tile.fungi + 0.48 * tile.bacteria + 0.35 * tile.worms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::woody::new_axis;

    fn weather(rain: f32) -> Climate {
        Climate {
            temperature: 14.0,
            daylight: 12.0,
            sunlight: if rain == 0.0 { 0.85 } else { 0.3 },
            wind: 0.25,
            rain,
        }
    }

    #[test]
    fn one_falling_trunk_keeps_its_joints_and_does_not_climb_its_own_cut_faces() {
        let patch = PatchSize::Woodland;
        let mut litter = Litter::EMPTY;
        let mut parent = None;
        let mut wood_mass_before = 0.;
        for i in 0..8 {
            let yaw = 0.11 + 0.09 * i as f32;
            let mut stem = new_axis(None, 1., 0, yaw, 0.999, 0.60, false, true);
            stem.length = 0.60;
            stem.start = Point::new(0., 0.6 * i as f32, 0.);
            stem.thickness = 0.12 - i as f32 * 0.006;
            stem.tip = stem.at(1.);
            wood_mass_before += wood_mass(stem.length, stem.radius());
            parent = Some(litter.drop_axis(12, Kind::Plum, &stem, parent, patch));
        }
        litter.settle(patch);
        assert_eq!(litter.wood.len(), 8);
        let last = litter.wood.last().unwrap().piece.ground[1];
        assert!(last.x.hypot(last.z) > 4.7);
        let mass: f32 = litter.wood.iter().map(|w| w.piece.mass).sum();
        assert!((mass - wood_mass_before).abs() < 0.00001);
        for wood in &litter.wood {
            let p = wood.piece;
            for e in p.ground {
                assert!(e.y - ground_height(e, patch.half_width()) < p.size + 0.025);
            }
        }
        for pair in litter.wood.windows(2) {
            let a = pair[0].piece.ground[1];
            let b = pair[1].piece.ground[0];
            assert!((a.x - b.x).hypot(a.z - b.z) < 0.005);
        }
    }

    #[test]
    fn a_trunk_displaces_brush_and_a_fall_past_the_edge_exports_the_overhang() {
        let patch = PatchSize::Large;
        let mut litter = Litter::EMPTY;
        for i in 0..12 {
            let mut twig = new_axis(None, 0., 1, super::super::TAU / 4., 0., 1., false, true);
            twig.thickness = 0.014;
            twig.start = Point::new(i as f32 * 0.02, 0., -0.5);
            twig.tip = twig.at(1.);
            litter.branch(1, Kind::Rose, &twig, patch);
        }
        litter.settle(patch);
        let mut trunk = new_axis(None, 0., 0, 0., 0., 2.4, false, true);
        trunk.start = Point::new(-1.2, 0., 0.);
        trunk.tip = trunk.at(1.);
        trunk.thickness = 0.18;
        litter.branch(2, Kind::Plum, &trunk, patch);
        litter.settle(patch);
        let log = litter.wood.last().unwrap();
        assert!(log.contact > 0.83);
        let a = Point::new(2., 0., 0.);
        let b = Point::new(4., 0., 0.);
        let (lo, hi) = clip_to_ground([a, b], patch).unwrap();
        assert!(lo == 0. && (hi - 0.4875).abs() < 0.001);
        assert!(clip_to_ground([b, Point::new(6., 0., 2.)], patch).is_none());
        let inside =
            clip_to_ground([Point::new(-5., 0., 2.9), Point::new(5., 0., 2.9)], patch).unwrap();
        assert!(inside.0 > 0.2 && inside.1 < 0.8 && inside.1 - inside.0 > 0.5);
    }

    #[test]
    fn timber_drops_when_its_support_decays() {
        let patch = PatchSize::Large;
        let mut litter = Litter::EMPTY;
        let mut soil = vec![Soil::BASE; patch.cells()];
        let mut lower = new_axis(None, 0.0, 0, 0.0, 0.0, 3.0, false, true);
        lower.start = Point::new(-1.4, 0.0, 0.0);
        lower.tip = lower.at(1.0);
        lower.thickness = 0.19;
        let mut upper = new_axis(None, 0.0, 0, super::super::TAU / 4.0, 0.0, 3.0, false, true);
        upper.start = Point::new(0.0, 0.0, -1.4);
        upper.tip = upper.at(1.0);
        upper.thickness = 0.12;
        litter.branch(1, Kind::Plum, &lower, patch);
        litter.settle(patch);
        litter.branch(2, Kind::Plum, &upper, patch);
        litter.settle(patch);

        let before = litter.wood[1].piece.ground;
        let middle = |ends: [Point; 2]| 0.5 * (ends[0].y + ends[1].y);
        let mut packed = Vec::new();
        litter.append(&mut packed);
        let top = packed
            .chunks_exact(crate::woody::STRIDE)
            .find(|row| row[0] == 2.0)
            .unwrap();
        assert_eq!(top[15], before[0].y);
        assert_eq!(top[18], before[1].y);
        litter.wood[0].piece.remaining = 0.04;
        let tile = litter.wood[0].piece.tile;
        let initial_litter = soil[tile].litter;
        litter.advance(patch, &mut soil, &weather(8.0), false);
        litter.settle(patch);

        assert_eq!(litter.wood.len(), 1);
        assert!(soil[tile].litter > initial_litter);
        let after = litter.wood[0].piece.ground;
        assert_eq!([before[0].x, before[1].z], [after[0].x, after[1].z]);
        assert!(middle(before) > middle(after) + 0.17);
    }

    #[test]
    fn a_falling_cane_splits_and_late_rot_also_conserves_wood() {
        let patch = PatchSize::Large;
        let mut litter = Litter::EMPTY;
        let mut axis = new_axis(None, 0.0, 0, 0.4, 0.76, 1.25, false, true);
        axis.start.y = 0.6;
        axis.dead = true;
        axis.tip = axis.at(1.0);
        litter.branch(1, Kind::Rose, &axis, patch);
        litter.settle(patch);
        assert_eq!(litter.wood.len(), 3);
        let mass: f32 = litter.wood.iter().map(|w| w.piece.mass).sum();
        assert!((mass - wood_mass(axis.length, axis.radius())).abs() < 1e-6);
        assert!(litter
            .wood
            .iter()
            .all(|w| w.piece.ground[0].y < 0.15 && w.piece.ground[1].y < 0.15));

        axis.thickness = 0.15;
        litter.branch(2, Kind::Plum, &axis, patch);
        let log = litter.wood.last_mut().unwrap();
        log.decay.strength = 0.19;
        log.piece.remaining = 0.58;
        let before = log.piece.remaining * log.piece.mass;
        litter.fracture_rotted(patch);
        let fragments: Vec<_> = litter.wood.iter().filter(|w| w.piece.owner == 2).collect();
        assert_eq!(fragments.len(), 2);
        let after: f32 = fragments
            .iter()
            .map(|w| w.piece.remaining * w.piece.mass)
            .sum();
        assert!((before - after).abs() < 1e-6);
    }

    #[test]
    fn broken_canopy_builds_a_lower_pile_than_rigid_canopy() {
        let patch = PatchSize::Large;
        let mut pile = Litter::EMPTY;
        let mut rigid = WoodContacts::EMPTY;
        rigid.begin(patch);
        let mut rigid_height: f32 = 0.0;
        for n in 0..26 {
            let yaw = n as f32 * 2.39996;
            let mut axis = new_axis(None, 0.0, 0, yaw, 0.66, 1.08, false, true);
            axis.start.y = 0.22 + (n % 4) as f32 * 0.16;
            axis.tip = axis.at(1.0);
            axis.dead = true;
            let direction = Point::new(yaw.cos(), 0.0, yaw.sin());
            let start = axis.start.offset(direction, axis.start.y * 0.18);
            let ends = [start, start.offset(direction, axis.length)];
            let radius = axis.radius();
            for end in rigid.place(WoodLine {
                ends,
                radius,
                depth: radius,
            }) {
                rigid_height = rigid_height.max(end.y);
            }
            pile.branch(1, Kind::Rose, &axis, patch);
        }
        pile.settle(patch);
        let highest = pile
            .wood
            .iter()
            .flat_map(|w| w.piece.ground)
            .map(|p| p.y)
            .fold(0.0, f32::max);
        assert!(
            highest < rigid_height * 0.85,
            "{highest:.3} vs rigid {rigid_height:.3}"
        );
    }

    #[test]
    fn damp_wood_grows_moss_and_fungal_fruit_while_dry_wood_stays_bare() {
        let mut wet = WoodDecay::new(0.08);
        let mut dry = wet;
        let wet_soil = Soil {
            water: 0.65,
            shade: 0.9,
            ..Soil::BASE
        };
        let dry_soil = Soil {
            water: 0.13,
            shade: 0.0,
            ..Soil::BASE
        };

        let mut peak_caps: f32 = 0.0;
        let mut peak_shelves: f32 = 0.0;
        for day in 0..4300 {
            wet.advance(
                &wet_soil,
                &weather(if day % 3 == 0 { 8.0 } else { 0.0 }),
                0.092,
                0.81,
            );
            dry.advance(&dry_soil, &weather(0.0), 0.092, 0.28);
            peak_caps = peak_caps.max(wet.caps);
            peak_shelves = peak_shelves.max(wet.brackets);
        }
        assert!(wet.moss > 0.37 && dry.moss < 0.05);
        assert!(peak_shelves > 0.33 && peak_caps > 0.14);
        assert!(wet.strength < dry.strength && wet.bark < dry.bark);
    }
}
