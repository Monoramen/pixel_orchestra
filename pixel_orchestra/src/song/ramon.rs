//! Рамонь. Партитуры на общих часах секвенсора: Ami, зимняя Callimba, гитарный «Просёлок» и своя из MIDI.
pub(crate) mod composer;
mod own;
mod road;
mod score;
mod winter;

use super::*;
use crate::{sequencer::LOOP_STEPS, synth::CONCERT};
use Track::*;
use composer::{Composer, Mood, Plan, Turn, Wishes};
use synth_engine::{
    BASE_KEY,
    ParamId::*,
    ambient::{Preset, Sends},
};

// Каналы 6–10 оставляем меню, шагам и погоде. На 11-м играет synth1.
const TOM: usize = CONCERT as usize + 1;
const CYMBAL: usize = TOM + 1;
const PIANO: usize = CYMBAL + 1;
const BELL: usize = PIANO + 1;
/// Партии усадьбы, которые совпадают с дорожками песни, играют на своих каналах, начиная с этого:
/// так поверх них можно записать свою партию другим звуком.
const OWN_VOICES: usize = BELL + 1;
const _: () = assert!(OWN_VOICES + TRACKS <= synth_engine::TRACKS);
const fn voice(track: Track) -> u8 {
    (OWN_VOICES + track as usize) as u8
}
/// Арпеджио играет `Lead`: его ноты повторяет дилей.
pub(crate) const SENDS: Sends = Sends {
    reverb: &[Pad as u8, voice(Pad), CONCERT, PIANO as u8, BELL as u8],
    delay: &[Lead as u8, voice(Lead)],
};

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Song>()
        .init_resource::<Wishes>()
        .insert_resource(Arrangement {
            own: own::Own::load(),
            ..default()
        })
        .add_systems(
            Update,
            (listen, share_wishes, follow_season)
                .chain()
                .before(SendSteps),
        )
        .add_systems(
            crate::ENTER_WORLD,
            |score: Res<Arrangement>, mut seq: ResMut<Sequencer>, clock: Res<Time<Audio>>| {
                if !score.silent {
                    seq.play(clock.now().0);
                }
            },
        );
    let synth = Preset::Dusk
        .track()
        .with(Knob4, 13.0)
        .with(Knob6, 0.38)
        .with(AmpAttack, 0.48)
        .with(AmpRelease, 2.25)
        .with(Cutoff, 1150.0)
        .with(Level, -14.5);
    app.world_mut().resource_mut::<Song>().invite(synth);
}

/// Что играет в усадьбе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tune {
    Ami,
    Callimba,
    Road,
    /// Пишется на ходу и слушает прогулку.
    Composer,
    /// Файл игрока, если он лежит рядом с программой.
    Own,
}

impl Tune {
    pub(crate) const ALL: [Self; 5] = [
        Self::Ami,
        Self::Callimba,
        Self::Road,
        Self::Composer,
        Self::Own,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ami => "AMI",
            Self::Callimba => "CALLIMBA",
            Self::Road => "Просёлок",
            Self::Composer => "Сочинитель",
            Self::Own => "Свой MIDI",
        }
    }
}

/// Пока игрок не выбрал музыку сам, её выбирает время года.
fn follow_season(
    sky: Option<Res<crate::weather::Sky>>,
    mut score: ResMut<Arrangement>,
    mut seq: ResMut<Sequencer>,
) {
    if score.silent {
        return;
    }
    let by_season = match sky {
        Some(sky) if sky.is_winter() => Tune::Callimba,
        _ => Tune::Ami,
    };
    let next = score.choice.unwrap_or(by_season);
    let clock = score.clock(next);
    if score.next != next || score.sent != Some(clock) {
        (score.next, score.sent) = (next, Some(clock));
        seq.set_score_bpm(clock.0);
        seq.set_score_shift(clock.1);
    }
}

/// Выбор в меню идёт сочинителю, а номер трека, до которого тот дошёл сам, — обратно в меню.
fn share_wishes(mut wishes: ResMut<Wishes>, mut score: ResMut<Arrangement>) {
    if wishes.is_changed() {
        score.wishes = *wishes;
    } else if *wishes != score.wishes {
        *wishes = score.wishes;
    }
}

/// За столько секунд музыка догоняет героя: остановка на миг её не обрывает.
const MOOD_SECONDS: f32 = 2.5;

/// Такая скорость — предел для музыки. Обычный бег до него не дотягивает, на нём играют не все.
const FASTEST: f32 = 1.4 * crate::player::FULL_SPEED;

