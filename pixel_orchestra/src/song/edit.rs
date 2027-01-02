//! Правки нот: высота, длина, громкость и карточка целиком. Каждая отменяется одним нажатием.
//!
//! У всех нот одного шага длина и громкость общие, поэтому аккорд меняется вместе.

use super::{BANK, PHRASE_STEPS, Phrase, Song, Step, Track};
use crate::{
    items::Backpack,
    phrases::{Chord, RUNGS, chord, keys_of, rung},
    synth::{SOURCES, sources_of},
};

/// Клавиши аккорда, которые видны на этой высоте. Чужая клавиша видна на ближайшей.
fn on_rung(track: usize, keys: Chord, level: usize) -> impl Iterator<Item = u8> {
    keys_of(keys).filter(move |key| rung(Track::ALL[track], *key).0 == level)
}

/// Клавиша одной из восьми высот.
pub fn rung_key(track: usize, level: usize) -> u8 {
    Track::ALL[track].home_keys()[0] + RUNGS[level]
}

impl Song {
    /// Нота, которую видно на этой высоте: её клавиша и сколько шагов она тянется, не дальше конца такта.
    pub fn visible_note(&self, track: usize, level: usize, step: usize) -> Option<(u8, usize)> {
        let keys = self.step(track, step).keys;
        // На одной высоте видна одна нота, и своя важнее чужой.
        let key = on_rung(track, keys, level).max_by_key(|key| rung(Track::ALL[track], *key).1)?;
        let length = self.held_steps(track, step, key).max(1);
        Some((key, length.min(PHRASE_STEPS - step)))
    }

    /// Шаг, с которого начинается нота, видная в этой клетке.
    pub fn note_start(&self, track: usize, level: usize, step: usize) -> Option<usize> {
        (0..=step).rev().find(|start| {
            self.visible_note(track, level, *start)
                .is_some_and(|(_, length)| start + length > step)
        })
    }

    /// Добавляет ноту. Если в шаге уже что-то звучит, получается аккорд.
    pub fn add_note(&mut self, track: usize, level: usize, step: usize) {
        self.remember();
        let step = &mut self.tracks[track].steps[step];
        if step.keys == 0 {
            (step.length, step.loud) = (1, true);
        }
        step.keys |= chord(&[rung_key(track, level)]);
    }

    /// Убирает всё, что видно на этой высоте, вместе с нотой мимо восьми высот.
    pub fn remove_note(&mut self, track: usize, level: usize, start: usize) {
        self.remember();
        let step = &mut self.tracks[track].steps[start];
        for key in on_rung(track, step.keys, level) {
            step.keys &= !(1 << key);
        }
        if step.keys == 0 {
            *step = Step::default();
        }
    }

    /// Длина, до которой можно дотянуть ноту: до следующей на той же высоте или до конца такта.
    pub fn fit_length(&self, track: usize, level: usize, start: usize, length: usize) -> usize {
        let steps = &self.tracks[track].steps;
        let room = (1..PHRASE_STEPS - start)
            .find(|after| on_rung(track, steps[start + after].keys, level).count() > 0)
            .unwrap_or(PHRASE_STEPS - start);
        length.clamp(1, room)
    }

    /// Меняет длину нот шага. Перед этим нужны `fit_length` и `remember`.
    pub fn set_length(&mut self, track: usize, start: usize, length: usize) {
        let step = &mut self.tracks[track].steps[start];
        if step.keys != 0 {
            step.length = length as u8;
        }
    }

    /// Громкие ноты шага становятся тихими и наоборот.
    pub fn toggle_loud(&mut self, track: usize, step: usize) {
        if self.has(track, step) {
            self.remember();
            let step = &mut self.tracks[track].steps[step];
            step.loud = !step.loud;
        }
    }

    /// Лежит ли на дорожке эта карточка: те же ноты и звук того же источника.
    pub fn has_card(&self, sound: usize, phrase: &Phrase) -> bool {
        let track = BANK[sound].track.index();
        self.source(track) == Some(sound) && self.tracks[track].steps == phrase.steps
    }

    /// Кладёт карточку вместо того, что было на дорожке.
    /// Если источник тот же, накрученные ручки остаются, как и у `take_card`.
    pub fn put_card(&mut self, sound: usize, phrase: &Phrase) {
        if !self.has_card(sound, phrase) {
            self.remember();
            self.lay_card(sound, phrase);
        }
    }

    pub(super) fn lay_card(&mut self, sound: usize, phrase: &Phrase) {
        self.lay_sound(sound);
        let track = &mut self.tracks[BANK[sound].track.index()];
        track.steps = phrase.steps;
        track.without_estate = true;
    }

    /// Звуки дорожки, которые можно поставить: чьи карточки уже найдены и тот, что играет. Места в `BANK`.
    pub fn found_sounds(&self, backpack: &Backpack, track: usize) -> Vec<usize> {
        sources_of(Track::ALL[track])
            .map(|source| (source, SOURCES[source].sound()))
            .filter(|(source, sound)| {
                backpack.has_any(*source) || self.source(track) == Some(*sound)
            })
            .map(|(_, sound)| sound)
            .chain(
                self.gifts
                    .iter()
                    .copied()
                    .filter(|gift| BANK[*gift].track.index() == track),
            )
            .collect()
    }

    /// Следующий или прошлый найденный звук дорожки, по кругу. `None` — менять не на что.
    pub fn next_sound(&self, backpack: &Backpack, track: usize, forward: bool) -> Option<usize> {
        let sounds = self.found_sounds(backpack, track);
        let now = self.source(track)?;
        let now = sounds.iter().position(|sound| *sound == now)?;
        let step = if forward { 1 } else { sounds.len() - 1 };
        (sounds.len() > 1).then(|| sounds[(now + step) % sounds.len()])
    }

