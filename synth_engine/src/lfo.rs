//! Медленный генератор, который сам крутит ручку. Скорость привязана к темпу.
//!
//! Устроен как в приборах Elektron: `скорость × множитель = 128` даёт один период за такт.
//! Фаза хранится в `f64`: в `f32` самый медленный LFO за час убегал бы на 5 %.

use crate::ParamId;
use crate::dsp::noise::hash;

/// Произведение скорости и множителя, при котором период равен такту.
const PRODUCT_PER_BAR: f64 = 128.0;
const BEATS_PER_BAR: f64 = 4.0;
/// Столько случайных значений за один период.
const RANDOM_STEPS: f64 = 16.0;
/// Столько случайных точек за период у блуждающей волны.
const WANDER_POINTS: f64 = 4.0;
/// Крутизна экспоненты: к концу периода остаётся `e^-5`, меньше процента.
const EXP_STEEPNESS: f64 = 5.0;
/// Самое долгое нарастание, в тактах.
const LONGEST_FADE_BARS: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWave {
    Triangle,
    Sine,
    Square,
    /// Сразу вверх, затем плавно вниз.
    Saw,
    /// Быстро падает от 1 к 0.
    Exponential,
    /// Ровно поднимается от 0 к 1.
    Ramp,
    /// 16 случайных ступенек за период.
    Random,
    /// Плавно блуждает и никогда не повторяется.
    Wander,
    /// Восемь ровных ступеней вверх.
    Stairs,
}

impl LfoWave {
    /// Новые волны дописывать в конец: номера лежат в сохранённых песнях.
    pub const ALL: [Self; 9] = [
        Self::Triangle,
        Self::Sine,
        Self::Square,
        Self::Saw,
        Self::Exponential,
        Self::Ramp,
        Self::Random,
        Self::Wander,
        Self::Stairs,
    ];

    /// `phase` от 0 до 1. Экспонента и подъём идут от 0 до 1, остальные волны от −1 до 1.
    fn at(self, phase: f64) -> f64 {
        match self {
            Self::Triangle => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
            Self::Sine => (std::f64::consts::TAU * phase).sin(),
            Self::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::Saw => 1.0 - 2.0 * phase,
            Self::Exponential => {
                let end = (-EXP_STEEPNESS).exp();
                ((-EXP_STEEPNESS * phase).exp() - end) / (1.0 - end)
            }
            Self::Ramp => phase,
            Self::Random | Self::Wander => 0.0,
            Self::Stairs => (phase * 8.0).floor() / 3.5 - 1.0,
        }
    }
}

/// Что нота делает с LFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoMode {
    /// Ничего: LFO всегда идёт сам по себе.
    Free,
    /// Начинает волну заново.
    Trigger,
    /// Запоминает нынешнее значение до следующей ноты.
    Hold,
    /// Начинает заново, проходит один период и замирает.
    One,
    /// То же, но половину периода.
    Half,
}

impl LfoMode {
    pub const ALL: [Self; 5] = [Self::Free, Self::Trigger, Self::Hold, Self::One, Self::Half];
}

/// Что крутит LFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    None,
    /// Высота, до октавы в каждую сторону.
    Pitch,
    Param(ParamId),
}

impl Destination {
    /// Ручки LFO имеют смысл только для старшего: третий управляет вторым и первым, второй — первым.
    /// Новые места дописывать в конец: номера лежат в сохранённых песнях.
    pub const ALL: [Self; 24] = [
        Self::None,
        Self::Pitch,
        Self::Param(ParamId::Knob1),
        Self::Param(ParamId::Knob2),
        Self::Param(ParamId::Knob3),
        Self::Param(ParamId::Knob4),
        Self::Param(ParamId::Knob5),
        Self::Param(ParamId::Knob6),
        Self::Param(ParamId::Knob7),
        Self::Param(ParamId::Knob8),
        Self::Param(ParamId::Level),
        Self::Param(ParamId::Pan),
        Self::Param(ParamId::Drive),
        Self::Param(ParamId::Cutoff),
        Self::Param(ParamId::Resonance),
        Self::Param(ParamId::FilterDepth),
        Self::Param(ParamId::Lfo1Speed),
        Self::Param(ParamId::Lfo1Depth),
        Self::Param(ParamId::Lfo2Speed),
        Self::Param(ParamId::Lfo2Depth),
        Self::Param(ParamId::Drift),
        Self::Param(ParamId::AmpDecay),
        Self::Param(ParamId::AmpRelease),
        Self::Param(ParamId::FilterDecay),
    ];
}

/// Вариант из списка по значению ручки.
pub(crate) fn choose<T: Copy>(list: &[T], units: f32) -> T {
    list[(units as usize).min(list.len() - 1)]
}

/// Ручки LFO в единицах из описания.
pub(crate) struct LfoSettings {
    pub speed: f32,
    /// Степень двойки.
    pub mult: f32,
    /// От −1 (плавно вступает) через 0 (сразу) до 1 (плавно затихает).
    pub fade: f32,
    pub wave: LfoWave,
    /// С какого места волны начинать. У случайной — насколько плавны переходы.
    pub start: f32,
    pub mode: LfoMode,
}

