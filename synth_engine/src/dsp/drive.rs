//! Насыщение.

/// Плавное ограничение: у нуля не меняет сигнал, результат всегда внутри ±1.
#[inline]
pub fn saturate(x: f32) -> f32 {
    x / (1.0 + x * x).sqrt()
}

/// То же с другим потолком. Чем он выше, тем чище тихий сигнал.
#[inline]
pub fn saturate_at(x: f32, limit: f32) -> f32 {
    limit * saturate(x / limit)
}

/// Плавное ограничение кубической параболой до `±limit`. Без деления и корня, поэтому годится
/// для петель фильтров, где оно нужно по многу раз на сэмпл.
#[inline]
pub fn soft_clip(x: f32, limit: f32) -> f32 {
    let x = x.clamp(-1.5 * limit, 1.5 * limit);
    x - x * x * x * (4.0 / 27.0 / (limit * limit))
}

/// Перегруз. Громкость полного размаха сохраняется.
#[derive(Clone, Copy, Default)]
pub struct Overdrive {
    gain: f32,
    makeup: f32,
    mix: f32,
}

impl Overdrive {
    /// `amount` от 0 (сигнал не меняется) до 1.
    #[inline]
    pub fn new(amount: f32) -> Self {
        let gain = 1.0 + 15.0 * amount * amount;
        Self {
            gain,
            makeup: (1.0 + gain * gain).sqrt() / gain,
            // Первая четверть ручки подмешивает насыщение к чистому сигналу.
            mix: (4.0 * amount).min(1.0),
        }
    }

    #[inline]
    pub fn process(self, x: f32) -> f32 {
        if self.mix == 0.0 {
            return x;
        }
        x + (saturate(x * self.gain) * self.makeup - x) * self.mix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overdrive_starts_clean_and_keeps_the_full_level() {
        for x in [-1.0, -0.3, 0.0, 0.5, 1.0] {
            assert_eq!(Overdrive::new(0.0).process(x), x);
        }
        for amount in [0.1, 0.5, 1.0] {
            let drive = Overdrive::new(amount);
            assert!((drive.process(1.0) - 1.0).abs() < 1e-5);
            assert!(drive.process(0.2) > 0.2);
        }
    }
}
