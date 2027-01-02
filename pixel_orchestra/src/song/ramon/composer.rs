//! Сочинитель: пишет музыку усадьбы сам, по такту, и слушает прогулку.
//!
//! Трек — это схема из каталога (`form`): стиль, тональность и части, которые повторяются и сменяются.
//! Место прогулки выбирает лад, шаги — сколько партий играет поверх части, погода и ночь — окраску.
//! Ноты записаны на белых клавишах, а тональность сдвигает всю музыку вместе с карточками игрока,
//! поэтому они всегда в лад. Без ECS: настроение приносит [`Mood`].

mod band;
mod form;
mod parts;
mod patches;

use bevy::math::IVec2;

pub(crate) use form::{Genre, Key, Kind, Plan, Scale, Wishes};

use self::form::Moment;
use super::{road::settle, score::Strike, *};
use crate::{
    concert::score::lead,
    world::{ecology::Zone, noise::chance},
};

/// Части трека складываются из фраз по столько тактов.
const PHRASE: usize = 4;
/// Гамма и её пять ступеней для мелодии.
const WHITE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const PENTATONIC: [u8; 5] = [0, 2, 4, 7, 9];
const MELODY: std::ops::RangeInclusive<u8> = 57..=88;
/// Самая низкая нота баса.
const BASS: u8 = 36;
/// Все дорожки движка, на которых играет сочинитель.
pub(super) const CHANNELS: [u8; 10] = [
    voice(Kick),
    voice(Snare),
    voice(Hat),
    voice(Bass),
    voice(Lead),
    voice(Pad),
    TOM as u8,
    CYMBAL as u8,
    PIANO as u8,
    BELL as u8,
];
/// Кто приседает под бочку и насколько.
const DUCKED: [(u8, f32); 4] = [
    (voice(Pad), 0.5),
    (voice(Bass), 0.4),
    (voice(Lead), 0.3),
    (PIANO as u8, 0.15),
];

/// Что происходит на прогулке.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mood {
    pub place: Zone,
    /// От 0 (стоит) до 1 (бежит).
    pub energy: f32,
    pub rain: f32,
    pub wind: f32,
    pub winter: bool,
    pub night: bool,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            place: Zone::Park,
            energy: 0.0,
            rain: 0.0,
            wind: 0.0,
            winter: false,
            night: false,
        }
    }
}

/// Партия вступает, когда густота дошла до этого числа. Аккорды и шорохи слышны всегда.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Chords,
    Texture,
    Bass,
    Arp,
    Melody,
    Pulse,
    Kick,
    Snare,
}

impl Part {
    fn enters_at(self) -> f32 {
        match self {
            Self::Chords | Self::Texture => f32::NEG_INFINITY,
            Self::Bass => 0.1,
            Self::Arp => 0.25,
            Self::Melody => 0.35,
            Self::Pulse => 0.42,
            Self::Kick => 0.5,
            Self::Snare => 0.65,
        }
    }

    fn channel(self) -> usize {
        match self {
            Self::Chords => Pad.index(),
            Self::Texture => BELL,
            Self::Bass => Bass.index(),
            Self::Arp => Lead.index(),
            Self::Melody => PIANO,
            Self::Pulse => Hat.index(),
            Self::Kick => Kick.index(),
            Self::Snare => Snare.index(),
        }
    }
}

/// Основные тоны аккордов, по одному на такт.
fn progressions(scale: Scale) -> [[u8; PHRASE]; 6] {
    const C: u8 = 0;
    const D: u8 = 2;
    const E: u8 = 4;
    const F: u8 = 5;
    const G: u8 = 7;
    const A: u8 = 9;
    match scale {
        Scale::Major => [
            [C, A, F, G],
            [F, C, D, A],
            [C, E, F, G],
            [F, G, E, A],
            [C, G, A, F],
            [C, C, F, F],
        ],
        Scale::Minor => [
            [A, F, C, G],
            [A, D, F, E],
            [F, G, A, A],
            [A, G, F, G],
            [A, C, D, F],
            [A, A, F, F],
        ],
        // Минор со светлой шестой ступенью.
        Scale::Dorian => [
            [D, G, D, C],
            [D, F, G, A],
            [D, D, F, G],
            [D, C, G, D],
            [D, A, C, G],
            [D, D, G, G],
        ],
        // Мажор без вводного тона, он шагает.
        Scale::Mixolydian => [
            [G, F, C, G],
            [G, D, F, C],
            [G, G, F, C],
            [G, C, F, D],
            [G, A, C, F],
            [G, G, C, C],
        ],
    }
}

