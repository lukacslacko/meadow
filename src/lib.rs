#[cfg(target_os = "macos")]
mod desktop;
mod ecosystem;
mod snow;
mod woody;

use ecosystem::{Birth, Day, Region, REGION_ROWS};

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

const CELL_SIZE: f32 = 0.12;
const SMALL_CELL_COUNT: usize = 400;
const TAU: f32 = core::f32::consts::TAU;
const SUMMARY_SIZE: usize = 43;
const SOW_BATCH: usize = 500;

const SEED: u8 = 0;
const SEEDLING: u8 = 1;
const GROWING: u8 = 2;
const FLOWERING: u8 = 3;
const SEEDING: u8 = 4;
const DRY: u8 = 5;
const DORMANT: u8 = 6;
const AIRBORNE: u8 = 7;
const HEADING: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchSize {
    Small,
    Large,
    Woodland,
    Meadow24,
    Meadow36,
}

impl PatchSize {
    pub const fn grid(self) -> usize {
        match self {
            Self::Small => 20,
            Self::Large => 50,
            Self::Woodland => 100,
            Self::Meadow24 => 200,
            Self::Meadow36 => 300,
        }
    }

    const fn cells(self) -> usize {
        self.grid() * self.grid()
    }

    const fn half_width(self) -> f32 {
        self.grid() as f32 * CELL_SIZE * 0.5
    }

    pub const fn from_grid(grid: u32) -> Self {
        match grid {
            20 => Self::Small,
            100 => Self::Woodland,
            200 => Self::Meadow24,
            300 => Self::Meadow36,
            _ => Self::Large,
        }
    }

    const fn capacity(self) -> usize {
        6200 * self.cells() / SMALL_CELL_COUNT
    }

    fn cell(self, x: f32, z: f32) -> usize {
        let half = self.half_width();
        let grid = self.grid();
        let to_grid = |v| (((v + half) / CELL_SIZE) as usize).min(grid - 1);
        to_grid(x) + to_grid(z) * grid
    }

    fn contains(self, x: f32, z: f32) -> bool {
        self.inside_margin(x, z, 0.015)
    }

    fn inside_margin(self, x: f32, z: f32, margin: f32) -> bool {
        let half = self.half_width();
        let corner = half * 0.9;
        let u = (x.abs() - corner).max(0.);
        let v = (z.abs() - corner).max(0.);
        u * u + v * v <= (half - corner - margin).powi(2)
    }
}