/// Что делает герой и что вокруг него, для сочинителя.
fn listen(
    time: Res<Time>,
    player: Option<Single<&crate::player::Player>>,
    sky: Option<Res<crate::weather::Sky>>,
    daytime: Option<Res<crate::light::Daytime>>,
    mut score: ResMut<Arrangement>,
) {
    if score.now != Tune::Composer && score.next != Tune::Composer {
        return;
    }
    let mood = &mut score.mood;
    if let Some(player) = player {
        let energy = (player.velocity().length() / FASTEST).min(1.0);
        let part = 1.0 - (-time.delta_secs() / MOOD_SECONDS).exp();
        mood.energy += (energy - mood.energy) * part;
        mood.place = crate::world::ramon::haunts::zone(player.ground());
    }
    if let Some(sky) = sky {
        let air = sky.air();
        (mood.rain, mood.wind, mood.winter) = (air.rain, air.wind, sky.is_winter());
    }
    if let Some(daytime) = daytime {
        mood.night = daytime.hour() == crate::light::Hour::Night;
    }
}

/// Нота партитуры для показа.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PartNote {
    /// Дорожка песни. `None` — голос, которого в песне нет: электропиано, том, тарелка.
    pub track: Option<usize>,
    pub key: u8,
    /// Сколько шагов тянется.
    pub length: f64,
    /// Мелодия сочинителя: в приборе она на месте гостя.
    pub is_melody: bool,
}

#[derive(Resource)]
pub(crate) struct Arrangement {
    now: Tune,
    /// Вступит с начала круга.
    next: Tune,
    /// Что выбрал игрок. `None` — музыка идёт за временем года.
    choice: Option<Tune>,
    /// Идёт прогулка со своей музыкой: партитура ждёт.
    silent: bool,
    own: Option<own::Own>,
    composer: Option<Composer>,
    mood: Mood,
    wishes: Wishes,
    /// Темп и сдвиг высоты, которые уже знает секвенсор.
    sent: Option<(Option<u32>, i8)>,
    kits: [TrackKit; TRACKS],
    extra: [(usize, TrackKit); 4],
    free: [bool; TRACKS],
    last: Option<usize>,
    steps: Vec<Vec<score::Strike>>,
    tick: usize,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self::ami(score::arrange())
    }
}

impl Arrangement {
    /// Звуки Ami с нотами `steps`.
    fn ami(steps: Vec<Vec<score::Strike>>) -> Self {
        let kits = Track::ALL.map(|track| {
            let kit = track.first_sound().kit();
            match track {
                Kick => kit
                    .with(Knob1, 68.0)
                    .with(Knob2, 0.19)
                    .with(Knob3, 13.0)
                    .with(Knob5, 0.09)
                    .with(Level, -10.5),
                Snare => kit
                    .with(Knob1, 245.0)
                    .with(Knob2, 0.14)
                    .with(Knob3, 0.18)
                    .with(Knob4, 1450.0)
                    .with(Knob6, 4.0)
                    .with(Level, -14.0),
                Hat => TrackKit::new(MachineKind::Hat)
                    .with(Knob1, 320.0)
                    .with(Knob2, 0.055)
                    .with(Knob3, 6300.0)
                    .with(Level, -20.0)
                    .with(Pan, 0.14),
                Bass => kit
                    .with(Knob1, 3.0)
                    .with(Knob2, 0.0)
                    .with(Knob3, 12.0)
                    .with(Knob6, 0.29)
                    .with(Knob7, 0.12)
                    .with(Cutoff, 240.0)
                    .with(FilterDepth, 1.0)
                    .with(AmpAttack, 0.055)
                    .with(AmpRelease, 0.86)
                    .with(Level, -8.5),
                Lead => Preset::Felt
                    .track()
                    .with(Knob2, 0.14)
                    .with(AmpAttack, 0.025)
                    .with(AmpRelease, 1.1)
                    .with(Cutoff, 2200.0)
                    .with(Level, -9.0)
                    .with(Pan, -0.12),
                Pad => Preset::Strings
                    .track()
                    .with(Knob4, 17.0)
                    .with(AmpAttack, 0.92)
                    .with(AmpRelease, 3.4)
                    .with(Cutoff, 1450.0)
                    .with(Level, -13.0),
            }
        });
        let extra = [
            (
                TOM,
                TrackKit::new(MachineKind::Tom)
                    .with(Knob1, 158.0)
                    .with(Knob2, 0.28)
                    .with(Knob3, 4.0)
                    .with(Knob5, 0.11)
                    .with(Pan, -0.24)
                    .with(Level, -15.0),
            ),
            (
                CYMBAL,
                TrackKit::new(MachineKind::Cymbal)
                    .with(Knob1, 310.0)
                    .with(Knob2, 0.52)
                    .with(Knob3, 6100.0)
                    .with(Pan, 0.27)
                    .with(Level, -22.0),
            ),
            (
                PIANO,
                crate::concert::piano()
                    .with(AmpRelease, 1.45)
                    .with(Cutoff, 2800.0)
                    .with(Level, -14.0),
            ),
            (
                BELL,
                Preset::Bell
                    .track()
                    .with(Knob2, 1.7)
                    .with(Pan, -0.3)
                    .with(Level, -18.0),
            ),
        ];
        Self {
            now: Tune::Ami,
            next: Tune::Ami,
            choice: None,
            silent: false,
            own: None,
            composer: None,
            mood: Mood::default(),
            wishes: Wishes::default(),
            sent: None,
            kits,
            extra,
            free: [true; TRACKS],
            last: None,
            steps,
            tick: 0,
        }
    }
}

