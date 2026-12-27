//! Фильтры с насыщением внутри петли: резонанс сам себя ограничивает и не взрывается.
//!
//! Оба построены на трапециевидном интегрировании, поэтому срез можно быстро менять на ходу,
//! а его частота точна до самого верха.

use std::f32::consts::PI;

use super::drive::soft_clip;
use super::flush;

/// Размах, у которого сигнал внутри фильтра начинает заметно сжиматься.
const HEADROOM: f32 = 4.0;

/// Коэффициент интегратора для частоты среза.
pub fn integrator(hz: f32, sample_rate: f32) -> f32 {
    (PI * hz.clamp(10.0, sample_rate * 0.45) / sample_rate).tan()
}

/// Выходы двухполюсного фильтра.
pub struct Bands {
    pub low: f32,
    /// В середине полосы уровень равен 1 при любой добротности.
    pub band: f32,
    pub high: f32,
}

/// Настройка двухполюсного фильтра. Деление дорогое, поэтому его результат хранится.
#[derive(Clone, Copy)]
pub struct SvfTuning {
    g: f32,
    damping: f32,
    feedback: f32,
    scale: f32,
}

impl SvfTuning {
    /// `g` — от [`integrator`]. `damping` — величина, обратная добротности:
    /// 1,41 без резонанса, 0,05 почти свистит.
    #[inline]
    pub fn new(g: f32, damping: f32) -> Self {
        let feedback = g + damping;
        Self {
            g,
            damping,
            feedback,
            scale: 1.0 / (1.0 + g * feedback),
        }
    }
}

/// Двухполюсный фильтр, 12 дБ на октаву.
#[derive(Default)]
pub struct Svf {
    band: f32,
    low: f32,
}

impl Svf {
    #[inline]
    pub fn process(&mut self, x: f32, tuning: SvfTuning) -> Bands {
        let g = tuning.g;
        let high = (x - tuning.feedback * self.band - self.low) * tuning.scale;
        let band = g * high + self.band;
        let low = g * band + self.low;
        self.band = soft_clip(g * high + band, HEADROOM);
        self.low = g * band + low;
        Bands {
            low,
            band: band * tuning.damping,
            high,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn level(&self) -> f32 {
        self.band.abs().max(self.low.abs())
    }
}

/// Настройка лестницы.
#[derive(Clone, Copy)]
pub struct LadderTuning {
    /// Какую часть расстояния до входа звено проходит за полшага.
    part: f32,
    rest: f32,
    feedback: f32,
    input: f32,
    scale: f32,
}

impl LadderTuning {
    /// `feedback` от 0 до 4, на четырёх фильтр запел бы сам.
    #[inline]
    pub fn new(g: f32, feedback: f32) -> Self {
        let rest = 1.0 / (1.0 + g);
        let part = g * rest;
        let square = part * part;
        Self {
            part,
            rest,
            feedback,
            // Обратная связь съедает низ, вход частично это возмещает.
            input: 1.0 + 0.4 * feedback,
            scale: 1.0 / (1.0 + feedback * square * square),
        }
    }
}

/// Четырёхполюсный НЧ, 24 дБ на октаву: лестница из четырёх звеньев с общей обратной связью.
#[derive(Default)]
pub struct Ladder([f32; 4]);

impl Ladder {
    #[inline]
    pub fn process(&mut self, x: f32, tuning: LadderTuning) -> f32 {
        let part = tuning.part;
        let mut stored = 0.0;
        for state in self.0 {
            stored = stored * part + state * tuning.rest;
        }
        let error = (x * tuning.input - tuning.feedback * stored) * tuning.scale;
        let mut signal = soft_clip(error, HEADROOM);
        for state in &mut self.0 {
            let step = (signal - *state) * part;
            signal = step + *state;
            *state = signal + step;
        }
        signal
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn level(&self) -> f32 {
        self.0.iter().fold(0.0, |max, state| max.max(state.abs()))
    }
}

/// Двухполюсный фильтр с постоянной настройкой, для шума внутри машин.
pub struct FixedSvf {
    svf: Svf,
    sample_rate: f32,
    tuning: SvfTuning,
}

impl FixedSvf {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            svf: Svf::default(),
            sample_rate,
            tuning: SvfTuning::new(0.1, 1.0),
        }
    }

    /// Убирает исчезающе малый остаток. Нужно, если настройка больше не меняется.
    pub fn settle(&mut self) {
        self.svf.band = flush(self.svf.band);
        self.svf.low = flush(self.svf.low);
    }

    pub fn set(&mut self, hz: f32, damping: f32) {
        self.settle();
        self.tuning = SvfTuning::new(integrator(hz, self.sample_rate), damping);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> Bands {
        self.svf.process(x, self.tuning)
    }

    pub fn reset(&mut self) {
        self.svf.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{SQRT_2, TAU};

    const RATE: f32 = 96_000.0;

    /// Усиление тихого тона в децибелах.
    fn gain_db(hz: f32, mut filter: impl FnMut(f32) -> f32) -> f32 {
        let (mut power, count) = (0.0, 96_000);
        for index in 0..2 * count {
            let y = filter(0.01 * (TAU * hz * (index % count) as f32 / RATE).sin());
            if index >= count {
                power += y * y;
            }
        }
        10.0 * (power / count as f32 * 2.0 / 1e-4).log10()
    }

    #[test]
    fn slopes_and_cutoff_are_exact() {
        let g = integrator(1_000.0, RATE);
        let low = |hz| {
            let mut svf = Svf::default();
            gain_db(hz, move |x| svf.process(x, SvfTuning::new(g, SQRT_2)).low)
        };
        let high = |hz| {
            let mut svf = Svf::default();
            gain_db(hz, move |x| svf.process(x, SvfTuning::new(g, SQRT_2)).high)
        };
        let ladder = |hz| {
            let mut ladder = Ladder::default();
            gain_db(hz, move |x| ladder.process(x, LadderTuning::new(g, 0.0)))
        };
        assert!(low(50.0).abs() < 0.1 && (low(1_000.0) + 3.01).abs() < 0.1);
        assert!((low(4_000.0) - low(8_000.0) - 12.0).abs() < 0.5);
        assert!((high(125.0) - high(62.0) - 12.0).abs() < 0.5);
        // Четыре звена по −3 дБ на срезе.
        assert!((ladder(1_000.0) + 12.04).abs() < 0.1);
        assert!((ladder(4_000.0) - ladder(8_000.0) - 24.0).abs() < 1.5);
    }

    #[test]
    fn resonance_never_explodes() {
        for hz in [20.0, 1_000.0, 20_000.0] {
            let g = integrator(hz, RATE);
            let (mut svf, mut ladder) = (Svf::default(), Ladder::default());
            for index in 0..200_000 {
                let x = 2.0 * (TAU * hz * index as f32 / RATE).sin();
                let level = svf.process(x, SvfTuning::new(g, 0.05)).low;
                assert!(level.abs() < 40.0, "{hz}: {level}");
                let level = ladder.process(x, LadderTuning::new(g, 3.6));
                assert!(level.abs() < 8.0, "{hz}: {level}");
            }
        }
    }
}
