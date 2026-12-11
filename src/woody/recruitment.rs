use super::{row, unit, Climate, Genome, Kind, Point, Soil, Supply, WoodSpace, TAU};

pub(super) struct Seedling {
    pub id: u32,
    pub kind: Kind,
    pub pos: Point,
    pub genes: Genome,
    pub age: u16,
    pub sucker: bool,
    pub height: f32,
    pub water: f32,
    pub reserves: f32,
    pub leaf_size: f32,
    pub nitrogen: f32,
    greenness: f32,
    pub yaw: f32,
    root_dirs: [Point; 3],
}

#[derive(Clone, Copy)]
pub(super) enum Fate {
    Growing,
    Established,
    Dead,
}

impl Seedling {
    pub fn new(id: u32, kind: Kind, pos: Point, genes: Genome, yaw: f32) -> Self {
        Self {
            id,
            kind,
            pos,
            genes,
            age: 0,
            sucker: false,
            height: 0.027,
            water: 0.58,
            reserves: 0.46,
            leaf_size: 0.12,
            greenness: 0.84,
            nitrogen: 0.65,
            yaw,
            root_dirs: core::array::from_fn(|i| {
                let turn = yaw + i as f32 * TAU / 3.;
                Point::new(turn.cos(), -0.52, turn.sin())
            }),
        }
    }

    pub fn stem_direction(&self) -> Point {
        let lean = if self.kind == Kind::Plum { 0.040 } else { 0.13 };
        Point::new(lean * self.root_dirs[0].x, 1., lean * self.root_dirs[0].z)
    }

    pub fn tip(&self) -> Point {
        self.pos.offset(self.stem_direction(), self.height)
    }

    pub fn root_tips(&self) -> [Point; 3] {
        self.root_dirs
            .map(|dir| self.pos.offset(dir, 0.032 + self.height * 0.61))
    }

    pub fn advance(
        &mut self,
        soil: &Soil,
        climate: &Climate,
        uptake: Supply,
        transmission: f32,
        solids: &WoodSpace,
    ) -> Fate {
        self.age = self.age.saturating_add(1);
        let warm = unit((climate.temperature - 4.0) / 16.0);
        let shade = soil.shade.min(0.9) * unit((soil.canopy - self.height + 0.08) * 2.6);
        let light = unit(climate.sunlight * 1.55 * transmission * (1.0 - 0.72 * shade));
        let access = uptake.water * (1.0 - 0.65 * unit((soil.water - 0.84) / 0.16));
        self.water += (access - self.water) * 0.21;
        self.nitrogen += (uptake.nitrogen - self.nitrogen) * 0.13;
        let shade_tolerance = match self.kind {
            Kind::Yew => 0.68,
            Kind::Rose => 0.91,
            Kind::Plum => 1.12,
        };
        let carbon = light.powf(shade_tolerance) * self.water.min(self.nitrogen) * warm;
        let activity = warm * unit((climate.daylight - 8.4) / 2.9);
        let frost = unit((-3.0 - climate.temperature) / 8.0) * (1.0 - self.genes[0] * 0.36);
        let drought = unit((0.32 - self.water) / 0.32);
        self.reserves = unit(
            self.reserves + 0.040 * carbon
                - 0.00052
                - 0.0115 * activity * shade_tolerance
                - 0.008 * warm * drought
                - 0.009 * frost,
        );
        let leaf_target = if self.kind == Kind::Yew {
            1.0
        } else {
            unit((climate.temperature - 3.8) / 8.0) * unit((climate.daylight - 8.7) / 2.65)
        };
        self.leaf_size += (leaf_target * (0.28 + 0.72 * self.reserves) - self.leaf_size) * 0.11;
        self.greenness +=
            (unit(0.18 + self.reserves * 0.90 - frost * 0.57) - self.greenness) * 0.13;
        let growth = (carbon - (0.115 + 0.020 * shade_tolerance)).max(0.0);
        let old_height = self.height;
        self.height += (0.0042 + 0.0026 * self.genes[1]) * growth * (0.48 + 0.52 * self.reserves);
        if solids.blocked(self.id, self.pos, self.tip(), 0.0014 + self.height * 0.013) {
            self.height = old_height;
            if solids.blocked(self.id, self.pos, self.tip(), 0.0014 + old_height * 0.013) {
                return Fate::Dead;
            }
            self.reserves = (self.reserves - 0.016 * warm).max(0.);
        }
        if self.reserves <= 0.002 {
            Fate::Dead
        } else if self.height
            > match self.kind {
                Kind::Plum => 0.40,
                Kind::Yew => 0.32,
                Kind::Rose => 0.20,
            }
            && self.reserves > 0.52
        {
            Fate::Established
        } else {
            Fate::Growing
        }
    }

