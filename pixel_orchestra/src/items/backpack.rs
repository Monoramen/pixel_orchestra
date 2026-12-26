//! Рюкзак: какие карточки ребёнок уже нашёл. Карточка — это фраза вместе со звуком источника.

use bevy::prelude::Resource;

use crate::{phrases::PHRASES_PER_TRACK, synth::SOURCES};

/// Для каждого источника из `SOURCES` — какие из фраз его дорожки уже найдены.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Backpack([[bool; PHRASES_PER_TRACK]; SOURCES.len()]);

impl Backpack {
    /// Всё уже найдено.
    pub fn full() -> Self {
        Self([[true; PHRASES_PER_TRACK]; SOURCES.len()])
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn has(&self, source: usize, phrase: usize) -> bool {
        self.0[source][phrase]
    }

    /// Есть ли хоть одна карточка этого источника.
    pub fn has_any(&self, source: usize) -> bool {
        self.0[source].contains(&true)
    }

    /// Кладёт карточку и возвращает номер её фразы. Если такая уже есть, берётся следующая по кругу,
    /// а если собраны все — `None`.
    pub fn add(&mut self, source: usize, phrase: usize) -> Option<usize> {
        let new = self.next(source, phrase)?;
        self.0[source][new] = true;
        Some(new)
    }

    /// Какую фразу отдаст источник, если разбудить его сейчас.
    pub fn next(&self, source: usize, phrase: usize) -> Option<usize> {
        (0..PHRASES_PER_TRACK)
            .map(|next| (phrase + next) % PHRASES_PER_TRACK)
            .find(|phrase| !self.has(source, *phrase))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_card_gives_the_next_one_until_all_are_found() {
        let mut backpack = Backpack::default();
        assert!(backpack.is_empty());
        let given: Vec<_> = (0..7).map(|_| backpack.add(1, 4)).collect();
        let expected = [Some(4), Some(5), Some(0), Some(1), Some(2), Some(3), None];
        assert_eq!(given, expected);
        assert!(backpack.has(1, 4) && !backpack.has(0, 4));
        assert!(backpack.next(1, 0).is_none() && !backpack.has_any(0));
    }
}
