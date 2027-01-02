//! Очередь звуков. Все, кто хочет звучать, складывают сюда ноты и настройки,
//! а раз в кадр одна система отправляет их движку.

use bevy::prelude::*;
use bevy_seedling::prelude::*;
use synth_engine::{BASE_KEY, Event, Kit, MachineKind, ParamId, TrackKit};

use super::{
    Foley, NotePool, Storm,
    bank::{BANK, Track},
    live::LiveSynth,
};

/// Дорожки движка для звуков вне песни. Их две, потому что смена машины обрывает звучащую ноту.
const SPARE: [u8; 2] = [6, 7];
/// Дорожка шагов героя.
const STEPS: u8 = 8;
/// Дорожки погоды: ветер и дождь.
const STORMS: [u8; Storm::COUNT] = [9, 10];
/// Дорожка электропиано из концерта.
pub const CONCERT: u8 = 11;
/// Тише этого погоду не слышно.
const CALM: f32 = 0.03;
/// Шесть дорожек вместе громче, чем нужно: с таким запасом лимитер почти не работает.
const MASTER_DECIBELS: f32 = -3.0;
/// Самая долгая атака у ноты, сыгранной вживую, в секундах.
const LIVE_ATTACK: f32 = 0.005;
/// Сколько держится нота, которую играют на пробу.
pub const PREVIEW_GATE: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Now,
    /// Через столько секунд.
    After(f64),
    /// В этот момент аудиочасов.
    At(f64),
}

impl When {
    /// На столько секунд позже.
    pub fn later(self, seconds: f64) -> Self {
        match self {
            Self::Now => Self::After(seconds),
            Self::After(delay) => Self::After(delay + seconds),
            Self::At(moment) => Self::At(moment + seconds),
        }
    }
}

/// Нота вне песни, которая тянется, пока её не отпустят через [`Sounds::release`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drone {
    track: u8,
    key: u8,
}

/// Удар готовым сэмплом вместо движка.
struct Hit {
    when: When,
    sample: Handle<AudioSample>,
    velocity: f32,
}

#[derive(Resource)]
pub struct Sounds {
    pub(super) ambient: bool,
    /// Настройки, которые движок уже получил или получит вместе с очередью.
    kit: Kit,
    events: Vec<(When, Event)>,
    hits: Vec<Hit>,
    /// WAV вместо звуков банка, в порядке `BANK`.
    pub(super) samples: [Option<Handle<AudioSample>>; BANK.len()],
    /// Место в `SPARE`, которое займёт следующий новый звук.
    next_spare: usize,
    /// Какая погода уже звучит.
    blowing: [bool; Storm::COUNT],
    /// Отправленные заранее ноты больше не нужны.
    is_hushed: bool,
    /// В очереди есть нота, сыгранная вживую: конца кадра она не ждёт.
    is_urgent: bool,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            kit: start_kit(),
            ambient: false,
            events: Vec::new(),
            hits: Vec::new(),
            samples: std::array::from_fn(|_| None),
            next_spare: 0,
            blowing: [false; Storm::COUNT],
            is_hushed: false,
            is_urgent: false,
        }
    }
}

/// Набор, с которым движок начинает.
pub fn start_kit() -> Kit {
    let mut kit = Kit::default();
    for track in Track::ALL {
        kit.tracks[track.index()] = track.first_sound().kit();
    }
    let level = ParamId::Level.info(MachineKind::KickDeep);
    kit.master_level = level.to_position(MASTER_DECIBELS);
    kit
}

impl Sounds {
    /// Доводит настройки дорожки движка до нужных. Если ничего не изменилось, ничего не отправляет.
    pub fn set_kit(&mut self, track: u8, kit: &TrackKit) {
        let sent = &mut self.kit.tracks[usize::from(track)];
        if sent.machine != kit.machine {
            sent.set_machine(kit.machine);
            let machine = kit.machine;
            self.events
                .push((When::Now, Event::Machine { track, machine }));
        }
        for param in ParamId::ALL {
            let value = kit.params[param.index()];
            if sent.params[param.index()] != value {
                sent.params[param.index()] = value;
                let event = Event::Param {
                    track,
                    param,
                    value,
                };
                self.events.push((When::Now, event));
            }
        }
    }

    pub fn set_tempo(&mut self, bpm: f32) {
        if self.kit.tempo != bpm {
            self.kit.tempo = bpm;
            self.events.push((When::Now, Event::Tempo { bpm }));
        }
    }