impl Arrangement {
    /// Партитура замолкает или возвращается. Темп, с которым она вернётся.
    pub(crate) fn set_silent(&mut self, silent: bool) -> Option<u32> {
        self.silent = silent;
        self.sent = None;
        self.bpm(self.next)
    }

    pub(crate) fn choice(&self) -> Option<Tune> {
        self.choice
    }

    /// `None` возвращает музыку времени года.
    pub(crate) fn choose(&mut self, tune: Option<Tune>) {
        self.choice = tune;
    }

    /// Всё, что можно выбрать.
    pub(crate) fn tunes(&self) -> impl Iterator<Item = Tune> {
        let has_own = self.own.is_some();
        let tunes = Tune::ALL.into_iter();
        tunes.filter(move |tune| *tune != Tune::Own || has_own)
    }

    /// Молчит ли партитура: на прогулке-сценарии музыка своя.
    pub(crate) fn is_silent(&self) -> bool {
        self.silent
    }

    /// Что сочинитель играет сейчас.
    pub(crate) fn now_playing(&self) -> Option<composer::NowPlaying> {
        Some(self.composer.as_ref()?.now(&self.wishes))
    }

    /// Темп и сдвиг высоты следующего такта.
    fn clock(&self, tune: Tune) -> (Option<u32>, i8) {
        if tune != Tune::Composer {
            return (self.bpm(tune), 0);
        }
        let (bpm, shift) = match &self.composer {
            Some(composer) => composer.coming(&self.wishes),
            None => Plan::new(&self.wishes).clock(&self.wishes),
        };
        (Some(bpm), shift)
    }

    /// Темп партитуры. У Ami он тот же, что у местности.
    fn bpm(&self, tune: Tune) -> Option<u32> {
        match tune {
            Tune::Ami => None,
            Tune::Callimba => Some(winter::BPM),
            Tune::Road => Some(road::BPM),
            Tune::Composer => self.clock(tune).0,
            Tune::Own => self.own.as_ref().map(|own| own.bpm),
        }
    }

    /// Какой дорожкой мира отзывается партия: под перебор гитары вспыхивают фонари.
    fn danced(&self, strike: &score::Strike) -> Option<usize> {
        let is_guitar = matches!(self.now, Tune::Road | Tune::Own) && strike.track == PIANO;
        if is_guitar {
            let is_seen = strike.offset == 0.0 && strike.velocity >= 0.7;
            return is_seen.then_some(Pad.index());
        }
        (strike.track < TRACKS).then_some(strike.track)
    }

    /// Темп транспорта тоже меняется только с начала круга.
    pub(super) fn start_bar(&mut self, song: &mut Song, sounds: &mut Sounds) {
        if self.next != self.now && !self.silent {
            let score = match (self.next, &self.own) {
                (Tune::Callimba, _) => winter::arrangement(),
                (Tune::Road, _) => road::arrangement(),
                (Tune::Composer, _) => composer::arrangement(&self.mood, &self.wishes),
                (Tune::Own, Some(own)) => own.arrangement(),
                (Tune::Ami | Tune::Own, _) => Self::default(),
            };
            *self = Self {
                now: self.next,
                next: self.next,
                choice: self.choice,
                silent: self.silent,
                own: self.own.take(),
                mood: self.mood,
                wishes: self.wishes,
                sent: self.sent,
                ..score
            };
            self.prepare(song, sounds);
        }
    }

