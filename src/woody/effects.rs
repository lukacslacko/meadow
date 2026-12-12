use super::{debris::Litter, unit, Genome, Point, Seed, Soil, WoodyEvents};

// Only occupied cells are merged. Each worker can update an entire plant without
// locks or modifying the light or resources seen by its neighbours that day.
#[derive(Default)]
struct CellEffect {
    index: usize,
    shade: f32,
    canopy: f32,
    obstruction: f32,
    litter: f32,
}

#[derive(Default)]
pub(super) struct SoilChanges {
    page_index: Vec<u32>,
    pages: Vec<[u32; 64]>,
    active_pages: Vec<usize>,
    cells: Vec<CellEffect>,
}

impl SoilChanges {
    pub fn prepare(&mut self, cells: usize) {
        self.page_index.resize(cells.div_ceil(64), 0);
    }
    fn cell(&mut self, index: usize) -> &mut CellEffect {
        let page = index / 64;
        let address = &mut self.page_index[page];
        if *address == 0 {
            self.active_pages.push(page);
            *address = self.active_pages.len() as u32;
            if self.pages.len() < self.active_pages.len() {
                self.pages.push([0; 64]);
            }
        }
        let slot = &mut self.pages[*address as usize - 1][index % 64];
        if *slot == 0 {
            self.cells.push(CellEffect {
                index,
                ..CellEffect::default()
            });
            *slot = self.cells.len() as u32;
        }
        &mut self.cells[*slot as usize - 1]
    }
    pub fn litter(&mut self, cell: usize, mass: f32) {
        self.cell(cell).litter += mass;
    }
    pub fn obstruct(&mut self, cell: usize, cover: f32) {
        self.cell(cell).obstruction += cover;
    }
    pub fn shade(&mut self, cell: u32, height: f32, strength: f32) {
        if cell != u32::MAX {
            let cell = self.cell(cell as usize);
            cell.shade += strength;
            cell.canopy = cell.canopy.max(height);
        }
    }
    pub fn apply(&mut self, soil: &mut [Soil]) {
        for effect in self.cells.drain(..) {
            let cell = &mut soil[effect.index];
            cell.canopy = cell.canopy.max(effect.canopy);
            cell.shade += effect.shade;
            cell.obstruction = unit(cell.obstruction + effect.obstruction);
            cell.litter += effect.litter;
        }
        for (slot, page) in self.active_pages.drain(..).enumerate() {
            self.page_index[page] = 0;
            self.pages[slot].fill(0);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum LeafEffect {
    #[default]
    None,
    Shed,
    Shade {
        ground: u32,
        shadow: u32,
        height: f32,
        strength: f32,
    },
}

pub(super) struct TreeDay {
    #[cfg(not(target_arch = "wasm32"))]
    pub canopy: Vec<LeafEffect>,
    pub soil: SoilChanges,
    pub litter: Litter,
    pub seeds: Vec<Seed>,
    pub sucker: Option<(Point, Genome, f32)>,
    pub events: WoodyEvents,
}
impl Default for TreeDay {
    fn default() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            canopy: Vec::new(),
            soil: SoilChanges::default(),
            litter: Litter::EMPTY,
            seeds: Vec::new(),
            sucker: None,
            events: WoodyEvents::default(),
        }
    }
}
