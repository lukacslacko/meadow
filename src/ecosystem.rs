use super::{
    mature_height, unit, Genome, PatchSize, Plant, Rng, Soil, AIRBORNE, DORMANT, DRY, FLOWERING,
    GROWING, HEADING, SEED, SEEDING, SEEDLING,
};

pub(super) const REGION_ROWS: usize = 2;

pub(super) struct Birth {
    pub kind: u8,
    pub x: f32,
    pub z: f32,
    pub genes: Genome,
    pub parent: u32,
    pub generation: u16,
    pub clone: bool,
}

#[derive(Default)]
pub(super) struct Totals {
    pub fallen: u32,
    pub germinated: u32,
    pub dead: u32,
    pub removed: usize,
    pub recycled: f32,
}

#[derive(Clone, Copy, Default)]
struct Cover {
    shoots: u16,
    flowers: u16,
    daisies: u16,
    canopy: f32,
    shade: f32,
}

#[derive(Default)]
pub(super) struct Census {
    cover: Vec<Cover>,
    pub flowers: Vec<usize>,
    pub pollen: [f64; 4],
    pub donors: usize,
}

impl Census {
    fn clear(&mut self, cells: usize) {
        self.cover.resize(cells, Cover::default());
        self.cover.fill(Cover::default());
        self.flowers.clear();
        self.donors = 0;
        self.pollen = [0.; 4];
    }
    fn record(&mut self, first: usize, index: usize, p: &Plant) {
        if !p.alive() {
            return;
        }
        let cell = &mut self.cover[p.cell as usize - first];
        cell.shoots += u16::from(p.kind == 0);
        cell.flowers += u16::from(p.kind != 0);
        cell.daisies += u16::from(p.kind == 1);
        if p.stage == DORMANT {
            return;
        }
        cell.canopy = cell.canopy.max(p.height);
        cell.shade += p.height * if p.kind == 0 { 0.18 } else { 0.42 };
        if p.stage == FLOWERING {
            if p.kind == 0 {
                for (sum, gene) in self.pollen.iter_mut().zip(p.genes) {
                    *sum += f64::from(gene);
                }
                self.donors += 1;
            } else {
                self.flowers.push(index);
            }
        }
    }
}

pub(super) struct Region {
    pub plants: Vec<Plant>,
    pub births: Vec<Birth>,
    pub totals: Totals,
    pub census: Census,
    rng: Rng,
}

pub(super) struct Day<'a> {
    pub patch: PatchSize,
    pub water: &'a [f32],
    pub temp: f32,
    pub daylight: f32,
    pub sun: f32,
    pub rain: f32,
    pub snowfall: f32,
    pub wind: f32,
    pub wind_donor: Option<Genome>,
}

impl Region {
    pub fn new() -> Self {
        Self {
            plants: Vec::new(),
            births: Vec::new(),
            totals: Totals::default(),
            census: Census::default(),
            rng: Rng::new(1),
        }
    }

    pub fn reset(&mut self, seed: u32) {
        self.plants.clear();
        self.births.clear();
        self.census.cover.clear();
        self.rng = Rng::new(seed);
    }

    pub fn prepare_ground(&mut self, first: usize, soil: &mut [Soil], water: &mut [f32]) {
        if self.census.cover.len() != soil.len() {
            self.census.clear(soil.len());
            for (index, p) in self.plants.iter().enumerate() {
                self.census.record(first, index, p);
            }
        }
        for ((tile, previous), c) in soil.iter_mut().zip(water).zip(&self.census.cover) {
            *previous = tile.water;
            tile.shoots = c.shoots;
            tile.flowers = c.flowers;
            tile.daisies = c.daisies;
            tile.shade = c.shade;
            tile.canopy = c.canopy;
            tile.obstruction = 0.;
        }
    }

    pub fn record_clone(&mut self, first: usize, index: usize) {
        self.census.record(first, index, &self.plants[index]);
    }