/// Аккорд из белых клавиш. `colour` — из чего он сложен: с ноной, простой септаккорд или без терции.
/// У «ми» нона звучала бы резко, там её нет.
fn chord(root: u8, colour: usize) -> Vec<u8> {
    let degree = WHITE.iter().position(|key| *key == root).unwrap_or(0);
    let third_up = |count: usize| WHITE[(degree + 2 * count) % WHITE.len()];
    let thirds = match colour {
        _ if root == 4 => [0, 1, 2, 3],
        0 => [4, 1, 2, 3],
        1 => [0, 1, 2, 3],
        2 => [0, 2, 3, 4],
        _ => [0, 1, 2, 4],
    };
    let mut classes: Vec<_> = thirds.map(third_up).into();
    classes.sort_unstable();
    classes
}

/// `hits` ударов как можно ровнее по шагам такта (евклидов ритм).
fn spread(hits: usize, turn: usize) -> impl Iterator<Item = usize> {
    (0..LOOP_STEPS).filter(move |step| {
        let place = (step + LOOP_STEPS - turn % LOOP_STEPS) % LOOP_STEPS;
        (place * hits) % LOOP_STEPS < hits
    })
}

pub(super) struct Composer {
    plan: Plan,
    /// Такт трека, который пишут сейчас.
    bar: usize,
    /// Место прогулки. Лад меняется только вместе с частью.
    place: Zone,
    /// Прежний аккорд: от него голоса идут к новому кратчайшим путём.
    voices: Vec<u8>,
    /// Какая половина круга нот написана последней.
    written: Option<usize>,
}

/// Что играет сочинитель сейчас, для показа.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NowPlaying {
    pub plan: Plan,
    pub key: Key,
    /// Номер части и такт внутри неё.
    pub section: usize,
    pub bar: usize,
}

/// Что произошло на границе такта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    SameBar,
    NextBar,
    /// Начался другой трек: у него другие инструменты.
    NewTrack,
}

impl Composer {
    pub fn new(wishes: &Wishes) -> Self {
        Self {
            plan: Plan::new(wishes),
            bar: 0,
            place: Zone::Park,
            voices: vec![57, 60, 64, 67],
            written: None,
        }
    }

    /// Случайность зависит только от трека, назначения и места.
    fn chance(&self, salt: u32, x: usize, y: usize) -> f32 {
        chance(self.plan.seed, salt, IVec2::new(x as i32, y as i32))
    }

    /// Одно из `count`.
    fn pick(&self, salt: u32, at: usize, count: usize) -> usize {
        (self.chance(salt, at, 0) * count as f32) as usize
    }

    fn moment(&self) -> Moment {
        Moment::new(&self.plan, self.bar)
    }

    /// Темп и сдвиг высоты следующего такта: транспорту они нужны до того, как такт начнётся.
    pub fn coming(&self, wishes: &Wishes) -> (u32, i8) {
        if !self.plan.is_for(wishes) {
            Plan::new(wishes).clock(wishes)
        } else if self.bar + 1 >= self.plan.bars() && self.written.is_some() {
            let mut next = *wishes;
            next.turn(true);
            Plan::new(&next).clock(&next)
        } else {
            self.plan.clock(wishes)
        }
    }

    pub fn now(&self, wishes: &Wishes) -> NowPlaying {
        let (section, bar) = self.plan.find(self.bar);
        NowPlaying {
            plan: self.plan,
            key: self.plan.key(wishes, self.place),
            section,
            bar,
        }
    }

