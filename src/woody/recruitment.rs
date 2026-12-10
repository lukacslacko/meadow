use super::{row, unit, Climate, Genome, Kind, PatchSize, Point, Soil, WoodyPlant, TAU};

pub(super) struct Seedling {
    pub id: u32,
    pub kind: Kind,
    pub pos: Point,
    pub genes: Genome,
    pub age: u16,
    pub height: f32,
    pub water: f32,
    pub reserves: f32,
    leaf_size: f32,
    greenness: f32,
    yaw: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Neighbor {
    pub pos: Point,
    pub shade_radius: f32,
    pub root_radius: f32,
    pub size: f32,
    pub canopy: f32,
}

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
            height: 0.027,
            water: 0.58,
            reserves: 0.46,
            leaf_size: 0.12,
            greenness: 0.84,
            yaw,
        }
    }

    pub fn advance(
        &mut self,
        soil: &mut Soil,
        climate: &Climate,
        density: f32,
        neighbors: &[Neighbor],
    ) -> Fate {
        self.age = self.age.saturating_add(1);
        let mut cover: f32 = 0.0;
        let mut roots: f32 = 0.0;
        for neighbor in neighbors {
            let dx = self.pos.x - neighbor.pos.x;
            let dz = self.pos.z - neighbor.pos.z;
            let distance = dx * dx + dz * dz;
            let overlap = unit(1.0 - distance / (neighbor.shade_radius * neighbor.shade_radius));
            let reach = unit(1.0 - distance / (neighbor.root_radius * neighbor.root_radius));
            cover += overlap * neighbor.canopy;
            roots += reach * neighbor.size;
        }

        let warm = unit((climate.temperature - 4.0) / 16.0);
        let shade = soil.shade * unit((soil.canopy - self.height + 0.08) * 2.6);
        let light = unit(climate.sunlight * 1.59 / (1.0 + cover * 1.74 + shade * 1.6));
        let moisture = unit((soil.water - 0.115 + self.genes[0] * 0.065) / 0.38)
            * (1.0 - 0.59 * unit((soil.water - 0.84) / 0.16));
        let access = moisture / (1.0 + roots * 0.73 + (density - 1.0).max(0.0) * 0.16);
        self.water += (access - self.water) * 0.21;
        let shade_tolerance = match self.kind {
            Kind::Yew => 0.69,
            Kind::Rose => 0.88,
            Kind::Plum => 1.16,
        };
        let carbon = light.powf(shade_tolerance) * self.water * warm * unit(soil.nitrogen + 0.42);
        let activity = warm * unit((climate.daylight - 8.4) / 2.9);
        let frost = unit((-3.0 - climate.temperature) / 8.0) * (1.0 - self.genes[0] * 0.36);
        let drought = unit((0.32 - self.water) / 0.32);
        self.reserves = unit(
            self.reserves + 0.044 * carbon
                - 0.0031 * activity
                - 0.008 * warm * drought
                - 0.009 * frost
                - 0.0032 * activity * unit(density / 8.0),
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
        self.height += (0.0033 + 0.0023 * self.genes[1]) * growth * (0.48 + 0.52 * self.reserves);
        soil.water = (soil.water - 0.0026 * self.height * self.water * warm).max(0.0);
        soil.nitrogen = (soil.nitrogen - growth * self.height * 0.0011).max(0.025);

        if self.reserves <= 0.002 {
            soil.litter += self.height * (0.019 + 0.036 * self.leaf_size);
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
        let tip = self.pos.offset(
            Point::new(0.13 * self.yaw.cos(), 1.0, 0.13 * self.yaw.sin()),
            self.height,
        );
        let radius = 0.0014 + self.height * 0.013;
        row(
            out,
            id,
            0.0,
            self.pos,
            self.pos,
            [1.0, self.age as f32, self.water, 0.0, 0.0, 0.0],
            self.kind,
        );
        row(
            out,
            id,
            1.0,
            self.pos,
            tip,
            [radius, self.age as f32, 1.0, self.height * 0.08, 0.0, 0.0],
            self.kind,
        );
        for i in 0..3 {
            let yaw = self.yaw + i as f32 * TAU / 3.0;
            let root = self.pos.offset(
                Point::new(yaw.cos(), -0.52, yaw.sin()),
                0.032 + self.height * 0.61,
            );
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

pub(super) fn neighbor(tree: &WoodyPlant) -> Neighbor {
    let height = tree
        .twigs
        .iter()
        .filter(|axis| !axis.dead)
        .map(|axis| axis.tip.y)
        .fold(0.0, f32::max);
    let root_radius = 0.65 + height * 0.62;
    let shade_radius = 0.33 + height * if tree.kind == Kind::Plum { 0.65 } else { 0.56 };
    let leaves = tree.foliage;
    let fraction = unit(
        leaves
            / match tree.kind {
                Kind::Plum => 850.0,
                Kind::Yew => 1600.0,
                Kind::Rose => 108.0,
            },
    );
    Neighbor {
        pos: tree.crown,
        shade_radius,
        root_radius,
        size: unit(height / 3.1) * 2.2,
        canopy: fraction * unit(height / 2.5) * 2.45,
    }
}

pub(super) fn density(census: &[f32], patch: PatchSize, pos: Point) -> f32 {
    let side = patch.grid();
    let cell = patch.cell(pos.x, pos.z);
    let x = cell % side;
    let z = cell / side;
    let mut count = census[cell];
    for row in z.saturating_sub(1)..=(z + 1).min(side - 1) {
        for col in x.saturating_sub(1)..=(x + 1).min(side - 1) {
            let near = row * side + col;
            if near != cell {
                count += 0.55 * census[near];
            }
        }
    }
    count
}
