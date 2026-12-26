//! Путь находки: карточка висит над источником, потом её ноты или она сама летят на полку. Без ECS.

use bevy::math::{IVec2, Vec2};

use crate::{
    phrases::{PHRASE_STEPS, Phrase, Step},
    synth::{SOURCES, bank::Track},
};

/// Сколько секунд летит одна нота или вся карточка.
pub const FLIGHT_SECONDS: f32 = 0.45;
/// Через сколько секунд за одной нотой вылетает следующая.
const NOTE_GAP: f32 = 0.06;
/// Сколько секунд место на полке показывает карточку, которая не легла в песню.
const BLINK_SECONDS: f32 = 0.5;

#[derive(Debug, Clone)]
pub struct Flight {
    /// Кто отдал карточку, место в `SOURCES`.
    pub source: usize,
    pub phrase: Phrase,
    /// Середина карточки в мире.
    pub from: Vec2,
    /// Легла ли карточка в песню. Если нет, она лежит в кармане.
    pub laid: bool,
    /// Чей звук был на дорожке раньше, место в `BANK`: его полка показывает до первой ноты.
    pub before: Option<usize>,
    /// Длина шага, секунды.
    pub step_seconds: f32,
    pub age: f32,
}

impl Flight {
    pub fn track(&self) -> Track {
        SOURCES[self.source].track()
    }

    /// Карточка висит ровно один такт.
    fn hang_seconds(&self) -> f32 {
        self.step_seconds * PHRASE_STEPS as f32
    }

    /// Сколько секунд прошло с начала полёта. Пока карточка висит, меньше нуля.
    fn flown(&self) -> f32 {
        self.age - self.hang_seconds()
    }

    pub fn is_hanging(&self) -> bool {
        self.flown() < 0.0
    }

    /// Шаг, который бежит по карточке, когда музыка стоит.
    pub fn own_step(&self) -> usize {
        (self.age / self.step_seconds) as usize % PHRASE_STEPS
    }

    fn filled_steps(&self) -> impl Iterator<Item = usize> {
        (0..PHRASE_STEPS).filter(|step| self.phrase.steps[*step].keys != 0)
    }

    /// Ноты, которые сейчас в воздухе: шаг и пройденная часть пути.
    pub fn flying_steps(&self) -> impl Iterator<Item = (usize, f32)> {
        let flown = if self.laid { self.flown() } else { -1.0 };
        self.filled_steps()
            .enumerate()
            .map(move |(order, step)| (step, (flown - order as f32 * NOTE_GAP) / FLIGHT_SECONDS))
            .filter(|(_, progress)| (0.0..1.0).contains(progress))
    }

    /// То, что ещё осталось на карточке.
    pub fn left_on_card(&self) -> Phrase {
        let mut phrase = self.phrase;
        if self.laid {
            for (order, step) in self.filled_steps().enumerate() {
                if self.flown() >= order as f32 * NOTE_GAP {
                    phrase.steps[step] = Step::default();
                }
            }
        }
        phrase
    }

    /// Пройденная часть пути карточки, которая летит целиком. `None` — уже прилетела.
    pub fn card_progress(&self) -> Option<f32> {
        let progress = (self.flown() / FLIGHT_SECONDS).max(0.0);
        (progress < 1.0).then_some(progress)
    }

    /// До полки долетела хотя бы первая нота или вся карточка.
    pub fn has_landed(&self) -> bool {
        self.flown() >= FLIGHT_SECONDS
    }

    /// Место на полке показывает, что новая карточка лежит в кармане.
    pub fn is_blinking(&self) -> bool {
        !self.laid && self.has_landed() && !self.is_over()
    }

    pub fn is_over(&self) -> bool {
        let rest = if self.laid {
            self.filled_steps().count().saturating_sub(1) as f32 * NOTE_GAP
        } else {
            BLINK_SECONDS
        };
        self.flown() >= FLIGHT_SECONDS + rest
    }
}

/// Точка пути: быстро срывается и мягко садится.
pub fn on_the_way(from: IVec2, to: IVec2, progress: f32) -> IVec2 {
    let left = 1.0 - progress.clamp(0.0, 1.0);
    to + ((from - to).as_vec2() * left * left).round().as_ivec2()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrases::Phrases;

    const STEP: f32 = 0.125;
    const HANG: f32 = 2.0;

    fn flight(laid: bool, age: f32) -> Flight {
        Flight {
            source: 0,
            phrase: Phrases::built_in().of(Track::Kick)[0],
            from: Vec2::ZERO,
            laid,
            before: None,
            step_seconds: STEP,
            age,
        }
    }

    #[test]
    fn step_runs_over_the_hanging_card() {
        let hanging = flight(true, STEP * 5.5);
        assert!(hanging.is_hanging() && hanging.own_step() == 5);
        assert_eq!(hanging.left_on_card(), hanging.phrase);
        assert_eq!(hanging.flying_steps().count(), 0);
        assert!(!flight(true, HANG).is_hanging());
    }

    #[test]
    fn notes_leave_the_card_one_by_one_and_all_arrive() {
        let first = flight(true, HANG + 0.01);
        let notes = first.filled_steps().count();
        assert!(notes > 1);
        assert_eq!(first.flying_steps().count(), 1);
        let mut seen = [false; PHRASE_STEPS];
        let mut age = HANG;
        while !flight(true, age).is_over() {
            let now = flight(true, age);
            for (step, _) in now.flying_steps() {
                seen[step] = true;
                assert_eq!(now.left_on_card().steps[step].keys, 0);
            }
            age += 0.02;
        }
        assert_eq!(seen.iter().filter(|seen| **seen).count(), notes);
        assert_eq!(flight(true, age).left_on_card(), Phrase::default());
        assert_eq!(flight(true, age).flying_steps().count(), 0);
    }

    #[test]
    fn card_for_a_busy_track_flies_whole_and_blinks_once() {
        let ages = (0..400).map(|frame| frame as f32 * 0.01);
        let blinks: Vec<_> = ages.map(|age| flight(false, age).is_blinking()).collect();
        let changes = blinks.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert_eq!(changes, 2, "зажглось и погасло");
        let flying = flight(false, HANG + 0.2);
        assert_eq!(flying.flying_steps().count(), 0);
        assert_eq!(flying.left_on_card(), flying.phrase);
        assert!(flying.card_progress().is_some_and(|part| part > 0.0));
    }

    #[test]
    fn card_without_notes_is_over_too() {
        let mut empty = flight(true, HANG);
        empty.phrase = Phrase::default();
        assert!(!empty.has_landed());
        empty.age += FLIGHT_SECONDS + 0.01;
        assert!(empty.has_landed() && empty.is_over());
    }

    #[test]
    fn way_starts_and_ends_in_its_places() {
        let (from, to) = (IVec2::new(200, 90), IVec2::new(17, 17));
        assert_eq!(on_the_way(from, to, 0.0), from);
        assert_eq!(on_the_way(from, to, 1.0), to);
    }
}