    /// Круг нот — два такта: один играет, прежний ещё слышен и виден на сетке.
    /// Новый такт пишется, когда до него дошли.
    pub fn turn(
        &mut self,
        tick: usize,
        steps: &mut [Vec<Strike>],
        mood: &Mood,
        wishes: &mut Wishes,
    ) -> Turn {
        let half = tick / LOOP_STEPS;
        let before = self.written.replace(half);
        if before == Some(half) {
            return Turn::SameBar;
        }
        let mut turn = Turn::NextBar;
        if before.is_some() {
            self.bar += 1;
        }
        let is_over = self.bar >= self.plan.bars();
        if is_over && self.plan.is_for(wishes) {
            wishes.turn(true);
        }
        if !self.plan.is_for(wishes) {
            (self.plan, self.bar) = (Plan::new(wishes), 0);
            turn = Turn::NewTrack;
        }
        let bar = self.write(mood, wishes);
        for (place, strikes) in steps[half * LOOP_STEPS..].iter_mut().zip(bar) {
            *place = strikes;
        }
        turn
    }

    /// Ноты нынешнего такта.
    fn write(&mut self, mood: &Mood, wishes: &Wishes) -> Vec<Vec<Strike>> {
        let moment = self.moment();
        if moment.place == 0 {
            self.place = mood.place;
        }
        let scale = self.plan.key(wishes, self.place).scale;
        // У каждой темы свой оборот, и он возвращается вместе с ней.
        let place = self.plan.rotate(1, 6) + moment.section.theme * 5;
        let chords = progressions(scale)[place % 6];
        // В эмбиенте и в каждом третьем треке аккорд стоит два такта.
        let is_slow = self.plan.genre == Genre::Ambient || self.plan.rotate(51, 3) == 0;
        let slow = if is_slow { 2 } else { 1 };
        let root = chords[moment.place / slow % PHRASE];
        self.voices = lead(&self.voices, &chord(root, self.plan.rotate(52, 4)));

        let mut page = self.page(moment.density(mood.energy));
        match self.guitar() {
            Some(crunch) => self.strum_guitar(&mut page, root, crunch),
            None => self.chords(&mut page),
        }
        self.texture(&mut page, mood);
        self.bass(&mut page, root);
        self.arp(&mut page);
        self.melody(&mut page);
        self.drums(&mut page);
        page.finish(self.chance(53, moment.section.round, 0) < 0.7)
    }

    /// Кто и насколько приседает под бочку: в клубе сильнее всего.
    pub fn ducked(&self) -> [(u8, f32); 4] {
        let pump = match self.plan.genre {
            Genre::Club => 1.6,
            Genre::Idm => 1.0,
            Genre::Ambient | Genre::Song => 0.6,
        };
        DUCKED.map(|(channel, depth)| (channel, depth * pump))
    }
}