    pub fn advance(&mut self, first_cell: usize, soil: &mut [Soil], day: &Day<'_>) {
        self.totals = Totals::default();
        let patch = day.patch;
        let grid = patch.grid();
        let cells = patch.cells();
        let warmth = unit((day.temp + 3.0) / 31.0);
        for (offset, soil) in soil.iter_mut().enumerate() {
            self.totals.recycled += recycle(soil, first_cell + offset, grid, cells, warmth, day);
        }

        let short_days = unit((11.5 - day.daylight) / 3.0);
        let wake_light = unit(day.daylight / 11.0);
        let flowering_day = unit((day.daylight - 8.6) / 4.5);
        let exposure = 1.1 + 1.3 * day.wind * day.wind + 0.13 * day.rain + 0.24 * day.snowfall;
        let before = self.plants.len();
        self.census.clear(soil.len());
        let mut retained = 0;
        self.plants.retain_mut(|p| {
            p.age = p.age.saturating_add(1);
            p.phase_age = p.phase_age.saturating_add(1);
            if p.stage == AIRBORNE {
                p.change(SEED);
                self.totals.fallen += 1;
                retained += 1;
                return true;
            }
            let soil = &mut soil[p.cell as usize - first_cell];
            if p.stalk_cm != 0 && p.weathering < u8::MAX {
                p.weather_stalk(exposure, soil.snow.depth());
            }
            let drought = 0.27 - p.genes[0] * 0.15;
            let water = unit((soil.water - drought * 0.75) / 0.32)
                * (1.0 - (soil.water - 0.86).max(0.0) * 3.0);
            let desired_light = if p.kind == 1 { 1.65 } else { 1.95 };
            let shade = soil.shade * unit((soil.canopy - p.height + 0.05) * 4.2);
            let light = unit(day.sun * desired_light * (1.0 - 0.58 * shade));
            let mut local_temp = day.temp + 1.8 * (light - 0.66) + 1.5 * (0.48 - soil.water);
            let burial = if soil.snow.depth() > 0. {
                unit(soil.snow.depth() / (0.026 + p.height * 0.80))
            } else {
                0.
            };
            local_temp *= 1.0 - 0.86 * burial;
            let warmth = || {
                unit((local_temp - 2.0) / 15.0)
                    * (1.0 - unit((local_temp - (28.0 + p.genes[0] * 6.0)) / 16.0))
            };
            // Dry litter, dormant crowns and most seeds do not draw
            // nutrients. Evaluate the cell's changing supply only on demand.
            let supply = |warmth: f32| {
                let food = unit(soil.nitrogen * 1.22 + 0.34);
                water
                    * food
                    * light
                    * (1.0 - 0.96 * burial)
                    * warmth
                    * (1.0 - 0.60 * soil.obstruction)
            };
            let crowd = || {
                if p.kind == 0 {
                    soil.shoots
                } else if p.kind == 1 {
                    soil.flowers + soil.daisies
                } else {
                    soil.flowers + (soil.flowers - soil.daisies)
                }
            };
            let space = if p.kind == 0 { 8 } else { 3 };
            let mut make_seeds = 0;
            let mut clone = false;
            match p.stage {
                SEED => {
                    let base_temp = if p.kind == 0 { 4.0 } else { 6.5 };
                    let wet_warmth =
                        unit((local_temp - base_temp) / 12.0) * unit((water - 0.24) / 0.65);
                    p.development =
                        (p.development + wet_warmth - 0.22 * unit((0.24 - water) / 0.24)).max(0.0);
                    let readiness = if p.kind == 0 { 4.0 } else { 7.0 } + 5.0 * (1.0 - p.genes[1]);
                    if p.development > readiness
                        && crowd() < space
                        && water > 0.27
                        && self.rng.next()
                            < supply(warmth()) * (0.10 + p.genes[1] * 0.17) * (1.0 - shade * 0.76)
                    {
                        p.change(SEEDLING);
                        p.height = 0.015;
                        p.biomass = 0.022;
                        soil.shoots += (p.kind == 0) as u16;
                        soil.flowers += (p.kind != 0) as u16;
                        soil.daisies += u16::from(p.kind == 1);
                        self.totals.germinated += 1;
                    } else if p.phase_age > 260
                        && self.rng.next()
                            < (if p.kind == 0 { 0.011 } else { 0.0025 })
                                + (p.age > 1900) as u8 as f32 * 0.03
                    {
                        return false;
                    } else {
                        retained += 1;
                        return true;
                    }
                }
                DRY => {
                    let decay = 0.003
                        + warmth()
                            * soil.water
                            * (0.008
                                + soil.fungi * 0.029
                                + soil.bacteria * 0.017
                                + soil.worms * 0.014);
                    let broken = p.biomass * decay;
                    p.biomass -= broken;
                    soil.litter += broken;
                    p.greenness *= 0.79 + 0.13 * soil.water;
                    p.height *= 1.0 - decay * 0.55;
                    if p.biomass < 0.012 {
                        soil.litter += p.biomass;
                        return false;
                    }
                    retained += 1;
                    return true;
                }
                DORMANT => {
                    let wake = unit((local_temp - 5.0) / 12.0) * water * wake_light;
                    p.development = (p.development + wake - 0.12).max(0.0);
                    p.cold_load *= 0.86;
                    p.greenness += (0.18 + 0.30 * wake - p.greenness) * 0.09;
                    let retained =
                        mature_height(p.kind, p.genes[2]) * if p.kind == 0 { 0.32 } else { 0.18 };
                    let shed = 0.075 * (p.height - retained).max(0.0) * (1.0 - wake);
                    if p.height > 0.0 {
                        let litter = p.biomass * shed / p.height;
                        p.biomass -= litter;
                        soil.litter += litter;
                        p.height -= shed;
                    }
                    p.health = unit(
                        p.health - 0.010 * unit((-8.0 - local_temp) / 7.0) - 0.002 * (1.0 - water),
                    );
                    if p.health <= 0.035 || self.rng.next() < 0.00027 {
                        p.die(soil);
                        self.totals.dead += 1;
                    } else if p.development > 3.2 + 4.0 * (1.0 - p.genes[1]) && p.cold_load < 1.2 {
                        p.change(GROWING);
                        p.pollinated = false;
                    }
                }
                _ => {
                    let crowd = crowd();
                    let warmth = warmth();
                    let supply = supply(warmth);
                    let chill = unit((6.0 + 2.0 * short_days - local_temp) / 7.0);
                    p.cold_load = p.cold_load * 0.88 + chill;
                    let dormancy = if p.kind == 0 { 3.0 } else { 3.8 } + 3.4 * p.genes[1];
                    let dry_stress = unit((0.32 - water) / 0.32);
                    let heat_stress = unit((local_temp - 30.0 - 5.0 * p.genes[0]) / 7.0);
                    let crowd_stress = unit((crowd as f32 - (space + 3) as f32) / 5.0);
                    let cold = unit(p.cold_load / dormancy);
                    let frost = unit((-3.0 - local_temp) / 8.0) * (1.0 - 0.55 * cold);
                    let low_light = unit((0.24 - light) / 0.24) * warmth;
                    let maintenance = 0.0028
                        + 0.018 * soil.obstruction
                        + 0.027 * dry_stress.max(heat_stress).max(crowd_stress)
                        + 0.018 * frost
                        + 0.010 * low_light;
                    p.health = unit(
                        p.health + 0.026 * supply
                            - maintenance
                            - (p.stage == SEEDLING && shade > 0.68) as u8 as f32 * 0.009,
                    );
                    let green_target = 1.0 - 0.64 * cold - 0.48 * dry_stress;
                    p.greenness += (unit(green_target) - p.greenness) * 0.14;
                    let target = mature_height(p.kind, p.genes[2]);
                    p.height += (target - p.height) * supply * (0.026 + p.genes[1] * 0.061);
                    soil.nitrogen = (soil.nitrogen - p.height * supply * 0.00035).max(0.04);
                    let mass_target = p.height * if p.kind == 0 { 1.32 } else { 1.9 };
                    p.biomass += (mass_target - p.biomass).max(0.0) * 0.08 * supply;
                    let old = p.age
                        > match p.kind {
                            0 => 760,
                            1 => 1300,
                            _ => 1020,
                        };
                    if p.health <= 0.035
                        || (old && self.rng.next() < 0.005)
                        || self.rng.next() < 0.00042
                    {
                        p.die(soil);
                        self.totals.dead += 1;
                    } else if p.cold_load > dormancy {
                        if p.stage == SEEDLING && p.biomass < 0.04 && self.rng.next() < frost * 0.19
                        {
                            p.die(soil);
                            self.totals.dead += 1;
                        } else {
                            p.change(DORMANT);
                        }
                    } else if p.stage == SEEDLING && p.height > target * 0.25 {
                        p.change(GROWING);
                    } else if p.stage == GROWING {
                        p.development += supply;
                        let flowering_light = flowering_day * light;
                        if p.height > target * 0.69
                            && p.development > if p.kind == 0 { 13.0 } else { 18.0 }
                            && self.rng.next()
                                < supply * flowering_light * if p.kind == 0 { 0.025 } else { 0.078 }
                        {
                            p.change(if p.kind == 0 { HEADING } else { FLOWERING });
                            p.pollinated = false;
                        }
                    } else if p.stage == HEADING {
                        p.development += warmth * water * light * (0.43 + 0.57 * p.health);
                        if p.heading_progress() >= 1.0 {
                            p.change(FLOWERING);
                        }
                    } else if p.stage == FLOWERING {
                        p.development += warmth * (0.32 + 0.68 * water);
                        if p.development > if p.kind == 0 { 5.0 } else { 8.0 } {
                            if p.kind == 0 || p.pollinated {
                                p.change(SEEDING);
                                if p.kind == 0 {
                                    p.pollen = day.wind_donor.unwrap_or(p.genes);
                                }
                            } else if p.development > 16.5 || (p.phase_age > 10 && p.health < 0.47)
                            {
                                p.change(GROWING);
                            }
                        }
                    } else if p.stage == SEEDING {
                        p.development += warmth * (0.32 + 0.68 * water);
                        if p.development > if p.kind == 0 { 10.0 } else { 13.0 } {
                            make_seeds = if p.kind == 0 {
                                3
                            } else {
                                3 + (self.rng.next() < 0.30) as u8
                            };
                            p.change(GROWING);
                        }
                    }
                    if matches!(p.stage, GROWING | HEADING | FLOWERING | SEEDING) && p.health > 0.68
                    {
                        if p.kind == 0 && crowd < 7 {
                            clone = self.rng.next() < supply * (0.003 + p.genes[1] * 0.009);
                        } else if p.kind == 1 && p.age > 120 && p.biomass > 0.18 {
                            // An established oxeye crown can feed a daughter rosette
                            // from a short rhizome, including between flowering flushes.
                            clone = self.rng.next() < supply * (0.0013 + 0.0020 * p.genes[1]);
                        }
                    }
                }
            }
            if clone {
                let (dx, dz) = self.rng.disk(if p.kind == 1 { 0.19 } else { 0.087 });
                let x = p.x + dx;
                let z = p.z + dz;
                if patch.contains(x, z) {
                    self.births.push(Birth {
                        kind: p.kind,
                        x,
                        z,
                        genes: p.genes,
                        parent: p.id,
                        generation: p.generation,
                        clone: true,
                    });
                }
            }
            for _ in 0..make_seeds {
                let (dx, dz) = self
                    .rng
                    .disk(0.17 + day.wind * if p.kind == 0 { 0.61 } else { 0.33 });
                let x = p.x + dx;
                let z = p.z + dz;
                if !patch.contains(x, z) || self.rng.next() < 0.10 {
                    continue;
                }
                let genes = core::array::from_fn(|j| {
                    let second = p.pollen[j];
                    let mix = if p.kind == 0 {
                        0.24
                    } else {
                        0.23 + self.rng.next() * 0.54
                    };
                    let mutation =
                        (self.rng.next() - 0.5) * if self.rng.next() < 0.07 { 0.32 } else { 0.072 };
                    unit(p.genes[j] * (1.0 - mix) + second * mix + mutation)
                });
                self.births.push(Birth {
                    kind: p.kind,
                    x,
                    z,
                    genes,
                    parent: p.id,
                    generation: p.generation.saturating_add(1),
                    clone: false,
                });
            }
            self.census.record(first_cell, retained, p);
            retained += 1;
            true
        });
        self.totals.removed = before - self.plants.len();
    }
}

