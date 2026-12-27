//! Источники: всё, что стоит в мире и звучит. Имя, значок и местность. Звук лежит в банке под тем же именем.

use super::bank::{BANK, Track};
use crate::{art::icons::Icon, world::Biome};

#[derive(Debug, Clone, Copy)]
pub struct Source {
    /// Имя звука в `BANK` и файла для его замены: `assets/sounds/<id>.wav`.
    pub id: &'static str,
    pub icon: Icon,
    /// Где источник водится.
    pub home: Biome,
}

const fn source(id: &'static str, icon: Icon, home: Biome) -> Source {
    Source { id, icon, home }
}

/// По дорожкам, в порядке `Track::ALL`: сначала лесной, потом пляжный.
pub const SOURCES: [Source; 12] = [
    source("kick", Icon::Kick, Biome::Forest),
    source("crash", Icon::Crash, Biome::Beach),
    source("cowbell", Icon::Cowbell, Biome::Forest),
    source("snare", Icon::Snare, Biome::Beach),
    source("hat", Icon::Hat, Biome::Forest),
    source("ride", Icon::Ride, Biome::Beach),
    source("bass", Icon::Bass, Biome::Forest),
    source("bass_synth", Icon::BassSynth, Biome::Beach),
    source("synth", Icon::Synth, Biome::Forest),
    source("electric_guitar", Icon::Guitar, Biome::Beach),
    source("lantern", Icon::Lantern, Biome::Forest),
    source("sea_lantern", Icon::Lantern, Biome::Beach),
];

impl Source {
    /// Место источника в `SOURCES`.
    pub fn find(id: &str) -> Option<usize> {
        SOURCES.iter().position(|source| source.id == id)
    }

    /// Место звука в `BANK`.
    pub fn sound(&self) -> usize {
        super::bank::find(self.id).expect("у каждого источника есть звук в банке")
    }

    pub fn track(&self) -> Track {
        BANK[self.sound()].track
    }

    /// Фонари стоят у перекрёстков, а остальные источники генератор раскладывает сам.
    pub fn is_lantern(&self) -> bool {
        self.icon == Icon::Lantern
    }
}

/// Источники дорожки, места в `SOURCES`.
pub fn sources_of(track: Track) -> impl DoubleEndedIterator<Item = usize> {
    (0..SOURCES.len()).filter(move |source| SOURCES[*source].track() == track)
}

/// Значок дорожки. `sound` — чей звук на ней играет, место в `BANK`.
/// У закрытой дорожки — её лесной источник.
pub fn track_icon(track: Track, sound: Option<usize>) -> Icon {
    let id = sound.map(|sound| BANK[sound].id);
    let owner = SOURCES.iter().find(|source| Some(source.id) == id);
    let owner = owner.or_else(|| SOURCES.iter().find(|source| source.track() == track));
    owner.expect("у каждой дорожки есть источник").icon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_track_has_a_source_in_the_forest_and_on_the_beach() {
        for (pair, track) in SOURCES.chunks(2).zip(Track::ALL) {
            assert_eq!([pair[0].home, pair[1].home], [Biome::Forest, Biome::Beach]);
            for source in pair {
                assert_eq!(source.track(), track, "{}", source.id);
                assert_eq!(track_icon(track, Some(source.sound())), source.icon);
            }
            assert_eq!(track_icon(track, None), pair[0].icon);
            assert_eq!(sources_of(track).count(), pair.len());
        }
        for (index, source) in SOURCES.iter().enumerate() {
            assert_eq!(Source::find(source.id), Some(index), "имя повторяется");
        }
    }
}
