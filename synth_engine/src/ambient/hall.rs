use crate::dsp::{flush, one_pole::OnePoleLp};

struct Line {
    delay: Box<[f32]>,
    cursor: usize,
    damping: OnePoleLp,
    feedback: f32,
}

/// Стереозал с временем затухания около 6 секунд на средних частотах.
pub struct Hall {
    lines: [Line; 8],
    bass: [OnePoleLp; 2],
}

impl Hall {
    /// Создайте один раз вне аудиопотока. Поддерживаются частоты 8–384 кГц.
    ///
    /// # Panics
    /// Если частота вне диапазона.
    pub fn new(sample_rate: f32) -> Self {
        Self::with_decay(sample_rate, 6.0)
    }

    pub(crate) fn with_decay(sample_rate: f32, decay: f32) -> Self {
        assert!((8000.0..=384_000.0).contains(&sample_rate));
        let lowpass = |hz| {
            let mut filter = OnePoleLp::new();
            filter.set_cutoff(hz, sample_rate);
            filter
        };
        // Разные длины не дают отражениям сходиться в один ритм.
        let lines = [1429, 1601, 1867, 2081, 2371, 2683, 2953, 3319].map(|n| {
            let len = (n as f32 * sample_rate / 48000.0).round() as usize;
            Line {
                delay: vec![0.0; len].into_boxed_slice(),
                cursor: 0,
                damping: lowpass(6800.0),
                feedback: 0.001_f32.powf(len as f32 / (decay * sample_rate)),
            }
        });
        Self {
            lines,
            bass: [lowpass(140.0), lowpass(140.0)],
        }
    }

    pub(crate) fn reset(&mut self) {
        for line in &mut self.lines {
            line.delay.fill(0.0);
            line.damping.state = 0.0;
        }
        for filter in &mut self.bass {
            filter.state = 0.0;
        }
    }

    /// Добавляет отражения к прямому сигналу. Для хвоста подавайте тишину.
    /// `wet` — уровень отражений от 0 до 1, начните с 0.3.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], wet: f32) {
        let wet = if wet.is_finite() {
            wet.clamp(0.0, 1.0)
        } else {
            0.0
        };
        for (l, r) in left.iter_mut().zip(right) {
            let a = *l - self.bass[0].process(*l);
            let b = *r - self.bass[1].process(*r);
            for filter in &mut self.bass {
                filter.state = flush(filter.state);
            }
            let input = [a, b, -a, -b, b, -a, -b, a];
            let taps: [f32; 8] = std::array::from_fn(|i| {
                let line = &self.lines[i];
                line.delay[line.cursor]
            });
            // Отражение Хаусхолдера: вычитаем удвоенное среднее.
            // Матрица сохраняет энергию, потери задаёт каждая линия отдельно.
            let twice_mean = taps.iter().sum::<f32>() * 0.25;
            for ((line, tap), source) in self.lines.iter_mut().zip(taps).zip(input) {
                line.damping.state = flush(line.damping.process(tap - twice_mean));
                line.delay[line.cursor] = source * 0.5 + line.damping.state * line.feedback;
                line.cursor += 1;
                if line.cursor == line.delay.len() {
                    line.cursor = 0;
                }
            }
            let [p, q, s, t, u, v, w, x] = taps;
            *l += wet * 0.5 * (p + s - u - w);
            *r += wet * 0.5 * (q + t - v - x);
        }
    }
}
