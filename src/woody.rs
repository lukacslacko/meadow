use super::{sine, unit, Genome, PatchSize, Rng, Soil, TAU};

mod architecture;
mod debris;
mod debris_contacts;
mod moss;
mod recruitment;
mod wood_decay;
use debris::{decay_activity, wood_mass, wood_rate, Litter};
use moss::BarkMoss;
use recruitment::{Fate, Neighbor, Seedling};

pub const STRIDE: usize = 28;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rose,
    Plum,
    Yew,
}

impl Kind {
    pub fn from_seed_kind(kind: u8) -> Option<Self> {
        match kind {
            3 => Some(Self::Rose),
            4 => Some(Self::Plum),
            5 => Some(Self::Yew),
            _ => None,
        }
    }

    fn supported(self, patch: PatchSize) -> bool {
        match self {
            Self::Rose => true,
            Self::Plum => patch == PatchSize::Woodland,
            Self::Yew => patch != PatchSize::Small,
        }
    }

    fn leaf_size(self) -> f32 {
        match self {
            Self::Rose => 0.094,
            Self::Plum => 0.102,
            Self::Yew => 0.064,
        }
    }
}
const SEED_LIMIT: usize = 8192;

#[derive(Clone, Copy, Default)]
struct Point {
    x: f32,
    y: f32,
    z: f32,
}

impl Point {
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn offset(self, dir: Self, length: f32) -> Self {
        Self::new(
            self.x + dir.x * length,
            self.y + dir.y * length,
            self.z + dir.z * length,
        )
    }
}

#[derive(Clone, Copy)]
struct Axis {
    parent: Option<usize>,
    attach: f32,
    start: Point,
    tip: Point,
    yaw: f32,
    slope: f32,
    arch: f32,
    direction: Point,
    length: f32,
    target: f32,
    thickness: f32,
    girth: f32,
    tier: u8,
    age: u16,
    stress_days: f32,
    weathering: f32,
    wood_left: f32,
    dead: bool,
    broken: bool,
}

impl Axis {
    fn at(&self, t: f32) -> Point {
        self.start.offset(self.direction, self.length * t).offset(
            Point::new(0.0, 1.0, 0.0),
            self.arch * self.length * t * (1.0 - t),
        )
    }

    fn radius(&self) -> f32 {
        self.thickness * self.girth * (0.30 + 0.70 * unit(self.length / self.target))
    }
}

#[derive(Clone, Copy)]
struct Attachment {
    axis: usize,
    t: f32,
    yaw: f32,
    offset: Point,
}

impl Attachment {
    fn at(self, axes: &[Axis]) -> Point {
        axes[self.axis].at(self.t).offset(self.offset, 1.0)
    }

    fn rotate(&mut self, turn: f32) {
        self.yaw += turn;
        let (sin, cos) = turn.sin_cos();
        self.offset = Point::new(
            self.offset.x * cos - self.offset.z * sin,
            self.offset.y,
            self.offset.x * sin + self.offset.z * cos,
        );
    }
}

struct Leaf {
    node: Attachment,
    size: f32,
    greenness: f32,
    age: u16,
    threshold: f32,
}

struct Flower {
    node: Attachment,
    growth: f32,
    pollen: Option<Genome>,
    delay: f32,
    age: u16,
}

struct Hip {
    node: Attachment,
    genes: Genome,
    fill: f32,
    age: u16,
}

#[derive(Clone, Copy)]
struct Seed {
    kind: Kind,
    pos: Point,
    genes: Genome,
    age: u16,
    warmth: f32,
    chilling: f32,
}

struct WoodyPlant {
    id: u32,
    kind: Kind,
    crown: Point,
    genes: Genome,
    age: u32,
    hydration: f32,
    reserves: f32,
    foliage: f32,
    stress: f32,
    dead_days: u16,
    twigs: Vec<Axis>,
    roots: Vec<Axis>,
    leaves: Vec<Leaf>,
    flowers: Vec<Flower>,
    hips: Vec<Hip>,
    moss: Option<Box<BarkMoss>>,
    chill: f32,
    forcing: f32,
    renewals: u16,
    rng: Rng,
}

#[derive(Default)]
pub struct WoodyCounts {
    pub plants: [usize; 3],
    pub seeds: usize,
    pub leaves: usize,
    pub branches: usize,
    pub roots: usize,
    pub flowers: usize,
    pub hips: usize,
}

#[derive(Default)]
pub struct WoodyEvents {
    pub germinated: u32,
    pub fallen: u32,
    pub dead: u32,
    pub pollinated: u32,
}

pub struct Climate {
    pub temperature: f32,
    pub daylight: f32,
    pub sunlight: f32,
    pub wind: f32,
    pub rain: f32,
}

pub struct WoodyPlants {
    plants: Vec<WoodyPlant>,
    seeds: Vec<Seed>,
    seedlings: Vec<Seedling>,
    neighbors: Vec<Neighbor>,
    recruit_census: Vec<f32>,
    next_id: u32,
    rng: Rng,
    flowers: Vec<(usize, usize)>,
    litter: Litter,
}

impl WoodyPlants {
    pub const EMPTY: Self = Self {
        plants: Vec::new(),
        seeds: Vec::new(),
        seedlings: Vec::new(),
        neighbors: Vec::new(),
        recruit_census: Vec::new(),
        next_id: 1,
        rng: Rng(1),
        flowers: Vec::new(),
        litter: Litter::EMPTY,
    };

    pub fn reset(&mut self, seed: u32, planted: bool, patch: PatchSize) {
        self.plants.clear();
        self.seeds.clear();
        self.seedlings.clear();
        self.neighbors.clear();
        self.flowers.clear();
        self.litter = Litter::EMPTY;
        self.next_id = 1;
        self.rng = Rng::new(seed ^ 0xaac9_58f3);
        if planted && patch != PatchSize::Small {
            let rose = if patch == PatchSize::Woodland {
                Point::new(-2.35, 0.0, 1.3)
            } else {
                Point::new(-0.73, 0.0, 0.32)
            };
            self.establish(Kind::Rose, rose, [0.63, 0.62, 0.56, 0.46], true);
            if patch == PatchSize::Woodland {
                self.establish(
                    Kind::Plum,
                    Point::new(-0.25, 0.0, -0.85),
                    [0.51, 0.55, 0.58, 0.72],
                    true,
                );
                self.establish(
                    Kind::Yew,
                    Point::new(2.85, 0.0, 1.10),
                    [0.74, 0.39, 0.45, 0.61],
                    true,
                );
            }
        }
    }

    fn establish(&mut self, kind: Kind, pos: Point, genes: Genome, grown: bool) {
        let seed = (self.rng.next() * u32::MAX as f32) as u32;
        self.plants
            .push(WoodyPlant::new(self.next_id, kind, pos, genes, seed, grown));
        self.next_id += 1;
    }

