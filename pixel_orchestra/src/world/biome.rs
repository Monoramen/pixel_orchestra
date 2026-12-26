//! Местности. Каждая задаёт свой характер музыки.

use bevy::prelude::Resource;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Biome {
    #[default]
    Forest,
    Beach,
}

impl Biome {
    /// Обычная скорость музыки, ударов в минуту.
    pub fn bpm(self) -> u32 {
        match self {
            Self::Forest => 90,
            Self::Beach => 100,
        }
    }

    /// На сколько полутонов местность сдвигает мелодию, записанную в до мажоре.
    pub fn shift(self) -> i8 {
        match self {
            Self::Forest => 0,
            Self::Beach => -5,
        }
    }
}

/// Местность, по которой сейчас идёт герой.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CurrentBiome(pub Biome);
