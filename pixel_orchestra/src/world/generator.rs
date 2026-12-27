//! Локации и чанки в них. Чанк зависит только от локации, номера и своих координат,
//! поэтому его можно выгрузить и построить заново точно таким же.

use bevy::math::IVec2;

use super::{map::Chunk, ramon};

/// Куда можно пойти. Новой локации нужна ветка в [`Generator`] и карточка в `places`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// Усадьба в Рамони, собранная по карте.
    Ramon,
}

impl Location {
    pub const ALL: &[Self] = &[Self::Ramon];
}

#[derive(Debug, Clone, Copy)]
pub struct Generator {
    location: Location,
    /// От номера зависит, кто из животных где поселился.
    seed: u32,
}

impl Generator {
    pub fn new(location: Location, seed: u32) -> Self {
        Self { location, seed }
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn start(&self) -> IVec2 {
        match self.location {
            Location::Ramon => ramon::START,
        }
    }

    pub fn chunk(&self, coord: IVec2) -> Chunk {
        match self.location {
            Location::Ramon => ramon::chunk(coord),
        }
    }
}