pub(super) fn arrangement(mood: &Mood, wishes: &Wishes) -> Arrangement {
    let composer = Composer::new(wishes);
    let (kits, extra) = composer.kits(mood);
    let steps = (0..2 * LOOP_STEPS).map(|_| Vec::new()).collect();
    Arrangement {
        kits,
        extra,
        composer: Some(composer),
        ..Arrangement::ami(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: [Zone; 4] = [Zone::Street, Zone::Lawn, Zone::Park, Zone::Wild];
    type Bar = Vec<Vec<Strike>>;

    fn mood(place: Zone, energy: f32) -> Mood {
        Mood {
            place,
            energy,
            ..Mood::default()
        }
    }

    fn wishes(track: u32, genre: Genre) -> Wishes {
        Wishes {
            track,
            genre: Some(genre),
            ..Wishes::default()
        }
    }

    /// Трек целиком и его схема.
    fn track(wishes: &Wishes, mood: Mood) -> (Plan, Vec<Bar>) {
        let mut composer = Composer::new(wishes);
        let count = composer.plan.bars();
        let bars = (0..count).map(|bar| {
            composer.bar = bar;
            composer.write(&mood, wishes)
        });
        let bars = bars.collect();
        (composer.plan, bars)
    }

    fn tracks(bar: &Bar) -> Vec<usize> {
        let mut tracks: Vec<_> = bar.iter().flatten().map(|strike| strike.track).collect();
        tracks.sort_unstable();
        tracks.dedup();
        tracks
    }

    #[test]
    fn every_note_is_in_tune_with_cards_and_ends_inside_its_bar() {
        let drums = [Kick.index(), Snare.index(), Hat.index(), TOM, CYMBAL];
        for (place, genre) in PLACES.into_iter().flat_map(|a| Genre::ALL.map(|b| (a, b))) {
            for number in 1..12 {
                let (_, bars) = track(&wishes(number, genre), mood(place, 1.0));
                for bar in &bars {
                    for (step, strikes) in bar.iter().enumerate() {
                        for strike in strikes {
                            let end = step as f64 + strike.offset + strike.length;
                            assert!(strike.length > 0.0 && end < LOOP_STEPS as f64);
                            assert!((0.0..=1.0).contains(&strike.velocity));
                            let is_drum = drums.contains(&strike.track);
                            assert!(is_drum || WHITE.contains(&(strike.key % 12)));
                            assert!(strike.track != PIANO || MELODY.contains(&strike.key));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn steps_add_parts_on_top_of_the_section() {
        let all = |energy| {
            let (plan, bars) = track(&wishes(3, Genre::Song), mood(Zone::Park, energy));
            let count: usize = bars.iter().flatten().map(Vec::len).sum();
            let verse = plan.form.iter().position(|one| one.kind == Kind::Verse);
            let before = &plan.form[..verse.unwrap()];
            let bar = before.iter().map(|one| one.bars).sum::<usize>();
            (tracks(&bars[bar]), count)
        };
        let ((still, few), (running, many)) = (all(0.0), all(1.0));
        assert!(!still.contains(&Kick.index()) && still.contains(&Pad.index()));
        assert!(running.contains(&Kick.index()) && running.contains(&Snare.index()));
        assert!(few < many, "{few} {many}");
    }

    #[test]
    fn sections_sound_different_and_the_theme_comes_back() {
        let sections = |form: &[form::Section], kind| {
            let places = form.iter().enumerate();
            let found = places.filter(|(_, one)| one.kind == kind);
            found.map(|(index, _)| index).collect::<Vec<_>>()
        };
        for number in 1..30 {
            let (plan, bars) = track(&wishes(number, Genre::Song), mood(Zone::Park, 0.5));
            let (verses, choruses) = (
                sections(&plan.form, Kind::Verse),
                sections(&plan.form, Kind::Chorus),
            );
            let rhythm = |section: usize| -> Vec<usize> {
                let start: usize = plan.form[..section].iter().map(|one| one.bars).sum();
                let steps = bars[start..][..PHRASE - 1].iter().flatten().enumerate();
                steps
                    .filter(|(_, all)| all.iter().any(|one| one.track == PIANO))
                    .map(|(step, _)| step)
                    .collect()
            };
            assert!(!rhythm(choruses[0]).is_empty(), "трек {number}");
            for again in &choruses[1..] {
                if plan.form[*again].theme == plan.form[choruses[0]].theme {
                    assert_eq!(rhythm(choruses[0]), rhythm(*again), "трек {number}");
                }
            }
            if plan.form[verses[0]].theme != plan.form[choruses[0]].theme {
                assert_ne!(rhythm(choruses[0]), rhythm(verses[0]), "трек {number}");
            }
        }
    }

    #[test]
    fn neighbours_in_the_catalogue_never_share_sounds_or_beats() {
        for genre in Genre::ALL {
            let open = |number| {
                let wishes = wishes(number, genre);
                let composer = Composer::new(&wishes);
                let (_, bars) = track(&wishes, mood(Zone::Park, 1.0));
                (composer.kits(&Mood::default()), bars)
            };
            for number in 1..25 {
                let ((kits, extra), bars) = open(number);
                let ((next, next_extra), next_bars) = open(number + 1);
                for (index, (one, other)) in kits.iter().zip(&next).enumerate() {
                    assert_ne!(one, other, "{genre:?} {number}, дорожка {index}");
                }
                assert_ne!(extra[2], next_extra[2]);
                assert_ne!(extra[3], next_extra[3]);
                let same = bars.iter().filter(|bar| next_bars.contains(bar)).count();
                assert_eq!(same, 0, "{genre:?} {number}");
            }
        }
    }

    #[test]
    fn club_drops_even_when_the_player_stands() {
        for number in 1..30 {
            let (plan, bars) = track(&wishes(number, Genre::Club), mood(Zone::Park, 0.0));
            let mut start = 0;
            let mut beats = Vec::new();
            for section in plan.form.iter() {
                let first = &bars[start];
                start += section.bars;
                if section.kind == Kind::Chorus {
                    let all = tracks(first);
                    for part in [Part::Kick, Part::Snare, Part::Bass] {
                        assert!(all.contains(&part.channel()), "{number}: {part:?}");
                    }
                    assert!(all.contains(&CYMBAL));
                    beats.push(first);
                }
            }
            // Второй дроп не повторяет первый.
            assert!(beats.len() >= 2 && beats[0] != beats[1], "{number}");
        }
    }

    #[test]
    fn genres_have_their_own_beat() {
        let beat = |genre, wanted: usize| {
            let (plan, bars) = track(&wishes(5, genre), mood(Zone::Lawn, 1.0));
            let verse = plan.form.iter().position(|one| one.kind == Kind::Verse);
            let before = &plan.form[..verse.unwrap()];
            let bar = &bars[before.iter().map(|one| one.bars).sum::<usize>()];
            let steps = bar.iter().enumerate();
            steps
                .filter(|(_, all)| all.iter().any(|one| one.track == wanted))
                .map(|(step, _)| step)
                .collect::<Vec<_>>()
        };
        assert_eq!(beat(Genre::Club, Kick.index()), [0, 4, 8, 12]);
        assert!(beat(Genre::Ambient, Kick.index()).is_empty());
        assert!(beat(Genre::Ambient, Hat.index()).is_empty());
        let broken = beat(Genre::Idm, Kick.index());
        assert!(broken[0] == 0 && broken[1..].iter().all(|step| step % 4 != 0));
    }

    #[test]
    fn track_ends_and_the_next_one_begins_with_its_own_clock() {
        let mut wishes = Wishes::default();
        let mut composer = Composer::new(&wishes);
        let mut steps: Vec<Vec<Strike>> = (0..2 * LOOP_STEPS).map(|_| Vec::new()).collect();
        let bars = composer.plan.bars();
        let mut turn = |composer: &mut Composer, wishes: &mut Wishes, bar: usize| {
            let clock = composer.coming(wishes);
            let turn = composer.turn(bar % 2 * LOOP_STEPS, &mut steps, &Mood::default(), wishes);
            // Темп и высоту, обещанные транспорту, такт и получил.
            assert_eq!(clock, composer.plan.clock(wishes), "такт {bar}");
            turn
        };
        for bar in 0..bars {
            assert_eq!(turn(&mut composer, &mut wishes, bar), Turn::NextBar);
        }
        assert_eq!(turn(&mut composer, &mut wishes, bars), Turn::NewTrack);
        assert_eq!((wishes.track, composer.bar), (2, 0));
        // Перемотка не ждёт конца трека.
        wishes.turn(true);
        assert_eq!(turn(&mut composer, &mut wishes, bars + 1), Turn::NewTrack);
        assert_eq!(composer.plan.track, 3);
    }

    #[test]
    fn mood_turns_knobs_but_never_swaps_machines() {
        let wet = Mood {
            rain: 1.0,
            wind: 1.0,
            night: true,
            ..mood(Zone::Wild, 1.0)
        };
        for (number, genre) in (1..20).flat_map(|a| Genre::ALL.map(|b| (a, b))) {
            let mut composer = Composer::new(&wishes(number, genre));
            let (calm, calm_extra) = composer.kits(&Mood::default());
            composer.bar = composer.plan.bars() / 2;
            let (storm, storm_extra) = composer.kits(&wet);
            assert_ne!(calm, storm);
            let extra = calm_extra.iter().zip(&storm_extra).map(|(a, b)| (a.1, b.1));
            for (before, after) in calm.into_iter().zip(storm).chain(extra) {
                assert_eq!(before.machine, after.machine);
            }
        }
    }

    /// `cargo test save_composer -- --ignored`: по два соседних трека каждого стиля целиком в `target/ramon/`.
    /// Герой идёт обычным шагом.
    #[test]
    #[ignore = "пишет WAV"]
    fn save_composer() {
        std::thread::scope(|threads| {
            for (genre, number) in Genre::ALL.into_iter().flat_map(|one| [(one, 1), (one, 2)]) {
                threads.spawn(move || save_track(genre, number));
            }
        });
    }

    /// Ноты и ручки трека. Герой идёт обычным шагом.
    fn perform(genre: Genre, number: u32) -> (Plan, u32, Sounds, Vec<super::super::tests::Kits>) {
        let wishes = wishes(number, genre);
        let mood = mood(Zone::Park, 0.5);
        let mut score = arrangement(&mood, &wishes);
        (score.now, score.next) = (Tune::Composer, Tune::Composer);
        (score.mood, score.wishes) = (mood, wishes);
        let plan = Plan::new(&wishes);
        let (bpm, shift) = plan.clock(&wishes);
        let (mut sounds, mut beats) = (Sounds::default(), Beats::default());
        let mut kits = Vec::new();
        for index in 0..plan.bars() * LOOP_STEPS {
            let at = StepAt {
                step: index % LOOP_STEPS,
                seconds: index as f64 * step_seconds(bpm),
                bpm,
                shift,
            };
            score.play(at, &mut sounds, &mut beats);
            if index % LOOP_STEPS == 0 {
                kits.push((score.kits, score.extra));
            }
        }
        (plan, bpm, sounds, kits)
    }

    fn save_track(genre: Genre, number: u32) {
        let (plan, bpm, sounds, kits) = perform(genre, number);
        let mut end = 0;
        let parts = plan.form.iter().map(|one| {
            end += one.bars;
            (one.kind.name(genre), end)
        });
        let parts: Vec<_> = parts.collect();
        let file = format!("composer_{genre:?}_{number}.wav");
        super::super::tests::write_bars(&sounds, &kits, bpm, &parts, &file);
    }

    /// Громкость куплета и дропа в разных треках:
    /// `cargo test measure_tracks -- --ignored --nocapture`.
    #[test]
    #[ignore = "для настройки громкостей"]
    fn measure_tracks() {
        std::thread::scope(|threads| {
            for genre in Genre::ALL {
                for half in 0..2 {
                    threads.spawn(move || {
                        for number in (1..7).filter(|number| number % 2 == half) {
                            let (plan, bpm, sounds, kits) = perform(genre, number);
                            for kind in [Kind::Verse, Kind::Chorus] {
                                let Some(index) = plan.form.iter().position(|one| one.kind == kind)
                                else {
                                    continue;
                                };
                                let from = plan.form[..index].iter().map(|one| one.bars).sum();
                                let loud = super::super::tests::loudness_of_bars(
                                    &sounds,
                                    &kits,
                                    bpm,
                                    from..from + 2,
                                );
                                let patch = plan.rotate(
                                    100 + Part::Melody as u32,
                                    patches::count(Part::Melody),
                                );
                                println!(
                                    "{genre:?} {number} {kind:?}: {loud:.1?}, мелодия {patch}"
                                );
                            }
                        }
                    });
                }
            }
        });
    }
}
