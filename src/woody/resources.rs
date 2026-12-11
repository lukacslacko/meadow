// Fine roots associated with each live root axis forage in shared 48 cm soil columns.
// Each column allocates its mobile water and mineral N simultaneously to all claimants.
use super::{unit, Climate, Kind, PatchSize, Point, Seedling, Soil, WoodyPlant};
use crate::CELL_SIZE;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

const WIDTH: usize = 4;

#[derive(Clone, Copy, Default)]
pub(super) struct Supply {
    pub water: f32,
    pub nitrogen: f32,
}

#[derive(Clone, Copy, Default)]
struct Column {
    demand: f32,
    share: Supply,
}

#[derive(Default)]
pub(super) struct RootClaim {
    taps: Vec<(usize, f32)>,
    demand: f32,
}

impl RootClaim {
    fn prepare(&mut self, grid: &RootZone, tree: &WoodyPlant, activity: f32) {
        self.taps.clear();
        if tree.dead_days > 0 {
            return;
        }
        let mut weight = 0.0;
        for root in tree.roots.iter().filter(|r| !r.dead && r.length > 0.005) {
            // The distal, finer orders support more absorptive rootlets per unit length.
            let uptake = root.length * (0.35 + 0.42 * f32::from(root.tier));
            for t in [0.50, 0.91] {
                let p = root.at(t);
                if grid.patch.contains(p.x, p.z) {
                    if root.tier == 2 {
                        // Unresolved fine laterals at an absorbing tip straddle
                        // nearby soil columns. Split the same uptake weight.
                        let reach = (root.length * 0.60).min(0.18);
                        let x = root.direction.z * reach;
                        let z = -root.direction.x * reach;
                        for side in [-1., 1.] {
                            let sample = Point::new(p.x + side * x, p.y, p.z + side * z);
                            if grid.patch.contains(sample.x, sample.z) {
                                self.taps.push((grid.cell(sample), uptake * 0.25));
                                weight += uptake * 0.25;
                            }
                        }
                    } else {
                        self.taps.push((grid.cell(p), uptake * 0.5));
                        weight += uptake * 0.5;
                    }
                }
            }
        }
        // Match demand to leaf area, cane spread and supporting wood.
        // Each modeled yew needle has a much smaller area than a broad leaf.
        let crown_demand = match tree.kind {
            Kind::Plum => 0.60 + 1.7 * tree.top.y + 2.8 * tree.breadth2 + 0.003 * tree.foliage,
            Kind::Rose => {
                // Long, arching canes may enclose a large, almost empty crown.
                // Transpiration follows current leaf area and stomatal closure.
                let wood = 0.34 + 0.60 * tree.top.y + 0.52 * tree.breadth2;
                let transpiration =
                    tree.foliage * 0.017 * (0.55 + 0.45 * unit(tree.hydration / 0.48));
                wood + transpiration
            }
            Kind::Yew => 0.30 + 0.76 * tree.top.y + 0.65 * tree.breadth2 + 0.00035 * tree.foliage,
        };
        self.demand = (crown_demand + weight * 0.12) * (0.35 + activity * 0.65);
        // A recently damaged root system can service only part of the canopy.
        self.demand = self.demand.max(0.03);
        let scale = (self.demand / weight.max(0.001)).min(4.8);
        for (_, w) in &mut self.taps {
            *w *= scale;
        }
    }
}

pub(super) struct RootZone {
    patch: PatchSize,
    side: usize,
    columns: Vec<Column>,
    trees: Vec<RootClaim>,
    seedlings: Vec<[usize; 3]>,
}

impl RootZone {
    pub const EMPTY: Self = Self {
        patch: PatchSize::Small,
        side: 0,
        columns: Vec::new(),
        trees: Vec::new(),
        seedlings: Vec::new(),
    };

    fn cell(&self, p: Point) -> usize {
        let cell = self.patch.cell(p.x, p.z);
        cell / self.patch.grid() / WIDTH * self.side + cell % self.patch.grid() / WIDTH
    }

