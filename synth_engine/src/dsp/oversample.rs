//! Удвоение частоты дискретизации и обратно: насыщение и фильтр рождают гармоники выше
//! слышимых, и на обычной частоте они вернулись бы свистом.
//!
//! Полуполосный фильтр из двух цепочек фазовращателей. Коэффициенты рассчитаны в Wolfram:
//! подавление 63 дБ, до 20 кГц при 48 кГц спад меньше 0,00001 дБ.

const EVEN: [f32; 3] = [0.091_568_95, 0.550_548_13, 0.920_493_7];
const ODD: [f32; 2] = [0.309_729_6, 0.754_282_2];

/// Цепочка фазовращателей: уровень не меняет, только сдвигает фазу.
struct Chain<const N: usize> {
    coeffs: [f32; N],
    inputs: [f32; N],
    outputs: [f32; N],
}

impl<const N: usize> Chain<N> {
    fn new(coeffs: [f32; N]) -> Self {
        Self {
            coeffs,
            inputs: [0.0; N],
            outputs: [0.0; N],
        }
    }

    fn reset(&mut self) {
        self.inputs = [0.0; N];
        self.outputs = [0.0; N];
    }

    #[inline]
    fn process(&mut self, mut x: f32) -> f32 {
        for index in 0..N {
            let y = self.inputs[index] + self.coeffs[index] * (x - self.outputs[index]);
            self.inputs[index] = x;
            self.outputs[index] = y;
            x = y;
        }
        x
    }
}

/// Обработка на удвоенной частоте.
pub struct Oversampler {
    up: (Chain<3>, Chain<2>),
    down: (Chain<3>, Chain<2>),
}

impl Oversampler {
    pub fn new() -> Self {
        Self {
            up: (Chain::new(EVEN), Chain::new(ODD)),
            down: (Chain::new(EVEN), Chain::new(ODD)),
        }
    }

    pub fn reset(&mut self) {
        self.up.0.reset();
        self.up.1.reset();
        self.down.0.reset();
        self.down.1.reset();
    }

    #[inline]
    pub fn process(&mut self, x: f32, mut effect: impl FnMut(f32) -> f32) -> f32 {
        let first = effect(self.up.0.process(x));
        let second = effect(self.up.1.process(x));
        0.5 * (self.down.0.process(second) + self.down.1.process(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn audible_band_passes_unchanged() {
        for hz in [50.0, 1_000.0, 10_000.0, 19_000.0] {
            let mut oversampler = Oversampler::new();
            let power: f32 = (0..48_000)
                .map(|index| {
                    let x = (TAU * hz * index as f32 / 48_000.0).sin();
                    oversampler.process(x, |x| x).powi(2)
                })
                .sum();
            let level = (power / 24_000.0).sqrt();
            assert!((level - 1.0).abs() < 0.002, "{hz}: {level}");
        }
    }
}
