use super::unit;

#[derive(Clone, Copy)]
pub(super) struct Snowpack {
    water_mm: f32,
    depth_mm: f32,
}

impl Snowpack {
    pub const EMPTY: Self = Self {
        water_mm: 0.0,
        depth_mm: 0.0,
    };

    pub fn depth(self) -> f32 {
        self.depth_mm * 0.001
    }

    pub fn advance(&mut self, snowfall: f32, rain: f32, temperature: f32, sunlight: f32) -> f32 {
        if snowfall > 0.0 {
            let density = (0.12 + temperature * 0.012).clamp(0.065, 0.15);
            self.water_mm += snowfall;
            self.depth_mm += snowfall / density;
        }
        if self.water_mm == 0.0 {
            return 0.0;
        }

        // The pack stores snow as water equivalent while its visible depth settles.
        let thaw = temperature.max(0.0);
        let solar = unit((temperature + 1.0) / 2.8) * sunlight;
        let melt = (thaw * (1.26 + rain * 0.042) + solar * 5.2).min(self.water_mm);
        let remaining = self.water_mm - melt;
        self.depth_mm *= remaining / self.water_mm;
        self.water_mm = remaining;
        let compaction = 0.024 + 0.065 * unit(thaw / 5.0) + 0.030 * unit(remaining / 45.0);
        self.depth_mm -= compaction * (self.depth_mm - remaining / 0.42).max(0.0);
        melt
    }
}

pub(super) fn split(precipitation: f32, temperature: f32) -> (f32, f32) {
    let snow = precipitation * (1.0 - unit(temperature / 1.8));
    (precipitation - snow, snow)
}

pub(super) fn solar_exposure(x: f32, z: f32, half: f32, seed: u32) -> f32 {
    // North-facing slopes in the procedural terrain receive less winter sun.
    let scale = half / 1.2;
    let (u, v) = (x / scale, z / scale);
    let southward_slope = 0.093 * (u * 7.0 + v * 6.2).cos()
        + 0.1008 * (u * 9.3 - v * 7.2).sin()
        + 0.196 * (v * 14.0 - u * 3.0).cos();
    let shelter = 0.57 * (exposure_noise(x * 0.61, z * 0.61, seed) - 0.5)
        + 0.26 * (exposure_noise(x * 1.9, z * 1.9, seed ^ 0x83d2_f491) - 0.5);
    (0.83 - southward_slope * 0.44 + shelter).clamp(0.39, 1.25)
}

// Small differences in shelter and exposure are spatially continuous.
fn exposure_noise(x: f32, z: f32, seed: u32) -> f32 {
    let col = x.floor() as i32;
    let row = z.floor() as i32;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let tx = ease(x - col as f32);
    let tz = ease(z - row as f32);
    let sample = |cx: i32, cz: i32| {
        let key =
            seed ^ (cx as u32).wrapping_mul(0x9e37_79b9) ^ (cz as u32).wrapping_mul(0x85eb_ca6b);
        let mixed = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
        let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x846c_a68b);
        ((mixed ^ (mixed >> 16)) >> 8) as f32 * (1.0 / 16_777_216.0)
    };
    let lerp = |a, b, t| a + (b - a) * t;
    let near = lerp(sample(col, row), sample(col + 1, row), tx);
    let far = lerp(sample(col, row + 1), sample(col + 1, row + 1), tx);
    lerp(near, far, tz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freezing_precipitation_is_stored_until_it_melts() {
        assert_eq!(split(12.0, -0.1), (0.0, 12.0));
        assert_eq!(split(12.0, 4.0), (12.0, 0.0));
        let (rain, snow) = split(12.0, 0.9);
        assert_eq!((rain, snow), (6.0, 6.0));

        let mut pack = Snowpack::EMPTY;
        assert_eq!(pack.advance(12.0, 0.0, -4.0, 0.3), 0.0);
        let fresh = pack.depth();
        assert!(fresh > 0.12);
        assert_eq!(pack.advance(0.0, 0.0, -3.0, 0.45), 0.0);
        assert!(pack.depth() < fresh);
        let released: f32 = (0..6).map(|_| pack.advance(0.0, 0.0, 5.0, 0.5)).sum();
        assert!((released - 12.0).abs() < 0.000_01);
        assert_eq!(pack.depth(), 0.0);
    }

    #[test]
    fn a_thaw_leaves_snow_in_shaded_patches_longer() {
        let mut sunny = Snowpack::EMPTY;
        sunny.advance(16.0, 0.0, -4.0, 0.0);
        let mut shaded = sunny;
        for _ in 0..3 {
            sunny.advance(0.0, 0.0, 1.6, 0.70);
            shaded.advance(0.0, 0.0, 1.6, 0.13);
        }
        assert_eq!(sunny.depth(), 0.0);
        assert!(shaded.depth() > 0.05);
    }
}
