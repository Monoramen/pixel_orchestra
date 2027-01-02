//! Посчитанные волны: пила, перезапуск, частотная модуляция, колокол, складки и орган.
//! Ручка `Warp` плавно меняет окраску. Новая волна — ещё одна ветка в [`Shape::at`].

use super::unison::{Copy, Unison, Wave, sine};
use crate::dsp::osc::{saw, wrap};
use crate::params::ParamInfo;

pub type Spectra = Unison<Spectrum>;

/// Громкость каждой гармоники органа, от первой.
const DRAWBARS: [f32; 5] = [1.0, 0.7, 0.5, 0.4, 0.3];

#[derive(Clone, Copy)]
enum Shape {
    /// Пила, к концу ручки — узкий импульс.
    Saw,
    /// Волна, которую перезапускают раньше, чем она кончится.
    Sync,
    /// Один синус качает частоту другого, гармоники ровные.
    Fm,
    /// То же, но гармоники мимо ряда, как у колокола.
    Bell,
    /// Синус, который складывается сам в себя.
    Fold,
    /// Пять гармоник, ручка добавляет верхние.
    Organ,
}

const SHAPES: [Shape; 6] = [
    Shape::Saw,
    Shape::Sync,
    Shape::Fm,
    Shape::Bell,
    Shape::Fold,
    Shape::Organ,
];

/// То же для любой фазы.
#[inline]
fn sine_at(phase: f32) -> f32 {
    let part = phase - phase as i32 as f32;
    sine(if part < 0.0 { part + 1.0 } else { part })
}

/// Частотная модуляция: `index` — на сколько радиан качается фаза.
#[inline]
fn fm(phase: f32, modulator: f32, index: f32) -> f32 {
    sine_at(phase + index * std::f32::consts::FRAC_1_PI * 0.5 * sine(modulator))
}

impl Shape {
    /// Во сколько раз второй синус быстрее первого.
    fn ratio(self) -> f32 {
        match self {
            Self::Bell => 3.5,
            _ => 2.0,
        }
    }

    /// `warp` от 0 до 1. `room` — сколько гармоник помещается ниже предела слышимого:
    /// высоким нотам окраска достаётся слабее, иначе они бы свистели.
    #[inline]
    fn at(self, copy: &Copy, warp: f32, room: f32) -> f32 {
        let phase = copy.phase;
        match self {
            Self::Saw => {
                let shifted = saw(wrap(phase + 0.5 - 0.4 * warp), copy.step);
                (saw(phase, copy.step) - warp * shifted) * (1.0 - 0.25 * warp)
            }
            Self::Sync => {
                let ratio = (1.0 + 7.0 * warp).min(room * 0.5).max(1.0);
                // К краям периода волна стихает плавно, поэтому перезапуск не щёлкает.
                let window = 4.0 * phase * (1.0 - phase);
                1.7 * sine_at(phase * ratio) * window * window
            }
            Self::Fm | Self::Bell => {
                let most = (room / self.ratio() - 1.5).max(0.0);
                0.8 * fm(phase, copy.modulator, (5.0 * warp).min(most))
            }
            Self::Fold => {
                let index = (1.0 + 6.0 * warp).min((room - 1.0).max(1.0));
                0.85 * fm(0.0, phase, index)
            }
            Self::Organ => {
                let (mut sum, mut total) = (0.0, 0.0);
                for (index, bar) in DRAWBARS.iter().enumerate() {
                    let harmonic = (index + 1) as f32;
                    // Гармоники вступают по очереди и не появляются разом у предела.
                    let open = (1.0 + 4.0 * warp - index as f32).clamp(0.0, 1.0);
                    let fits = (room - harmonic).clamp(0.0, 1.0);
                    let level = if index == 0 { 1.0 } else { bar * open * fits };
                    sum += level * sine_at(phase * harmonic);
                    total += level;
                }
                1.2 * sum / total.sqrt()
            }
        }
    }
}

/// Волна и сколько гармоник ей можно.
pub struct Spectrum {
    shape: Shape,
    room: f32,
}

impl Wave for Spectrum {
    const CHOICE: ParamInfo = ParamInfo::choice("Shape", SHAPES.len(), 0);
    const CHANGE: ParamInfo = ParamInfo::amount("Warp", 0.3);

    fn new(choice: usize, room: f32) -> Self {
        Self {
            shape: SHAPES[choice.min(SHAPES.len() - 1)],
            room,
        }
    }

    fn ratio(&self) -> f32 {
        self.shape.ratio()
    }

    #[inline]
    fn at(&self, copy: &Copy, change: f32) -> f32 {
        self.shape.at(copy, change, self.room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_sine_is_close_to_the_real_one() {
        for index in -400..400 {
            let phase = index as f32 / 100.0 + 0.003;
            let real = (std::f32::consts::TAU * phase).sin();
            assert!((sine_at(phase) - real).abs() < 3e-4, "{phase}");
        }
    }
}
