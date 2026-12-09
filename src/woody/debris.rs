use super::debris_contacts::{WoodContacts, WoodLine};
use super::{unit, Axis, Kind, PatchSize, Point, Rng, Soil};

#[derive(Clone, Copy)]
enum Material {
    Leaf,
    Wood,
    Fruit,
}

pub(super) struct Debris {
    owner: u32,
    species: Kind,
    id: u32,
    material: Material,
    start: [Point; 2],
    ground: [Point; 2],
    tile: usize,
    size: f32,
    mass: f32,
    remaining: f32,
    age: u16,
    angle: f32,
}

pub(super) struct Litter {
    pieces: Vec<Debris>,
    next_id: u32,
    contacts: WoodContacts,
    wood_count: usize,
    resettle_after: u8,
    new_wood_from: Option<usize>,
    removed_support: bool,
}

impl Litter {
    pub const EMPTY: Self = Self {
        pieces: Vec::new(),
        next_id: 0,
        contacts: WoodContacts::EMPTY,
        wood_count: 0,
        resettle_after: 0,
        new_wood_from: None,
        removed_support: false,
    };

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
        self.push(Debris {
            owner,
            species,
            id: 0,
            material: Material::Leaf,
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
        self.push(Debris {
            owner,
            species: Kind::Plum,
            id: 0,
            material: Material::Fruit,
            start: [point; 2],
            ground: [ground; 2],
            tile: patch.cell(ground.x, ground.z),
            size: 0.031 * (0.3 + 0.7 * unit(fill * 3.5)),
            mass: 0.064 * fill,
            remaining: 1.0,
            age: 0,
            angle: fill,
        });
        ground
    }

    pub fn branch(&mut self, owner: u32, species: Kind, axis: &Axis, patch: PatchSize) {
        self.wood_count += 1;
        self.new_wood_from.get_or_insert(self.pieces.len());
        let direction = axis.direction;
        let spread = direction.x.hypot(direction.z).max(0.001);
        let heading = if spread > 0.002 {
            Point::new(direction.x / spread, 0.0, direction.z / spread)
        } else {
            Point::new(axis.yaw.cos(), 0.0, axis.yaw.sin())
        };
        let size = axis.radius();
        let ground = on_ground(axis.start.offset(heading, axis.start.y * 0.18), patch);
        let tip = on_ground(ground.offset(heading, axis.length), patch);
        let tile = patch.cell((ground.x + tip.x) * 0.5, (ground.z + tip.z) * 0.5);
        self.push(Debris {
            owner,
            species,
            id: 0,
            material: Material::Wood,
            start: [axis.start, axis.tip],
            ground: [ground, tip],
            tile,
            size,
            mass: wood_mass(axis.length, size),
            remaining: 1.0,
            age: 0,
            angle: axis.arch * axis.length,
        });
    }

    fn push(&mut self, mut piece: Debris) {
        piece.id = self.next_id;
        self.next_id = (self.next_id + 1) % 0x0100_0000;
        self.pieces.push(piece);
    }

    pub fn advance(&mut self, soil: &mut [Soil], temperature: f32) {
        self.resettle_after = self.resettle_after.saturating_sub(1);
        self.pieces.retain_mut(|piece| {
            piece.age = piece.age.saturating_add(1);
            let tile = &mut soil[piece.tile];
            let rate = match piece.material {
                Material::Leaf => {
                    if piece.species == Kind::Yew {
                        0.010
                    } else {
                        0.019
                    }
                }
                Material::Wood => wood_rate(piece.size) * 0.74,
                Material::Fruit => 0.045,
            };
            let activity = decay_activity(tile, temperature);
            let next = piece.remaining * (1.0 - activity * rate);
            let next = if next < 0.043 { 0.0 } else { next };
            tile.litter += piece.mass * (piece.remaining - next);
            piece.remaining = next;
            if matches!(piece.material, Material::Wood) {
                tile.obstruction = unit(tile.obstruction + 8.0 * piece.size * next);
                if next == 0.0 {
                    self.wood_count -= 1;
                    self.removed_support = true;
                }
            }
            next > 0.0
        });
    }

    pub fn settle(&mut self, patch: PatchSize) {
        if self.wood_count == 0 {
            self.resettle_after = 0;
            return;
        }

        let new_wood = self.new_wood_from.take();
        let start = if self.removed_support || self.resettle_after == 0 {
            self.contacts.begin(patch);
            self.removed_support = false;
            self.resettle_after = 14;
            0
        } else if let Some(start) = new_wood {
            start
        } else {
            return;
        };

        // Pieces keep deposition order. A new fall only needs the existing
        // stack; a resettle rebuilds that stack from the ground up.
        for piece in &mut self.pieces[start..] {
            if matches!(piece.material, Material::Wood) {
                piece.ground = self.contacts.place(WoodLine {
                    ends: piece.ground,
                    radius: piece.size * piece.remaining.sqrt(),
                });
            }
        }
    }

    pub fn append(&self, out: &mut Vec<f32>) {
        for piece in &self.pieces {
            let [a, b] = piece.start;
            let [ground, tip] = piece.ground;
            let kind = match piece.material {
                Material::Leaf => 6.,
                Material::Wood => 7.,
                Material::Fruit => 9.,
            };
            out.extend_from_slice(&[
                piece.owner as f32,
                kind,
                a.x,
                a.y,
                a.z,
                b.x,
                b.y,
                b.z,
                piece.size,
                piece.age as f32,
                piece.remaining,
                piece.angle,
                0.,
                piece.id as f32,
                ground.x,
                ground.y,
                ground.z,
                tip.x,
                tip.y,
                tip.z,
                piece.species as u8 as f32 + 3.0,
            ]);
        }
    }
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

    #[test]
    fn timber_rests_at_its_snapshot_height_and_drops_when_support_decays() {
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

        let before = litter.pieces[1].ground;
        let middle = |ends: [Point; 2]| 0.5 * (ends[0].y + ends[1].y);
        let mut packed = Vec::new();
        litter.append(&mut packed);
        let top = packed
            .chunks_exact(crate::woody::STRIDE)
            .find(|row| row[0] == 2.0)
            .unwrap();
        assert_eq!(top[15], before[0].y);
        assert_eq!(top[18], before[1].y);
        litter.pieces[0].remaining = 0.04;
        let tile = litter.pieces[0].tile;
        let initial_litter = soil[tile].litter;
        litter.advance(&mut soil, 22.0);
        litter.settle(patch);

        assert_eq!(litter.wood_count, 1);
        assert!(soil[tile].litter > initial_litter);
        let after = litter.pieces[0].ground;
        assert_eq!([before[0].x, before[1].z], [after[0].x, after[1].z]);
        assert!(middle(before) > middle(after) + 0.17);
    }
}