    pub fn sow(
        &mut self,
        kind: Kind,
        x: f32,
        z: f32,
        amount: u32,
        genes: Genome,
        patch: PatchSize,
    ) -> usize {
        if !kind.supported(patch) {
            return 0;
        }
        let previous = self.seeds.len();
        let placed = x.is_finite() && z.is_finite();
        let half = patch.half_width() - 0.08;
        for i in 0..amount.min((SEED_LIMIT - previous) as u32) {
            let (x, z) = if placed {
                let (dx, dz) = if i == 0 {
                    (0.0, 0.0)
                } else {
                    self.rng.disk(0.16)
                };
                (x + dx, z + dz)
            } else {
                (
                    (self.rng.next() * 2.0 - 1.0) * half,
                    (self.rng.next() * 2.0 - 1.0) * half,
                )
            };
            if patch.contains(x, z) {
                let genes = genes.map(|gene| unit(gene + (self.rng.next() - 0.5) * 0.09));
                // Sown seeds start after cold stratification, like nursery seed.
                self.seeds.push(Seed {
                    kind,
                    pos: Point::new(x, 0.0, z),
                    genes,
                    age: 0,
                    warmth: 0.0,
                    chilling: 15.0,
                });
            }
        }
        self.seeds.len() - previous
    }

    pub fn flower_census(&mut self) -> usize {
        self.flowers.clear();
        for (r, rose) in self.plants.iter().enumerate() {
            for (f, flower) in rose.flowers.iter().enumerate() {
                if flower.growth > 2.5 && flower.growth < 10.0 && !rose.twigs[flower.node.axis].dead
                {
                    self.flowers.push((r, f));
                }
            }
        }
        self.flowers.len()
    }

    pub fn visit(
        &mut self,
        index: usize,
        pollen: &mut Option<(usize, Genome, Kind)>,
    ) -> ([f32; 3], bool) {
        let (r, f) = self.flowers[index];
        let rose = &mut self.plants[r];
        let flower = &mut rose.flowers[f];
        let mut pollinated = false;
        if let Some((prior, genes, kind)) = *pollen {
            if kind == rose.kind && prior != index && flower.pollen.is_none() {
                flower.pollen = Some(genes);
                pollinated = true;
            }
        }
        if rose.kind == Kind::Plum && flower.pollen.is_none() {
            flower.pollen = Some(rose.genes);
            pollinated = true;
        }
        *pollen = Some((index, rose.genes, rose.kind));
        let p = flower.node.at(&rose.twigs);
        ([p.x, p.y, p.z], pollinated)
    }

    pub fn advance(
        &mut self,
        patch: PatchSize,
        soil: &mut [Soil],
        climate: Climate,
    ) -> WoodyEvents {
        let mut events = WoodyEvents::default();
        self.litter.advance(patch, soil, &climate);
        for rose in &mut self.plants {
            if let Some(moss) = &mut rose.moss {
                moss.advance(
                    &rose.twigs[0],
                    &soil[patch.cell(rose.crown.x, rose.crown.z)],
                    &climate,
                );
            }
            if rose.dead_days > 0 {
                rose.dead_days = rose.dead_days.saturating_add(1);
                for root in &mut rose.roots {
                    root.decay_root(soil, patch, climate.temperature);
                }
                rose.advance_branches(soil, patch, &climate, &mut self.litter);
                continue;
            }
            rose.age = rose.age.saturating_add(1);
            rose.advance_roots(soil, patch, &climate);
            events.pollinated += rose.advance_shoots(soil, patch, &climate, &mut self.litter);
            let life = match rose.kind {
                Kind::Rose => 23_000,
                Kind::Plum => 30_000,
                Kind::Yew => 250_000,
            };
            let dying = match rose.kind {
                Kind::Rose => 350.0,
                Kind::Plum => 510.0,
                Kind::Yew => 800.0,
            };
            if rose.stress > dying
                || rose.age > life
                || (rose.twigs.iter().all(|axis| axis.dead)
                    && (rose.kind != Kind::Rose || rose.roots.iter().all(|root| root.dead)))
            {
                rose.dead_days = 1;
                events.dead += 1;
                for axis in rose.twigs.iter_mut().chain(&mut rose.roots) {
                    axis.dead = true;
                }
                for leaf in &mut rose.leaves {
                    leaf.drop(
                        &rose.twigs,
                        rose.id,
                        rose.kind,
                        &mut self.litter,
                        patch,
                        climate.wind,
                        &mut rose.rng,
                    );
                }
                rose.leaves.clear();
                rose.flowers.clear();
                rose.hips.clear();
                continue;
            }
            events.fallen += rose.advance_fruit(&mut self.seeds, patch, &climate, &mut self.litter);
        }
        self.litter.settle(patch);
        self.plants.retain(|rose| {
            rose.dead_days == 0
                || rose.twigs.iter().any(Axis::attached)
                || rose.roots.iter().any(|root| root.length > 0.0)
        });

        self.advance_recruits(patch, soil, &climate, &mut events);
        let mut i = 0;
        while i < self.seeds.len() {
            let seed = &mut self.seeds[i];
            seed.age += 1;
            let site = &soil[patch.cell(seed.pos.x, seed.pos.z)];
            let moisture = unit((site.water - 0.20) / 0.28);
            let warmth = unit((climate.temperature - 7.5) / 13.0);
            seed.chilling += unit((9.0 - climate.temperature) / 7.0);
            if seed.chilling > 13.0 {
                seed.warmth = (seed.warmth + warmth * moisture - 0.25 * (1.0 - moisture)).max(0.0);
            }
            let readiness = 12.0 + 16.0 * (1.0 - seed.genes[1]);
            let exposed_seedbed = (1.0 - 0.70 * site.obstruction) / (1.0 + site.litter * 0.47);
            if seed.warmth > readiness
                && self.rng.next() < 0.24 * warmth * moisture * exposed_seedbed
            {
                let seed = self.seeds.swap_remove(i);
                self.seedlings.push(Seedling::new(
                    self.next_id,
                    seed.kind,
                    seed.pos,
                    seed.genes,
                    self.rng.next() * TAU,
                ));
                self.next_id += 1;
                events.germinated += 1;
            } else if seed.age > 1460
                || (seed.age > 35 && self.rng.next() < 0.0014 + 0.004 * site.water * site.fungi)
            {
                self.seeds.swap_remove(i);
            } else {
                i += 1;
            }
        }
        events
    }

    fn advance_recruits(
        &mut self,
        patch: PatchSize,
        soil: &mut [Soil],
        climate: &Climate,
        events: &mut WoodyEvents,
    ) {
        if self.seedlings.is_empty() {
            return;
        }
        self.neighbors.clear();
        self.neighbors.extend(
            self.plants
                .iter()
                .filter(|tree| tree.dead_days == 0)
                .map(recruitment::neighbor),
        );
        self.recruit_census.resize(soil.len(), 0.0);
        self.recruit_census.fill(0.0);
        for seedling in &self.seedlings {
            let cell = patch.cell(seedling.pos.x, seedling.pos.z);
            self.recruit_census[cell] += 0.85 + seedling.height * 4.6;
        }

        self.seedlings.retain_mut(|seedling| {
            let cell = patch.cell(seedling.pos.x, seedling.pos.z);
            let density = recruitment::density(&self.recruit_census, patch, seedling.pos);
            match seedling.advance(&mut soil[cell], climate, density, &self.neighbors) {
                Fate::Growing => true,
                Fate::Established => {
                    let seed = (self.rng.next() * u32::MAX as f32) as u32;
                    self.plants.push(WoodyPlant::from_seedling(seedling, seed));
                    false
                }
                Fate::Dead => {
                    events.dead += 1;
                    false
                }
            }
        });
    }