impl LfoSettings {
    /// `units` — восемь ручек подряд, начиная со скорости.
    pub fn new(units: &[f32]) -> Self {
        Self {
            speed: units[0],
            mult: units[1],
            fade: units[2],
            wave: choose(&LfoWave::ALL, units[4]),
            start: units[5],
            mode: choose(&LfoMode::ALL, units[6]),
        }
    }

    /// Периодов в секунду. Отрицательная скорость ведёт волну назад.
    fn hertz(&self, tempo: f32) -> f64 {
        let bars_per_second = f64::from(tempo) / 60.0 / BEATS_PER_BAR;
        f64::from(self.speed) * f64::from(1_u32 << self.mult as u32) / PRODUCT_PER_BAR
            * bars_per_second
    }
}

pub(crate) struct Lfo {
    seed: u32,
    /// Пройдено периодов с начала.
    cycles: f64,
    /// Тактов с последней ноты.
    bars: f64,
    /// Сколько было нот: чтобы случайные ступеньки каждый раз были новыми.
    notes: u32,
    held: f64,
    noted: bool,
}

impl Lfo {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            cycles: 0.0,
            bars: 0.0,
            notes: 0,
            held: 0.0,
            noted: false,
        }
    }

    /// Только отмечает ноту: настройки для неё могут прийти следующим событием.
    pub fn note(&mut self) {
        self.noted = true;
    }

    /// Значение после `seconds` с прошлого вызова, от −1 до 1.
    pub fn advance(&mut self, settings: &LfoSettings, tempo: f32, seconds: f64) -> f32 {
        self.cycles += settings.hertz(tempo) * seconds;
        self.bars += f64::from(tempo) / 60.0 / BEATS_PER_BAR * seconds;

        let noted = std::mem::take(&mut self.noted);
        if noted {
            self.bars = 0.0;
            if !matches!(settings.mode, LfoMode::Free | LfoMode::Hold) {
                self.cycles = 0.0;
                self.notes = self.notes.wrapping_add(1);
            }
            self.held = self.value(settings, self.cycles);
        }
        let value = match settings.mode {
            LfoMode::Free | LfoMode::Trigger => self.value(settings, self.cycles),
            LfoMode::Hold => self.held,
            LfoMode::One => self.value(settings, stop_at(self.cycles, 1.0)),
            LfoMode::Half => self.value(settings, stop_at(self.cycles, 0.5)),
        };
        (value * self.fade(settings.fade)) as f32
    }

    fn value(&self, settings: &LfoSettings, cycles: f64) -> f64 {
        if settings.wave == LfoWave::Random {
            return self.random(cycles * RANDOM_STEPS, f64::from(settings.start));
        }
        if settings.wave == LfoWave::Wander {
            return self.wander((cycles + f64::from(settings.start)) * WANDER_POINTS);
        }
        let position = cycles + f64::from(settings.start);
        // У крошечного отрицательного числа `rem_euclid` округляется до единицы.
        let phase = position.rem_euclid(1.0);
        settings.wave.at(if phase < 1.0 { phase } else { 0.0 })
    }

    /// Случайные точки, между которыми волна идёт без изломов.
    fn wander(&self, position: f64) -> f64 {
        let step = position.floor();
        let at = |step: f64| f64::from(hash(!self.seed, step as i64 as u32));
        let part = position - step;
        let part = part * part * (3.0 - 2.0 * part);
        at(step) + (at(step + 1.0) - at(step)) * part
    }

    /// `slew` — какую долю ступеньки занимает переход от прошлого значения.
    fn random(&self, position: f64, slew: f64) -> f64 {
        let step = position.floor();
        let at = |step: f64| {
            let place = (step as i64 as u32).wrapping_add(self.notes.wrapping_mul(0x9e37_79b9));
            f64::from(hash(self.seed, place))
        };
        let passed = position - step;
        if passed >= slew {
            at(step)
        } else {
            let from = at(step - 1.0);
            from + (at(step) - from) * passed / slew
        }
    }

    fn fade(&self, fade: f32) -> f64 {
        let fade = f64::from(fade);
        if fade == 0.0 {
            return 1.0;
        }
        let passed = (self.bars / (fade * fade * LONGEST_FADE_BARS)).min(1.0);
        if fade < 0.0 { passed } else { 1.0 - passed }
    }
}

