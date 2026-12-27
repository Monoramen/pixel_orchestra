//! Рамонь. Партитуры на общих часах секвенсора: Ami, зимняя Callimba, гитарный «Просёлок» и своя из MIDI.
mod own;
mod road;
mod score;
mod winter;

use super::*;
use crate::{sequencer::LOOP_STEPS, synth::CONCERT};
use Track::*;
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
const _: () = assert!(BELL < synth_engine::TRACKS);
/// Арпеджио играет `Lead`: его ноты повторяет дилей.
pub(crate) const SENDS: Sends = Sends {
    reverb: &[Pad as u8, CONCERT, PIANO as u8, BELL as u8],
    delay: &[Lead as u8],
};

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Song>()
        .insert_resource(Arrangement {
            own: own::Own::load(),
            ..default()
        })
        .add_systems(Update, follow_season.before(SendSteps))
        .add_systems(
            crate::ENTER_WORLD,
            |mut seq: ResMut<Sequencer>, clock: Res<Time<Audio>>| {
                seq.play(clock.now().0);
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
    /// Файл игрока, если он лежит рядом с программой.
    Own,
}

impl Tune {
    pub(crate) const ALL: [Self; 4] = [Self::Ami, Self::Callimba, Self::Road, Self::Own];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ami => "AMI",
            Self::Callimba => "CALLIMBA",
            Self::Road => "ПРОСЁЛОК",
            Self::Own => "СВОЙ MIDI",
        }
    }
}

/// Пока игрок не выбрал музыку сам, её выбирает время года.
fn follow_season(
    sky: Option<Res<crate::weather::Sky>>,
    mut score: ResMut<Arrangement>,
    mut seq: ResMut<Sequencer>,
) {
    let by_season = match sky {
        Some(sky) if sky.is_winter() => Tune::Callimba,
        _ => Tune::Ami,
    };
    let next = score.choice.unwrap_or(by_season);
    if score.next != next {
        score.next = next;
        seq.set_score_bpm(score.bpm(next));
    }
}

#[derive(Resource)]
pub(crate) struct Arrangement {
    now: Tune,
    /// Вступит с начала круга.
    next: Tune,
    /// Что выбрал игрок. `None` — музыка идёт за временем года.
    choice: Option<Tune>,
    own: Option<own::Own>,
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
            own: None,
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

    /// Темп партитуры. У Ami он тот же, что у местности.
    fn bpm(&self, tune: Tune) -> Option<u32> {
        match tune {
            Tune::Ami => None,
            Tune::Callimba => Some(winter::BPM),
            Tune::Road => Some(road::BPM),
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
    pub(super) fn start_bar(&mut self, song: &Song, sounds: &mut Sounds) {
        if self.next != self.now {
            let score = match (self.next, &self.own) {
                (Tune::Callimba, _) => winter::arrangement(),
                (Tune::Road, _) => road::arrangement(),
                (Tune::Own, Some(own)) => own.arrangement(),
                (Tune::Ami | Tune::Own, _) => Self::default(),
            };
            *self = Self {
                now: self.next,
                next: self.next,
                choice: self.choice,
                own: self.own.take(),
                ..score
            };
            self.prepare(song, sounds);
        }
    }

    pub(super) fn prepare(&mut self, song: &Song, sounds: &mut Sounds) {
        sounds.set_kit(CONCERT, song.kit(GUEST));
        for (channel, kit) in &self.extra {
            sounds.set_kit(*channel as u8, kit);
        }
        for i in 0..TRACKS {
            self.free[i] = song.is_track_empty(i) && song.edited() != Some(i);
            sounds.set_kit(
                i as u8,
                if self.free[i] {
                    &self.kits[i]
                } else {
                    song.kit(i)
                },
            );
        }
    }

    pub(super) fn play(&mut self, at: StepAt, sounds: &mut Sounds, beats: &mut Beats) {
        let advance = match self.last.replace(at.step) {
            None => at.step,
            Some(last) if at.step > last => at.step - last,
            Some(last) => LOOP_STEPS - last + at.step,
        };
        self.tick = (self.tick + advance) % self.steps.len();
        let step = step_seconds(at.bpm);
        for strike in &self.steps[self.tick] {
            let track = strike.track;
            let channel = if track == GUEST {
                CONCERT
            } else if track >= TOM || self.free[track] {
                track as u8
            } else {
                continue;
            };
            let start = at.seconds + strike.offset * step;
            let length = strike.length * step;
            sounds.press(channel, strike.key, strike.velocity, When::At(start));
            sounds.note_off(channel, strike.key, When::At(start + length));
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

    fn perform(tune: Tune) -> (Vec<(f64, Event)>, f64) {
        let mut app = App::new();
        install(&mut app);
        let mut score = app.world_mut().remove_resource::<Arrangement>().unwrap();
        let mut sounds = Sounds::default();
        let bpm = score.bpm(tune).unwrap_or(90);
        sounds.set_tempo(bpm as f32);
        score.next = tune;
        score.start_bar(app.world().resource::<Song>(), &mut sounds);
        score.prepare(app.world().resource::<Song>(), &mut sounds);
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
        (events, ticks as f64 * seconds)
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
        let audio = crate::concert::tests::render_with_sends(&events, end + tail, Some(SENDS));
        let peak = audio.iter().flatten().fold(0.0_f32, |p, x| p.max(x.abs()));
        assert!(peak > 0.0 && audio.iter().flatten().all(|x| x.is_finite()));
        println!("{end:.2} s, {:.1} LUFS, peak {peak}", loudness(&audio));
        let [left, right] = audio;
        let volume = MASTER_VOLUME.linear();
        let samples = left
            .into_iter()
            .zip(right)
            .flat_map(|(l, r)| [l * volume, r * volume]);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file), wav(samples)).unwrap();
    }
}
