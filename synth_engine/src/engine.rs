//! Движок: делит блок по событиям и складывает дорожки.

use crate::dsp::smooth::Smooth;
use crate::midi::MidiInput;
use crate::params::level_gain;
use crate::track::Track;
use crate::{
    CONTROL_INTERVAL, Event, FX_TRACK, Kit, ParamId, TRACKS, TimedEvent,
    ambient::{Haze, PingPong, Sends},
};

/// Когда звучит столько голосов, новые ноты отбирают голоса у своей же дорожки.
const MAX_VOICES: usize = 24;

/// Куда идёт дорожка.
#[derive(Clone, Copy, PartialEq)]
enum Route {
    Dry,
    Reverb,
    Delay,
}

pub struct Engine {
    /// Всегда `TRACKS` дорожек.
    tracks: Box<[Track]>,
    /// Дилей и шиммер-реверберация.
    ambience: Option<Box<(PingPong, Haze)>>,
    routes: [Route; TRACKS],
    master: Smooth,
    tempo: f32,
    midi: MidiInput,
    /// Сэмплов до следующих медленных расчётов. Не зависит от границ блоков.
    until_control: usize,
}

impl Engine {
    /// Движок с набором [`Kit::default`]. Вся память выделяется здесь.
    ///
    /// # Panics
    ///
    /// Если частота дискретизации ниже 8 кГц или не число.
    pub fn new(sample_rate: f32) -> Self {
        assert!(
            sample_rate.is_finite() && sample_rate >= 8_000.0,
            "неподходящая частота дискретизации: {sample_rate}"
        );
        crate::dsp::tables::prepare();
        let kit = Kit::default();
        let mut master = Smooth::new(sample_rate);
        master.set(level_gain(kit.master_level));
        let tracks = kit.tracks.iter().zip(1_u32..).map(|(track, number)| {
            // Нечётный множитель разводит зёрна соседних дорожек далеко друг от друга.
            Track::new(track, sample_rate, number.wrapping_mul(0x9e37_79b9))
        });
        Self {
            tracks: tracks.collect(),
            ambience: None,
            routes: [Route::Dry; TRACKS],
            master,
            tempo: kit.tempo,
            midi: MidiInput::default(),
            until_control: 0,
        }
    }

    /// Дилей и шиммер-реверберация только для выбранных дорожек. Создавать вне звукового потока.
    ///
    /// # Panics
    /// Частота должна быть в пределах 8–384 кГц.
    pub fn with_ambience(sample_rate: f32, sends: Sends) -> Self {
        let mut engine = Self::new(sample_rate);
        engine.routes = std::array::from_fn(|i| {
            let i = i as u8;
            if sends.delay.contains(&i) {
                Route::Delay
            } else if sends.reverb.contains(&i) {
                Route::Reverb
            } else {
                Route::Dry
            }
        });
        let haze = Haze::new(sample_rate);
        engine.ambience = Some(Box::new((PingPong::new(sample_rate), haze)));
        engine
    }

    /// Можно вызывать в звуковом потоке. Звучащие ноты доигрывают с новыми настройками.
    pub fn load_kit(&mut self, kit: &Kit) {
        for (track, settings) in self.tracks.iter_mut().zip(&kit.tracks) {
            track.load(settings);
        }
        self.master.set(level_gain(kit.master_level));
        self.set_tempo(kit.tempo);
        self.midi.settings = kit.midi;
    }

    /// Уровни хоруса и комнаты от 0 до 1 на гитарной дорожке. Нули дают сухой звук.
    /// Настройка сохраняется при смене набора. По умолчанию эффекты только на чистом звуке.
    pub fn set_guitar_fx(&mut self, track: u8, chorus: f32, reverb: f32) {
        if let Some(track) = self.tracks.get_mut(usize::from(track)) {
            track.set_guitar_fx(chorus, reverb);
        }
    }

    /// Разбирает одно MIDI-сообщение по настройкам набора. Событие нужно передать в [`Self::process`].
    pub fn decode_midi(&mut self, message: &[u8]) -> Option<Event> {
        self.midi.decode(message)
    }

