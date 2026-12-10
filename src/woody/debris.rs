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

#[derive(Clone, Copy)]
struct Timber {
    piece: Debris,
    decay: WoodDecay,
    contact: f32,
    can_split: bool,
}

impl Timber {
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
        owner: u32,
        species: Kind,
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

    pub fn branch(&mut self, owner: u32, species: Kind, axis: &Axis, patch: PatchSize) {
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
        let yaw = if axis.direction.x.hypot(axis.direction.z) > 0.002 {
            axis.direction.z.atan2(axis.direction.x)
        } else {
            axis.yaw
        };
        let heading = Point::new(yaw.cos(), 0.0, yaw.sin());
        let origin = axis.start.offset(heading, axis.start.y * 0.18);
        let mass = wood_mass(length, size);
        let mut from = 0.0;

        for index in 0..count {
            let id = self.next_id();
            let to = if index + 1 == count {
                1.0
            } else {
                (index as f32 + 1.0 + (variation(id ^ 97) - 0.5) * 0.34) / count as f32
            };
            let fragment_size = size * (1.0 - 0.32 * from);
            let mut ends = [
                origin.offset(heading, length * from),
                origin.offset(heading, length * to),
            ];
            if count > 1 {
                ends = drift(
                    ends,
                    (variation(id ^ 277) - 0.5) * 0.94,
                    (variation(id) - 0.5) * 0.19,
                );
            }
            ends = ends.map(|p| on_ground(p, patch));
            self.wood.push(Timber {
                piece: Debris {
                    owner,
                    species,
                    id,
                    start: [axis.at(from), axis.at(to)],
                    ground: ends,
                    tile: tile_at(ends, patch),
                    size: fragment_size,
                    mass: mass * mass_fraction(from, to),
                    remaining: 1.0,
                    age: 0,
                    angle: 0.0,
                },
                decay: WoodDecay::new(brittle),
                contact: 0.55,
                can_split: length * (to - from) > 0.46 && fragment_size > 0.018,
            });
            from = to;
        }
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
        #[cfg(not(target_arch = "wasm32"))]
        if parallel {
            self.ground_litter
                .par_iter_mut()
                .zip(soil.par_chunks_mut(span))
                .enumerate()
                .for_each(update);
        }
        if !parallel {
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
            first.piece.ground = drift([ends[0], lerp(ends[0], break_at, 0.97)], -0.055, -0.029)
                .map(|p| on_ground(p, patch));
            second.piece.ground = drift([lerp(break_at, ends[1], 0.035), ends[1]], 0.12, 0.051)
                .map(|p| on_ground(p, patch));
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

        let periodic = self.resettle_after == 0;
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
        for (i, wood) in self.wood.iter_mut().enumerate().skip(start) {
            let line = wood.contact_line();
            let new_piece = i >= new_start;
            if !periodic && !new_piece && !self.contacts.is_disturbed(line) {
                self.contacts.register(line);
                continue;
            }
            let p = &mut wood.piece;
            let loose = p.size < 0.049 && (p.age == 0 || (periodic && wood.decay.strength < 0.24));
            p.ground = if loose {
                tumble(
                    &mut self.contacts,
                    line,
                    patch,
                    p.id ^ u32::from(p.age / 14),
                )
            } else {
                self.contacts.place(line)
            };
            if loose {
                p.tile = tile_at(p.ground, patch);
            }
            if !periodic
                && !new_piece
                && p.ground
                    .iter()
                    .zip(line.ends)
                    .any(|(a, b)| (a.y - b.y).abs() > 0.001)
            {
                self.contacts.disturb(line);
            }
            wood.contact = ground_contact(p.ground, line.depth, patch);
        }
    }

    pub fn append(&self, out: &mut Vec<f32>) {
        for loose in self.ground_litter.iter().flatten().chain(&self.loose) {
            loose.piece.append(out, if loose.fruit { 9.0 } else { 6.0 });
            out.extend_from_slice(&[0.0; 7]);
        }
        for wood in &self.wood {
            wood.piece.append(out, 7.0);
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

fn tumble(contacts: &mut WoodContacts, line: WoodLine, patch: PatchSize, seed: u32) -> [Point; 2] {
    let mut best = contacts.rest(line);
    let floor = ground_height(lerp(best[0], best[1], 0.5), patch.half_width());
    let merit = |ends: [Point; 2]| (ends[0].y + ends[1].y) * 0.44 + ends[0].y.max(ends[1].y) * 0.12;
    let mut best_score = merit(best);
    if best_score - floor > line.depth + 0.037 {
        let sign = if variation(seed) < 0.5 { 1.0 } else { -1.0 };
        for (turn, shift) in [(0.24, 0.115), (-0.24, -0.115), (0.49, 0.215)] {
            let ends = drift(line.ends, turn * sign, shift * sign).map(|p| on_ground(p, patch));
            let candidate = contacts.rest(WoodLine { ends, ..line });
            let score = merit(candidate) + shift.abs() * 0.092;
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