fn recycle(
    soil: &mut Soil,
    i: usize,
    grid: usize,
    cells: usize,
    warmth: f32,
    day: &Day<'_>,
) -> f32 {
    let prev = day.water;
    soil.shade = soil.shade.min(0.89);
    let mut around = 0.0;
    let mut count = 0.0;
    let column = i % grid;
    for (valid, j) in [
        (column > 0, i.wrapping_sub(1)),
        (column + 1 < grid, i + 1),
        (i >= grid, i.wrapping_sub(grid)),
        (i + grid < cells, i + grid),
    ] {
        if valid {
            around += prev[j];
            count += 1.0;
        }
    }
    let mut water_input = day.rain;
    let mut warmth = warmth;
    let mut cover = 0.0;
    if day.snowfall > 0.0 || soil.snow.depth() > 0.0 {
        let sun = day.sun * soil.snow_exposure * (1.0 - soil.shade * 0.93);
        water_input += soil.snow.advance(day.snowfall, day.rain, day.temp, sun);
        cover = unit(soil.snow.depth() / 0.065);
        warmth += (3.0 / 31.0 - warmth).max(0.0) * 0.86 * cover;
    }
    let recharge = water_input * (0.010 + soil.humus * 0.008 + soil.worms * 0.005);
    let evap = (0.015 + 0.039 * day.sun * warmth)
        * (1.0 - soil.shade * 0.38)
        * (1.0 - 0.93 * cover)
        * soil.water;
    let seep = (soil.water - 0.55 - soil.humus * 0.11).max(0.0) * 0.16;
    soil.water = unit(soil.water + recharge - evap - seep + (around / count - prev[i]) * 0.13);
    let microbial = warmth * unit(soil.water * 2.3) * (1.0 - unit((soil.water - 0.82) * 3.0));
    let food = unit(soil.litter * 2.0 + soil.humus * 0.6);
    soil.fungi = (soil.fungi + (0.09 + food * microbial - soil.fungi) * 0.035).clamp(0.03, 0.85);
    soil.bacteria = (soil.bacteria
        + (0.08 + food * microbial * soil.water * 1.3 - soil.bacteria) * 0.062)
        .clamp(0.02, 0.87);
    soil.worms = unit(
        soil.worms + (0.020 + food * microbial * 0.50 - soil.worms) * 0.013
            - (soil.water < 0.13) as u8 as f32 * 0.003,
    );
    let breakdown = soil.litter
        * microbial
        * (0.010 + soil.fungi * 0.055 + soil.bacteria * 0.061 + soil.worms * 0.043);
    soil.litter -= breakdown;
    soil.humus = unit(soil.humus + breakdown * 0.017 - soil.humus * 0.00058);
    soil.nitrogen =
        unit(soil.nitrogen + breakdown * 0.029 + 0.00042 - water_input * soil.nitrogen * 0.00022);
    breakdown
}
