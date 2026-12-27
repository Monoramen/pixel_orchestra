//! Гриф гитары: строй, аккорды и где какая нота прижата. Без ECS.

use crate::phrases::{Chord, keys_of};

pub const STRINGS: usize = 6;
/// Лады, которые видны на приборе. Нулевой — открытая струна.
pub const FRETS: usize = 13;
/// Клавиши открытых струн, от толстой к тонкой: ми ля ре соль си ми.
pub const OPEN: [u8; STRINGS] = [40, 45, 50, 55, 59, 64];

/// Лад на каждой струне. `None` — струна молчит.
pub type Shape = [Option<u8>; STRINGS];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Quality {
    #[default]
    Major,
    Minor,
    Seventh,
    /// Две ступени без терции: для хрипа.
    Power,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Major, Self::Minor, Self::Seventh, Self::Power];

    pub fn name(self) -> &'static str {
        match self {
            Self::Major => "МАЖОР",
            Self::Minor => "МИНОР",
            Self::Seventh => "СЕПТ",
            Self::Power => "КВИНТА",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

/// Основные тоны: от «до» до «си».
pub const ROOTS: [&str; 7] = ["ДО", "РЕ", "МИ", "ФА", "СОЛЬ", "ЛЯ", "СИ"];

/// Обычные аппликатуры, от толстой струны к тонкой. `x` — струна молчит.
const SHAPES: [[&str; ROOTS.len()]; Quality::ALL.len()] = [
    [
        "x32010", "xx0232", "022100", "133211", "320003", "x02220", "x24442",
    ],
    [
        "x35543", "xx0231", "022000", "133111", "355333", "x02210", "x24432",
    ],
    [
        "x32310", "xx0212", "020100", "131211", "320001", "x02020", "x21202",
    ],
    [
        "x355xx", "xx023x", "022xxx", "133xxx", "355xxx", "x022xx", "x244xx",
    ],
];

pub fn shape(root: usize, quality: Quality) -> Shape {
    let mut frets = SHAPES[quality as usize][root].bytes();
    std::array::from_fn(|_| {
        let fret = frets.next()?;
        fret.is_ascii_digit().then(|| fret - b'0')
    })
}

pub fn key(string: usize, fret: usize) -> u8 {
    OPEN[string] + fret as u8
}

pub fn keys(shape: Shape) -> Chord {
    let pressed = shape.iter().zip(OPEN);
    pressed.fold(0, |keys, (fret, open)| match fret {
        Some(fret) => keys | 1 << (open + fret),
        None => keys,
    })
}

/// Как взять эти ноты: каждая на самой тонкой свободной струне. Чего на грифе нет, того не видно.
pub fn fingering(keys: Chord) -> Shape {
    let mut shape = [None; STRINGS];
    let mut free = STRINGS;
    let mut from_the_top: Vec<u8> = keys_of(keys).collect();
    from_the_top.reverse();
    for key in from_the_top {
        let string = (0..free).rev().find(|string| OPEN[*string] <= key);
        if let Some(string) = string
            && usize::from(key - OPEN[string]) < FRETS
        {
            shape[string] = Some(key - OPEN[string]);
            free = string;
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    /// В аккорде только его ступени, и звучит он от основного тона.
    #[test]
    fn shapes_are_real_chords() {
        let steps: [&[u8]; 4] = [&[0, 4, 7], &[0, 3, 7], &[0, 4, 7, 10], &[0, 7]];
        for (quality, steps) in Quality::ALL.into_iter().zip(steps) {
            for (root, tone) in [0, 2, 4, 5, 7, 9, 11].into_iter().enumerate() {
                let notes: Vec<u8> = keys_of(keys(shape(root, quality))).collect();
                assert_eq!(notes[0] % 12, tone, "{} {quality:?}", ROOTS[root]);
                let mut heard: Vec<u8> = notes.iter().map(|n| (n + 12 - tone) % 12).collect();
                heard.sort_unstable();
                heard.dedup();
                // Открытый септаккорд гитаристы берут и без квинты: пальцев на неё не хватает.
                let no_fifth = quality == Quality::Seventh && heard == [0, 4, 10];
                assert!(
                    heard == steps || no_fifth,
                    "{} {quality:?}: {heard:?}",
                    ROOTS[root]
                );
            }
        }
    }

    #[test]
    fn fingering_sounds_like_the_chord() {
        for quality in Quality::ALL {
            for (root, name) in ROOTS.iter().enumerate() {
                let chord = keys(shape(root, quality));
                assert_eq!(keys(fingering(chord)), chord, "{name} {quality:?}");
            }
        }
        // Открытые аккорды берутся так же, как их показывает кнопка.
        assert_eq!(
            fingering(keys(shape(0, Quality::Major))),
            shape(0, Quality::Major)
        );
        // Ниже нижней струны нот нет.
        assert_eq!(fingering(1 << 30), [None; STRINGS]);
    }
}
