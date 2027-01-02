//! Кирпичики обработки звука.

pub mod adsr;
pub mod comb;
pub mod crush;
pub mod drive;
pub mod env;
pub mod filter;
pub mod metal;
pub mod noise;
pub mod one_pole;
pub mod osc;
pub mod oversample;
pub mod pulse;
pub mod resonator;
pub mod smooth;
pub mod tables;
pub mod vowel;

/// Ниже этого уровня (−100 дБ) звук считается затихшим.
pub const SILENCE: f32 = 1e-5;

/// Множитель на один сэмпл, при котором уровень за `seconds` падает на 60 дБ.
pub fn decay_per_sample(seconds: f32, sample_rate: f32) -> f32 {
    // Натуральный логарифм тысячи: 60 дБ.
    (-6.907_755_4 / (seconds * sample_rate)).exp()
}

/// Убирает исчезающе малый остаток: на таких числах процессор считает в десятки раз медленнее.
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}
