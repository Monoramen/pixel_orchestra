//! Белый шум. Одинаковое зерно всегда даёт одинаковую последовательность.

/// Генератор xorshift32.
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        // Ноль генератор превращает в вечный ноль.
        Self(if seed == 0 { 0x9e37_79b9 } else { seed })
    }

    /// От −1 до 1.
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1_u32 << 23) as f32 - 1.0
    }
}

/// Случайное число от −1 до 1, которое зависит только от зерна и места.
pub fn hash(seed: u32, place: u32) -> f32 {
    let mut x = seed ^ place.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    x ^= x >> 16;
    (x >> 8) as f32 / (1_u32 << 23) as f32 - 1.0
}