    /// Звуки партии для прибора. Мелодию в нём показывает только сочинитель: у остальных там своё электропиано.
    fn live(&self) -> Option<(super::LiveKey, super::LiveKits)> {
        let now = self.now_playing();
        let track = now.map_or(0, |now| now.plan.track);
        let genre = now.map_or(0, |now| now.plan.genre as usize);
        let melody = self.extra.iter().find(|(channel, _)| *channel == PIANO);
        let melody = melody.filter(|_| now.is_some()).map(|(_, kit)| *kit);
        let kits = std::array::from_fn(|pad| match self.kits.get(pad) {
            Some(kit) => Some(*kit),
            None => melody,
        });
        (!self.silent).then_some(((self.now as usize, track, genre), kits))
    }

    pub(super) fn prepare(&mut self, song: &mut Song, sounds: &mut Sounds) {
        song.set_live(self.live());
        sounds.set_kit(CONCERT, song.kit(GUEST));
        for (channel, kit) in &self.extra {
            let live = song
                .live_kit(GUEST)
                .filter(|_| *channel == PIANO && self.composer.is_some());
            sounds.set_kit(*channel as u8, live.unwrap_or(kit));
        }
        for i in 0..TRACKS {
            self.free[i] = song.has_estate_part(i);
            sounds.set_kit(i as u8, song.kit(i));
            let part = song.live_kit(i).unwrap_or(&self.kits[i]);
            sounds.set_kit((OWN_VOICES + i) as u8, part);
        }
    }

    /// Ноты партитуры в шаге `step` того такта, который слышен. `heard` — слышимый шаг:
    /// партитура отправлена вперёд и могла уже перейти в следующий такт.
    pub(crate) fn part(&self, step: usize, heard: Option<usize>) -> impl Iterator<Item = PartNote> {
        let is_playing = !self.silent;
        let sent = self.last.unwrap_or(0);
        let length = self.steps.len();
        let bars_behind = usize::from(heard.is_some_and(|heard| heard > sent));
        let start = self.tick + length * (1 + LOOP_STEPS.div_ceil(length)) - sent;
        let index = (start - bars_behind * LOOP_STEPS + step) % length;
        self.steps[index].iter().filter_map(move |strike| {
            let track = (strike.track < TRACKS).then_some(strike.track);
            let is_heard = is_playing && track.is_none_or(|track| self.free[track]);
            is_heard.then_some(PartNote {
                track,
                key: strike.key,
                length: strike.length,
                is_melody: self.composer.is_some() && strike.track == PIANO,
            })
        })
    }