    /// Записывает в каналы следующие сэмплы. События должны идти по возрастанию `offset`.
    ///
    /// Опоздавшее событие срабатывает сразу, а событие за концом блока — на его границе.
    pub fn process(&mut self, events: &[TimedEvent], left: &mut [f32], right: &mut [f32]) {
        debug_assert_eq!(left.len(), right.len());
        let length = left.len().min(right.len());
        let (left, right) = (&mut left[..length], &mut right[..length]);

        let mut done = 0;
        for timed in events {
            let offset = (timed.offset as usize).clamp(done, length);
            self.render(&mut left[done..offset], &mut right[done..offset]);
            self.apply(timed.event);
            done = offset;
        }
        self.render(&mut left[done..], &mut right[done..]);
    }

    fn set_tempo(&mut self, bpm: f32) {
        if bpm.is_finite() {
            self.tempo = bpm.clamp(20.0, 400.0);
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::NoteOn {
                track,
                key,
                velocity,
            } => {
                let voices: usize = self.tracks.iter().map(Track::active_voices).sum();
                if let (Some(track), true) = (self.track(track), velocity.is_finite()) {
                    track.note_on(key, velocity.clamp(0.0, 1.0), voices >= MAX_VOICES);
                }
            }
            Event::NoteOff { track, key } => {
                if let Some(track) = self.track(track) {
                    track.note_off(key);
                }
            }
            Event::Pedal { track, down } => {
                if let Some(track) = self.track(track) {
                    track.set_pedal(down);
                }
            }
            Event::Machine { track, machine } => {
                if let Some(track) = self.track(track) {
                    track.set_machine(machine);
                }
            }
            Event::Tempo { bpm } => self.set_tempo(bpm),
            Event::Bend { track, semitones } => {
                if let (Some(track), true) = (self.track(track), semitones.is_finite()) {
                    track.bend(semitones);
                }
            }
            Event::Duck { track, depth } => {
                if let (Some(track), true) = (self.track(track), depth.is_finite()) {
                    track.duck(depth.clamp(0.0, 1.0));
                }
            }
            Event::Param { value, .. } | Event::Lock { value, .. } if !value.is_finite() => {}
            // У мастера нет нот, поэтому `Lock` для него не имеет смысла.
            Event::Param {
                track: FX_TRACK,
                param: ParamId::Level,
                value,
            } => self.master.set(level_gain(value)),
            Event::Param {
                track,
                param,
                value,
            } => {
                if let Some(track) = self.track(track) {
                    track.set_param(param, value);
                }
            }
            Event::Lock {
                track,
                param,
                value,
            } => {
                if let Some(track) = self.track(track) {
                    track.lock_param(param, value);
                }
            }
            Event::AllOff => self.tracks.iter_mut().for_each(Track::choke),
        }
    }

    fn track(&mut self, index: u8) -> Option<&mut Track> {
        self.tracks.get_mut(usize::from(index))
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let mut done = 0;
        while done < left.len() {
            let tick = self.until_control == 0;
            if tick {
                self.until_control = CONTROL_INTERVAL;
            }
            let end = left.len().min(done + self.until_control);
            self.until_control -= end - done;

            let (left, right) = (&mut left[done..end], &mut right[done..end]);
            left.fill(0.0);
            right.fill(0.0);
            // Эффекты считаются прямо в выходном буфере, поэтому сухие дорожки ложатся последними.
            let (tracks, routes, tempo) = (&mut self.tracks, &self.routes, self.tempo);
            let mut add = |route, left: &mut [f32], right: &mut [f32]| {
                for (track, _) in tracks.iter_mut().zip(routes).filter(|(_, r)| **r == route) {
                    track.add_to(left, right, tick, tempo);
                }
            };
            if let Some(ambience) = &mut self.ambience {
                let (delay, haze) = &mut **ambience;
                add(Route::Delay, left, right);
                delay.process(left, right, tempo);
                add(Route::Reverb, left, right);
                haze.process(left, right);
            }
            add(Route::Dry, left, right);
            for (left, right) in left.iter_mut().zip(right) {
                let gain = self.master.next();
                *left *= gain;
                *right *= gain;
            }
            done = end;
        }
    }
}