    /// Начинает ноту. `sound` — место в `BANK`: если для него есть WAV, звучит он.
    pub fn note_on(&mut self, track: u8, sound: usize, key: u8, velocity: f32, when: When) {
        if let Some(sample) = &self.samples[sound] {
            self.hits.push(Hit {
                when,
                sample: sample.clone(),
                velocity,
            });
        } else {
            let event = Event::NoteOn {
                track,
                key,
                velocity,
            };
            self.events.push((when, event));
        }
    }

    /// Отправить очередь, не дожидаясь конца кадра.
    pub fn hurry(&mut self) {
        self.is_urgent = true;
    }

    /// Нота, только что начатая на дорожке, вступает сразу. Мягкая атака хороша в записи,
    /// а под пальцами она слышна как опоздание. Звать сразу после самой ноты.
    pub fn sharpen(&mut self, track: u8, kit: &TrackKit, when: When) {
        let param = ParamId::AmpAttack;
        let info = param.info(kit.machine);
        if info.to_units(kit.params[param.index()]) > LIVE_ATTACK {
            let value = info.to_position(LIVE_ATTACK);
            self.events.push((
                when,
                Event::Lock {
                    track,
                    param,
                    value,
                },
            ));
        }
    }

    /// Нажимает клавишу на дорожке, где стоит звук не из банка.
    pub fn press(&mut self, track: u8, key: u8, velocity: f32, when: When) {
        let event = Event::NoteOn {
            track,
            key,
            velocity,
        };
        self.events.push((when, event));
    }

    /// Педаль: пока она нажата, отпущенные клавиши звучат.
    pub fn pedal(&mut self, track: u8, down: bool, when: When) {
        self.events.push((when, Event::Pedal { track, down }));
    }

    /// Дорожка на миг приседает, чтобы пропустить удар бочки.
    pub fn duck(&mut self, track: u8, depth: f32, when: When) {
        self.events.push((when, Event::Duck { track, depth }));
    }

    pub fn note_off(&mut self, track: u8, key: u8, when: When) {
        self.events.push((when, Event::NoteOff { track, key }));
    }

    /// Звук банка сам по себе, без песни: источник в мире, музыкант в меню.
    pub fn play(&mut self, sound: usize) {
        self.play_softly(sound, 1.0, When::Now);
    }

    /// То же с другой силой и в нужный момент.
    pub fn play_softly(&mut self, sound: usize, strength: f32, when: When) {
        for key in BANK[sound].track.home_keys() {
            let pitch = key.saturating_add_signed(BANK[sound].shift);
            self.play_note(sound, pitch, strength, when, PREVIEW_GATE);
        }
    }

    /// Тянет самую низкую ноту звука.
    pub fn hold(&mut self, sound: usize) -> Drone {
        let key = BANK[sound].track.home_keys()[0].saturating_add_signed(BANK[sound].shift);
        let track = self.take_spare(&BANK[sound].kit());
        self.note_on(track, sound, key, 1.0, When::Now);
        Drone { track, key }
    }

    pub fn release(&mut self, drone: Drone) {
        self.note_off(drone.track, drone.key, When::Now);
    }

    /// Звон меню: `semitones` полутонов вверх от «до», через `delay` секунд.
    pub fn ring(&mut self, semitones: u8, delay: f64) {
        let synth = super::bank::find("synth").expect("синтезатор есть в банке");
        let pitch = (60 + semitones).saturating_add_signed(BANK[synth].shift);
        self.play_note(synth, pitch, 1.0, When::After(delay), PREVIEW_GATE);
    }

    /// Одна нота звука банка на запасной дорожке. `pitch` — клавиша движка, все сдвиги уже в ней.
    pub fn play_note(&mut self, sound: usize, pitch: u8, strength: f32, when: When, seconds: f64) {
        let track = self.take_spare(&BANK[sound].kit());
        self.note_on(track, sound, pitch, strength, when);
        self.note_off(track, pitch, when.later(seconds));
    }

    /// Звук материала: шаг, плеск, камень. `rung` — ступень пентатоники, `shift` — сдвиг местности.
    pub fn touch(&mut self, sound: Foley, rung: usize, shift: i8, strength: f32, when: When) {
        let kit = sound.kit();
        let track = if sound.rings() {
            self.take_spare(&kit)
        } else {
            self.set_kit(STEPS, &kit);
            STEPS
        };
        // Эти машины затихают сами, отпускать ноту не нужно.
        let event = Event::NoteOn {
            track,
            key: sound.key(rung, shift),
            velocity: strength,
        };
        self.events.push((when, event));
    }

    /// Клюв дятла: сухой стук на запасной дорожке, где шаги его не перебьют.
    pub fn peck(&mut self, strength: f32, when: When) {
        let track = self.take_spare(&Foley::Wood.kit());
        self.press(track, Foley::Wood.key(4, 0), strength, when);
    }

