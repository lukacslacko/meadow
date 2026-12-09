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
}

impl Litter {
    pub const EMPTY: Self = Self {
        pieces: Vec::new(),
        next_id: 0,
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
            }
            next > 0.0
        });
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
    let bound = patch.half_width() - 0.025;
    Point::new(p.x.clamp(-bound, bound), 0., p.z.clamp(-bound, bound))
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
