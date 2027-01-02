//! Сглаженные буквы: слова — Roboto Condensed, числа и заголовки — IBM Plex Mono. Маски собраны
//! под каждую плотность холста скриптом `tools/ui_fonts.py`, поэтому буквы всегда ложатся
//! в пиксели экрана.

use std::sync::LazyLock;

use super::canvas::DENSEST;

const EXTRA: &str = "Ёё—«»";
const COUNT: usize = 95 + 64 + 5;
const UNITS: usize = DENSEST as usize;

/// Размер надписи. Порядок тот же, что в файле.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Подписи на панелях.
    Small,
    Text,
    Big,
    /// Заголовки окон и имена, пожирнее.
    Title,
}

/// Размеров у слов, у чисел столько же, и ещё заголовки.
const WORDS: usize = 3;

/// Буквы одного размера для одной плотности. Всё в пикселях плотного холста.
pub struct Mono {
    /// Ширина маски: она общая, а место буквы в строке у каждой своё.
    width: usize,
    height: usize,
    /// От верха маски до строки.
    pub baseline: i32,
    /// Высота заглавных.
    pub cap: i32,
    advances: &'static [u8],
    masks: &'static [u8],
}

static SIZES: LazyLock<Vec<Mono>> =
    LazyLock::new(|| read(include_bytes!("../../assets/fonts/ui.bin")));

/// Все размеры из файла по порядку.
pub fn read(mut data: &'static [u8]) -> Vec<Mono> {
    let fonts = std::iter::from_fn(|| {
        let [width, height, baseline, cap] = *data.first_chunk::<4>()?;
        let (width, height) = (usize::from(width), usize::from(height));
        let (advances, tail) = data[4..].split_at(COUNT);
        let (masks, tail) = tail.split_at(COUNT * width * height);
        data = tail;
        Some(Mono {
            width,
            height,
            baseline: baseline.into(),
            cap: cap.into(),
            advances,
            masks,
        })
    });
    fonts.collect()
}

/// Число пишется моноширинным: цифры не скачут, когда оно меняется.
pub fn is_number(text: &str) -> bool {
    !text.chars().any(char::is_alphabetic)
}

/// Место буквы в файле.
fn index(letter: char) -> Option<usize> {
    match letter {
        ' '..='~' => Some(letter as usize - ' ' as usize),
        'А'..='я' => Some(95 + letter as usize - 'А' as usize),
        _ => EXTRA
            .chars()
            .position(|extra| extra == letter)
            .map(|at| 95 + 64 + at),
    }
}

#[cfg(test)]
pub fn is_known(letter: char) -> bool {
    index(letter).is_some()
}

impl Mono {
    /// Шрифт зависит и от самой надписи: у чисел он свой.
    pub fn new(face: Face, unit: i32, text: &str) -> &'static Self {
        let row = match face {
            Face::Title => 2 * WORDS,
            _ if is_number(text) => WORDS + face as usize,
            _ => face as usize,
        };
        &SIZES[row * UNITS + unit as usize - 1]
    }

    /// Сколько места буква занимает в строке. Незнакомая буква — пробел.
    pub fn advance(&self, letter: char) -> i32 {
        self.advances[index(letter).unwrap_or(0)].into()
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().map(|letter| self.advance(letter)).sum()
    }

    /// Ряды маски сверху вниз. Незнакомая буква — пробел.
    pub fn rows(&self, letter: char) -> impl Iterator<Item = &'static [u8]> + use<> {
        let size = self.height * self.width;
        let start = index(letter).unwrap_or(0) * size;
        self.masks[start..start + size].chunks_exact(self.width)
    }
}

/// Ширина в точках интерфейса, в которую надпись поместится при любой плотности.
pub fn width(face: Face, text: &str) -> i32 {
    // Плотность один бывает только в тестах.
    (2..=DENSEST)
        .map(|unit| (Mono::new(face, unit, text).width(text) + unit - 1) / unit)
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_a_smooth_mask_in_every_size() {
        assert_eq!(SIZES.len(), (2 * WORDS + 1) * UNITS);
        for mono in SIZES.iter() {
            for letter in ('А'..='я').chain('!'..='~').chain(EXTRA.chars()) {
                assert!(mono.rows(letter).flatten().any(|dot| *dot > 0), "{letter}");
            }
            assert!(!mono.rows('Й').eq(mono.rows('И')));
            assert!(mono.rows('О').flatten().any(|dot| (1..255).contains(dot)));
        }
    }

    #[test]
    fn letters_keep_their_size_on_any_screen() {
        for face in [Face::Small, Face::Text, Face::Big, Face::Title] {
            for (unit, text) in (2..=DENSEST).flat_map(|unit| [(unit, "Сетка"), (unit, "128")])
            {
                let mono = Mono::new(face, unit, text);
                let size = |dots: i32| dots as f32 / unit as f32;
                let model = Mono::new(face, 4, text);
                assert!((size(mono.cap) - model.cap as f32 / 4.0).abs() <= 0.5);
                let part = size(mono.width(text)) / (model.width(text) as f32 / 4.0);
                assert!(
                    (0.9..1.15).contains(&part),
                    "{face:?} {unit} {text}: {part}"
                );
            }
        }
    }

    #[test]
    fn digits_of_a_number_have_the_same_width() {
        let font = Mono::new(Face::Small, 4, "120");
        assert!(('0'..='9').all(|digit| font.advance(digit) == font.advance('0')));
        assert!(is_number("+12 %") && !is_number("12 мс"));
    }
}
