//! Вкладка «Сочинитель»: что он напишет. То же самое меняет его меню на прогулке, выбор у них общий.

use crate::song::ramon::composer::{Genre, Key, Scale, Wishes};

/// Строка вкладки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Genre,
    Track,
    Key,
    Tempo,
}

/// Тональностей на квинтовом круге, мажорных и минорных вместе.
const KEYS: usize = 24;

/// Следующее или прошлое из `count` значений. Между последним и первым стоит «сам», он же `None`.
fn next(now: Option<usize>, count: usize, forward: bool) -> Option<usize> {
    let now = now.map_or(0, |index| index + 1);
    let step = if forward { 1 } else { count };
    ((now + step) % (count + 1)).checked_sub(1)
}

impl Wish {
    pub const ALL: [Self; 4] = [Self::Genre, Self::Track, Self::Key, Self::Tempo];

    pub fn name(self) -> &'static str {
        match self {
            Self::Genre => "Стиль",
            Self::Track => "Трек",
            Self::Key => "Тональность",
            Self::Tempo => "Темп",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Self::Track => "Вбок: прошлый, следующий",
            _ => "Нажми — выберет сам",
        }
    }

    pub fn change(self, wishes: &mut Wishes, forward: bool) {
        match self {
            Self::Genre => {
                let now = wishes.genre;
                let now = Genre::ALL.iter().position(|one| Some(*one) == now);
                wishes.genre = next(now, Genre::ALL.len(), forward).map(|at| Genre::ALL[at]);
            }
            Self::Track => wishes.turn(forward),
            Self::Key => {
                let now = wishes.key.map(|key| {
                    usize::from(key.fifths) * 2 + usize::from(key.scale == Scale::Minor)
                });
                wishes.key = next(now, KEYS, forward).map(|at| Key {
                    fifths: (at / 2) as u8,
                    scale: [Scale::Major, Scale::Minor][at % 2],
                });
            }
            Self::Tempo => wishes.change_tempo(forward),
        }
    }

    /// Нажатие посередине: пусть решает сочинитель. Трек просто следующий.
    pub fn leave_to_composer(self, wishes: &mut Wishes) {
        match self {
            Self::Genre => wishes.genre = None,
            Self::Track => wishes.turn(true),
            Self::Key => wishes.key = None,
            Self::Tempo => wishes.bpm = None,
        }
    }

    pub fn value(self, wishes: &Wishes) -> String {
        let (value, is_she) = match self {
            Self::Genre => (wishes.genre.map(|genre| genre.name().into()), false),
            Self::Track => (Some(wishes.track.to_string()), false),
            Self::Key => {
                let key = wishes.key;
                let name = key.map(|key| format!("{} {}", key.letter(), key.scale.name()));
                (name, true)
            }
            Self::Tempo => (wishes.bpm.map(|bpm| format!("{bpm} BPM")), false),
        };
        value.unwrap_or_else(|| if is_she { "Сама" } else { "Сам" }.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wish_turns_both_ways_and_is_left_to_the_composer() {
        for wish in Wish::ALL {
            let start = Wishes::default();
            let mut wishes = start;
            wish.change(&mut wishes, true);
            assert_ne!(wishes, start, "{wish:?}");
            if wish != Wish::Tempo {
                wish.change(&mut wishes, false);
                assert_eq!(wishes, start, "{wish:?}");
            }
            if wish != Wish::Track {
                wish.change(&mut wishes, true);
                wish.leave_to_composer(&mut wishes);
                assert_eq!(wishes, start, "{wish:?}");
            }
        }
    }

    #[test]
    fn keys_go_round_and_all_differ() {
        let mut wishes = Wishes::default();
        let mut seen = Vec::new();
        for _ in 0..=KEYS {
            let value = Wish::Key.value(&wishes);
            assert!(!seen.contains(&value), "{value}");
            seen.push(value);
            Wish::Key.change(&mut wishes, true);
        }
        assert_eq!(wishes, Wishes::default());
    }
}