    /// Погода с силой от 0 до 1. Звать каждый кадр: нота тянется, пока сила не упадёт до нуля.
    pub fn blow(&mut self, storm: Storm, strength: f32) {
        let track = STORMS[storm.index()];
        let is_heard = strength > CALM;
        if is_heard {
            let kit = if self.ambient {
                storm.ambient_kit(strength)
            } else {
                storm.kit(strength)
            };
            self.set_kit(track, &kit);
        }
        let was_heard = std::mem::replace(&mut self.blowing[storm.index()], is_heard);
        match (was_heard, is_heard) {
            (false, true) => {
                let event = Event::NoteOn {
                    track,
                    key: BASE_KEY,
                    velocity: 1.0,
                };
                self.events.push((When::Now, event));
            }
            (true, false) => self.note_off(track, BASE_KEY, When::Now),
            _ => {}
        }
    }

    /// Тишина: всё, что звучит, смолкает, а отправленные заранее ноты и их концы отменяются.
    /// Иначе конец прежней ноты оборвал бы такую же новую.
    ///
    /// Свой WAV, отправленный за мгновение до этого, ещё прозвучит: ударные коротки.
    pub fn hush(&mut self) {
        self.hits.clear();
        self.events.push((When::Now, Event::AllOff));
        self.is_hushed = true;
        self.forget_storms();
    }

    /// Начать ноты погоды заново: прежние движок потерял.
    pub(super) fn forget_storms(&mut self) {
        self.blowing = [false; Storm::COUNT];
    }

    /// Ставит звук на запасную дорожку.
    fn take_spare(&mut self, kit: &TrackKit) -> u8 {
        // Если этот звук уже стоит на запасной дорожке, прошлые ноты спокойно дозвучат.
        let ready = |track: &u8| self.kit.tracks[usize::from(*track)] == *kit;
        let place = SPARE.iter().position(ready).unwrap_or(self.next_spare);
        self.next_spare = (place + 1) % SPARE.len();
        self.set_kit(SPARE[place], kit);
        SPARE[place]
    }

    /// Настройки, которые есть у движка.
    #[cfg(test)]
    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    /// Всё, что ждёт отправки движку.
    #[cfg(test)]
    pub fn events(&self) -> &[(When, Event)] {
        &self.events
    }
}

pub(super) fn is_urgent(sounds: Res<Sounds>) -> bool {
    sounds.is_urgent
}

