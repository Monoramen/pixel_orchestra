//! Волновые таблицы: двенадцать рядов по восемь волн, между волнами звук плавно переходит.
//!
//! Таблицы не записаны, а посчитаны из гармоник при первом обращении: это делает
//! [`crate::Engine::new`], вне звукового потока. Каждая волна хранится в девяти видах, от 256 гармоник
//! до одной: чем выше нота, тем меньше гармоник, поэтому ничего не свистит.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use super::noise::hash;

pub const TABLES: usize = 12;
const FRAMES: usize = 8;
const LEVELS: usize = 9;
const HARMONICS: usize = 256;
/// Средняя громкость каждой волны и её предел на пиках.
const LOUDNESS: f32 = 0.5;
const PEAK: f32 = 1.5;

/// Сколько точек в волне, где `harmonics` гармоник: на самую быструю приходится не меньше восьми.
const fn size(level: usize) -> usize {
    let points = (HARMONICS >> level) * 8;
    if points < 64 { 64 } else { points }
}

/// Где начинается вид волны. Последнее число — длина всей волны.
const STARTS: [usize; LEVELS + 1] = {
    let mut starts = [0; LEVELS + 1];
    let mut level = 0;
    while level < LEVELS {
        starts[level + 1] = starts[level] + size(level);
        level += 1;
    }
    starts
};
const FRAME: usize = STARTS[LEVELS];

static WAVES: LazyLock<Vec<f32>> = LazyLock::new(build);

/// Готовит таблицы заранее: в звуковом потоке выделять память нельзя.
pub fn prepare() {
    LazyLock::force(&WAVES);
}

/// Ряд волн и вид, который подходит высоте ноты.
#[derive(Clone, Copy)]
pub struct Table {
    waves: &'static [f32],
    start: usize,
    size: usize,
}

impl Table {
    /// `room` — сколько гармоник помещается ниже предела слышимого.
    pub fn new(table: usize, room: f32) -> Self {
        let level = (0..LEVELS).find(|level| (HARMONICS >> level) as f32 <= room);
        let level = level.unwrap_or(LEVELS - 1);
        let length = FRAMES * FRAME;
        Self {
            waves: &WAVES[table.min(TABLES - 1) * length..][..length],
            start: STARTS[level],
            size: size(level),
        }
    }

    /// `position` от 0 до 1 — место в ряду, `phase` — в периодах, от 0 до 1.
    #[inline]
    pub fn at(&self, position: f32, phase: f32) -> f32 {
        let place = position * (FRAMES - 1) as f32;
        let frame = (place as usize).min(FRAMES - 2);
        let point = phase * self.size as f32;
        let index = point as usize;
        let part = point - index as f32;
        // Размер всегда степень двойки.
        let (first, second) = (index & (self.size - 1), (index + 1) & (self.size - 1));
        let read = |frame: usize| {
            let wave = &self.waves[frame * FRAME + self.start..][..self.size];
            wave[first] + (wave[second] - wave[first]) * part
        };
        let (near, far) = (read(frame), read(frame + 1));
        near + (far - near) * (place - frame as f32)
    }
}

/// Полосы голосового тракта для У, О, А, Э, И, в герцах.
pub const VOWELS: [[f32; 3]; 5] = [
    [310.0, 760.0, 2_250.0],
    [480.0, 880.0, 2_450.0],
    [760.0, 1_180.0, 2_550.0],
    [500.0, 1_800.0, 2_550.0],
    [290.0, 2_250.0, 2_950.0],
];

/// Полосы между соседними гласными. `place` от 0 до 1.
pub fn vowel(place: f32) -> [f32; 3] {
    let place = place.clamp(0.0, 1.0) * (VOWELS.len() - 1) as f32;
    let index = (place as usize).min(VOWELS.len() - 2);
    let part = place - index as f32;
    std::array::from_fn(|band| {
        let (from, to) = (VOWELS[index][band], VOWELS[index + 1][band]);
        from + (to - from) * part
    })
}

/// Горка высотой 1 вокруг `middle`.
fn bump(x: f32, middle: f32, width: f32) -> f32 {
    let far = (x - middle) / width;
    (-far * far).exp()
}

