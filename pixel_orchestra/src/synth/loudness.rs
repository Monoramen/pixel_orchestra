//! Общая громкость: пять ступеней, которые меняют на паузе.

use bevy::prelude::*;
use bevy_seedling::prelude::*;

/// Обычная громкость. Умеренная: ребёнок может играть в наушниках.
pub(crate) const MASTER_VOLUME: Volume = Volume::Linear(0.6);
/// Соседние ступени отличаются на слух одинаково, примерно на 4,6 дБ: `Volume::Linear` — это корень
/// из множителя. На верхней самая громкая песня, с пиком 1,6, ещё не упирается в лимитер.
const LEVELS: [Volume; 5] = [
    Volume::Linear(0.27),
    Volume::Linear(0.35),
    Volume::Linear(0.46),
    MASTER_VOLUME,
    Volume::Linear(0.78),
];

/// Кнопка «без звука» на прогулке. Не запоминается: игра про музыку, и начинается она со звуком.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mute(pub bool);

/// Ступень громкости, от нуля. Тихо совсем бывает только с [`Mute`].
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loudness(usize);

impl Default for Loudness {
    fn default() -> Self {
        Self(3)
    }
}

impl Loudness {
    pub const COUNT: usize = LEVELS.len();

    pub fn level(self) -> usize {
        self.0
    }

    /// Ставит ступень. Возвращает `false`, если она уже такая.
    pub fn set(&mut self, level: usize) -> bool {
        let level = level.min(Self::COUNT - 1);
        std::mem::replace(&mut self.0, level) != level
    }

    fn volume(self) -> Volume {
        LEVELS[self.0]
    }
}

pub(super) fn set_master_volume(
    loudness: Res<Loudness>,
    mut mute: ResMut<Mute>,
    mut main: Single<&mut VolumeNode, With<MainBus>>,
) {
    // Крутят громкость — значит, хотят слышать.
    if mute.0 && loudness.is_changed() {
        mute.0 = false;
    }
    let volume = if mute.0 {
        Volume::Linear(0.0)
    } else {
        loudness.volume()
    };
    if main.volume != volume {
        main.volume = volume;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_louder_and_the_usual_one_did_not_change() {
        for pair in LEVELS.windows(2) {
            let step = pair[1].decibels() - pair[0].decibels();
            assert!((4.4..=4.9).contains(&step), "{step} дБ");
        }
        assert_eq!(Loudness::default().volume(), MASTER_VOLUME);
        let loudest = LEVELS[Loudness::COUNT - 1].amp() * 1.6;
        assert!(loudest < 1.0, "лимитер: {loudest}");
    }

    #[test]
    fn level_stays_in_range() {
        let mut loudness = Loudness::default();
        assert!(loudness.set(100));
        assert_eq!(loudness.level(), Loudness::COUNT - 1);
        assert!(!loudness.set(100));
    }
}
