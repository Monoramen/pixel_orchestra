use bevy::prelude::*;

use super::{Backpack, Wakes};
use crate::{
    phrases::PHRASES_PER_TRACK,
    song::TRACKS,
    synth::SOURCES,
    ui::{Canvas, rect},
    world::WorldMap,
};

const TRIO: usize = 3;
const CARDS: usize = SOURCES.len() * PHRASES_PER_TRACK;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Goal {
    Trio,
    Orchestra,
    Sources,
    Album,
    Complete,
}

pub(super) struct Progress {
    pub goal: Goal,
    count: usize,
    total: usize,
    tracks: [bool; TRACKS],
}

impl Backpack {
    pub(super) fn progress(&self) -> Progress {
        let mut tracks = [false; TRACKS];
        let mut sources = 0;
        let mut cards = 0;
        for (index, source) in SOURCES.iter().enumerate() {
            if self.has_any(index) {
                tracks[source.track().index()] = true;
                sources += 1;
                cards += (0..PHRASES_PER_TRACK)
                    .filter(|&p| self.has(index, p))
                    .count();
            }
        }
        let voices = tracks.iter().filter(|&&open| open).count();
        let (goal, count, total) = if voices < TRIO {
            (Goal::Trio, voices, TRIO)
        } else if voices < TRACKS {
            (Goal::Orchestra, voices, TRACKS)
        } else if sources < SOURCES.len() {
            (Goal::Sources, sources, SOURCES.len())
        } else if cards < CARDS {
            (Goal::Album, cards, CARDS)
        } else {
            (Goal::Complete, CARDS, CARDS)
        };
        Progress {
            goal,
            count,
            total,
            tracks,
        }
    }

    pub(crate) fn guide(&self, map: &WorldMap, wakes: &Wakes, hero: IVec2) -> Option<IVec2> {
        let progress = self.progress();
        if matches!(progress.goal, Goal::Trio | Goal::Complete) {
            return None;
        }
        map.chunks()
            .flat_map(|(_, chunk)| chunk.sources())
            .filter(|spot| {
                let useful = match progress.goal {
                    Goal::Orchestra => !progress.tracks[SOURCES[spot.source].track().index()],
                    Goal::Sources => !self.has_any(spot.source),
                    Goal::Album => self.next(spot.source, spot.phrase).is_some(),
                    _ => false,
                };
                useful && wakes.0.get(&spot.tile).is_some_and(|wake| !wake.is_awake())
            })
            .map(|spot| spot.tile)
            .min_by_key(|tile| ((*tile - hero).length_squared(), tile.y, tile.x))
    }
}

impl Progress {
    pub fn draw(&self, canvas: &mut Canvas, celebrate: bool) {
        let label = match (self.goal, celebrate) {
            (Goal::Orchestra, true) => "ЗВЕЗДА НА КАРТЕ",
            (Goal::Sources, true) => "ОРКЕСТР СОБРАН",
            (Goal::Album, true) => "ВСЕ ЗВУКИ НАЙДЕНЫ",
            (Goal::Trio, _) => "РАЗБУДИ ТРИ ГОЛОСА",
            (Goal::Orchestra, _) => "СОБЕРИ ОРКЕСТР",
            (Goal::Sources, _) => "НАЙДИ ВСЕ ЗВУКИ",
            (Goal::Album, _) => "СОБЕРИ КАРТОЧКИ",
            (Goal::Complete, _) => "АЛЬБОМ СОБРАН",
        };
        canvas.text_centered(179, 11, label, if celebrate { 'y' } else { 'w' });
        canvas.fill(rect(137, 21, 55, 3), 'k');
        let width = (53 * self.count / self.total) as i32;
        canvas.fill(rect(138, 22, width, 1), 'y');
        canvas.text_centered(208, 20, &format!("{}/{}", self.count, self.total), 'S');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        items::wake::Wake,
        world::{Cell, Chunk, Ground, ItemSpot},
    };

    #[test]
    fn star_skips_known_tracks_and_awake_sources() {
        let mut map = WorldMap::new(IVec2::ZERO);
        let mut chunk = Chunk::from_fn(|_| Cell::empty(Ground::Grass));
        let mut wakes = Wakes::default();
        for source in [1, 6, 8] {
            let tile = IVec2::new(source as i32, 1);
            let spot = ItemSpot {
                tile,
                source,
                phrase: 0,
            };
            chunk.items.push(spot);
            if source == 6 {
                wakes.rouse(spot);
            } else {
                wakes
                    .0
                    .insert(tile, Wake::new(SOURCES[source].track(), tile, false));
            }
        }
        map.insert(IVec2::ZERO, chunk);
        let mut bag = Backpack::default();
        bag.add(0, 0);
        bag.add(2, 0);
        assert_eq!(bag.guide(&map, &wakes, IVec2::ZERO), None);
        bag.add(4, 0);
        assert_eq!(bag.guide(&map, &wakes, IVec2::ZERO), Some(IVec2::new(8, 1)));
        bag.add(8, 0);
        assert_eq!(bag.guide(&map, &wakes, IVec2::ZERO), None);
    }

    #[test]
    fn repeated_voices_count_as_cards_but_do_not_unlock_the_guide() {
        let mut bag = Backpack::default();
        for source in [0, 0, 1, 2] {
            bag.add(source, 0);
        }
        assert_eq!(bag.progress().count, 2);
        bag.add(4, 0);
        assert_eq!(bag.progress().goal, Goal::Orchestra);
        for source in [6, 8, 10] {
            bag.add(source, 0);
        }
        assert_eq!(bag.progress().goal, Goal::Sources);
        assert_eq!(bag.progress().count, 7);
        for source in [3, 5, 7, 9, 11] {
            bag.add(source, 0);
        }
        assert_eq!(bag.progress().goal, Goal::Album);
        assert_eq!(bag.progress().count, 13);
        assert_eq!(Backpack::full().progress().goal, Goal::Complete);
    }
}
