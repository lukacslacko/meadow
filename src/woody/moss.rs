use super::{row, sine, unit, Axis, Climate, Kind, Point, Soil, TAU};

const SIDES: usize = 12;
const HEIGHTS: usize = 7;

#[derive(Clone, Copy)]
struct Cell {
    moisture: f32,
    cover: f32,
}

pub(super) struct BarkMoss {
    cells: [Cell; SIDES * HEIGHTS],
}

impl BarkMoss {
    pub fn new() -> Self {
        Self {
            cells: [Cell {
                moisture: 0.25,
                cover: 0.002,
            }; SIDES * HEIGHTS],
        }
    }

    pub fn advance(&mut self, trunk: &Axis, soil: &Soil, climate: &Climate) {
        if trunk.broken || trunk.length < 0.30 {
            return;
        }
        let warmth = unit((climate.temperature + 1.0) / 16.0)
            * (1.0 - 0.68 * unit((climate.temperature - 24.0) / 12.0));
        let rain = unit(climate.rain / 7.0);
        let shelter = unit(soil.shade * 0.24 + trunk.length * 0.07);
        for (slot, cell) in self.cells.iter_mut().enumerate() {
            let v = slot / SIDES;
            let angle = (slot % SIDES) as f32 * TAU / SIDES as f32;
            let south = 0.5 + 0.5 * sine(angle + TAU / 4.0);
            // z increases towards the south. Low sun exposes south-facing bark most strongly.
            let exposure =
                (0.17 + 0.83 * south.powi(2)) * climate.sunlight * (1.0 - 0.42 * shelter);
            let height = v as f32 / (HEIGHTS - 1) as f32;
            let seepage = soil.water * (0.10 - 0.065 * height) * (0.6 + 0.4 * shelter);
            let wetting = rain * (0.20 + 0.33 * (1.0 - height)) + seepage;
            let drying = (0.032 + climate.wind * 0.034 + exposure * 0.37) * (0.42 + 0.58 * warmth);
            cell.moisture =
                unit(cell.moisture + wetting * (1.0 - cell.moisture) - drying * cell.moisture);
            let activity =
                warmth * unit((cell.moisture - 0.20) / 0.42) * (1.0 - 0.72 * unit(exposure));
            let mortality = 0.00045 + (1.0 - cell.moisture).powi(3) * (0.004 + 0.012 * exposure);
            let space = 1.0 - cell.cover;
            cell.cover = unit(
                cell.cover + activity * space * (0.00042 + 0.038 * cell.cover)
                    - mortality * cell.cover,
            );
        }
    }

    pub fn append(&self, out: &mut Vec<f32>, id: u32, trunk: &Axis) {
        if trunk.broken || trunk.length < 0.30 {
            return;
        }
        let length = (trunk.length * 0.46).min(1.65);
        for (slot, cell) in self.cells.iter().enumerate() {
            let angle = (slot % SIDES) as f32 * TAU / SIDES as f32;
            let height = (slot / SIDES) as f32 / HEIGHTS as f32;
            let t = (0.035 + length * (height + 0.5 / HEIGHTS as f32)) / trunk.length;
            let center = trunk.at(t);
            let radius = trunk.radius() * (1.07 - t * 0.63);
            let p = center.offset(
                Point::new(sine(angle), 0.0, sine(angle + TAU / 4.0)),
                radius,
            );
            row(
                out,
                id as f32,
                8.0,
                p,
                p,
                [radius, 0.0, cell.cover, angle, cell.moisture, slot as f32],
                Kind::Plum,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::woody::new_axis;

    #[test]
    fn moist_shaded_bark_outgrows_exposed_or_dry_bark() {
        let trunk = new_axis(None, 0.0, 0, 0.0, 0.99, 3.0, false, true);
        let mut wet = BarkMoss::new();
        let mut dry = BarkMoss::new();
        let climate = Climate {
            temperature: 16.0,
            daylight: 13.0,
            sunlight: 0.71,
            wind: 0.29,
            rain: 0.0,
        };
        let dry_soil = Soil {
            water: 0.13,
            ..Soil::BASE
        };
        for day in 0..1800 {
            wet.advance(
                &trunk,
                &Soil::BASE,
                &Climate {
                    rain: if day % 4 == 0 { 5.0 } else { 0.0 },
                    ..climate
                },
            );
            dry.advance(&trunk, &dry_soil, &climate);
        }
        let north = wet.cells[SIDES / 2].cover;
        assert!(north > 0.30);
        assert!(north > wet.cells[0].cover + 0.14);
        assert!(north > dry.cells[SIDES / 2].cover + 0.18);
    }
}