/// Замирает чуть раньше конца, иначе волна прыгнула бы в начало.
fn stop_at(cycles: f64, end: f64) -> f64 {
    let end = end - 1e-9;
    cycles.clamp(-end, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f64 = 16.0 / 48_000.0;

    fn settings(wave: LfoWave, mode: LfoMode) -> LfoSettings {
        LfoSettings {
            speed: 32.0,
            mult: 2.0,
            fade: 0.0,
            wave,
            start: 0.0,
            mode,
        }
    }

    /// Значение через `seconds` после ноты при темпе 120: период равен двум секундам.
    fn after_note(settings: &LfoSettings, seconds: f64) -> f32 {
        let mut lfo = Lfo::new(1);
        lfo.advance(settings, 120.0, 0.77);
        lfo.note();
        let mut value = lfo.advance(settings, 120.0, TICK);
        for _ in 0..(seconds / TICK).round() as usize {
            value = lfo.advance(settings, 120.0, TICK);
        }
        value
    }

    #[test]
    fn product_of_128_is_one_bar() {
        for (speed, mult, hertz) in [
            (32.0, 2.0, 0.5),
            (1.0, 0.0, 1.0 / 256.0),
            (-64.0, 11.0, -512.0),
        ] {
            let settings = LfoSettings {
                speed,
                mult,
                ..settings(LfoWave::Sine, LfoMode::Free)
            };
            assert!((settings.hertz(120.0) - hertz).abs() < 1e-12);
        }
    }

    #[test]
    fn slow_lfo_keeps_time_for_an_hour() {
        let settings = LfoSettings {
            speed: 1.0,
            mult: 0.0,
            ..settings(LfoWave::Sine, LfoMode::Free)
        };
        let mut lfo = Lfo::new(1);
        for _ in 0..(3600.0 / TICK) as usize {
            lfo.advance(&settings, 120.0, TICK);
        }
        assert!((lfo.cycles - 3600.0 / 256.0).abs() < 1e-6, "{}", lfo.cycles);
    }

    #[test]
    fn waves_have_the_right_shape() {
        let cases = [
            (LfoWave::Triangle, [0.0, 1.0, 0.0, -1.0]),
            (LfoWave::Sine, [0.0, 1.0, 0.0, -1.0]),
            (LfoWave::Square, [1.0, 1.0, -1.0, -1.0]),
            (LfoWave::Saw, [1.0, 0.5, 0.0, -0.5]),
            (LfoWave::Exponential, [1.0, 0.2817, 0.0759, 0.0169]),
            (LfoWave::Ramp, [0.0, 0.25, 0.5, 0.75]),
            (LfoWave::Stairs, [-1.0, -0.4286, 0.1429, 0.7143]),
        ];
        for (wave, expected) in cases {
            for (quarter, expected) in expected.into_iter().enumerate() {
                let value = wave.at(quarter as f64 / 4.0);
                assert!((value - expected).abs() < 1e-3, "{wave:?}: {value}");
            }
        }
    }

    #[test]
    fn wander_is_smooth_and_does_not_repeat() {
        let settings = settings(LfoWave::Wander, LfoMode::Free);
        let mut lfo = Lfo::new(3);
        let values: Vec<_> = (0..(8.0 / TICK) as usize)
            .map(|_| lfo.advance(&settings, 120.0, TICK))
            .collect();
        assert!(values.iter().all(|value| value.abs() <= 1.0));
        assert!(
            values
                .windows(2)
                .all(|pair| (pair[1] - pair[0]).abs() < 0.01)
        );
        // Период — две секунды.
        let second = values.len() / 4;
        assert!((values[second / 2] - values[second + second / 2]).abs() > 1e-3);
        let (min, max) = values
            .iter()
            .fold((1.0_f32, -1.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(max - min > 0.8, "{min} {max}");
    }

    #[test]
    fn modes_react_to_notes() {
        let at = |mode, seconds| after_note(&settings(LfoWave::Triangle, mode), seconds);
        assert!((at(LfoMode::Trigger, 0.5) - 1.0).abs() < 1e-3);
        assert!((at(LfoMode::Free, 0.5) - 1.0).abs() > 0.1);
        assert_eq!(at(LfoMode::Hold, 0.0), at(LfoMode::Hold, 1.3));
        assert!((at(LfoMode::One, 1.5) + 1.0).abs() < 1e-3);
        assert!(at(LfoMode::One, 2.5).abs() < 1e-3);
        assert!(at(LfoMode::Half, 1.5).abs() < 1e-3);
    }

    #[test]
    fn fade_goes_in_and_out() {
        // Половина ручки — четверть от восьми тактов, то есть 4 секунды.
        let at = |fade, seconds| {
            let settings = LfoSettings {
                fade,
                ..settings(LfoWave::Square, LfoMode::Trigger)
            };
            after_note(&settings, seconds)
        };
        assert!(at(-0.5, 0.0) < 0.01 && (at(-0.5, 4.5) - 1.0).abs() < 1e-3);
        assert!(at(0.5, 0.0) > 0.99 && at(0.5, 4.5).abs() < 1e-3);
    }

    #[test]
    fn random_changes_sixteen_times_per_cycle_and_after_every_note() {
        let settings = settings(LfoWave::Random, LfoMode::Trigger);
        let mut lfo = Lfo::new(5);
        let mut values = Vec::new();
        for _ in 0..(2.0 / TICK) as usize - 1 {
            values.push(lfo.advance(&settings, 120.0, TICK));
        }
        assert!(values.iter().all(|value| value.abs() <= 1.0));
        let first = values[0];
        values.dedup();
        assert_eq!(values.len(), 16);
        lfo.note();
        assert_ne!(lfo.advance(&settings, 120.0, TICK), first);
    }
}