fn unit(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn sine(x: f32) -> f32 {
    let mut x = x % TAU;
    if x > core::f32::consts::PI {
        x -= TAU;
    }
    if x < -core::f32::consts::PI {
        x += TAU;
    }
    let a = 1.273_239_5 * x - 0.405_284_73 * x * x.abs();
    0.225 * (a * a.abs() - a) + a
}

fn daylight_hours(day: u32) -> f32 {
    let orbit = (day % 365) as f32 / 365.0;
    12.0 + 3.8 * sine((orbit - 0.218) * TAU)
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    fn disk(&mut self, r: f32) -> (f32, f32) {
        let angle = self.next() * TAU;
        let d = dmax(self.next(), self.next()) * r;
        (sine(angle + TAU * 0.25) * d, sine(angle) * d)
    }
}

fn dmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

type Genome = [f32; 4]; // Drought tolerance, growth rate, mature height, pigment.

#[derive(Clone, Copy)]
struct Plant {
    x: f32,
    z: f32,
    height: f32,
    health: f32,
    biomass: f32,
    development: f32,
    cold_load: f32,
    greenness: f32,
    kind: u8,
    stage: u8,
    age: u16,
    phase_age: u16,
    // Remains of the last inflorescence, independent of the living rosette.
    stalk_cm: u8,
    weathering: u8,
    generation: u16,
    cell: u32,
    origin: u8,
    id: u32,
    parent: u32,
    genes: Genome,
    pollen: Genome,
    pollinated: bool,
}

impl Plant {
    const EMPTY: Self = Self {
        x: 0.0,
        z: 0.0,
        height: 0.0,
        health: 0.0,
        biomass: 0.0,
        development: 0.0,
        cold_load: 0.0,
        greenness: 0.0,
        kind: 0,
        stage: SEED,
        age: 0,
        phase_age: 0,
        stalk_cm: 0,
        weathering: 0,
        generation: 0,
        cell: 0,
        origin: 0,
        id: 0,
        parent: 0,
        genes: [0.0; 4],
        pollen: [0.0; 4],
        pollinated: false,
    };

    fn alive(&self) -> bool {
        matches!(
            self.stage,
            SEEDLING | GROWING | HEADING | FLOWERING | SEEDING | DORMANT
        )
    }

    fn change(&mut self, stage: u8) {
        if self.kind != 0 {
            if stage == FLOWERING {
                self.stalk_cm = 0;
                self.weathering = 0;
            } else if matches!(self.stage, FLOWERING | SEEDING) && stage != SEEDING {
                self.stalk_cm = (100. * self.height).round() as u8;
                self.weathering = 0;
            }
        }
        self.stage = stage;
        self.phase_age = 0;
        self.development = 0.0;
    }

    fn weather_stalk(&mut self, exposure: f32, depth: f32) {
        let load = unit(100. * depth / f32::from(self.stalk_cm));
        let fragility = (self.id.wrapping_mul(2654435761) >> 24) as f32 / 255.;
        let wear = (exposure + 4. * load) * (0.78 + 0.9 * fragility);
        self.weathering = self.weathering.saturating_add((wear as u8).max(1));
    }

    fn heading_progress(&self) -> f32 {
        unit(self.development / (6.8 + 2.8 * (1.0 - self.genes[1])))
    }

    fn die(&mut self, soil: &mut Soil) {
        self.change(DRY);
        soil.litter += self.biomass * 0.13;
        self.biomass *= 0.87;
    }
}

#[derive(Clone, Copy)]
struct Soil {
    water: f32,
    nitrogen: f32,
    humus: f32,
    litter: f32,
    fungi: f32,
    bacteria: f32,
    worms: f32,
    shade: f32,
    obstruction: f32,
    shoots: u16,
    flowers: u16,
    daisies: u16,
    canopy: f32,
    snow: snow::Snowpack,
    snow_exposure: f32,
}

impl Soil {
    const BASE: Self = Self {
        water: 0.49,
        nitrogen: 0.65,
        humus: 0.19,
        litter: 0.03,
        fungi: 0.34,
        bacteria: 0.39,
        worms: 0.08,
        shade: 0.0,
        obstruction: 0.0,
        shoots: 0,
        flowers: 0,
        daisies: 0,
        canopy: 0.0,
        snow: snow::Snowpack::EMPTY,
        snow_exposure: 1.0,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Conditions {
    pub rainfall: f32,
    pub sunlight: f32,
    pub temperature: f32,
    pub bees: f32,
}

impl Conditions {
    pub const STANDARD: Self = Self {
        rainfall: 0.62,
        sunlight: 0.76,
        temperature: 13.0,
        bees: 0.58,
    };
}

// Display sampling never enters an ecological update or consumes its RNG.
#[derive(Clone, Copy)]
struct DisplayView {
    x: f32,
    z: f32,
    selected: u32,
}
impl DisplayView {
    const OVERVIEW: Self = Self {
        x: f32::NAN,
        z: f32::NAN,
        selected: 0,
    };
    fn visible(self, x: f32, z: f32, id: u32, fraction: f32) -> bool {
        if fraction >= 1. || id == self.selected {
            return true;
        }
        let dist2 = (x - self.x).powi(2) + (z - self.z).powi(2);
        let near = if dist2 < 36. {
            unit((36. - dist2) / 24.)
        } else {
            0.
        };
        let hash = (id ^ (id >> 16)).wrapping_mul(0x7feb352d);
        let hash = (hash ^ (hash >> 15)).wrapping_mul(0x846ca68b);
        (((hash ^ (hash >> 16)) >> 8) as f32) < (fraction + near * (1. - fraction)) * 16_777_216.
    }
}

pub struct World {
    patch: PatchSize,
    regions: Vec<Region>,
    dispersal: Vec<Birth>,
    plant_count: usize,
    soil: Vec<Soil>,
    previous_water: Vec<f32>,
    view: DisplayView,
    flowering: Vec<(usize, usize)>,
    flower_patches: Vec<[Vec<usize>; 2]>,
    woody: woody::WoodyPlants,
    next_id: u32,
    rng: Rng,
    weather_rng: Rng,
    conditions: Conditions,
    day: u32,
    rain: f32,
    snowfall: f32,
    sun: f32,
    daylight: f32,
    temp: f32,
    temperature_anomaly: f32,
    wind: f32,
    wet_days: u8,
    bee_visits: u16,
    last_bee: [f32; 2],
    last_bee_height: f32,
    last_bird: [f32; 2],
    bird: bool,
    germinated: u32,
    dead: u32,
    fallen: u32,
    cloned: u32,
    pollinations: u32,
    recycled: f32,
    picked: u32,
}

impl World {
    const EMPTY: Self = Self {
        patch: PatchSize::Small,
        regions: Vec::new(),
        dispersal: Vec::new(),
        plant_count: 0,
        soil: Vec::new(),
        previous_water: Vec::new(),
        view: DisplayView::OVERVIEW,
        flowering: Vec::new(),
        flower_patches: Vec::new(),
        woody: woody::WoodyPlants::EMPTY,
        next_id: 1,
        rng: Rng(1),
        weather_rng: Rng(1),
        conditions: Conditions::STANDARD,
        day: 156,
        rain: 0.0,
        snowfall: 0.0,
        daylight: 15.6,
        temperature_anomaly: 0.0,
        sun: 0.81,
        temp: 22.0,
        wind: 0.25,
        wet_days: 0,
        bee_visits: 0,
        last_bee: [0.0; 2],
        last_bee_height: 0.0,
        last_bird: [0.0; 2],
        bird: false,
        germinated: 0,
        dead: 0,
        fallen: 0,
        cloned: 0,
        pollinations: 0,
        recycled: 0.0,
        picked: 0,
    };

    pub fn new(patch: PatchSize) -> Self {
        Self {
            patch,
            regions: (0..patch.grid().div_ceil(REGION_ROWS))
                .map(|_| Region::new())
                .collect(),
            soil: vec![Soil::BASE; patch.cells()],
            previous_water: vec![0.0; patch.cells()],
            ..Self::EMPTY
        }
    }

    fn reset_ground(&mut self, seed: u32, litter: f32) {
        self.plant_count = 0;
        self.view = DisplayView::OVERVIEW;
        for (index, region) in self.regions.iter_mut().enumerate() {
            region.reset(seed ^ (index as u32 + 1).wrapping_mul(0x9e37_79b9));
        }
        self.flowering.clear();
        self.next_id = 1;
        self.rng = Rng::new(seed);
        self.weather_rng = Rng::new(seed ^ 0x83d2_f491);
        self.day = 156;
        self.rain = 0.0;
        self.snowfall = 0.0;
        self.wind = 0.25;
        self.wet_days = 0;
        self.bee_visits = 0;
        self.last_bee = [0.0; 2];
        self.last_bee_height = 0.0;
        self.last_bird = [0.0; 2];
        self.bird = false;
        self.germinated = 0;
        self.dead = 0;
        self.fallen = 0;
        self.cloned = 0;
        self.pollinations = 0;
        self.recycled = 0.0;
        self.picked = 0;
        self.temp = self.conditions.temperature + 8.5;
        self.temperature_anomaly = 0.0;
        self.sun = self.conditions.sunlight;
        self.daylight = daylight_hours(self.day);
        let grid = self.patch.grid();
        let half = self.patch.half_width();
        for (i, soil) in self.soil.iter_mut().enumerate() {
            *soil = Soil::BASE;
            soil.litter = litter;
            soil.water += (self.rng.next() - 0.5) * 0.21;
            soil.nitrogen += (self.rng.next() - 0.5) * 0.31;
            soil.worms *= 0.2 + self.rng.next() * 1.6;
            let x = (i % grid) as f32 * CELL_SIZE + 0.5 * CELL_SIZE - half;
            let z = (i / grid) as f32 * CELL_SIZE + 0.5 * CELL_SIZE - half;
            soil.snow_exposure = snow::solar_exposure(x, z, half, seed);
        }
    }

    pub fn reset_empty(&mut self, seed: u32) {
        self.reset_ground(seed, 0.0);
        self.woody.reset(seed, false, self.patch);
    }

    pub fn reset(&mut self, seed: u32) {
        self.reset_ground(seed, Soil::BASE.litter);
        self.woody.reset(seed, true, self.patch);
        let cells = self.patch.cells();
        let half = self.patch.half_width();
        let grasses = if self.patch.grid() >= 100 { 1650 } else { 2450 };
        for _ in 0..(grasses * cells / SMALL_CELL_COUNT) {
            let x = (self.rng.next() * 2.0 - 1.0) * half;
            let z = (self.rng.next() * 2.0 - 1.0) * half;
            let canopy = 0.79 + 0.14 * sine(x * 11.0 + z * 7.0) + 0.1 * sine(z * 12.0 - x * 4.0);
            let under_canopy = self.patch.grid() >= 100 && self.woody.sheltered_ground(x, z);
            if self.rng.next() < canopy * if under_canopy { 0.43 } else { 1.0 } {
                self.initial(0, x, z);
            }
        }
        let groups = [
            (1, -0.55, 0.58, 23),
            (1, 0.61, -0.44, 28),
            (1, 0.74, 0.64, 9),
            (1, -0.8, -0.59, 12),
            (2, -0.27, -0.43, 22),
            (2, 0.46, 0.5, 19),
            (2, -0.86, 0.78, 12),
            (2, 0.84, -0.78, 7),
        ];
        if self.patch == PatchSize::Small {
            for (kind, x, z, count) in groups {
                self.initial_group(kind, x, z, count, 0.37);
            }
        } else {
            let groups = if self.patch.grid() >= 100 {
                70 * cells / 10_000
            } else {
                32
            };
            for i in 0..groups {
                let x = (self.rng.next() * 2.0 - 1.0) * (half - 0.28);
                let z = (self.rng.next() * 2.0 - 1.0) * (half - 0.28);
                let count = 16 + (self.rng.next() * 22.0) as usize;
                let radius = 0.28 + self.rng.next() * 0.36;
                self.initial_group(1 + (i % 2) as u8, x, z, count, radius);
            }
        }
        for i in 0..(300 * cells / SMALL_CELL_COUNT) {
            let x = (self.rng.next() * 2.0 - 1.0) * half;
            let z = (self.rng.next() * 2.0 - 1.0) * half;
            let kind = if i % 5 == 0 { 1 + (i % 2) as u8 } else { 0 };
            let genes = self.wild_genome(kind);
            self.spawn(kind, SEED, x, z, genes, 0, 0, 0);
        }
    }

    fn initial_group(&mut self, kind: u8, x: f32, z: f32, count: usize, radius: f32) {
        for _ in 0..count {
            let (dx, dz) = self.rng.disk(radius);
            self.initial(kind, x + dx, z + dz);
        }
    }

    fn wild_genome(&mut self, kind: u8) -> Genome {
        let base = match kind {
            0 => [0.49, 0.57, 0.47, 0.42],
            1 => [0.46, 0.54, 0.64, 0.45],
            _ => [0.56, 0.46, 0.48, 0.55],
        };
        base.map(|value| unit(value + (self.rng.next() - 0.5) * 0.53))
    }

    fn initial(&mut self, kind: u8, x: f32, z: f32) {
        if !self.patch.contains(x, z) {
            return;
        }
        let genes = self.wild_genome(kind);
        let choice = self.rng.next();
        let stage = if kind == 0 {
            if choice < 0.06 {
                FLOWERING
            } else if choice > 0.94 {
                DRY
            } else {
                GROWING
            }
        } else if choice < 0.7 {
            FLOWERING
        } else {
            GROWING
        };
        let Some((region, index)) = self.spawn(kind, stage, x, z, genes, 0, 0, 0) else {
            return;
        };
        let plant = &mut self.regions[region].plants[index];
        plant.height = mature_height(kind, genes[2]) * (0.40 + self.rng.next() * 0.62);
        if stage == FLOWERING && kind != 0 {
            plant.height = mature_height(kind, genes[2]) * (0.77 + self.rng.next() * 0.30);
        }
        plant.health = 0.80 + self.rng.next() * 0.20;
        plant.biomass = (0.60 + self.rng.next() * 0.6) * if kind == 0 { 0.33 } else { 0.65 };
        plant.age = 26 + (self.rng.next() * 109.0) as u16;
        plant.phase_age = if stage == DRY {
            18
        } else {
            (self.rng.next() * 8.0) as u16
        };
        plant.development = plant.phase_age as f32 * 0.7;
        if stage == DRY {
            plant.greenness = 0.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn(
        &mut self,
        kind: u8,
        stage: u8,
        x: f32,
        z: f32,
        genes: Genome,
        parent: u32,
        generation: u16,
        origin: u8,
    ) -> Option<(usize, usize)> {
        // Leave room for one hand-sown batch even when natural seed rain has
        // filled the patch. Sown plants compete normally once on the ground.
        let limit = self.patch.capacity() + if origin == 2 { SOW_BATCH } else { 0 };
        if self.plant_count >= limit || !self.patch.contains(x, z) {
            return None;
        }
        let cell = self.patch.cell(x, z);
        let region = cell / (self.patch.grid() * REGION_ROWS);
        let plants = &mut self.regions[region].plants;
        let index = plants.len();
        plants.push(Plant {
            x,
            z,
            cell: cell as u32,
            kind,
            stage,
            genes,
            id: self.next_id,
            parent,
            generation,
            origin,
            health: 1.0,
            greenness: 1.0,
            ..Plant::EMPTY
        });
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.plant_count += 1;
        Some((region, index))
    }

    fn plants(&self) -> impl Iterator<Item = &Plant> {
        self.regions.iter().flat_map(|region| &region.plants)
    }

    pub fn sow(&mut self, kind: u8, x: f32, z: f32, amount: u32, genes: Genome) -> usize {
        if let Some(species) = woody::Kind::from_seed_kind(kind) {
            return self.woody.sow(species, x, z, amount, genes, self.patch);
        }
        let before = self.plant_count;
        let kind = kind.min(2);
        let amount = amount.min(SOW_BATCH as u32);
        let placed = x.is_finite() && z.is_finite();
        let half = self.patch.half_width() - 0.05;
        for i in 0..amount {
            let (x, z) = if i == 0 && placed {
                (x, z)
            } else if placed {
                let (dx, dz) = self.rng.disk(0.15);
                (x + dx, z + dz)
            } else {
                (
                    (self.rng.next() * 2.0 - 1.0) * half,
                    (self.rng.next() * 2.0 - 1.0) * half,
                )
            };
            let offspring = genes.map(|g| unit(g + (self.rng.next() - 0.5) * 0.11));
            self.spawn(kind, AIRBORNE, x, z, offspring, 0, 0, 2);
        }
        self.plant_count - before
    }

    pub fn set_conditions(&mut self, conditions: Conditions) {
        self.conditions = conditions;
    }

    pub fn advance(&mut self, days: u32) {
        for _ in 0..days {
            self.tick(false);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn advance_in_pool(&mut self, days: u32, pool: &rayon::ThreadPool) {
        if pool.current_num_threads() == 1 {
            self.advance(days);
        } else {
            pool.install(|| {
                for _ in 0..days {
                    self.tick(true);
                }
            });
        }
    }

    fn weather(&mut self) {
        let phase = (self.day % 365) as f32 / 365.0;
        let warm = sine((phase - 0.295) * TAU);
        self.daylight = daylight_hours(self.day);
        let roll = self.weather_rng.next();
        let chance = self.conditions.rainfall * (0.40 + 0.07 * sine(phase * TAU * 2.0));
        let recurrence = if self.wet_days > 0 { 0.12 } else { 0.0 };
        let precipitation = if roll < chance + recurrence * self.conditions.rainfall {
            (1.0 + self.weather_rng.next() * 13.0) * self.conditions.rainfall / 0.62
        } else {
            0.0
        };
        self.wet_days = if precipitation > 0.0 {
            self.wet_days.saturating_add(1)
        } else {
            0
        };
        self.sun = self.conditions.sunlight
            * (self.daylight / 15.8)
            * if precipitation > 0.0 {
                0.51
            } else {
                0.85 + self.weather_rng.next() * 0.15
            };
        self.temperature_anomaly =
            self.temperature_anomaly * 0.66 + (self.weather_rng.next() - 0.5) * 6.0;
        self.temp = self.conditions.temperature + 11.5 * warm + self.temperature_anomaly
            - precipitation * 0.12;
        (self.rain, self.snowfall) = snow::split(precipitation, self.temp);
        self.wind = unit(0.08 + self.weather_rng.next() * 0.65 + precipitation * 0.011);
    }

    fn pollinate(&mut self) {
        self.bee_visits = 0;
        if self.temp < 10.0 || self.rain > 1.9 || self.conditions.bees <= 0.0 {
            return;
        }
        let meadow = self.flowering.len();
        let count = meadow + self.woody.flower_census();
        if count == 0 {
            return;
        }
        // Visiting insects often work several flowers of one species in the
        // same stand. Build local forage patches only on suitable flying days.
        let side = self.patch.grid().div_ceil(12);
        self.flower_patches
            .resize_with(side * side, Default::default);
        for patch in &mut self.flower_patches {
            for flowers in patch {
                flowers.clear();
            }
        }
        for (index, &(r, i)) in self.flowering.iter().enumerate() {
            let p = &self.regions[r].plants[i];
            let cell = p.cell as usize;
            let bin = cell / self.patch.grid() / 12 * side + cell % self.patch.grid() / 12;
            self.flower_patches[bin][p.kind as usize - 1].push(index);
        }
        let area_ratio = self.patch.cells() as f32 / SMALL_CELL_COUNT as f32;
        let visitors = (self.conditions.bees * (2.8 * area_ratio) + self.rng.next()) as usize;
        for _ in 0..visitors {
            let mut previous = [None, None];
            let mut rose_pollen = None;
            let mut last_patch: Option<(usize, usize, usize)> = None;
            let visits = 2 + (self.rng.next() * 8.0) as usize;
            for _ in 0..visits {
                let mut choice = (self.rng.next() * count as f32) as usize;
                if choice < meadow {
                    if let Some((bin, species, prior)) = last_patch {
                        let group = &self.flower_patches[bin][species];
                        if group.len() >= 2 && self.rng.next() < 0.72 {
                            let mut slot = (self.rng.next() * (group.len() - 1) as f32) as usize;
                            if group[slot] == prior {
                                slot = group.len() - 1;
                            }
                            choice = group[slot];
                        }
                    }
                }
                if choice >= meadow {
                    last_patch = None;
                    let ([x, y, z], pollinated) =
                        self.woody.visit(choice - meadow, &mut rose_pollen);
                    self.bee_visits += 1;
                    self.pollinations += u32::from(pollinated);
                    self.last_bee = [x, z];
                    self.last_bee_height = y;
                    continue;
                }
                let (region, plant) = self.flowering[choice];
                let p = &mut self.regions[region].plants[plant];
                let k = (p.kind - 1) as usize;
                let cell = p.cell as usize;
                last_patch = Some((
                    cell / self.patch.grid() / 12 * side + cell % self.patch.grid() / 12,
                    k,
                    choice,
                ));
                if let Some((id, genes)) = previous[k] {
                    if p.id != id && !p.pollinated {
                        p.pollen = genes;
                        p.pollinated = true;
                        self.pollinations += 1;
                    }
                }
                previous[k] = Some((p.id, p.genes));
                self.bee_visits += 1;
                self.last_bee = [p.x, p.z];
                self.last_bee_height = p.height;
            }
        }
    }

    fn visit_bird(&mut self) {
        let grid = self.patch.grid();
        let cells = self.patch.cells();
        let half = self.patch.half_width();
        self.bird = false;
        if self.rain + self.snowfall >= 6.0 || self.temp <= 2.0 {
            return;
        }
        let areas = cells.div_ceil(10_000);
        let flyby_chance = 0.125 * cells as f32 / (areas * SMALL_CELL_COUNT) as f32;
        for _ in 0..areas {
            if self.rng.next() >= flyby_chance {
                continue;
            }
            let i = (self.rng.next() * cells as f32) as usize;
            if self.soil[i].worms > 0.035 {
                self.soil[i].worms -= 0.024;
                self.last_bird = [
                    ((i % grid) as f32 + 0.5) * CELL_SIZE - half,
                    ((i / grid) as f32 + 0.5) * CELL_SIZE - half,
                ];
                self.bird = true;
                self.picked += 1;
            }
        }
    }

    fn tick(&mut self, parallel: bool) {
        self.day += 1;
        self.weather();
        self.update_ecosystem(parallel);
    }

    fn update_ecosystem(&mut self, parallel: bool) {
        let span = self.patch.grid() * REGION_ROWS;
        // A small cover copy costs less than waking the entire pool.
        let distribute = parallel && self.patch.grid() > 100;
        #[cfg(not(target_arch = "wasm32"))]
        if distribute {
            self.regions
                .par_iter_mut()
                .zip(self.soil.par_chunks_mut(span))
                .zip(self.previous_water.par_chunks_mut(span))
                .enumerate()
                .for_each(|(i, ((region, soil), water))| {
                    region.prepare_ground(i * span, soil, water)
                });
        }
        if !distribute {
            for (i, ((region, soil), water)) in self
                .regions
                .iter_mut()
                .zip(self.soil.chunks_mut(span))
                .zip(self.previous_water.chunks_mut(span))
                .enumerate()
            {
                region.prepare_ground(i * span, soil, water);
            }
        }
        let mut wind_pollen = [0.0_f64; 4];
        let mut pollen_sources = 0;
        self.flowering.clear();
        for (i, region) in self.regions.iter().enumerate() {
            self.flowering
                .extend(region.census.flowers.iter().map(|&p| (i, p)));
            pollen_sources += region.census.donors;
            for (sum, genes) in wind_pollen.iter_mut().zip(region.census.pollen) {
                *sum += genes;
            }
        }
        self.visit_bird();
        self.pollinate();

        let rose_events = self.woody.step(
            self.patch,
            &mut self.soil,
            woody::Climate {
                temperature: self.temp,
                daylight: self.daylight,
                sunlight: self.sun,
                wind: self.wind,
                rain: self.rain,
            },
            parallel,
        );
        self.germinated += rose_events.germinated;
        self.pollinations += rose_events.pollinated;
        self.cloned += rose_events.cloned;
        self.fallen += rose_events.fallen;
        self.dead += rose_events.dead;

        let day = Day {
            patch: self.patch,
            water: &self.previous_water,
            temp: self.temp,
            daylight: self.daylight,
            sun: self.sun,
            rain: self.rain,
            snowfall: self.snowfall,
            wind: self.wind,
            wind_donor: (pollen_sources > 0)
                .then(|| wind_pollen.map(|sum| (sum / pollen_sources as f64) as f32)),
        };
        #[cfg(target_arch = "wasm32")]
        let _ = parallel;
        #[cfg(not(target_arch = "wasm32"))]
        if parallel {
            self.regions
                .par_iter_mut()
                .zip(self.soil.par_chunks_mut(span))
                .enumerate()
                .for_each(|(index, (region, soil))| region.advance(index * span, soil, &day));
        } else {
            for (index, (region, soil)) in self
                .regions
                .iter_mut()
                .zip(self.soil.chunks_mut(span))
                .enumerate()
            {
                region.advance(index * span, soil, &day);
            }
        }
        #[cfg(target_arch = "wasm32")]
        for (index, (region, soil)) in self
            .regions
            .iter_mut()
            .zip(self.soil.chunks_mut(span))
            .enumerate()
        {
            region.advance(index * span, soil, &day);
        }

        self.commit_births();
    }

    fn commit_births(&mut self) {
        let mut births = std::mem::take(&mut self.dispersal);
        for region in &mut self.regions {
            self.germinated += region.totals.germinated;
            self.dead += region.totals.dead;
            self.fallen += region.totals.fallen;
            self.recycled += region.totals.recycled;
            self.plant_count -= region.totals.removed;
            births.append(&mut region.births);
        }
        let capacity = self.patch.capacity();
        let space = capacity.saturating_sub(self.plant_count);
        if space > 0 && births.len() > space {
            // At saturation, seeds and rhizomes from every strip get an equal
            // chance, independent of which end of the field a worker updated.
            for i in (1..births.len()).rev() {
                let j = (self.rng.next() * (i + 1) as f32) as usize;
                births.swap(i, j);
            }
        }
        for birth in births.drain(..) {
            if self.plant_count >= capacity {
                break;
            }
            let cell = self.patch.cell(birth.x, birth.z);
            if birth.clone
                && (if birth.kind == 0 {
                    self.soil[cell].shoots >= 7
                } else {
                    self.soil[cell].daisies > 0
                        || self.soil[cell].flowers >= 2
                        || self.soil[cell].obstruction > 0.50
                })
            {
                continue;
            }
            let stage = if birth.clone { SEEDLING } else { AIRBORNE };
            let child = self.spawn(
                birth.kind,
                stage,
                birth.x,
                birth.z,
                birth.genes,
                birth.parent,
                birth.generation,
                birth.clone as u8,
            );
            if let Some((region, index)) = child {
                if birth.clone {
                    let plant = &mut self.regions[region].plants[index];
                    plant.height = 0.018;
                    plant.biomass = 0.026;
                    self.regions[region]
                        .record_clone(region * self.patch.grid() * REGION_ROWS, index);
                    self.soil[cell].shoots += u16::from(birth.kind == 0);
                    self.soil[cell].flowers += u16::from(birth.kind != 0);
                    self.soil[cell].daisies += u16::from(birth.kind == 1);
                    self.cloned += 1;
                }
            }
        }
        self.dispersal = births;
    }

    pub const PLANT_STRIDE: usize = 18;
    pub const SOIL_STRIDE: usize = 9;

    fn append_shrubs(&self, data: &mut Vec<f32>) {
        self.woody.append_view(data, self.patch, self.view);
    }

    fn display_capacity(&self) -> usize {
        if self.patch.grid() > 100 {
            self.plant_count.min(165_000)
        } else {
            self.plant_count
        }
    }

    fn append_plants(&self, data: &mut Vec<f32>) {
        let fraction = if self.patch.grid() > 100 {
            (118_000. / self.plant_count.max(1) as f32).min(1.)
        } else {
            1.
        };
        for p in self.plants() {
            if !self.view.visible(p.x, p.z, p.id, fraction) {
                continue;
            }
            data.extend_from_slice(&[
                p.x,
                p.z,
                p.height,
                p.kind as f32,
                p.stage as f32,
                p.age as f32,
                p.health,
                (p.id & 0x00ff_ffff) as f32,
                p.genes[0],
                p.genes[1],
                p.genes[2],
                p.genes[3],
                (p.parent & 0x00ff_ffff) as f32,
                p.generation as f32,
                if p.stage == HEADING {
                    p.heading_progress()
                } else if p.kind != 0 && matches!(p.stage, DRY | DORMANT) {
                    // Reuse the development channel while the crown is resting.
                    f32::from(u16::from_be_bytes([p.stalk_cm, p.weathering]))
                } else {
                    p.development
                },
                (u32::from(p.origin) | (p.id >> 24) << 2 | (p.parent >> 24) << 10) as f32,
                p.biomass,
                p.greenness,
            ]);
        }
    }

    fn append_soil(&self, data: &mut Vec<f32>) {
        for v in &self.soil {
            data.extend_from_slice(&[
                v.water,
                v.humus,
                v.fungi,
                v.bacteria,
                v.worms,
                v.nitrogen,
                v.shade,
                v.obstruction,
                v.snow.depth(),
            ]);
        }
    }

    pub fn summary(&self) -> [f32; SUMMARY_SIZE] {
        let mut v = [0.0; SUMMARY_SIZE];
        v[0] = self.day as f32;
        v[1] = self.rain;
        v[41] = self.snowfall;
        v[2] = self.sun;
        v[3] = self.temp;
        v[4] = self.wind;
        v[5] = self.bee_visits as f32;
        for p in self.plants() {
            if p.alive() {
                v[6 + p.kind as usize] += 1.0;
            }
            if p.stage == FLOWERING && p.kind > 0 {
                v[9] += 1.0;
            }
            if p.stage == SEED || p.stage == AIRBORNE {
                v[10] += 1.0;
            }
            if p.stage == DRY {
                v[11] += 1.0;
            }
            if p.alive() {
                v[30] += p.genes[0];
                v[31] += 1.0;
            }
        }
        if v[31] > 0.0 {
            v[30] /= v[31];
        }
        for soil in &self.soil {
            v[12] += soil.water;
            v[13] += soil.humus;
            v[14] += soil.litter;
            v[15] += soil.fungi;
            v[16] += soil.bacteria;
            v[17] += soil.worms * 0.36;
            v[29] += soil.nitrogen;
            v[42] += soil.snow.depth();
        }
        for i in [12, 13, 15, 16, 29, 42] {
            v[i] /= self.patch.cells() as f32;
        }
        v[18] = self.germinated as f32;
        v[19] = self.dead as f32;
        v[20] = self.fallen as f32;
        v[21] = self.cloned as f32;
        v[22] = self.pollinations as f32;
        v[23] = self.recycled;
        v[24] = self.picked as f32;
        v[25..27].copy_from_slice(&self.last_bee);
        v[27..29].copy_from_slice(&self.last_bird);
        if !self.bird {
            v[27] = 100.0;
        }
        v[32] = self.daylight;
        v[33] = self.last_bee_height;
        let rose = self.woody.totals();
        v[34] = rose.plants[0] as f32;
        v[39] = rose.plants[1] as f32;
        v[40] = rose.plants[2] as f32;
        v[35] = rose.leaves as f32;
        v[36] = rose.branches as f32;
        v[37] = rose.hips as f32;
        v[38] = rose.roots as f32;
        v[9] += rose.flowers as f32;
        v[10] += rose.seeds as f32;
        v
    }
}

fn mature_height(kind: u8, height_gene: f32) -> f32 {
    match kind {
        0 => 0.138 + height_gene * 0.26,
        1 => 0.27 + height_gene * 0.39,
        _ => 0.18 + height_gene * 0.32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spent_stalk_survives_regrowth_and_weathers_under_snow() {
        let mut daisy = Plant {
            kind: 1,
            id: 71,
            stage: SEEDING,
            height: 0.47,
            ..Plant::EMPTY
        };
        daisy.change(GROWING);
        daisy.height = 0.12;
        daisy.change(DORMANT);
        assert_eq!(daisy.stalk_cm, 47);
        let mut exposed = daisy;
        for _ in 0..14 {
            daisy.weather_stalk(1.2, 0.);
            exposed.weather_stalk(2.1, 0.28);
        }
        assert!(exposed.weathering > daisy.weathering);
        assert_eq!(daisy.height, 0.12);
        daisy.change(GROWING);
        daisy.change(FLOWERING);
        assert_eq!((daisy.stalk_cm, daisy.weathering), (0, 0));
    }

    fn phenology_for_date(day: u32) -> Vec<(u32, u8, u32, u32)> {
        let mut world = World::new(PatchSize::Small);
        world.reset(87236419);
        world.day = day;
        for (temperature, daylight) in [(17.0, 13.1), (-2.0, 9.6), (19.0, 12.7)] {
            world.temp = temperature;
            world.daylight = daylight;
            world.sun = 0.61;
            world.rain = 4.0;
            for _ in 0..24 {
                world.update_ecosystem(false);
            }
        }
        world
            .plants()
            .map(|p| (p.id, p.stage, p.height.to_bits(), p.greenness.to_bits()))
            .collect()
    }

    #[test]
    fn equal_environment_produces_equal_plants_on_different_dates() {
        assert_eq!(phenology_for_date(15), phenology_for_date(292));
    }

    #[test]
    fn snow_delays_infiltration_and_a_reset_clears_the_pack() {
        let mut freezing = World::new(PatchSize::Small);
        let mut liquid = World::new(PatchSize::Small);
        for world in [&mut freezing, &mut liquid] {
            world.reset_empty(87236419);
            world.temp = -5.0;
        }
        freezing.snowfall = 12.0;
        liquid.rain = 12.0;
        freezing.update_ecosystem(false);
        liquid.update_ecosystem(false);
        assert!(freezing.summary()[42] > 0.12);
        assert_eq!(liquid.summary()[42], 0.0);
        assert!(liquid.summary()[12] - freezing.summary()[12] > 0.10);

        freezing.snowfall = 0.0;
        freezing.temp = 12.0;
        let previously = freezing.summary()[12];
        freezing.update_ecosystem(false);
        assert_eq!(freezing.summary()[42], 0.0);
        assert!(freezing.summary()[12] - previously > 0.10);

        freezing.temp = -5.0;
        freezing.snowfall = 12.0;
        freezing.update_ecosystem(false);
        freezing.reset_empty(87236419);
        assert_eq!(freezing.summary()[41..43], [0.0, 0.0]);
    }

    #[test]
    fn grass_heads_develop_over_several_days_before_pollen_release() {
        let mut world = World::new(PatchSize::Small);
        world.reset_empty(87236419);
        world.temp = 23.0;
        world.daylight = 15.5;
        world.sun = 0.88;
        let genes = [0.6, 0.66, 0.51, 0.5];
        let (region, slot) = world.spawn(0, HEADING, 0.0, 0.0, genes, 0, 0, 0).unwrap();
        let p = &mut world.regions[region].plants[slot];
        p.height = mature_height(0, genes[2]);
        p.biomass = 0.4;
        let mut phases = Vec::new();
        for _ in 0..20 {
            for soil in &mut world.soil {
                soil.water = 0.68;
            }
            world.update_ecosystem(false);
            let p = world.plants().next().unwrap();
            if p.stage == FLOWERING {
                break;
            }
            assert_eq!(p.stage, HEADING);
            assert!(p.alive());
            phases.push(p.heading_progress());
        }
        assert_eq!(world.plants().next().unwrap().stage, FLOWERING);
        assert!(phases.len() >= 6);
        assert!(phases.iter().any(|p| (0.12..0.42).contains(p)));
        assert!(phases.iter().any(|p| (0.48..0.93).contains(p)));
        assert!(phases.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn cold_acclimation_varies_between_plants_and_warmth_restarts_growth() {
        let mut world = World::new(PatchSize::Small);
        world.rng = Rng::new(87236419);
        world.temp = -0.5;
        world.daylight = 10.0;
        world.rain = 1.8;
        for i in 0..12 {
            let kind = if i % 2 == 0 { 0 } else { 1 };
            let vigor = i as f32 / 11.0;
            let (region, index) = world
                .spawn(
                    kind,
                    GROWING,
                    i as f32 * 0.16 - 0.9,
                    0.0,
                    [0.5, vigor, 0.5, 0.5],
                    0,
                    0,
                    0,
                )
                .unwrap();
            world.regions[region].plants[index].height = 0.28;
            world.regions[region].plants[index].biomass = 0.30;
        }
        let count = |world: &World, stage| world.plants().filter(|p| p.stage == stage).count();
        world.update_ecosystem(false);
        assert_eq!(count(&world, DORMANT), 0);
        assert!(world.plants().next().unwrap().height > 0.27);

        for _ in 0..8 {
            world.update_ecosystem(false);
        }
        assert!((1..12).contains(&count(&world, DORMANT)));
        assert!(world.plants().next().unwrap().height > 0.16);

        world.temp = 19.0;
        for _ in 0..24 {
            world.update_ecosystem(false);
        }
        assert!(count(&world, GROWING) + count(&world, FLOWERING) >= 10);
    }

    #[test]
    fn sowing_and_bee_activity_do_not_change_weather() {
        fn weather_with(intervention: bool) -> Vec<[f32; 5]> {
            let mut world = World::new(PatchSize::Small);
            world.reset(87236419);
            if intervention {
                world.sow(2, 0.02, 0.03, 75, [0.5; 4]);
                world.conditions.bees = 0.0;
            }
            (0..35)
                .map(|_| {
                    world.tick(false);
                    [
                        world.temp,
                        world.rain,
                        world.sun,
                        world.wind,
                        world.daylight,
                    ]
                })
                .collect()
        }
        assert_eq!(weather_with(false), weather_with(true));
    }

    #[test]
    fn an_empty_patch_stays_bare_until_sown() {
        let seed = 87236419;
        let mut world = World::new(PatchSize::Small);
        world.reset(seed);
        assert!(world.summary()[6] > 0.0);
        assert!(world.summary()[10] > 0.0);

        world.set_conditions(Conditions {
            rainfall: 0.81,
            ..Conditions::STANDARD
        });
        world.reset_empty(seed);
        assert_eq!(world.conditions.rainfall, 0.81);
        assert_eq!(world.summary()[14], 0.0);
        assert!(world.summary()[13] > 0.0);
        world.advance(20);
        assert!(world.plant_count == 0);
        assert_eq!(world.summary()[6..12], [0.0; 6]);

        world.sow(0, 0.02, 0.02, 12, [0.60, 0.80, 0.55, 0.50]);
        world.advance(1);
        assert_eq!(world.fallen, 12);
        world.advance(85);
        assert!(world.germinated > 0);
        assert!(world.cloned > 0);
        assert!(world.summary()[6] > 0.0);

        world.reset(seed);
        assert!(world.summary()[7] > 0.0);
        assert!(world.summary()[8] > 0.0);
        assert_eq!(world.germinated, 0);
    }

    #[test]
    fn large_patch_simulates_and_samples_ground_outside_the_old_boundary() {
        let mut world = World::new(PatchSize::Large);
        world.reset_empty(87236419);
        assert_eq!(world.soil.len(), 2500);
        assert_eq!(world.patch.capacity(), 38_750);

        world.sow(0, 2.7, -2.7, 8, [0.7, 0.9, 0.5, 0.5]);
        assert_eq!(world.plant_count, 8);
        assert_eq!(
            world.plants().find(|plant| plant.id == 1).unwrap().cell as usize,
            2 * 50 + 47
        );
        assert!(world.plants().all(|plant| plant.x > 2.5 && plant.z < -2.5));
        world.advance(90);
        assert!(world.plants().any(|plant| plant.alive() && plant.x > 2.0));
        assert!(world.cloned > 0);
    }

    #[test]
    fn rose_canopy_roots_and_low_stems_change_the_meadow() {
        let seed = 87236419;
        let mut roses = World::new(PatchSize::Large);
        let mut meadow = World::new(PatchSize::Large);
        roses.reset(seed);
        meadow.reset(seed);
        meadow.woody.reset(seed, false, PatchSize::Large);
        let initial = roses.woody.totals();
        assert!(initial.branches > 20 && initial.roots > 20 && initial.leaves > 100);
        roses.advance(1);
        meadow.advance(1);

        assert!(roses.soil.iter().any(|soil| soil.obstruction > 0.10));
        assert!(roses
            .soil
            .iter()
            .zip(&meadow.soil)
            .any(|(rose, meadow)| rose.shade > meadow.shade + 0.20));
        // A fine-root zone draws from multiple soil cells within its reach.
        let (water, nitrogen) =
            roses
                .soil
                .iter()
                .zip(&meadow.soil)
                .fold((0., 0.), |(w, n), (a, b)| {
                    (
                        w + (b.water - a.water).max(0.),
                        n + (b.nitrogen - a.nitrogen).max(0.),
                    )
                });
        assert!(water > 0.02 && nitrogen > 0.002);
    }

    #[test]
    fn rose_flowers_set_hips_only_after_visits_and_seeds_can_establish() {
        let seed = 87236419;
        let mut world = World::new(PatchSize::Large);
        world.reset_empty(seed);
        world.woody.reset(seed, true, PatchSize::Large);
        world.conditions.bees = 0.0;
        world.advance(16);
        assert_eq!(world.woody.totals().hips, 0);

        world.reset_empty(seed);
        world.woody.reset(seed, true, PatchSize::Large);
        world.conditions.bees = 1.0;
        world.advance(16);
        assert!(world.woody.totals().hips > 0);

        world.reset_empty(seed);
        assert_eq!(world.woody.totals().plants[0], 0);
        assert_eq!(world.sow(3, 0.0, 0.0, 1, [0.63, 0.62, 0.56, 0.46]), 1);
        world.advance(125);
        let juvenile = world.woody.totals();
        assert_eq!(juvenile.plants[0], 1);
        assert!(juvenile.roots >= 3 && juvenile.branches >= 1);
    }

    #[test]
    fn large_meadows_keep_cell_scale_and_scattered_founders_and_can_start_bare() {
        for size in [PatchSize::Meadow24, PatchSize::Meadow36] {
            let mut world = World::new(size);
            world.reset(87236419);
            assert_eq!(PatchSize::from_grid(size.grid() as u32), size);
            let plots = size.cells() / 10_000;
            assert_eq!(world.woody.totals().plants, [plots; 3]);
            assert!(world
                .plants()
                .all(|p| p.cell as usize == size.cell(p.x, p.z)));
            world.reset_empty(44);
            assert_eq!(world.plant_count, 0);
            assert_eq!(world.woody.totals().plants, [0; 3]);
            let edge = size.half_width() - 0.24;
            assert!(!size.contains(edge, edge));
            assert_eq!(world.sow(1, edge * 0.73, edge, 1, [0.5; 4]), 1);
            world.advance(3);
            let p = world.plants().next().unwrap();
            assert_eq!(p.cell as usize, size.cell(edge * 0.73, edge));
            if size == PatchSize::Meadow36 {
                assert!(p.cell > u32::from(u16::MAX));
            }
        }
    }

    #[test]
    fn oversubscribed_seed_rain_admits_seeds_from_both_ends_of_the_meadow() {
        let mut world = World::new(PatchSize::Small);
        world.reset_empty(103);
        for _ in 0..world.patch.capacity() - 64 {
            world.spawn(0, SEED, 0., 0., [0.5; 4], 0, 0, 0).unwrap();
        }
        for z in [-0.9, 0.9] {
            let region = world.patch.cell(0., z) / (world.patch.grid() * REGION_ROWS);
            for _ in 0..128 {
                world.regions[region].births.push(Birth {
                    kind: 1,
                    x: 0.,
                    z,
                    genes: [0.5; 4],
                    parent: 1,
                    generation: 1,
                    clone: false,
                });
            }
        }
        world.commit_births();
        let north = world.plants().filter(|p| p.z < 0.).count();
        let south = world.plants().filter(|p| p.z > 0.).count();
        assert_eq!(north + south, 64);
        assert!(north > 12 && south > 12);
    }

    #[test]
    fn a_full_natural_seed_bank_can_receive_a_hand_sown_batch() {
        let mut world = World::new(PatchSize::Small);
        world.reset_empty(12);
        for _ in 0..world.patch.capacity() {
            world.spawn(0, SEED, 0., 0., [0.5; 4], 0, 0, 0).unwrap();
        }
        assert_eq!(world.sow(1, 0., 0., 35, [0.5; 4]), 35);
        assert!(world.spawn(0, SEED, 0., 0., [0.5; 4], 0, 0, 0).is_none());
        assert_eq!(world.sow(1, 0., 0., 500, [0.5; 4]), SOW_BATCH - 35);
        assert_eq!(world.sow(1, 0., 0., 1, [0.5; 4]), 0);
    }

    #[test]
    fn an_isolated_oxeye_can_form_a_daughter_rosette_without_pollen() {
        let mut world = World::new(PatchSize::Small);
        world.reset_empty(10682);
        world.conditions.bees = 0.;
        let (r, i) = world.spawn(1, GROWING, 0., 0., [0.6; 4], 0, 0, 0).unwrap();
        let founder = &mut world.regions[r].plants[i];
        founder.age = 350;
        founder.height = 0.46;
        founder.biomass = 0.76;
        let id = founder.id;
        for _ in 0..2000 {
            world.advance(1);
            if let Some(daughter) = world.plants().find(|p| p.parent == id && p.origin == 1) {
                assert_eq!(daughter.kind, 1);
                assert_eq!(daughter.genes, [0.6; 4]);
                assert!(daughter.x.hypot(daughter.z) <= 0.195);
                assert_eq!(world.pollinations, 0);
                return;
            }
        }
        panic!("no daughter rosette established");
    }

    #[test]
    fn display_sampling_preserves_nearby_plants_and_exact_ids_after_sixteen_million_births() {
        let mut world = World::new(PatchSize::Meadow36);
        world.reset_empty(1);
        world.next_id = 0x2812_4321;
        let parent = 0x1800_6001;
        world
            .spawn(1, GROWING, 15., 15., [0.5; 4], parent, 2, 1)
            .unwrap();
        let mut packet = vec![];
        world.append_plants(&mut packet);
        let flags = packet[15] as u32;
        assert_eq!(flags & 3, 1);
        assert_eq!((packet[7] as u32) | ((flags >> 2) & 255) << 24, 0x2812_4321);
        assert_eq!((packet[12] as u32) | (flags >> 10) << 24, parent);
        let view = DisplayView {
            x: 15.,
            z: 15.,
            selected: 1002,
        };
        assert!(view.visible(15., 15., 400, 0.));
        assert!(view.visible(-15., -15., 1002, 0.));
        assert!(!view.visible(-15., -15., 400, 0.));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn worker_count_does_not_change_the_simulation() {
        let mut serial = World::new(PatchSize::Woodland);
        let mut threaded = World::new(PatchSize::Woodland);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        serial.reset(87236419);
        threaded.reset(87236419);
        serial.advance(400);
        threaded.advance_in_pool(400, &pool);
        assert_eq!(serial.summary(), threaded.summary());
        let mut a = Vec::new();
        let mut b = Vec::new();
        serial.append_plants(&mut a);
        threaded.append_plants(&mut b);
        serial.append_soil(&mut a);
        threaded.append_soil(&mut b);
        serial.append_shrubs(&mut a);
        threaded.append_shrubs(&mut b);
        assert_eq!(a, b);
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use core::cell::UnsafeCell;

    struct State {
        world: World,
        plants: Vec<f32>,
        soil: Vec<f32>,
        shrubs: Vec<f32>,
        summary: [f32; SUMMARY_SIZE],
    }

    // The browser instantiates one module inside a dedicated worker. No shared memory is used.
    struct WorkerState(UnsafeCell<State>);
    unsafe impl Sync for WorkerState {}
    static STATE: WorkerState = WorkerState(UnsafeCell::new(State {
        world: World::EMPTY,
        plants: Vec::new(),
        soil: Vec::new(),
        shrubs: Vec::new(),
        summary: [0.0; SUMMARY_SIZE],
    }));
    fn state() -> &'static mut State {
        unsafe { &mut *STATE.0.get() }
    }

    #[no_mangle]
    pub extern "C" fn reset(seed: u32, grid: u32, empty: u32) {
        let s = state();
        let size = PatchSize::from_grid(grid);
        if s.world.patch != size || s.world.soil.is_empty() {
            let conditions = s.world.conditions;
            s.world = World::new(size);
            s.world.set_conditions(conditions);
        }
        if empty == 0 {
            s.world.reset(seed);
        } else {
            s.world.reset_empty(seed);
        }
    }

    #[no_mangle]
    pub extern "C" fn grid_width() -> usize {
        state().world.patch.grid()
    }

    #[no_mangle]
    pub extern "C" fn advance(days: u32) {
        state().world.advance(days);
    }

    #[no_mangle]
    pub extern "C" fn set_conditions(rain: f32, sun: f32, temperature: f32, bees: f32) {
        state().world.set_conditions(Conditions {
            rainfall: unit(rain),
            sunlight: unit(sun),
            temperature: temperature.clamp(-5.0, 32.0),
            bees: unit(bees),
        });
    }

    #[no_mangle]
    pub extern "C" fn sow(
        kind: u32,
        x: f32,
        z: f32,
        count: u32,
        drought: f32,
        growth: f32,
        height: f32,
        pigment: f32,
    ) -> usize {
        let world = &mut state().world;
        world.sow(
            kind.min(5) as u8,
            x,
            z,
            count,
            [drought, growth, height, pigment],
        )
    }

    #[no_mangle]
    pub extern "C" fn set_view(x: f32, z: f32, selected: u32) {
        state().world.view = DisplayView { x, z, selected };
    }
    #[no_mangle]
    pub extern "C" fn snapshot() -> usize {
        let s = state();
        s.plants.clear();
        s.plants
            .reserve(s.world.display_capacity() * World::PLANT_STRIDE);
        s.world.append_plants(&mut s.plants);
        s.soil.clear();
        s.soil.reserve(s.world.soil.len() * World::SOIL_STRIDE);
        s.world.append_soil(&mut s.soil);
        s.shrubs.clear();
        s.world.append_shrubs(&mut s.shrubs);
        s.summary = s.world.summary();
        s.plants.len() / World::PLANT_STRIDE
    }

    #[no_mangle]
    pub extern "C" fn plant_ptr() -> *const f32 {
        state().plants.as_ptr()
    }
    #[no_mangle]
    pub extern "C" fn soil_ptr() -> *const f32 {
        state().soil.as_ptr()
    }
    #[no_mangle]
    pub extern "C" fn shrub_ptr() -> *const f32 {
        state().shrubs.as_ptr()
    }
    #[no_mangle]
    pub extern "C" fn shrub_count() -> usize {
        state().shrubs.len() / woody::STRIDE
    }
    #[no_mangle]
    pub extern "C" fn summary_ptr() -> *const f32 {
        state().summary.as_ptr()
    }
}