    pub fn totals(&self) -> WoodyCounts {
        let mut counts = WoodyCounts {
            seeds: self.seeds.len(),
            ..WoodyCounts::default()
        };
        for seedling in &self.seedlings {
            counts.plants[seedling.kind as usize] += 1;
            counts.branches += 1;
            counts.roots += 3;
            counts.leaves += seedling.visible_leaves();
        }
        for rose in &self.plants {
            counts.plants[rose.kind as usize] += usize::from(rose.dead_days == 0);
            counts.leaves += rose.leaves.iter().filter(|leaf| leaf.size > 0.06).count();
            counts.branches += rose.twigs.iter().filter(|axis| axis.attached()).count();
            counts.roots += rose.roots.iter().filter(|axis| axis.attached()).count();
            counts.flowers += rose
                .flowers
                .iter()
                .filter(|flower| flower.growth >= 2.5)
                .count();
            counts.hips += rose.hips.len();
        }
        counts
    }

    pub fn append(&self, out: &mut Vec<f32>) {
        for seedling in &self.seedlings {
            seedling.append(out);
        }
        for rose in &self.plants {
            let id = rose.id as f32;
            row(
                out,
                id,
                0.0,
                rose.crown,
                rose.crown,
                [
                    0.0,
                    rose.age as f32,
                    rose.hydration,
                    0.0,
                    rose.dead_days as f32,
                    rose.renewals as f32,
                ],
                rose.kind,
            );
            if let Some(moss) = &rose.moss {
                moss.append(out, rose.id, &rose.twigs[0]);
            }
            for (kind, axes) in [(1.0, &rose.twigs), (2.0, &rose.roots)] {
                for (slot, axis) in axes.iter().enumerate().filter(|(_, axis)| axis.attached()) {
                    row(
                        out,
                        id,
                        kind,
                        axis.start,
                        axis.tip,
                        [
                            axis.radius() * axis.wood_left.sqrt(),
                            axis.age as f32,
                            if axis.dead { 0.0 } else { 1.0 },
                            axis.arch * axis.length,
                            axis.tier as f32,
                            slot as f32,
                        ],
                        rose.kind,
                    );
                }
            }
            for (slot, leaf) in rose
                .leaves
                .iter()
                .enumerate()
                .filter(|(_, leaf)| leaf.size > 0.06)
            {
                let p = leaf.node.at(&rose.twigs);
                row(
                    out,
                    id,
                    3.0,
                    p,
                    p,
                    [
                        rose.kind.leaf_size() * leaf.size,
                        leaf.age as f32,
                        leaf.greenness,
                        leaf.node.yaw,
                        leaf.node.axis as f32,
                        slot as f32,
                    ],
                    rose.kind,
                );
            }
            for (slot, flower) in rose
                .flowers
                .iter()
                .enumerate()
                .filter(|(_, flower)| flower.growth > 0.45)
            {
                let p = flower.node.at(&rose.twigs);
                row(
                    out,
                    id,
                    4.0,
                    p,
                    p,
                    [
                        if rose.kind == Kind::Plum {
                            0.033
                        } else {
                            0.054
                        } * (0.28 + 0.72 * unit(flower.growth / 3.7)),
                        flower.age as f32,
                        unit((flower.growth - 1.1) / 3.0),
                        flower.node.yaw,
                        rose.genes[3],
                        slot as f32,
                    ],
                    rose.kind,
                );
            }
            for hip in &rose.hips {
                let p = hip.node.at(&rose.twigs);
                row(
                    out,
                    id,
                    5.0,
                    p,
                    p,
                    [
                        if rose.kind == Kind::Plum {
                            0.031
                        } else {
                            0.020
                        } * (0.3 + 0.7 * unit(hip.fill * 3.5)),
                        hip.age as f32,
                        unit((hip.fill - 0.48) * 1.9),
                        hip.node.yaw,
                        0.0,
                        hip.node.axis as f32,
                    ],
                    rose.kind,
                );
            }
        }
        self.litter.append(out);
    }
}

fn row(
    out: &mut Vec<f32>,
    id: f32,
    kind: f32,
    a: Point,
    b: Point,
    details: [f32; 6],
    species: Kind,
) {
    out.extend_from_slice(&[id, kind, a.x, a.y, a.z, b.x, b.y, b.z]);
    out.extend_from_slice(&details);
    out.extend_from_slice(&[0.0; 6]);
    out.push(species as u8 as f32 + 3.0);
    out.extend_from_slice(&[0.0; 7]);
}

