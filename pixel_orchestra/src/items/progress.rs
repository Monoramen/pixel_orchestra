use bevy::{math::IRect, prelude::*};

use super::{Backpack, Wakes};
use crate::{
    phrases::PHRASES_PER_TRACK,
    song::TRACKS,
    synth::SOURCES,
    ui::{Canvas, Print, panel, rect},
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
    fn label(&self, celebrate: bool) -> &'static str {
        match (self.goal, celebrate) {
            (Goal::Orchestra, true) => "Звезда на карте",
            (Goal::Sources, true) => "Оркестр собран",
            (Goal::Album, true) => "Все звуки найдены",
            (Goal::Trio, _) => "Разбуди три голоса",
            (Goal::Orchestra, _) => "Собери оркестр",
            (Goal::Sources, _) => "Найди все звуки",
            (Goal::Album, _) => "Собери карточки",
            (Goal::Complete, _) => "Альбом собран",
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, celebrate: bool) {
        let color = if celebrate { 'λ' } else { '▇' };
        draw_goal(canvas, self.label(celebrate), color, self.count, self.total);
    }
}

/// Плашка цели в левом верхнем углу.
pub(super) const GOAL: IRect = rect(4, 4, 126, 27);
/// Столько ромбиков помещается в строку, дальше вместо них полоска.
const DIAMONDS: usize = 12;
const DIAMOND: [&str; 7] = [
    "...#...", "..###..", ".#####.", "#######", ".#####.", "..###..", "...#...",
];
const DIAMOND_FACE: [&str; 5] = ["..#..", ".###.", "#####", ".###.", "..#.."];

/// Что искать дальше и сколько уже есть.
pub(super) fn draw_goal(canvas: &mut Canvas, label: &str, color: char, count: usize, total: usize) {
    panel(canvas, GOAL);
    let (left, line) = (GOAL.min.x + 7, GOAL.min.y + 16);
    Print::Text.write_shaded(canvas, IVec2::new(left, GOAL.min.y + 5), label, color);
    let mut right = left;
    if total <= DIAMONDS {
        for index in 0..total {
            let at = IVec2::new(left + 8 * index as i32, line);
            let (edge, face) = if index < count {
                ('τ', 'λ')
            } else {
                ('▆', '△')
            };
            canvas.stencil(at, &DIAMOND, edge);
            canvas.stencil(at + 1, &DIAMOND_FACE, face);
            right = at.x + 8;
        }
    } else {
        let bar = rect(left, line + 1, 80, 5);
        canvas.plate(bar, '△');
        let width = (78 * count / total) as i32;
        canvas.fill(rect(bar.min.x + 1, bar.min.y + 1, width, 3), 'λ');
        right = bar.max.x;
    }
    let text = format!("{count}/{total}");
    canvas.text(IVec2::new(right + 4, line + 1), &text, 'Ψ');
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
    fn every_goal_fits_its_plate() {
        let voices = |sources: &[usize]| {
            let mut bag = Backpack::default();
            for source in sources {
                bag.add(*source, 0);
            }
            bag
        };
        let all: Vec<_> = (0..SOURCES.len()).collect();
        for bag in [
            voices(&[]),
            voices(&[0, 2, 4]),
            voices(&[0, 2, 4, 6, 8, 10]),
            voices(&all),
            Backpack::full(),
        ] {
            let (progress, room) = (bag.progress(), GOAL.width() - 12);
            for celebrate in [false, true] {
                assert!(Print::Text.width(progress.label(celebrate)) <= room);
            }
        }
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
