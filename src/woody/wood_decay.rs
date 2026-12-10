use super::{unit, Climate, Soil};

#[derive(Clone, Copy)]
pub(super) struct WoodDecay {
    pub bark: f32,
    pub strength: f32,
    pub moss: f32,
    pub moisture: f32,
    pub fungi: f32,
    pub brackets: f32,
    pub caps: f32,
}

impl WoodDecay {
    pub fn new(brittleness: f32) -> Self {
        Self {
            bark: 1.0 - 0.28 * brittleness,
            strength: 1.0 - 0.31 * brittleness,
            moss: 0.0,
            moisture: 0.27,
            fungi: 0.02 + 0.09 * brittleness,
            brackets: 0.0,
            caps: 0.0,
        }
    }

    pub fn dimensions(self, radius: f32, remaining: f32) -> (f32, f32) {
        let solid_radius = radius * remaining.sqrt();
        (
            solid_radius * (1.0 + 0.20 * (1.0 - self.strength)),
            solid_radius * (0.37 + 0.63 * self.strength),
        )
    }

    pub fn advance(&mut self, tile: &Soil, climate: &Climate, radius: f32, contact: f32) -> f32 {
        let rain = unit(climate.rain / 8.0);
        let light = unit(climate.sunlight * (1.0 - 0.67 * unit(tile.shade)));
        let mild = unit((climate.temperature + 1.0) / 19.0);
        let heat = unit((climate.temperature - 22.0) / 15.0);
        let wetting =
            rain * (0.25 + (1.0 - self.bark) * 0.15) + tile.water * (0.025 + 0.15 * contact);
        let drying = (0.019 + 0.15 * light + 0.046 * climate.wind + 0.074 * heat)
            * (0.44 + 0.56 * mild)
            * (1.0 - 0.43 * contact);
        self.moisture =
            unit(self.moisture + wetting * (1.0 - self.moisture) - drying * self.moisture);

        let damp = unit((self.moisture - 0.24) / 0.45);
        let aerated = 1.0 - 0.62 * unit((self.moisture - 0.91) / 0.09);
        let growth = damp * mild * (1.0 - 0.52 * heat);
        self.fungi = unit(
            self.fungi + (0.0014 + 0.016 * self.fungi) * growth * (1.0 - self.fungi)
                - (0.00033 + (1.0 - damp) * 0.0013) * self.fungi,
        );
        let shade = 1.0 - 0.72 * light;
        let holds_moss = unit((radius - 0.004) / 0.018);
        let moss_growth = growth * shade * holds_moss * (0.48 + 0.52 * (1.0 - self.bark));
        self.moss = unit(
            self.moss + (0.0007 + 0.033 * self.moss) * moss_growth * (1.0 - self.moss)
                - (0.00035 + (1.0 - damp).powi(2) * (0.0038 + heat * 0.007)) * self.moss,
        );

        let fungal_activity = 0.26 + 0.46 * tile.fungi + 0.25 * tile.bacteria + 0.60 * self.fungi;
        let loss = super::debris::wood_rate(radius)
            * (0.58 + contact * 0.52)
            * mild
            * damp
            * aerated
            * fungal_activity;
        let weather = (0.22 + rain * 0.67 + climate.wind * 0.25) * (0.18 + 0.82 * mild);
        self.bark = unit(self.bark - weather * (0.00037 + 1.25 * loss) - loss * 0.60);
        self.strength = unit(self.strength - loss * (1.29 + 0.68 * self.fungi));

        let substrate = unit((radius - 0.011) / 0.034);
        let shelf_target = substrate
            * self.fungi
            * unit((self.moisture - 0.33) / 0.42)
            * unit((self.strength - 0.06) / 0.30)
            * (0.6 + 0.4 * mild);
        self.brackets += (shelf_target - self.brackets)
            * if shelf_target > self.brackets {
                0.037
            } else {
                0.009
            };

        let cool = unit((climate.temperature - 3.0) / 8.0)
            * (1.0 - unit((climate.temperature - 19.0) / 9.0));
        let cap_target = substrate
            * self.fungi
            * unit((0.72 - self.strength) / 0.57)
            * unit((self.moisture - 0.58) / 0.28)
            * cool
            * (0.58 + 0.42 * rain);
        self.caps += (cap_target - self.caps) * if cap_target > self.caps { 0.16 } else { 0.12 };
        loss
    }

    pub fn pack(self) -> [f32; 7] {
        [
            self.bark,
            self.strength,
            self.moss,
            self.moisture,
            self.fungi,
            self.brackets,
            self.caps,
        ]
    }
}