impl WoodyPlant {
    fn new(id: u32, kind: Kind, crown: Point, genes: Genome, seed: u32, grown: bool) -> Self {
        let mut rng = Rng::new(seed);
        let twigs = if kind == Kind::Rose {
            framework(&mut rng, crown, genes[2], false, grown)
        } else {
            architecture::crown(&mut rng, crown, genes[2], kind, grown)
        };
        let mut roots = framework(&mut rng, crown, genes[0], true, grown);
        if kind != Kind::Rose {
            let size = if kind == Kind::Plum { 2.6 } else { 1.48 };
            for root in &mut roots {
                root.target *= size;
                root.length *= size;
                root.thickness *= size;
                root.direction.y /= 1.44;
            }
            architecture::position(&mut roots, crown);
        }
        let mut leaves = Vec::new();
        let mut flowers = Vec::new();
        for (i, axis) in twigs.iter().enumerate() {
            let offset_yaw = axis.yaw + 0.65;
            let leaf_sites = match (kind, axis.tier) {
                (Kind::Rose, 0) => 3,
                (Kind::Rose, _) => 5,
                (Kind::Plum, 0) if !grown => 5,
                (Kind::Plum, 0..=1) => 0,
                (Kind::Plum, 2) => 5,
                (Kind::Plum, _) => 10,
                (Kind::Yew, 0) => 0,
                (Kind::Yew, 1) => 28,
                (Kind::Yew, _) => 34,
            };
            for j in 0..leaf_sites {
                let yaw = if kind == Kind::Yew {
                    axis.yaw + if j % 2 == 0 { 1.0 } else { -1.0 } * (0.72 + rng.next() * 0.62)
                } else {
                    offset_yaw + j as f32 * 2.39996
                };
                let distance = if kind == Kind::Yew { 0.018 } else { 0.037 };
                let offset = Point::new(
                    sine(yaw + TAU / 4.0) * distance,
                    rng.next() * 0.03,
                    sine(yaw) * distance,
                );
                leaves.push(Leaf {
                    node: Attachment {
                        axis: i,
                        t: if kind == Kind::Plum && axis.tier == 0 {
                            0.52 + j as f32 * 0.10
                        } else if kind == Kind::Rose {
                            0.29 + j as f32 * 0.16
                        } else if kind == Kind::Yew {
                            0.13 + (j / 2) as f32 / (leaf_sites / 2) as f32 * 0.86
                        } else {
                            0.12 + j as f32 / leaf_sites as f32 * 0.88
                        },
                        yaw,
                        offset,
                    },
                    size: if grown { 0.57 + rng.next() * 0.42 } else { 0.0 },
                    age: if grown {
                        17 + (rng.next() * 26.0) as u16
                    } else {
                        0
                    },
                    greenness: 1.0,
                    threshold: 0.35 + rng.next() * 0.53,
                });
            }
            let flowers_here = match kind {
                Kind::Rose => usize::from(axis.tier > 0 && (axis.tier == 1 || i % 3 != 0)),
                Kind::Plum => usize::from(axis.tier >= 3 && i % 2 == 0) * 2,
                Kind::Yew => 0,
            };
            for j in 0..flowers_here {
                let yaw = axis.yaw + rng.next() * TAU;
                let offset = Point::new(
                    sine(yaw + TAU / 4.0) * 0.044,
                    0.013 + rng.next() * 0.046,
                    sine(yaw) * 0.044,
                );
                flowers.push(Flower {
                    node: Attachment {
                        axis: i,
                        t: 0.92 - j as f32 * 0.43,
                        yaw,
                        offset,
                    },
                    growth: if grown && kind == Kind::Rose && rng.next() < 0.73 {
                        2.7 + rng.next() * 3.5
                    } else {
                        0.0
                    },
                    age: if grown { 4 } else { 0 },
                    pollen: None,
                    delay: if kind == Kind::Plum {
                        9.0 + 16.0 * rng.next()
                    } else {
                        rng.next() * 8.0
                    },
                });
            }
        }
        let hips = if kind == Kind::Plum && grown {
            flowers
                .iter()
                .enumerate()
                .filter(|(i, _)| i % 7 == 0)
                .map(|(_, flower)| Hip {
                    node: flower.node,
                    genes,
                    fill: 0.30 + 0.23 * rng.next(),
                    age: 47,
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            id,
            kind,
            crown,
            genes,
            age: if grown && kind != Kind::Rose {
                2600
            } else if grown {
                1050
            } else {
                0
            },
            hydration: 0.66,
            reserves: if grown { 0.84 } else { 0.43 },
            foliage: leaves.iter().map(|leaf| leaf.size * leaf.greenness).sum(),
            stress: 0.0,
            dead_days: 0,
            twigs,
            roots,
            leaves,
            flowers,
            hips,
            moss: (kind == Kind::Plum).then(|| Box::new(BarkMoss::new())),
            chill: 0.0,
            forcing: 0.0,
            renewals: 0,
            rng,
        }
    }

    fn from_seedling(recruit: &Seedling, seed: u32) -> Self {
        let mut tree = Self::new(
            recruit.id,
            recruit.kind,
            recruit.pos,
            recruit.genes,
            seed,
            false,
        );
        tree.age = u32::from(recruit.age);
        tree.hydration = recruit.water;
        tree.reserves = recruit.reserves;
        let leader = &mut tree.twigs[0];
        leader.length = recruit.height.min(leader.target);
        leader.girth = if recruit.kind == Kind::Plum {
            0.56
        } else {
            0.9
        };
        for root in tree.roots.iter_mut().filter(|root| root.parent.is_none()) {
            root.length = root.target.min(recruit.height * 0.48 + 0.065);
        }
        architecture::position(&mut tree.twigs, tree.crown);
        architecture::position(&mut tree.roots, tree.crown);
        for leaf in tree.leaves.iter_mut().filter(|leaf| leaf.node.axis == 0) {
            leaf.size = 0.46;
        }
        tree
    }

    fn advance_roots(&mut self, soil: &mut [Soil], patch: PatchSize, climate: &Climate) {
        let warmth = unit((climate.temperature + 0.5) / 16.0);
        let mut water = 0.0;
        let mut nutrients = 0.0;
        let mut extent = 0.0;
        for i in 0..self.roots.len() {
            let (start, parent_live, established) = anchor(&self.roots, i, self.crown);
            let root = &mut self.roots[i];
            if root.dead || !parent_live {
                root.dead = true;
                root.decay_root(soil, patch, climate.temperature);
                continue;
            }
            let sample = root.at(0.76);
            if !patch.contains(sample.x, sample.z) {
                root.suffer(1.0, 160.0);
                continue;
            }
            let tile = &mut soil[patch.cell(sample.x, sample.z)];
            let supply = unit((tile.water - 0.075) / 0.45);
            if established {
                root.grow(
                    start,
                    warmth * (0.18 + 0.82 * supply) * self.reserves,
                    0.028,
                );
            }
            if root.length > 0.008 {
                let demand = root.length * (0.008 + 0.031 * warmth) * (0.43 + self.reserves * 0.57);
                let extraction = (tile.water * 0.095).min(demand * supply);
                let mineral = (tile.nitrogen * 0.08).min(extraction * 0.23);
                tile.water -= extraction;
                tile.nitrogen -= mineral;
                water += supply * root.length;
                nutrients += tile.nitrogen * root.length;
                extent += root.length;
                root.suffer(1.0 - supply, 135.0 + 65.0 * self.genes[0]);
            }
        }
        let moisture = if extent > 0.001 { water / extent } else { 0.22 };
        self.hydration += (moisture - self.hydration) * 0.19;
        let mineral_quality = if extent > 0.001 {
            nutrients / extent
        } else {
            0.4
        };
        self.foliage = self
            .leaves
            .iter()
            .map(|leaf| leaf.size * leaf.greenness)
            .sum();
        let carbon =
            self.hydration * climate.sunlight * warmth * (0.3 + 0.7 * unit(self.foliage / 88.0));
        self.reserves = (self.reserves
            + (0.20 + 0.86 * carbon * (0.6 + mineral_quality) - self.reserves) * 0.075)
            .clamp(0.13, 1.0);
        let wilt = unit((0.40 - self.hydration - 0.19 * self.genes[0]) / 0.28);
        self.stress = (self.stress + wilt * (0.4 + warmth) - (1.0 - wilt) * 0.47).max(0.0);
    }

    fn advance_branches(
        &mut self,
        soil: &mut [Soil],
        patch: PatchSize,
        climate: &Climate,
        litter: &mut Litter,
    ) {
        let warmth = unit((climate.temperature - 5.0) / 16.0);
        let vigor = warmth * self.hydration * self.reserves;
        if self.kind == Kind::Rose
            && self.dead_days == 0
            && vigor > 0.055
            && self.rng.next() < vigor * 0.24
        {
            if let Some(index) = self
                .twigs
                .iter()
                .position(|axis| axis.parent.is_none() && axis.broken)
            {
                self.renew_cane(index);
            }
        }
        for i in 0..self.twigs.len() {
            let (start, parent_live, established) = anchor(&self.twigs, i, self.crown);
            let parent_broke = self.twigs[i]
                .parent
                .is_some_and(|parent| self.twigs[parent].broken);
            let axis = &mut self.twigs[i];
            if axis.broken {
                continue;
            }
            axis.dead |= !parent_live;
            if established && !axis.dead {
                let light = exposure(soil, patch, axis.tip, climate.sunlight);
                let gain = vigor * (0.52 + 0.48 * light);
                let rate = match self.kind {
                    Kind::Rose => 0.025 + 0.012 * self.genes[1],
                    Kind::Plum => 0.008 + 0.006 * self.genes[1],
                    Kind::Yew => 0.013 + 0.008 * self.genes[1],
                };
                axis.grow(start, gain, rate);
                if self.kind == Kind::Plum {
                    axis.girth = (axis.girth + gain * 0.00036).min(1.20);
                }
                if self.kind == Kind::Rose && axis.tier == 0 {
                    let years = 4.5 + 3.0 * (0.5 + 0.5 * sine(axis.yaw * 2.3)) + self.genes[0];
                    axis.dead |= axis.age as f32 > years * 365.0;
                }
                axis.suffer(
                    unit((0.25 - self.hydration) / 0.25),
                    125.0 + 65.0 * self.genes[0],
                );
            }
            if parent_broke || axis.fails(climate.wind) {
                if axis.length > 0.012 {
                    litter.branch(self.id, self.kind, axis, patch);
                }
                axis.broken = true;
                axis.dead = true;
                continue;
            }
            if axis.length > 0.015 && axis.start.y < 0.22 {
                for t in [0.13, 0.41, 0.69] {
                    let part = axis.at(t);
                    if part.y < 0.22 {
                        let tile = &mut soil[patch.cell(part.x, part.z)];
                        tile.obstruction =
                            unit(tile.obstruction + axis.radius() * 5.5 * (1.0 - part.y / 0.22));
                    }
                }
            }
        }
    }

    fn advance_shoots(
        &mut self,
        soil: &mut [Soil],
        patch: PatchSize,
        climate: &Climate,
        litter: &mut Litter,
    ) -> u32 {
        self.advance_branches(soil, patch, climate, litter);
        let warmth = unit((climate.temperature - 5.0) / 16.0);
        let water = self.hydration;
        let vigor = warmth * water * self.reserves;
        let chill = if self.kind == Kind::Yew {
            0.0
        } else {
            0.64 * unit((5.0 - climate.temperature) / 8.0)
                + 0.36 * unit((10.6 - climate.daylight) / 3.3)
        };
        for leaf in &mut self.leaves {
            let axis = &self.twigs[leaf.node.axis];
            if leaf.size == 0.0 && axis.dead {
                continue;
            }
            let position = leaf.node.at(&self.twigs);
            let above_old_trunk = self.kind != Kind::Plum || axis.tier > 0 || axis.length < 1.52;
            let wants_leaf = above_old_trunk
                && !axis.dead
                && axis.length > 0.038
                && self.stress < 125.0
                && climate.temperature > 5.0 + leaf.threshold * 4.0
                && climate.daylight > 9.1;
            if wants_leaf && chill < 0.38 {
                let light = exposure(soil, patch, position, climate.sunlight);
                let light = if self.kind == Kind::Yew {
                    light.sqrt()
                } else {
                    light
                };
                leaf.size += (1.0 - leaf.size) * vigor * light * (0.20 + leaf.threshold * 0.10);
                leaf.greenness += (1.0 - leaf.greenness) * 0.12;
            }
            leaf.age = leaf.age.saturating_add(u16::from(leaf.size > 0.06));
            if leaf.size == 0.0 {
                continue;
            }
            let life = if self.kind == Kind::Yew {
                560.0 + leaf.threshold * 980.0
            } else {
                136.0 + leaf.threshold * 125.0
            };
            let drought = if self.kind == Kind::Yew { 0.235 } else { 0.34 };
            let senescence = chill
                + if above_old_trunk { 0.0 } else { 0.54 }
                + 0.63 * unit((drought - water) / drought)
                + 0.56 * unit((leaf.age as f32 - life) / 42.0)
                + if axis.dead { 1.0 } else { 0.0 };
            leaf.greenness = unit(leaf.greenness - senescence * 0.095);
            if leaf.greenness < 0.22 + 0.12 * leaf.threshold || axis.broken {
                leaf.drop(
                    &self.twigs,
                    self.id,
                    self.kind,
                    litter,
                    patch,
                    climate.wind,
                    &mut self.rng,
                );
            }
            if leaf.size > 0.04 {
                let strength = leaf.size
                    * (0.13 + 0.14 * leaf.greenness)
                    * if self.kind == Kind::Yew { 0.25 } else { 1.0 };
                let solar = unit((climate.daylight - 8.2) / 7.6);
                let shadow = Point::new(
                    position.x + position.y * (4.6 - solar) / (3.8 + 2.3 * solar),
                    position.y,
                    position.z - position.y * (3.35 - 0.7 * solar) / (3.8 + 2.3 * solar),
                );
                shade(soil, patch, position, strength * 0.75);
                shade(soil, patch, shadow, strength * 0.55);
            }
        }
        if self.kind == Kind::Plum {
            return self.plum_blossom(soil, patch, climate, vigor);
        }
        for flower in &mut self.flowers {
            let axis = &self.twigs[flower.node.axis];
            if axis.dead || (chill > 0.48 && flower.growth > 0.0) {
                let p = flower.node.at(&self.twigs);
                soil[patch.cell(p.x, p.z)].litter += flower.growth * 0.002;
                flower.growth = 0.0;
                flower.pollen = None;
                flower.age = 0;
                flower.delay = 13.0;
                continue;
            }
            flower.delay -= vigor;
            if self.age > 175
                && axis.length > 0.08
                && flower.delay <= 0.0
                && climate.daylight > 11.7
                && climate.temperature > 10.0
                && climate.sunlight > 0.25
            {
                flower.growth += 0.36 + vigor * 0.81;
                flower.age = flower.age.saturating_add(1);
            }
            if flower.growth >= 10.0 || flower.age > 22 {
                if let Some(pollen) = flower.pollen.take() {
                    let genes = core::array::from_fn(|i| {
                        unit(
                            self.genes[i] * 0.64
                                + pollen[i] * 0.36
                                + (self.rng.next() - 0.5) * 0.08,
                        )
                    });
                    self.hips.push(Hip {
                        node: flower.node,
                        genes,
                        fill: 0.04,
                        age: 0,
                    });
                }
                let p = flower.node.at(&self.twigs);
                soil[patch.cell(p.x, p.z)].litter += 0.015;
                flower.growth = 0.0;
                flower.age = 0;
                flower.delay = 41.0 + 22.0 * self.rng.next();
            }
        }
        0
    }

    fn renew_cane(&mut self, basal: usize) {
        let turn = (self.rng.next() - 0.5) * 1.78;
        let reach = 0.83 + self.rng.next() * 0.34;
        let mut growing = vec![false; self.twigs.len()];
        for i in basal..self.twigs.len() {
            let axis = self.twigs[i];
            growing[i] = i == basal || axis.parent.is_some_and(|parent| growing[parent]);
            if growing[i] {
                self.twigs[i] = new_axis(
                    axis.parent,
                    axis.attach,
                    axis.tier,
                    axis.yaw + turn,
                    (axis.slope + (self.rng.next() - 0.5) * 0.23).clamp(-0.4, 0.96),
                    (axis.target * reach).clamp(0.19, 1.55),
                    false,
                    false,
                );
            }
        }
        for leaf in &mut self.leaves {
            if growing[leaf.node.axis] {
                leaf.node.rotate(turn);
            }
        }
        for flower in &mut self.flowers {
            if growing[flower.node.axis] {
                flower.node.rotate(turn);
            }
        }
        self.renewals = self.renewals.saturating_add(1);
    }

    fn plum_blossom(
        &mut self,
        soil: &mut [Soil],
        patch: PatchSize,
        climate: &Climate,
        vigor: f32,
    ) -> u32 {
        if climate.daylight < 10.7 && climate.temperature < 8.5 {
            if self.forcing > 0.0 {
                self.forcing = 0.0;
                self.chill = 0.0;
                for flower in &mut self.flowers {
                    flower.delay = 9.0 + 16.0 * self.rng.next();
                }
            }
            self.chill = (self.chill + unit((8.5 - climate.temperature) / 7.0)).min(50.0);
        }
        if self.chill >= 25.0 && climate.daylight > 10.7 {
            self.forcing = (self.forcing + unit((climate.temperature - 4.0) / 10.0)).min(100.0);
        }
        let mut selfed = 0;
        for flower in &mut self.flowers {
            let axis = self.twigs[flower.node.axis];
            if flower.growth == 0.0 {
                if self.age > 900
                    && !axis.dead
                    && axis.length > 0.18
                    && self.hydration > 0.21
                    && self.forcing > flower.delay
                    && self.forcing < flower.delay + 19.0
                {
                    flower.growth = 0.52;
                } else {
                    continue;
                }
            }
            let frost = climate.temperature < -2.0 || axis.dead;
            let open = flower.growth > 2.5 && flower.growth < 9.5;
            if open
                && !frost
                && flower.pollen.is_none()
                && self.rng.next() < 0.038 * unit((climate.temperature - 3.0) / 11.0)
            {
                flower.pollen = Some(self.genes);
                selfed += 1;
            }
            flower.age += 1;
            flower.growth += 0.29 + 0.36 * unit((climate.temperature - 1.0) / 13.0) + vigor * 0.65;
            if frost || flower.growth >= 10.0 || flower.age > 29 {
                if !frost {
                    if let Some(pollen) = flower.pollen {
                        let genes = core::array::from_fn(|i| {
                            unit(
                                self.genes[i] * 0.5
                                    + pollen[i] * 0.5
                                    + (self.rng.next() - 0.5) * 0.08,
                            )
                        });
                        self.hips.push(Hip {
                            node: flower.node,
                            genes,
                            fill: 0.026,
                            age: 0,
                        });
                    }
                }
                let pos = flower.node.at(&self.twigs);
                soil[patch.cell(pos.x, pos.z)].litter += 0.004;
                flower.growth = 0.0;
                flower.delay = f32::INFINITY;
                flower.pollen = None;
                flower.age = 0;
            }
        }
        selfed
    }

    fn advance_fruit(
        &mut self,
        seeds: &mut Vec<Seed>,
        patch: PatchSize,
        climate: &Climate,
        litter: &mut Litter,
    ) -> u32 {
        let heat = unit((climate.temperature - 5.0) / 17.0);
        let mut produced = 0;
        let plum = self.kind == Kind::Plum;
        self.hips.retain_mut(|hip| {
            hip.age = hip.age.saturating_add(1);
            let attached = !self.twigs[hip.node.axis].dead;
            let growth = if plum { 0.014 } else { 0.024 };
            hip.fill = (hip.fill + heat * (0.4 + self.hydration * 0.6) * growth).min(1.0);
            let ripe = hip.fill >= 0.99;
            let ready = ripe && (hip.age > if plum { 180 } else { 125 } || self.rng.next() < 0.022);
            if !attached || ready || hip.age >= if plum { 220 } else { 280 } {
                let p = hip.node.at(&self.twigs);
                let count = if plum {
                    1
                } else {
                    3 + (self.rng.next() * 4.0) as usize
                };
                for _ in 0..count {
                    let pos = if plum {
                        litter.fruit(self.id, p, hip.fill, patch, &mut self.rng)
                    } else {
                        let distance = if self.rng.next() < 0.1 { 2.35 } else { 0.85 };
                        let (x, z) = self.rng.disk(distance);
                        Point::new(p.x + x, 0.0, p.z + z)
                    };
                    let pos = if plum && ripe && self.rng.next() < 0.08 {
                        let (dx, dz) = self.rng.disk(4.4);
                        Point::new(pos.x + dx, 0.0, pos.z + dz)
                    } else {
                        pos
                    };
                    if ripe && seeds.len() < SEED_LIMIT && patch.contains(pos.x, pos.z) {
                        seeds.push(Seed {
                            kind: self.kind,
                            pos,
                            genes: hip.genes,
                            age: 0,
                            warmth: 0.0,
                            chilling: 0.0,
                        });
                        produced += 1;
                    }
                }
                false
            } else {
                true
            }
        });
        produced
    }
}

impl Leaf {
    fn drop(
        &mut self,
        axes: &[Axis],
        owner: u32,
        kind: Kind,
        litter: &mut Litter,
        patch: PatchSize,
        wind: f32,
        rng: &mut Rng,
    ) {
        if self.size > 0.0 {
            litter.leaf(owner, kind, self.node.at(axes), self.size, patch, wind, rng);
        }
        self.size = 0.0;
        self.age = 0;
        self.greenness = 1.0;
    }
}

fn framework(
    rng: &mut Rng,
    crown: Point,
    trait_height: f32,
    underground: bool,
    grown: bool,
) -> Vec<Axis> {
    let mut axes = Vec::new();
    let primary = 5;
    for i in 0..primary {
        let yaw = i as f32 * TAU / primary as f32 + (rng.next() - 0.5) * 0.65;
        let slope = if underground {
            -0.23 - rng.next() * 0.30
        } else {
            0.57 + rng.next() * 0.35
        };
        let len = (0.58 + 0.51 * rng.next())
            * (0.82 + 0.43 * trait_height)
            * if underground { 1.0 } else { 1.28 };
        axes.push(new_axis(None, 0.0, 0, yaw, slope, len, underground, grown));
    }
    for tier in 1..=2 {
        let count = axes.len();
        for parent in 0..count {
            let axis = axes[parent];
            if axis.tier + 1 != tier {
                continue;
            }
            let forks = if tier == 1 { 3 } else { 2 };
            for j in 0..forks {
                let side = if (parent + j) % 2 == 0 { 1.0 } else { -1.0 };
                let yaw = axis.yaw + side * (0.40 + rng.next() * 1.02);
                let slope = if underground {
                    (-0.13 - rng.next() * 0.25).max(axis.slope - 0.18)
                } else {
                    (axis.slope * 0.43 + (rng.next() - 0.41) * 0.79).clamp(-0.24, 0.68)
                };
                let length = axis.target * (0.33 + rng.next() * 0.31);
                let attach = if tier == 1 {
                    0.34 + 0.24 * j as f32
                } else {
                    0.55 + 0.32 * j as f32
                };
                axes.push(new_axis(
                    Some(parent),
                    attach,
                    tier,
                    yaw,
                    slope,
                    length,
                    underground,
                    grown,
                ));
            }
        }
    }
    for i in 0..axes.len() {
        let (start, _, _) = anchor(&axes, i, crown);
        axes[i].start = start;
        axes[i].tip = axes[i].at(1.0);
    }
    axes
}

#[allow(clippy::too_many_arguments)]
fn new_axis(
    parent: Option<usize>,
    attach: f32,
    tier: u8,
    yaw: f32,
    slope: f32,
    target: f32,
    underground: bool,
    grown: bool,
) -> Axis {
    let spread = (1.0 - slope * slope).sqrt();
    let direction = Point::new(sine(yaw + TAU / 4.0) * spread, slope, sine(yaw) * spread);
    Axis {
        parent,
        attach,
        start: Point::default(),
        tip: Point::default(),
        yaw,
        slope,
        arch: if underground {
            -0.08
        } else if tier == 0 {
            0.48
        } else {
            0.23
        },
        direction,
        target,
        length: if grown {
            target * 0.88
        } else if parent.is_none() {
            0.021
        } else {
            0.0
        },
        thickness: if underground {
            [0.020, 0.010, 0.004][tier.min(2) as usize]
        } else {
            [0.024, 0.011, 0.004][tier.min(2) as usize]
        },
        girth: 1.0,
        tier,
        age: if grown {
            360 + 180 * (2 - tier.min(2) as u16)
        } else {
            0
        },
        stress_days: 0.0,
        weathering: 0.0,
        wood_left: 1.0,
        dead: false,
        broken: false,
    }
}

fn anchor(axes: &[Axis], i: usize, crown: Point) -> (Point, bool, bool) {
    let child = &axes[i];
    if let Some(parent) = child.parent {
        let axis = &axes[parent];
        (
            axis.at(child.attach),
            !axis.dead,
            axis.length / axis.target > (0.44 + 0.22 * child.attach),
        )
    } else {
        (crown, true, true)
    }
}

impl Axis {
    fn grow(&mut self, start: Point, gain: f32, rate: f32) {
        self.age = self.age.saturating_add(1);
        self.start = start;
        self.length += (self.target - self.length) * gain * rate;
        self.tip = self.at(1.0);
    }

    fn suffer(&mut self, pressure: f32, limit: f32) {
        self.stress_days = (self.stress_days + pressure - 0.28 * (1.0 - pressure)).max(0.0);
        if self.stress_days > limit {
            self.dead = true;
        }
    }

    fn attached(&self) -> bool {
        !self.broken && self.length > 0.012
    }

    fn fails(&mut self, wind: f32) -> bool {
        let radius = self.radius();
        if self.dead {
            // Dead tips become brittle sooner than the main canes.
            self.weathering += (1.0 + 4.0 * wind.powi(3)) * (0.76 + self.attach * 0.44);
            if self.weathering > 26.0 + 4200.0 * radius {
                return true;
            }
        }
        let wind_load = unit((wind - 0.75) / 0.17) * self.length * (0.48 + self.slope.abs() * 0.52);
        let resistance = (0.17 + radius * 23.0) * if self.dead { 0.56 } else { 1.0 };
        self.length > 0.04 && wind_load > resistance
    }

    fn decay_root(&mut self, soil: &mut [Soil], patch: PatchSize, temperature: f32) {
        if self.length == 0.0 {
            return;
        }
        let sample = self.at(0.65);
        let tile = &mut soil[patch.cell(sample.x, sample.z)];
        let radius = self.radius();
        let rate = decay_activity(tile, temperature) * wood_rate(radius);
        let next = self.wood_left * (1.0 - rate);
        let next = if next < 0.043 { 0.0 } else { next };
        tile.litter += wood_mass(self.length, radius) * (self.wood_left - next);
        self.wood_left = next;
        if next == 0.0 {
            self.length = 0.0;
        }
    }
}

fn exposure(soil: &[Soil], patch: PatchSize, pos: Point, sunlight: f32) -> f32 {
    let ground = &soil[patch.cell(pos.x, pos.z)];
    let overlap = unit((ground.canopy - pos.y + 0.09) * 2.4);
    unit(sunlight * 1.45 * (1.0 - overlap * ground.shade.min(0.89) * 0.62))
}

fn shade(soil: &mut [Soil], patch: PatchSize, p: Point, strength: f32) {
    if !patch.contains(p.x, p.z) {
        return;
    }
    let tile = &mut soil[patch.cell(p.x, p.z)];
    tile.shade += strength;
    tile.canopy = tile.canopy.max(p.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(roses: &WoodyPlants, kind: f32) -> Vec<[f32; STRIDE]> {
        let mut data = Vec::new();
        roses.append(&mut data);
        data.chunks_exact(STRIDE)
            .filter(|row| row[1] == kind)
            .map(|row| row.try_into().unwrap())
            .collect()
    }

    fn warm_weather() -> Climate {
        Climate {
            temperature: 23.0,
            daylight: 14.0,
            sunlight: 0.8,
            wind: 0.15,
            rain: 0.0,
        }
    }

    #[test]
    fn plum_pits_germinate_with_adults_present_including_beneath_the_canopy() {
        let patch = PatchSize::Woodland;
        let mut grove = WoodyPlants::EMPTY;
        let mut soil = vec![Soil::BASE; patch.cells()];
        for x in [-3.0, 0.0, 3.0] {
            grove.establish(Kind::Plum, Point::new(x, 0.0, 0.0), [0.5; 4], true);
        }
        assert_eq!(grove.sow(Kind::Plum, 0.12, -0.05, 9, [0.5; 4], patch), 9);
        for _ in 0..75 {
            for tile in &mut soil {
                tile.water = 0.59;
            }
            grove.advance(patch, &mut soil, warm_weather());
        }
        assert_eq!(
            grove
                .plants
                .iter()
                .filter(|tree| tree.dead_days == 0)
                .count(),
            3
        );
        assert!(grove.seedlings.len() > 2);
        assert!(grove
            .seedlings
            .iter()
            .all(|seedling| seedling.pos.x.abs() < 0.4));
    }

    #[test]
    fn a_plum_seedling_establishes_in_a_gap_but_can_die_under_competition() {
        let mut gap = Seedling::new(1, Kind::Plum, Point::default(), [0.55; 4], 0.0);
        let mut shade = Seedling::new(2, Kind::Plum, Point::default(), [0.55; 4], 0.0);
        let close_tree = Neighbor {
            pos: Point::default(),
            root_radius: 2.8,
            shade_radius: 2.6,
            size: 2.3,
            canopy: 2.4,
        };
        let mut established = false;
        let mut died = false;
        for _ in 0..720 {
            if !established {
                let mut site = Soil {
                    water: 0.58,
                    ..Soil::BASE
                };
                established = matches!(
                    gap.advance(&mut site, &warm_weather(), 1.0, &[]),
                    Fate::Established
                );
            }
            if !died {
                let mut site = Soil {
                    water: 0.58,
                    shade: 0.86,
                    canopy: 4.0,
                    ..Soil::BASE
                };
                died = matches!(
                    shade.advance(&mut site, &warm_weather(), 4.0, &[close_tree]),
                    Fate::Dead
                );
            }
        }
        assert!(established && died);
        assert!(gap.height > shade.height * 6.0);
    }

    #[test]
    fn wilted_leaves_fall_and_feed_the_soil_when_it_warms() {
        let patch = PatchSize::Large;
        let mut soil = vec![Soil::BASE; patch.grid() * patch.grid()];
        let mut roses = WoodyPlants::EMPTY;
        roses.reset(87236419, true, patch);
        let initial = roses.totals().leaves;

        for _ in 0..11 {
            roses.advance(
                patch,
                &mut soil,
                Climate {
                    temperature: -6.0,
                    daylight: 8.0,
                    ..warm_weather()
                },
            );
        }

        let fallen = snapshot(&roses, 6.0);
        assert!(fallen.len() > initial / 2);
        assert!(roses.totals().leaves < initial);
        assert!(fallen.iter().any(|leaf| leaf[3] > 0.20 && leaf[15] == 0.0));
        assert!(fallen.iter().all(|leaf| leaf[10] == 1.0));

        for tile in &mut soil {
            tile.litter = 0.0;
        }
        for _ in 0..45 {
            roses.advance(patch, &mut soil, warm_weather());
        }

        let remaining = snapshot(&roses, 6.0);
        assert!(remaining.iter().map(|leaf| leaf[10]).sum::<f32>() < fallen.len() as f32 * 0.85);
        assert!(soil.iter().any(|tile| tile.litter > 0.03));
        assert!(roses.totals().leaves > initial / 2);
    }

    #[test]
    fn an_isolated_plum_sets_fruit_and_drops_viable_pits() {
        let patch = PatchSize::Woodland;
        let mut soil = vec![Soil::BASE; patch.cells()];
        let mut grove = WoodyPlants::EMPTY;
        grove.establish(Kind::Plum, Point::default(), [0.55; 4], true);
        grove.plants[0].hips.clear();
        for _ in 0..60 {
            grove.advance(
                patch,
                &mut soil,
                Climate {
                    temperature: 2.5,
                    daylight: 9.2,
                    ..warm_weather()
                },
            );
        }
        let mut tally = WoodyEvents::default();
        let mut fruit = 0;
        for day in 0..210 {
            let climate = if day < 60 {
                Climate {
                    temperature: 13.0,
                    daylight: 12.8,
                    ..warm_weather()
                }
            } else {
                warm_weather()
            };
            let events = grove.advance(patch, &mut soil, climate);
            tally.pollinated += events.pollinated;
            tally.fallen += events.fallen;
            fruit = fruit.max(grove.totals().hips);
        }
        assert!(tally.pollinated > 0 && fruit > 0 && tally.fallen > 0);
        assert!(snapshot(&grove, 9.0).iter().all(|plum| plum[20] == 4.0));
    }

    #[test]
    fn yew_keeps_needles_and_old_rose_canopy_grows_replacements() {
        let patch = PatchSize::Woodland;
        let mut soil = vec![Soil::BASE; patch.cells()];
        let mut grove = WoodyPlants::EMPTY;
        grove.reset(87236419, true, patch);
        let needles = |grove: &WoodyPlants| {
            snapshot(grove, 3.0)
                .iter()
                .filter(|leaf| leaf[20] == 5.0)
                .count()
        };
        let initial = needles(&grove);
        let original_direction = grove.plants[0].twigs[0].yaw;
        grove.plants[0].twigs[0].age = 3300;
        for _ in 0..56 {
            grove.advance(
                patch,
                &mut soil,
                Climate {
                    temperature: 0.0,
                    daylight: 8.5,
                    ..warm_weather()
                },
            );
        }
        assert!(initial > 1000);
        assert!(needles(&grove) > initial * 9 / 10);
        for _ in 0..365 {
            for tile in &mut soil {
                tile.water = 0.55;
            }
            grove.advance(patch, &mut soil, warm_weather());
        }
        let rose = &grove.plants[0];
        assert!(rose.renewals > 0 && rose.twigs[0].yaw != original_direction);
        assert!(!rose.twigs[0].dead && rose.twigs[0].length > 0.20);
    }

    #[test]
    fn gusts_can_remove_live_branches_and_dead_roots_decay_in_place() {
        let patch = PatchSize::Large;
        let mut soil = vec![Soil::BASE; patch.grid() * patch.grid()];
        let mut roses = WoodyPlants::EMPTY;
        roses.reset(87236419, true, patch);

        let branches = roses.totals().branches;
        roses.advance(
            patch,
            &mut soil,
            Climate {
                wind: 0.88,
                ..warm_weather()
            },
        );
        assert_eq!(roses.totals().plants[0], 1);
        assert!(roses.totals().branches < branches);
        assert!(snapshot(&roses, 7.0).iter().any(|wood| wood[9] == 0.0));
        let standing = roses.totals().branches;

        roses.plants[0].stress = 500.0;
        assert_eq!(roses.advance(patch, &mut soil, warm_weather()).dead, 1);
        let roots = snapshot(&roses, 2.0);
        let fine = roots.iter().find(|root| root[12] == 2.0).unwrap();
        let thick = roots.iter().find(|root| root[12] == 0.0).unwrap();
        for _ in 0..160 {
            roses.advance(patch, &mut soil, warm_weather());
        }
        assert_eq!(roses.totals().branches, 0);
        assert!(snapshot(&roses, 7.0).len() >= standing);
        let decaying = snapshot(&roses, 2.0);
        let after = |before: &[f32; STRIDE]| {
            let root = decaying.iter().find(|root| root[13] == before[13]).unwrap();
            assert_eq!(&root[2..8], &before[2..8]);
            assert!(root[8] < before[8]);
            root[8] / before[8]
        };
        assert!(after(fine) < after(thick));
    }
}