    pub fn allocate(
        &mut self,
        patch: PatchSize,
        plants: &[WoodyPlant],
        young: &[Seedling],
        soil: &mut [Soil],
        climate: &Climate,
        parallel: bool,
    ) {
        self.patch = patch;
        self.side = patch.grid().div_ceil(WIDTH);
        self.columns
            .resize(self.side * self.side, Column::default());
        self.columns.fill(Column::default());
        let activity = unit((climate.temperature + 1.0) / 18.0);
        let mut claims = std::mem::take(&mut self.trees);
        claims.resize_with(plants.len(), RootClaim::default);
        let prepare =
            |(tree, claim): (&WoodyPlant, &mut RootClaim)| claim.prepare(self, tree, activity);
        #[cfg(not(target_arch = "wasm32"))]
        if parallel && plants.len() >= 24 {
            plants
                .par_iter()
                .zip(claims.par_iter_mut())
                .for_each(prepare);
        } else {
            plants.iter().zip(&mut claims).for_each(prepare);
        }
        #[cfg(target_arch = "wasm32")]
        plants.iter().zip(&mut claims).for_each(prepare);
        #[cfg(target_arch = "wasm32")]
        let _ = parallel;
        for roots in &claims {
            for &(cell, amount) in &roots.taps {
                self.columns[cell].demand += amount;
            }
        }
        self.trees = claims;
        self.seedlings.clear();
        for seedling in young {
            let taps = seedling.root_tips().map(|p| self.cell(p));
            let demand = (0.27 + 2.6 * seedling.height) * (0.54 + 0.46 * activity);
            for cell in taps {
                self.columns[cell].demand += demand / 3.;
            }
            self.seedlings.push(taps);
        }

        let grid = patch.grid();
        for (index, column) in self
            .columns
            .iter_mut()
            .enumerate()
            .filter(|(_, c)| c.demand > 0.)
        {
            let x = index % self.side * WIDTH;
            let z = index / self.side * WIDTH;
            let width = WIDTH.min(grid - x);
            let height = WIDTH.min(grid - z);
            let mut available = Supply::default();
            let mut herbs = 0;
            for dz in 0..height {
                let first = (z + dz) * grid + x;
                for s in &soil[first..first + width] {
                    available.water += (s.water - 0.095).max(0.);
                    available.nitrogen += (s.nitrogen - 0.032).max(0.);
                    herbs += u32::from(s.shoots) + 2 * u32::from(s.flowers);
                }
            }
            let cells = (width * height) as f32;
            let area = (CELL_SIZE * WIDTH as f32).powi(2);
            let understory = 1.0 / (1.0 + herbs as f32 / cells * 0.14);
            let water = available.water / cells;
            let n = available.nitrogen / cells;
            let capacity = area * 9.0 * understory * cells / (WIDTH * WIDTH) as f32;
            // Even below the column's extraction limit, intersecting fine
            // roots encounter some of the same water and nutrient pockets.
            let share = |capacity: f32| {
                let pressure = column.demand / capacity;
                (1. / (1. + 0.055 * pressure)).min(1. / pressure)
            };
            column.share.water = unit(water / 0.40) * share(capacity);
            column.share.nitrogen = unit(n / 0.49) * share(capacity * 0.92);
            let water_taken = column.demand * column.share.water * (0.047 + 0.115 * activity);
            let n_taken = column.demand * column.share.nitrogen * (0.0018 + 0.0054 * activity);
            let w_fraction = unit(water_taken / available.water.max(0.00001));
            let n_fraction = unit(n_taken / available.nitrogen.max(0.00001));
            for dz in 0..height {
                let first = (z + dz) * grid + x;
                for s in &mut soil[first..first + width] {
                    s.water -= (s.water - 0.095).max(0.) * w_fraction;
                    s.nitrogen -= (s.nitrogen - 0.032).max(0.) * n_fraction;
                }
            }
        }
    }

    pub fn tree(&self, index: usize) -> Supply {
        let claim = &self.trees[index];
        let mut supply = Supply::default();
        for &(cell, amount) in &claim.taps {
            let share = self.columns[cell].share;
            supply.water += share.water * amount;
            supply.nitrogen += share.nitrogen * amount;
        }
        supply.water = unit(supply.water / claim.demand.max(0.001));
        supply.nitrogen = unit(supply.nitrogen / claim.demand.max(0.001));
        supply
    }

    pub fn seedling(&self, index: usize) -> Supply {
        let mut supply = Supply::default();
        for cell in self.seedlings[index] {
            supply.water += self.columns[cell].share.water / 3.0;
            supply.nitrogen += self.columns[cell].share.nitrogen / 3.0;
        }
        supply
    }
}

#[derive(Clone, Copy)]
struct Crown {
    pos: Point,
    id: u32,
    radius: f32,
    height: f32,
    opacity: f32,
}

pub(super) struct Canopies {
    side: usize,
    half: f32,
    buckets: Vec<Vec<Crown>>,
}

impl Canopies {
    pub const EMPTY: Self = Self {
        side: 0,
        half: 0.,
        buckets: Vec::new(),
    };

    fn coord(&self, p: f32) -> usize {
        (((p + self.half) / (2.0 * self.half) * self.side as f32) as usize).min(self.side - 1)
    }

    pub fn rebuild(&mut self, patch: PatchSize, plants: &[WoodyPlant]) {
        self.half = patch.half_width();
        self.side = patch.grid().div_ceil(8);
        self.buckets.resize_with(self.side * self.side, Vec::new);
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        for tree in plants.iter().filter(|t| t.dead_days == 0 && t.foliage > 0.) {
            let height = tree.top.y;
            let radius = 0.10 + tree.breadth2.sqrt();
            let leaves_per_area = if tree.kind == Kind::Yew { 600. } else { 110. };
            let opacity = unit(tree.foliage / (leaves_per_area * radius * radius + 1.0));
            let crown = Crown {
                pos: tree.crown,
                radius,
                id: tree.id,
                height,
                opacity,
            };
            for z in self.coord(crown.pos.z - radius)..=self.coord(crown.pos.z + radius) {
                for x in self.coord(crown.pos.x - radius)..=self.coord(crown.pos.x + radius) {
                    self.buckets[z * self.side + x].push(crown);
                }
            }
        }
    }

    pub fn light(&self, pos: Point, own_id: u32) -> f32 {
        let mut light = 1.;
        for c in &self.buckets[self.coord(pos.z) * self.side + self.coord(pos.x)] {
            if c.id == own_id || pos.y >= c.height {
                continue;
            }
            let r2 = (pos.x - c.pos.x).powi(2) + (pos.z - c.pos.z).powi(2);
            let overlap = unit(1. - r2 / c.radius.powi(2));
            light *= 1.
                - 0.89 * c.opacity * overlap * unit((c.height - pos.y) / (0.35 * c.height + 0.05));
        }
        light
    }
}