    pub(super) fn play(&mut self, at: StepAt, sounds: &mut Sounds, beats: &mut Beats) {
        if self.silent {
            return;
        }
        let advance = match self.last.replace(at.step) {
            None => at.step,
            Some(last) if at.step > last => at.step - last,
            Some(last) => LOOP_STEPS - last + at.step,
        };
        self.tick = (self.tick + advance) % self.steps.len();
        if let Some(composer) = &mut self.composer {
            let turn = composer.turn(self.tick, &mut self.steps, &self.mood, &mut self.wishes);
            if turn != Turn::SameBar {
                (self.kits, self.extra) = composer.kits(&self.mood);
            }
            if turn == Turn::NewTrack {
                // Инструменты сменятся в следующем кадре: к этому мигу старые ноты уже стихнут.
                for channel in composer::CHANNELS {
                    sounds.duck(channel, 1.0, When::Now);
                }
            }
        }
        let step = step_seconds(at.bpm);
        for strike in &self.steps[self.tick] {
            let track = strike.track;
            let channel = if track == GUEST {
                CONCERT
            } else if track >= TOM {
                track as u8
            } else if self.free[track] {
                (OWN_VOICES + track) as u8
            } else {
                continue;
            };
            let start = at.seconds + strike.offset * step;
            let length = strike.length * step;
            // Тональность сдвигает только сочинителя: остальные партитуры записаны как звучат.
            let is_drum = track == TOM || track == CYMBAL || track < Bass.index();
            let key = if self.composer.is_some() && !is_drum {
                strike.key.saturating_add_signed(at.shift)
            } else {
                strike.key
            };
            sounds.press(channel, key, strike.velocity, When::At(start));
            if let Some(composer) = &self.composer
                && track == Kick.index()
            {
                for (channel, depth) in composer.ducked() {
                    sounds.duck(channel, depth * strike.velocity, When::At(start));
                }
            }
            sounds.note_off(channel, key, When::At(start + length));
            if self.now == Tune::Callimba
                && let Some(gain) = winter::right_voice(track)
            {
                let right = winter::RIGHT as u8;
                sounds.press(right, strike.key, strike.velocity * gain, When::At(start));
                sounds.note_off(right, strike.key, When::At(start + length));
            }
            if let Some(track) = self.danced(strike) {
                beats.send(Beat {
                    track,
                    start,
                    step,
                    length,
                    loud: strike.velocity >= 0.7,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{
        MASTER_VOLUME,
        bank::tests::{loudness, wav},
    };
    use synth_engine::Event;

    fn enter_ramon(season: crate::weather::Season) -> App {
        use crate::state::StatePlugin;
        use crate::weather::{Sky, Year};
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .insert_resource(Sky::new(0, None).with_year(Year::new(season)))
            .init_resource::<Time<Audio>>()
            .init_resource::<Sequencer>()
            .add_message::<StepDue>()
            .add_plugins(SongPlugin);
        install(&mut app);
        for state in [GameState::Places, GameState::Explore] {
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(state);
            app.update();
        }
        app
    }

    #[test]
    fn entering_ramon_starts_at_ninety_and_leaves_room_for_cards() {
        let mut app = enter_ramon(crate::weather::Season::Summer);
        let seq = app.world().resource::<Sequencer>();
        assert!(seq.is_playing());
        assert_eq!(seq.bpm(), 90);
        let phrases = Phrases::built_in();
        app.world_mut()
            .resource_mut::<Song>()
            .take_card(Bass.first_sound_index(), &phrases.of(Bass)[0]);
        app.world_mut().write_message(StepDue(StepAt {
            step: 0,
            seconds: 0.0,
            bpm: 90,
            shift: 0,
        }));
        app.update();
        let score = app.world().resource::<Arrangement>();
        assert!(!score.free[Bass.index()]);
        assert!(score.free[Lead.index()]);
        assert!(
            app.world()
                .resource::<Sounds>()
                .events()
                .iter()
                .any(|(_, event)| matches!(event, Event::NoteOn { track: CONCERT, .. }))
        );
    }

    #[test]
    fn own_notes_are_heard_together_with_the_estate_part() {
        let mut app = enter_ramon(crate::weather::Season::Summer);
        let track = Bass.index();
        let mut song = app.world_mut().resource_mut::<Song>();
        song.open(Bass.first_sound_index());
        song.record(track, 36, 0, 0.0);
        assert!(song.has_estate_part(track));
        app.update();
        // Партия усадьбы и своя запись звучат на разных каналах, но одним звуком: его и показывает прибор.
        let sent = |app: &App, track: usize| app.world().resource::<Sounds>().kit().tracks[track];
        let part = app.world().resource::<Arrangement>().kits[track];
        assert_eq!(*app.world().resource::<Song>().kit(track), part);
        assert_eq!(sent(&app, track), part);
        assert_eq!(sent(&app, OWN_VOICES + track), part);
        // Поворот ручки слышен в самой партии.
        let mut song = app.world_mut().resource_mut::<Song>();
        song.turn(track, Cutoff, 0.9);
        app.update();
        let turned = sent(&app, OWN_VOICES + track).params[Cutoff.index()];
        assert!((turned - 0.9).abs() < 1e-5);
        assert_eq!(sent(&app, track), sent(&app, OWN_VOICES + track));
        app.world_mut().resource_mut::<Song>().undo();

        let mut song = app.world_mut().resource_mut::<Song>();
        song.toggle_estate_part(track);
        app.update();
        assert!(!app.world().resource::<Arrangement>().free[track]);
        app.world_mut().resource_mut::<Song>().undo();
        app.update();
        assert!(app.world().resource::<Arrangement>().free[track]);
    }

    #[test]
    fn shown_part_is_the_bar_that_is_heard() {
        let note = |key| score::Strike {
            track: Lead.index(),
            key,
            velocity: 1.0,
            offset: 0.0,
            length: 1.0,
        };
        // Три такта, в каждом одна нота: 60, 61 и 62.
        let mut steps: Vec<Vec<_>> = (0..3 * LOOP_STEPS).map(|_| Vec::new()).collect();
        for bar in 0..3 {
            steps[bar * LOOP_STEPS + 5].push(note(60 + bar as u8));
        }
        let mut score = Arrangement::ami(steps);
        let keys = |score: &Arrangement, heard| {
            let notes = (0..LOOP_STEPS).flat_map(|step| score.part(step, heard));
            notes.map(|note| note.key).collect::<Vec<_>>()
        };
        assert_eq!(keys(&score, None), [60]);
        let (mut sounds, mut beats) = (Sounds::default(), Beats::default());
        for step in 0..=LOOP_STEPS {
            let at = StepAt {
                step: step % LOOP_STEPS,
                seconds: 0.0,
                bpm: 90,
                shift: 0,
            };
            score.play(at, &mut sounds, &mut beats);
        }
        // Отправлен уже второй такт, а слышен ещё конец первого.
        assert_eq!(keys(&score, Some(14)), [60]);
        assert_eq!(keys(&score, Some(0)), [61]);
    }

    #[test]
    fn winter_plays_callimba_until_the_first_bar_of_spring() {
        use crate::weather::{Season, Sky, Year};
        let mut app = enter_ramon(Season::Winter);
        assert_eq!(app.world().resource::<Sequencer>().bpm(), winter::BPM);
        let send = |app: &mut App, step, bpm| {
            app.world_mut().write_message(StepDue(StepAt {
                step,
                seconds: step as f64 * step_seconds(bpm),
                bpm,
                shift: 0,
            }));
            app.update();
        };
        for step in 0..=3 {
            send(&mut app, step, winter::BPM);
        }
        assert!(app.world().resource::<Arrangement>().now == Tune::Callimba);
        assert!(app.world().resource::<Sounds>().events().iter().any(
            |(_, event)| matches!(event, Event::NoteOn { track, key: 78, .. } if *track == BELL as u8)
        ));
        app.insert_resource(Sky::new(0, None).with_year(Year::new(Season::Spring)));
        send(&mut app, 4, winter::BPM);
        assert_eq!(app.world().resource::<Arrangement>().now, Tune::Callimba);
        assert_eq!(app.world().resource::<Sequencer>().chosen_bpm(), 90);
        send(&mut app, 0, 90);
        let score = app.world().resource::<Arrangement>();
        assert_eq!(score.now, Tune::Ami);
        assert_eq!(score.tick, 0);
    }

    #[test]
    fn chosen_tune_plays_in_any_season_until_the_choice_is_dropped() {
        use crate::weather::Season;
        let mut app = enter_ramon(Season::Winter);
        let bar = |app: &mut App, choice| {
            app.world_mut().resource_mut::<Arrangement>().choose(choice);
            app.update();
            app.world_mut().write_message(StepDue(StepAt {
                step: 0,
                seconds: 0.0,
                bpm: road::BPM,
                shift: 0,
            }));
            app.update();
            let score = app.world().resource::<Arrangement>();
            assert_eq!(score.choice(), choice);
            score.now
        };
        assert_eq!(bar(&mut app, Some(Tune::Road)), Tune::Road);
        assert_eq!(app.world().resource::<Sequencer>().chosen_bpm(), road::BPM);
        assert_eq!(bar(&mut app, None), Tune::Callimba);
    }

    #[test]
    fn chosen_composer_writes_bar_after_bar_and_ducks_under_the_kick() {
        let mut app = enter_ramon(crate::weather::Season::Summer);
        let mut score = app.world_mut().resource_mut::<Arrangement>();
        score.choose(Some(Tune::Composer));
        score.mood.energy = 1.0;
        let key = composer::Key {
            fifths: 2,
            scale: composer::Scale::Minor,
        };
        app.insert_resource(Wishes {
            genre: Some(composer::Genre::Club),
            key: Some(key),
            bpm: Some(120),
            ..default()
        });
        app.update();
        assert_eq!(app.world().resource::<Sequencer>().chosen_bpm(), 120);
        // Вступление без бочки, поэтому дальше него.
        for index in 0..12 * LOOP_STEPS {
            app.world_mut().write_message(StepDue(StepAt {
                step: index % LOOP_STEPS,
                seconds: index as f64 * step_seconds(120),
                bpm: 120,
                shift: key.shift(),
            }));
            app.update();
            let score = app.world().resource::<Arrangement>();
            let has_chord = score
                .part(0, None)
                .any(|note| note.track == Some(Pad.index()));
            assert!(has_chord, "шаг {index}");
        }
        let count = |app: &App, wanted: fn(&Event) -> bool| {
            let sounds = app.world().resource::<Sounds>();
            sounds
                .events()
                .iter()
                .filter(|(_, event)| wanted(event))
                .count()
        };
        assert!(count(&app, |event| matches!(event, Event::Duck { .. })) > 0);
        // Си минор: на две ступени по кругу выше до мажора, то есть на тон.
        for (_, event) in app.world().resource::<Sounds>().events() {
            if let Event::NoteOn { track, key, .. } = event
                && *track == voice(Pad)
            {
                assert!([2, 4, 6, 7, 9, 11, 1].contains(&(key % 12)), "{key}");
            }
        }
        // Перемотка из меню: трек сменится с ближайшего такта, и меню это видит.
        app.world_mut().resource_mut::<Wishes>().turn(true);
        app.update();
        app.world_mut().write_message(StepDue(StepAt {
            step: 0,
            seconds: 100.0,
            bpm: 120,
            shift: 0,
        }));
        app.update();
        let now = app.world().resource::<Arrangement>().now_playing().unwrap();
        assert_eq!((now.plan.track, now.section, now.bar), (2, 0, 0));
        assert!(
            count(
                &app,
                |event| matches!(event, Event::NoteOn { track, .. } if *track == voice(Pad))
            ) >= 12
        );
    }

    fn timed(sounds: &Sounds) -> Vec<(f64, Event)> {
        let mut events: Vec<_> = sounds
            .events()
            .iter()
            .map(|&(when, event)| {
                (
                    match when {
                        When::At(t) => t,
                        _ => 0.0,
                    },
                    event,
                )
            })
            .collect();
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        events
    }

    fn perform(tune: Tune) -> (Vec<(f64, Event)>, f64) {
        let mut app = App::new();
        install(&mut app);
        let mut score = app.world_mut().remove_resource::<Arrangement>().unwrap();
        let mut sounds = Sounds::default();
        let bpm = score.bpm(tune).unwrap_or(90);
        sounds.set_tempo(bpm as f32);
        score.next = tune;
        let mut song = app.world_mut().resource_mut::<Song>();
        score.start_bar(&mut song, &mut sounds);
        score.prepare(&mut song, &mut sounds);
        let mut beats = Beats::default();
        let ticks: usize = score.steps.len();
        let seconds = step_seconds(bpm);
        for i in 0..=ticks {
            let at = StepAt {
                step: i % LOOP_STEPS,
                bpm,
                shift: 0,
                seconds: i as f64 * seconds,
            };
            if i == ticks {
                let mut extra = Sounds::default();
                score.play(at, &mut extra, &mut beats);
                assert_eq!(score.tick, 0);
            } else {
                score.play(at, &mut sounds, &mut beats);
            }
        }
        (timed(&sounds), ticks as f64 * seconds)
    }

    #[test]
    fn full_score_releases_every_key_before_the_loop() {
        for tune in [Tune::Ami, Tune::Callimba, Tune::Road] {
            check_score(tune);
        }
    }

    fn check_score(tune: Tune) {
        let (events, end) = perform(tune);
        let mut active = std::collections::HashSet::new();
        let mut tracks = std::collections::HashSet::new();
        for (time, event) in events {
            assert!(time < end);
            match event {
                Event::NoteOn { track, key, .. } => {
                    tracks.insert(track);
                    assert!(active.insert((track, key)), "{time} {track} {key}");
                }
                Event::NoteOff { track, key } => assert!(active.remove(&(track, key))),
                _ => {}
            }
        }
        assert!(active.is_empty());
        if tune == Tune::Road {
            // Без тома, колокольчика и гостя.
            assert_eq!(tracks.len(), TRACKS + 2);
            return;
        }
        assert_eq!(tracks.len(), TRACKS + 1 + 4);
        for track in [TOM, CYMBAL, PIANO, BELL] {
            assert!(tracks.contains(&(track as u8)));
        }
    }

    #[test]
    #[ignore = "пишет WAV"]
    fn save_ramon() {
        save(Tune::Ami, "ramon.wav");
    }

    #[test]
    #[ignore = "пишет WAV"]
    fn save_callimba() {
        save(Tune::Callimba, "callimba.wav");
    }

    #[test]
    #[ignore = "пишет WAV"]
    fn save_road() {
        save(Tune::Road, "road.wav");
    }

    fn save(tune: Tune, file: &str) {
        let (events, end) = perform(tune);
        let tail = if tune == Tune::Callimba { 0.0 } else { 8.0 };
        write(&events, end + tail, file);
    }

    /// Ручки партий в каждом такте.
    pub(super) type Kits = ([TrackKit; TRACKS], [(usize, TrackKit); 4]);

    /// События тактов `bars` вместе с поворотами ручек. Время идёт от первого из них.
    fn bar_events(
        sounds: &Sounds,
        kits: &[Kits],
        bpm: u32,
        bars: std::ops::Range<usize>,
    ) -> (Vec<(f64, Event)>, f64) {
        let bar = LOOP_STEPS as f64 * step_seconds(bpm);
        let (from, length) = (bars.start as f64 * bar, bars.len() as f64 * bar);
        let mut hands = Sounds::default();
        hands.set_tempo(bpm as f32);
        let mut events = timed(&hands);
        for (number, (own, extra)) in kits[bars].iter().enumerate() {
            let sent = hands.events().len();
            for (track, kit) in own.iter().enumerate() {
                hands.set_kit((OWN_VOICES + track) as u8, kit);
            }
            for (channel, kit) in extra {
                hands.set_kit(*channel as u8, kit);
            }
            let turned = hands.events()[sent..].iter();
            events.extend(turned.map(|(_, event)| (number as f64 * bar, *event)));
        }
        let notes = timed(sounds).into_iter();
        let notes = notes.map(|(time, event)| (time - from, event));
        events.extend(notes.filter(|(time, _)| (0.0..length).contains(time)));
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        (events, length)
    }

    /// Пишет трек сочинителя целиком. `parts` — название и конец каждой части.
    pub(super) fn write_bars(
        sounds: &Sounds,
        kits: &[Kits],
        bpm: u32,
        parts: &[(&str, usize)],
        file: &str,
    ) {
        let (events, length) = bar_events(sounds, kits, bpm, 0..kits.len());
        let audio = write(&events, length + 4.0, file);
        let (mut from, mut report) = (0, String::new());
        for (name, to) in parts {
            let place =
                |bars: usize| (bars as f64 * length / kits.len() as f64 * 48_000.0) as usize;
            let part = audio
                .each_ref()
                .map(|side| side[place(from)..place(*to)].to_vec());
            report += &format!(" {name} {:.1}", loudness(&part));
            from = *to;
        }
        println!("{file}:{report}");
    }

    /// Громкость тактов `bars`: всё вместе, аккорды, бас, арпеджио, мелодия и шорохи.
    pub(super) fn loudness_of_bars(
        sounds: &Sounds,
        kits: &[Kits],
        bpm: u32,
        bars: std::ops::Range<usize>,
    ) -> Vec<f64> {
        let (events, length) = bar_events(sounds, kits, bpm, bars);
        let parts = [
            voice(Pad),
            voice(Bass),
            voice(Lead),
            PIANO as u8,
            BELL as u8,
        ];
        let wanted = std::iter::once(None).chain(parts.map(Some));
        let loud = wanted.map(|wanted| {
            let mut events = events.clone();
            events.retain(|(_, event)| match event {
                Event::NoteOn { track, .. } => wanted.is_none_or(|one| one == *track),
                _ => true,
            });
            loudness(&crate::concert::tests::render_with_sends(
                &events,
                length,
                Some(SENDS),
            ))
        });
        loud.collect()
    }

    /// Громкость нот, сыгранных одним тембром.
    pub(super) fn loudness_of(
        track: u8,
        kit: TrackKit,
        notes: &[(f64, Event)],
        seconds: f64,
    ) -> f32 {
        let mut hands = Sounds::default();
        hands.set_kit(track, &kit);
        let mut events = timed(&hands);
        events.extend_from_slice(notes);
        loudness(&crate::concert::tests::render_with_sends(
            &events, seconds, None,
        )) as f32
    }

    fn write(events: &[(f64, Event)], seconds: f64, file: &str) -> [Vec<f32>; 2] {
        let audio = crate::concert::tests::render_with_sends(events, seconds, Some(SENDS));
        let peak = audio.iter().flatten().fold(0.0_f32, |p, x| p.max(x.abs()));
        assert!(peak > 0.0 && audio.iter().flatten().all(|x| x.is_finite()));
        println!(
            "{file}: {seconds:.2} s, {:.1} LUFS, peak {peak}",
            loudness(&audio)
        );
        let volume = MASTER_VOLUME.linear();
        let pairs = audio[0].iter().zip(&audio[1]);
        let samples = pairs.flat_map(|(l, r)| [l * volume, r * volume]);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file), wav(samples)).unwrap();
        audio
    }
}