    pub fn visible_leaves(&self) -> usize {
        if self.kind.leaf_size() * self.leaf_size * (0.35 + self.height * 0.9) > 0.002 {
            (2.0 + self.height * 12.0) as usize
        } else {
            0
        }
    }

    pub fn append(&self, out: &mut Vec<f32>) {
        let id = self.id as f32;
        let tip = self.tip();
        let radius = 0.0014 + self.height * 0.013;
        row(
            out,
            id,
            0.0,
            self.pos,
            self.pos,
            [
                if self.sucker { 2. } else { 1. },
                self.age as f32,
                self.water,
                0.0,
                0.0,
                0.0,
            ],
            self.kind,
        );
        let crown_row = out.len() - super::STRIDE;
        out[crown_row + 14] = self.nitrogen;
        row(
            out,
            id,
            1.0,
            self.pos,
            tip,
            [radius, self.age as f32, 1.0, self.height * 0.08, 0.0, 0.0],
            self.kind,
        );
        if self.kind == Kind::Plum {
            let start = out.len() - super::STRIDE;
            out[start + 14] = 0.0011 + self.height * 0.003;
            out[start + 15] = 1.;
        }
        for (i, root) in self.root_tips().into_iter().enumerate() {
            row(
                out,
                id,
                2.0,
                self.pos,
                root,
                [radius * 0.58, self.age as f32, 1.0, 0.009, 0.0, i as f32],
                self.kind,
            );
        }
        let leaves = self.visible_leaves();
        for i in 0..leaves {
            let t = (i + 1) as f32 / (leaves + 1) as f32;
            let yaw = self.yaw + i as f32 * 2.39996;
            let leaf = self.pos.offset(
                Point::new(tip.x - self.pos.x, self.height, tip.z - self.pos.z),
                t,
            );
            let size = self.kind.leaf_size() * self.leaf_size * (0.35 + self.height * 0.9);
            if size > 0.002 {
                row(
                    out,
                    id,
                    3.0,
                    leaf,
                    leaf,
                    [size, self.age as f32, self.greenness, yaw, 0.0, i as f32],
                    self.kind,
                );
            }
        }
    }
}

pub(super) struct DeadRadicle {
    owner: u32,
    species: Kind,
    slot: usize,
    start: Point,
    end: Point,
    radius: f32,
    cell: usize,
    mass: f32,
    remaining: f32,
    age: u16,
}
impl DeadRadicle {
    pub fn from_seedling(s: &Seedling, patch: super::PatchSize) -> [Self; 3] {
        let tips = s.root_tips();
        core::array::from_fn(|i| Self {
            owner: s.id,
            species: s.kind,
            slot: i,
            start: s.pos,
            end: tips[i],
            radius: (0.0014 + s.height * 0.013) * 0.58,
            cell: patch.cell(tips[i].x, tips[i].z),
            mass: s.height * 0.02 / 3.,
            remaining: 1.,
            age: s.age,
        })
    }
    pub fn decay(&mut self, soil: &mut [Soil], temperature: f32) -> bool {
        let tile = &mut soil[self.cell];
        let next = self.remaining * (1. - super::decay_activity(tile, temperature) * 0.024);
        let next = if next < 0.043 { 0. } else { next };
        tile.litter += self.mass * (self.remaining - next);
        self.remaining = next;
        self.age = self.age.saturating_add(1);
        next > 0.
    }
    pub fn append(&self, out: &mut Vec<f32>) {
        row(
            out,
            self.owner as f32,
            2.,
            self.start,
            self.end,
            [
                self.radius * self.remaining.sqrt(),
                self.age as f32,
                0.,
                0.009,
                0.,
                self.slot as f32,
            ],
            self.species,
        );
    }
}