    /// Ставит на дорожку другой звук целиком, со всеми ручками. Ноты остаются.
    pub fn put_sound(&mut self, sound: usize) {
        let track = BANK[sound].track.index();
        let is_same = self.source(track) == Some(sound);
        if !is_same || self.live_kit(track).is_some() {
            self.remember();
            self.lay_sound(sound);
        }
    }

    fn lay_sound(&mut self, sound: usize) {
        let track = &mut self.tracks[BANK[sound].track.index()];
        if track.source != Some(sound) {
            track.source = Some(sound);
            track.kit = super::initial_kit(sound, self.ambient);
        }
        // Звук, выбранный игроком, заменяет и звук партии усадьбы.
        let (track, kit) = (
            BANK[sound].track.index(),
            super::initial_kit(sound, self.ambient),
        );
        if let Some(live) = &mut self.live {
            live.put(track, kit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{phrases::Phrases, synth::bank::find};
    use synth_engine::ParamId;

    const LEAD: usize = Track::Lead as usize;

    fn note(keys: &[u8], length: u8) -> Step {
        Step {
            keys: chord(keys),
            length,
            loud: true,
        }
    }

    #[test]
    fn card_replaces_notes_and_sound_and_one_undo_returns_both() {
        let phrases = Phrases::built_in();
        let [synth, guitar] = ["synth", "electric_guitar"].map(|id| find(id).unwrap());
        let cards = phrases.of(Track::Lead);
        let mut song = Song::default();
        song.take_card(synth, &cards[0]);
        song.turn(LEAD, ParamId::Cutoff, 0.3);
        song.finish_turn();
        let before = song.tracks[LEAD];

        song.put_card(guitar, &cards[1]);
        assert!(song.has_card(guitar, &cards[1]) && !song.has_card(synth, &cards[1]));
        assert_eq!(*song.kit(LEAD), BANK[guitar].kit());
        // Та же карточка ещё раз ничего не меняет, и лишней отмены нет.
        song.put_card(guitar, &cards[1]);
        song.undo();
        assert_eq!(song.tracks[LEAD], before);

        song.put_card(synth, &cards[2]);
        assert_eq!(*song.kit(LEAD), before.kit, "ручки того же источника");
    }

    #[test]
    fn card_is_recognized_until_its_notes_change() {
        let phrases = Phrases::built_in();
        let card = &phrases.of(Track::Lead)[0];
        let synth = find("synth").unwrap();
        let mut song = Song::default();
        song.take_card(synth, card);
        let start = (0..PHRASE_STEPS).find(|step| song.has(LEAD, *step));
        song.toggle_loud(LEAD, start.unwrap());
        assert!(!song.has_card(synth, card));
        song.undo();
        assert!(song.has_card(synth, card));
    }

    #[test]
    fn length_stops_at_the_end_of_the_bar_and_at_the_next_same_note() {
        let mut song = Song::all_open();
        song.add_note(LEAD, 2, 13);
        assert_eq!(song.fit_length(LEAD, 2, 13, 9), 3);
        assert_eq!(song.fit_length(LEAD, 2, 13, 0), 1);
        assert_eq!(song.fit_length(LEAD, 2, 15, 9), 1);
        song.add_note(LEAD, 2, 4);
        song.add_note(LEAD, 5, 6);
        // Другая высота не мешает, а такая же нота останавливает.
        assert_eq!(song.fit_length(LEAD, 2, 4, 20), 9);
        // Записанная длина может выходить за такт, но в сетке нота кончается вместе с ним.
        song.set_length(LEAD, 13, 16);
        assert_eq!(song.visible_note(LEAD, 2, 13), Some((64, 3)));
    }

    #[test]
    fn long_note_is_found_by_its_tail_until_the_next_one_starts() {
        let mut song = Song::all_open();
        song.set_step(LEAD, 2, note(&[60, 67], 6));
        song.set_step(LEAD, 5, note(&[60], 1));
        let starts = |level| [1, 2, 4, 5, 6, 7, 8].map(|step| song.note_start(LEAD, level, step));
        let (long, short) = (Some(2), Some(5));
        assert_eq!(starts(0), [None, long, long, short, None, None, None]);
        assert_eq!(starts(3), [None, long, long, long, long, long, None]);
    }

    #[test]
    fn notes_of_one_step_are_a_chord() {
        let mut song = Song::all_open();
        song.add_note(LEAD, 0, 0);
        song.set_length(LEAD, 0, 4);
        song.add_note(LEAD, 3, 0);
        assert_eq!(*song.step(LEAD, 0), note(&[60, 67], 4));
        song.remove_note(LEAD, 0, 0);
        assert_eq!(*song.step(LEAD, 0), note(&[67], 4));
        song.remove_note(LEAD, 3, 0);
        assert_eq!(*song.step(LEAD, 0), Step::default());
        song.undo();
        assert!(song.has(LEAD, 0));
    }

    #[test]
    fn note_beside_the_eight_heights_is_seen_nearby_and_can_be_removed() {
        let mut song = Song::all_open();
        song.set_step(LEAD, 3, note(&[61, 72], 1));
        assert_eq!(song.visible_note(LEAD, 0, 3), Some((61, 1)));
        // Своя нота на той же высоте закрывает чужую, а уходят они вместе.
        song.add_note(LEAD, 0, 3);
        assert_eq!(song.visible_note(LEAD, 0, 3), Some((60, 1)));
        song.remove_note(LEAD, 0, 3);
        assert_eq!(*song.step(LEAD, 3), note(&[72], 1));
    }
}