/// Сила гармоники `number`, когда ручка стоит на `x`.
fn harmonic(table: usize, number: usize, x: f32) -> f32 {
    let n = number as f32;
    let is_odd = number % 2 == 1;
    let odd = |even: f32| if is_odd { 1.0 } else { even };
    let random = |salt: u32| hash(salt, number as u32).abs();
    match table {
        // Заря: от синуса к пиле.
        0 => x.powf(0.8 * n.log2()) / n,
        // Меандр: от пилы к прямоугольнику.
        1 => odd(1.0 - x) / n,
        // Импульс: всё уже и уже.
        2 => (PI * n * (0.5 - 0.46 * x)).sin() / n,
        // Гласные: горло поёт У, О, А, Э, И.
        3 => {
            let bands = vowel(x);
            let hz = 130.0 * n;
            let voice: f32 = (0..3)
                .map(|band| bump(hz, bands[band], 110.0 + 60.0 * band as f32) / (band + 1) as f32)
                .sum();
            (voice + 0.03) / n.powf(0.3)
        }
        // Орган: трубы вступают по очереди.
        4 => {
            let pipe = [1, 2, 3, 4, 6, 8, 12, 16]
                .iter()
                .position(|one| *one == number);
            pipe.map_or(0.0, |pipe| {
                (1.0 + 7.0 * x - pipe as f32).clamp(0.0, 1.0) / (1.0 + 0.35 * pipe as f32)
            })
        }
        // Колокол: редкие далёкие гармоники.
        5 => match number {
            1 => 1.0,
            4 | 9 | 14 | 21 | 30 => bump(n, 4.0 + 26.0 * x, 9.0) * 0.8,
            _ => 0.0,
        },
        // Гребень: провалы бегут по пиле.
        6 => (PI * n * (0.04 + 0.3 * x)).cos().abs() / n,
        // Тростник: нечётные гармоники, от кларнета к гобою.
        7 => odd(0.08 + 0.6 * x) / n.powf(1.7 - 0.9 * x),
        // Стекло: тон и яркое пятно высоко над ним.
        8 => (if number == 1 { 1.0 } else { 0.0 }) + 0.45 * bump(n, 4.0 + 36.0 * x, 2.5),
        // Рык: два горба на пиле идут навстречу.
        9 => {
            let peaks = bump(n, 3.0 + 22.0 * x, 3.0) + bump(n, 30.0 - 24.0 * x, 4.0);
            (0.25 + 3.0 * peaks) / n
        }
        // Осколки: случайные гармоники, одни сменяют другие.
        10 => {
            let (from, to) = (random(1).powi(4), random(2).powi(4));
            (from + (to - from) * x) / n.sqrt() + if number == 1 { 0.6 } else { 0.0 }
        }
        // Хор: мягкая пила с горлом посередине.
        _ => {
            let bands = vowel(0.25 + 0.5 * x);
            (0.15 + bump(130.0 * n, bands[0], 260.0) + 0.5 * bump(130.0 * n, bands[1], 300.0)) / n
        }
    }
}

/// С какого места периода начинается гармоника. У ряда оно одно на все волны,
/// иначе соседние гасили бы друг друга на переходе.
fn phase(table: usize, number: usize) -> f32 {
    match table {
        3 | 9 | 10 | 11 if number > 1 => 0.5 + 0.5 * hash(table as u32 + 7, number as u32),
        _ => 0.0,
    }
}

fn build() -> Vec<f32> {
    const POINTS: usize = size(0);
    let sine: Vec<f32> = (0..POINTS)
        .map(|index| (TAU * index as f32 / POINTS as f32).sin())
        .collect();
    let mut waves = vec![0.0; TABLES * FRAMES * FRAME];
    for (index, frame) in waves.chunks_exact_mut(FRAME).enumerate() {
        let (table, x) = (
            index / FRAMES,
            (index % FRAMES) as f32 / (FRAMES - 1) as f32,
        );
        for level in 0..LEVELS {
            let wave = &mut frame[STARTS[level]..STARTS[level + 1]];
            let stride = POINTS / wave.len();
            for number in 1..=HARMONICS >> level {
                let force = harmonic(table, number, x);
                if force.abs() < 1e-5 {
                    continue;
                }
                let start = (phase(table, number) * POINTS as f32) as usize;
                for (point, sample) in wave.iter_mut().enumerate() {
                    *sample += force * sine[(start + point * stride * number) % POINTS];
                }
            }
        }
        // Мера общая на все виды волны: иначе высокие ноты были бы громче.
        let full = &frame[..STARTS[1]];
        let power = full.iter().map(|sample| sample * sample).sum::<f32>() / full.len() as f32;
        let top = full
            .iter()
            .fold(0.0_f32, |top, sample| top.max(sample.abs()));
        let gain = (LOUDNESS / power.sqrt()).min(PEAK / top);
        frame.iter_mut().for_each(|sample| *sample *= gain);
    }
    waves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wave_is_loud_enough_centered_and_within_limits() {
        for table in 0..TABLES {
            for position in 0..=20 {
                let wave = Table::new(table, 1_000.0);
                let count = 4_096;
                let samples: Vec<f32> = (0..count)
                    .map(|index| wave.at(position as f32 / 20.0, index as f32 / count as f32))
                    .collect();
                let mean = samples.iter().sum::<f32>() / count as f32;
                let power = samples.iter().map(|x| x * x).sum::<f32>() / count as f32;
                let name = format!("ряд {table}, место {position}: {}", power.sqrt());
                assert!(samples.iter().all(|x| x.abs() <= PEAK + 1e-3), "{name}");
                assert!(mean.abs() < 1e-2, "{name}");
                assert!((0.15..=0.52).contains(&power.sqrt()), "{name}");
            }
        }
    }

    #[test]
    fn neighbour_rows_differ_and_high_notes_keep_few_harmonics() {
        let wave = |table, room| -> Vec<f32> {
            let table = Table::new(table, room);
            (0..256).map(|i| table.at(0.6, i as f32 / 256.0)).collect()
        };
        for table in 1..TABLES {
            assert_ne!(wave(table, 300.0), wave(table - 1, 300.0));
        }
        // На самой высокой ноте остаётся один синус.
        let sine = wave(1, 1.5);
        let top = sine.iter().fold(0.0_f32, |top, x| top.max(x.abs()));
        for (index, sample) in sine.iter().enumerate() {
            let real = top * (TAU * index as f32 / 256.0).sin();
            assert!((sample - real).abs() < 0.01 * top);
        }
    }
}