pub(super) fn send(
    mut sounds: ResMut<Sounds>,
    clock: Res<Time<Audio>>,
    mut synth: LiveSynth,
    mut commands: Commands,
) {
    let now = clock.now().0;
    let moment = |when| match when {
        When::Now => None,
        When::After(delay) if delay <= 0.0 => None,
        When::After(delay) => Some(now + delay),
        When::At(seconds) => Some(seconds),
    };
    for hit in sounds.hits.drain(..) {
        // Громкость растёт с силой так же, как в движке.
        let volume = Volume::Linear(hit.velocity * hit.velocity);
        let player = SamplePlayer::new(hit.sample).with_volume(volume);
        match moment(hit.when) {
            None => commands.spawn((NotePool, player)),
            Some(seconds) => {
                // Именно «с начала»: с `PlayFrom::Resume` сэмплер ставит ноту на паузу,
                // то есть сразу издаёт щелчок, а в нужный момент молчит.
                let settings = PlaybackSettings::default()
                    .with_playback(false)
                    .with_play_from(PlayFrom::BEGINNING);
                let mut events = AudioEvents::new(&clock);
                settings.play_at(None, InstantSeconds(seconds), &mut events);
                commands.spawn((NotePool, player, settings, events))
            }
        };
    }
    let is_hushed = std::mem::take(&mut sounds.is_hushed);
    let is_urgent = std::mem::take(&mut sounds.is_urgent);
    if synth.is_ready() {
        let events = sounds.events.drain(..);
        let events = events.map(|(when, event)| (moment(when), event)).collect();
        synth.send(is_hushed, is_urgent, events);
    } else {
        // Узла ещё нет: ноты пропадают, а настройки надо будет отправить заново.
        sounds.events.clear();
        sounds.kit = start_kit();
        sounds.forget_storms();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machines(sounds: &Sounds) -> usize {
        let is_machine = |event: &Event| matches!(event, Event::Machine { .. });
        let events = sounds.events.iter();
        events.filter(|(_, event)| is_machine(event)).count()
    }

    /// Дорожки начатых нот.
    fn started(sounds: &Sounds) -> Vec<u8> {
        let track = |event: &(When, Event)| match event.1 {
            Event::NoteOn { track, .. } => Some(track),
            _ => None,
        };
        sounds.events.iter().filter_map(track).collect()
    }

    #[test]
    fn only_changed_knobs_are_sent() {
        let mut sounds = Sounds::default();
        let kit = Track::Kick.first_sound().kit();
        sounds.set_kit(0, &kit);
        assert!(sounds.events.is_empty());
        let mut turned = kit;
        turned.params[ParamId::Cutoff.index()] = 0.25;
        sounds.set_kit(0, &turned);
        sounds.set_kit(0, &turned);
        let expected = Event::Param {
            track: 0,
            param: ParamId::Cutoff,
            value: 0.25,
        };
        assert_eq!(sounds.events, [(When::Now, expected)]);
    }

    #[test]
    fn repeated_sound_keeps_its_track_and_new_ones_take_turns() {
        let mut sounds = Sounds::default();
        for semitones in [0, 4, 7] {
            sounds.ring(semitones, 0.0);
        }
        assert_eq!((started(&sounds), machines(&sounds)), (vec![6, 6, 6], 1));
        sounds.events.clear();
        for id in ["cowbell", "snare", "cowbell"] {
            sounds.play(crate::synth::bank::find(id).unwrap());
        }
        assert_eq!(started(&sounds), [7, 6, 7]);
    }

    #[test]
    fn steps_have_their_own_track_and_do_not_stop_a_ringing_stone() {
        let mut sounds = Sounds::default();
        for sound in [Foley::Stone, Foley::Sand, Foley::Water, Foley::Sand] {
            sounds.touch(sound, 0, 0, 0.5, When::Now);
        }
        assert_eq!(started(&sounds), [6, 8, 8, 8]);
    }

    #[test]
    fn held_note_sounds_until_it_is_released() {
        let mut sounds = Sounds::default();
        let bass = crate::synth::bank::find("bass").unwrap();
        assert!(BANK[bass].machine.is_held());
        let drone = sounds.hold(bass);
        let is_off = |event: &(When, Event)| matches!(event.1, Event::NoteOff { .. });
        assert_eq!(started(&sounds).len(), 1);
        assert!(!sounds.events.iter().any(is_off));
        sounds.release(drone);
        assert!(sounds.events.last().is_some_and(is_off));
    }

    #[test]
    fn ambient_weather_uses_the_engine_presets() {
        use synth_engine::ambient::Preset;
        let mut sounds = Sounds {
            ambient: true,
            ..Sounds::default()
        };
        for (storm, preset) in [(Storm::Wind, Preset::Wind), (Storm::Rain, Preset::Rain)] {
            sounds.blow(storm, 1.0);
            let track = usize::from(STORMS[storm.index()]);
            assert_eq!(sounds.kit.tracks[track], preset.track());
        }
    }

    #[test]
    fn rain_starts_once_and_stops_when_it_is_over() {
        let mut sounds = Sounds::default();
        let notes = |sounds: &Sounds| {
            let is_note =
                |event: &Event| matches!(event, Event::NoteOn { .. } | Event::NoteOff { .. });
            let events = sounds.events.iter().map(|(_, event)| *event);
            events.filter(is_note).collect::<Vec<_>>()
        };
        for strength in [0.0, 0.3, 0.6, 1.0, 0.5] {
            sounds.blow(Storm::Rain, strength);
        }
        assert_eq!(started(&sounds), [10]);
        assert_eq!(notes(&sounds).len(), 1);
        sounds.blow(Storm::Rain, 0.0);
        sounds.blow(Storm::Rain, 0.0);
        let off = Event::NoteOff {
            track: 10,
            key: BASE_KEY,
        };
        assert_eq!(notes(&sounds)[1..], [off]);
        // После смены звукового устройства дождь начинается снова.
        sounds.blow(Storm::Rain, 1.0);
        sounds.forget_storms();
        sounds.blow(Storm::Rain, 1.0);
        assert_eq!(started(&sounds), [10, 10, 10]);
    }

    #[test]
    fn wav_plays_instead_of_the_engine() {
        let mut sounds = Sounds::default();
        sounds.samples[0] = Some(Handle::default());
        sounds.note_on(0, 0, 60, 1.0, When::Now);
        assert_eq!((sounds.hits.len(), started(&sounds).len()), (1, 0));
        sounds.note_on(0, 1, 60, 1.0, When::Now);
        assert_eq!((sounds.hits.len(), started(&sounds).len()), (1, 1));
    }
}
