//! Голосовой фильтр: три узкие полосы стоят там, где их ставит горло на гласных.

use super::filter::{Svf, SvfTuning, integrator};
use super::tables::vowel;

const LEVELS: [f32; 3] = [1.0, 0.7, 0.4];
const LEVEL: f32 = 1.6;
/// Немного исходного звука, чтобы он не терял низ.
const DRY: f32 = 0.08;

pub struct Vowel {
    bands: [Svf; 3],
    tunings: [SvfTuning; 3],
}

impl Default for Vowel {
    fn default() -> Self {
        Self {
            bands: Default::default(),
            tunings: [SvfTuning::new(0.1, 1.0); 3],
        }
    }
}

impl Vowel {
    /// Срез от 20 Гц до 20 кГц проходит все гласные. `resonance` делает полосы уже.
    pub fn set(&mut self, hz: f32, resonance: f32, sample_rate: f32) {
        let place = (hz / 20.0).log10() / 3.0;
        let damping = 0.45 * 0.12_f32.powf(resonance);
        for (tuning, band) in self.tunings.iter_mut().zip(vowel(place)) {
            *tuning = SvfTuning::new(integrator(band, sample_rate), damping);
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut sum = DRY * x;
        for ((band, tuning), level) in self.bands.iter_mut().zip(self.tunings).zip(LEVELS) {
            sum += band.process(x, tuning).band * level;
        }
        LEVEL * sum
    }

    pub fn level(&self) -> f32 {
        self.bands.iter().map(Svf::level).fold(0.0, f32::max)
    }

    pub fn reset(&mut self) {
        self.bands.iter_mut().for_each(Svf::reset);
    }
}
