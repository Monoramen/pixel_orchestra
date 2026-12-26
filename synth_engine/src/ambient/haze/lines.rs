//! Линии задержки с чтением между сэмплами.

/// Начало линии повторено после её конца, чтобы четыре соседа всегда лежали подряд.
const GUARD: usize = 3;
/// Запас между линиями: без него места записи спорили бы за одни строки кэша.
const PADDING: usize = 64;

/// `N` линий задержки, в которые пишут одновременно.
pub(super) struct DelayBank<const N: usize> {
    data: Box<[f32]>,
    stride: usize,
    cursor: usize,
    mask: usize,
}

impl<const N: usize> DelayBank<N> {
    /// Вмещает задержки до `longest` сэмплов вместе с соседями.
    pub fn new(longest: usize) -> Self {
        let length = (longest + GUARD).next_power_of_two();
        let stride = length + PADDING;
        Self {
            data: vec![0.0; stride * N].into_boxed_slice(),
            stride,
            cursor: 0,
            mask: length - 1,
        }
    }

    #[inline]
    pub fn write(&mut self, frame: [f32; N]) {
        for (line, x) in frame.into_iter().enumerate() {
            let start = line * self.stride;
            self.data[start + self.cursor] = x;
            if self.cursor < GUARD {
                self.data[start + self.cursor + self.mask + 1] = x;
            }
        }
        self.cursor = (self.cursor + 1) & self.mask;
    }

    /// Сэмпл, записанный `delay` записей назад. 1 — самый новый.
    #[inline]
    pub fn read_whole(&self, line: usize, delay: usize) -> f32 {
        self.data[line * self.stride + (self.cursor.wrapping_sub(delay) & self.mask)]
    }

    /// Читает линию `line` в месте `taps[i]`.
    #[inline]
    pub fn read<const M: usize>(&self, line: usize, taps: &Taps<M>, i: usize) -> f32 {
        let oldest = taps.oldest[i] as usize;
        let start = line * self.stride + (self.cursor.wrapping_sub(oldest) & self.mask);
        let s = &self.data[start..start + 4];
        let [a, b, c, d] = &taps.weights;
        s[0] * a[i] + s[1] * b[i] + s[2] * c[i] + s[3] * d[i]
    }
}

/// Места чтения и готовые веса соседей. Если место не движется, веса можно не пересчитывать.
pub(super) struct Taps<const N: usize> {
    /// Задержка самого старого из четырёх соседей.
    oldest: [i32; N],
    /// От старого соседа к новому.
    weights: [[f32; N]; 4],
}

impl<const N: usize> Taps<N> {
    /// Задержки в сэмплах, каждая не меньше 2.
    #[inline]
    pub fn new(delays: [f32; N]) -> Self {
        let whole = delays.map(|delay| delay.max(2.0) as i32);
        Self::split(
            whole,
            std::array::from_fn(|i| delays[i].max(2.0) - whole[i] as f32),
        )
    }

    /// То же, но целая и дробная части уже разделены.
    #[inline]
    pub fn split(whole: [i32; N], part: [f32; N]) -> Self {
        // Кривая Катмулла — Рома: чем больше задержка, тем старее сэмпл.
        let mut weights = [[0.0; N]; 4];
        for i in 0..N {
            let t = part[i];
            let u = 1.0 - t;
            let half = 0.5 * t * u;
            weights[0][i] = -half * t;
            weights[1][i] = t * (1.0 + u - 1.5 * u * u);
            weights[2][i] = u * (1.0 + t - 1.5 * t * t);
            weights[3][i] = -half * u;
        }
        Self {
            oldest: whole.map(|whole| whole + 2),
            weights,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_between_samples_is_exact_on_a_ramp() {
        let mut bank = DelayBank::<2>::new(50);
        for newest in 1..200 {
            let newest = newest as f32;
            bank.write([newest, -newest]);
            if newest < 60.0 {
                continue;
            }
            assert_eq!(bank.read_whole(0, 1), newest);
            for i in 0..480 {
                let delay = 2.0 + i as f32 * 0.1;
                let taps = Taps::new([delay]);
                let expected = newest + 1.0 - delay;
                assert!((bank.read(0, &taps, 0) - expected).abs() < 1e-3, "{delay}");
                assert!((bank.read(1, &taps, 0) + expected).abs() < 1e-3, "{delay}");
            }
        }
    }

    /// Хвост ходит через это чтение по кругу, поэтому усиливать оно не должно.
    #[test]
    fn reading_never_amplifies() {
        for t in 0..=50 {
            let taps = Taps::split([2], [t as f32 / 50.0]);
            for w in 0..=200 {
                let w = f64::from(w) / 200.0 * std::f64::consts::PI;
                let (mut re, mut im) = (0.0, 0.0);
                for (i, weight) in taps.weights.iter().enumerate() {
                    re += f64::from(weight[0]) * (w * i as f64).cos();
                    im += f64::from(weight[0]) * (w * i as f64).sin();
                }
                assert!(re.hypot(im) <= 1.001, "{t} {w}");
            }
        }
    }
}
