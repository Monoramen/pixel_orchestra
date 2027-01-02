//! Ход прогулки «Вечерние окна»: какие места пройдены, разговор с дятлом, что сейчас слышно
//! и порядок концерта. Без рендера и звука. Ноты лежат в `Song`: здесь только то, чего в ней нет.

use std::collections::VecDeque;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    panel::Target,
    road::{self, Spot},
};
use crate::{
    items::Pin,
    phrases::{PHRASE_STEPS, Step, keys_of},
    sequencer::{LOOKAHEAD, STEPS_PER_BEAT, StepAt, step_seconds},
    song::{Song, TRACKS},
    synth::{
        Delay,
        bank::{Track, find},
    },
    world::{on_screen, tile_at},
};

/// Тактов в концерте.
pub const BARS: usize = 8;
/// Два и четыре такта без изменений: первая подсказка и пример.
const HINT_SECONDS: [f32; 2] = [5.3, 10.7];
/// Сколько висят слова о том, что получилось.
const PRAISE_SECONDS: f32 = 6.0;
/// Насколько тише свои партии, пока спрашивает дятел.
const UNDER_THE_BIRD: f32 = 0.6;
/// Дятел стучит на первой и третьей долях.
const BEAKS: u8 = 0b0101;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Gate,
    Ring,
    Alley,
    Arch,
    Garden,
    Palace,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::Gate,
        Self::Ring,
        Self::Alley,
        Self::Arch,
        Self::Garden,
        Self::Palace,
    ];

    pub fn track(self) -> Track {
        match self {
            Self::Gate => Track::Kick,
            Self::Ring => Track::Hat,
            Self::Alley => Track::Bass,
            Self::Arch => Track::Lead,
            Self::Garden => Track::Pad,
            Self::Palace => Track::Snare,
        }
    }

    /// Звук места в `BANK`.
    pub fn sound(self) -> usize {
        self.track().first_sound_index()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Gate => "Калитка",
            Self::Ring => "Кольцо",
            Self::Alley => "Аллея",
            Self::Arch => "Дятел",
            Self::Garden => "Цветник",
            Self::Palace => "Дворец",
        }
    }

    /// Подсказки по порядку и слова после того, как получилось.
    pub fn words(self) -> [&'static str; 4] {
        match self {
            Self::Gate => [
                "Тронь кружок",
                "Послушай весь круг",
                "Удар можно поставить сюда",
                "Слышишь? Он вернулся. Это петля",
            ],
            Self::Ring => [
                "С какой стороны шуршит?",
                "Наступи на лист",
                "Шорох живёт между ударами",
                "Между ударами тоже есть место",
            ],
            Self::Alley => [
                "Дёрни струну",
                "До какого столба она дотянется?",
                "Попробуй короткую и длинную",
                "Начало одно, а тянется дольше",
            ],
            Self::Arch => [
                "Послушай дятла",
                "Когда он ждёт?",
                "Зажги огонь там, где он молчит",
                "Хочешь ещё один огонёк?",
            ],
            Self::Garden => [
                "Разбуди два цветка",
                "Их место в одной колонке",
                "Слышишь их вместе?",
                "Приоткрой бутон: звук станет ярче",
            ],
            Self::Palace => [
                "Посмотри, кто играет в окнах",
                "Что изменится в конце такта?",
                "Сыграем для всех?",
                "Сыграй ещё, измени или гуляй дальше",
            ],
        }
    }
}

/// Стучит ли дятел на этой доле.
pub fn has_beak(beat: usize) -> bool {
    BEAKS >> beat & 1 == 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Ответа не было.
    Silence,
    /// Хоть один огонь попал на клюв.
    Together,
    /// Все огни стоят в паузах.
    Answer,
}

/// Как огни встретились с дятлом. Бит — доля, младший — первая.
pub fn judge(answer: u8) -> Verdict {
    match answer {
        0 => Verdict::Silence,
        _ if answer & BEAKS != 0 => Verdict::Together,
        _ => Verdict::Answer,
    }
}

/// Окончание такта: без малого барабана или с ним.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Variant {
    #[default]
    A,
    B,
}

/// Что попросили на экране выбора.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    New,
    Continue,
    /// Обычная прогулка без сценария.
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Concert {
    /// Такт, который отправлен. `None` — ждём начала круга.
    pub bar: Option<usize>,
    /// Играет открытка, а не черновик.
    pub is_replay: bool,
    /// В каком порядке вступают непустые дорожки.
    order: Vec<usize>,
}

impl Concert {
    pub fn new(song: &Song, is_replay: bool) -> Option<Self> {
        const ORDER: [Track; 5] = [
            Track::Kick,
            Track::Hat,
            Track::Bass,
            Track::Lead,
            Track::Pad,
        ];
        let has_notes = |track: &usize| !song.is_track_empty(*track);
        let mut order: Vec<_> = ORDER
            .map(Track::index)
            .into_iter()
            .filter(has_notes)
            .collect();
        if order.is_empty() {
            order.extend(Some(Track::Snare.index()).filter(has_notes));
        }
        (!order.is_empty()).then_some(Self {
            bar: None,
            is_replay,
            order,
        })
    }

    fn gains(&self, bar: usize) -> [f32; TRACKS] {
        let mut gains = [0.0; TRACKS];
        if bar < BARS {
            for track in self.order.iter().take(bar + 1) {
                gains[*track] = 1.0;
            }
            if bar == 5 || bar == 7 {
                gains[Track::Snare.index()] = 1.0;
            }
        }
        gains
    }
}

/// Шаг, который отправлен в звук, но, может быть, ещё не слышен.
#[derive(Debug, Clone, Copy)]
struct Sent {
    at: StepAt,
    notes: [Step; TRACKS],
    /// Набор огней, с которым прозвучал шаг, и спрашивал ли тогда дятел.
    version: u32,
    is_asking: bool,
    /// Последний шаг концерта.
    is_last: bool,
}

/// Ноты дорожки, которые уже слышно.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sounding {
    pub start: f64,
    pub seconds: f64,
    pub step: Step,
}

/// Что случилось, когда шаг стал слышен.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Дятлу ответили в паузах: пора перенести огни в песню.
    Answered,
    /// Концерт доиграл.
    Finished,
}

/// Что добавить к песне в отправленном шаге.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Extra {
    pub peck: bool,
    pub answer: bool,
    /// Больше ничего не отправлять.
    pub stop: bool,
}

#[derive(Resource, Debug)]
pub struct Walk {
    pub(super) is_on: bool,
    pub(super) request: Option<Start>,
    /// Земля под героем ещё готовится.
    pub(super) is_loading: bool,
    /// Есть ли что продолжить.
    pub(super) has_save: bool,
    pub(super) done: [bool; Place::ALL.len()],
    pub(super) panel: Option<Place>,
    /// Панель была открыта в этом кадре: `Esc`, который её закрыл, паузу не открывает.
    pub(super) was_open: bool,
    pub(super) near: Option<Spot>,
    pub(super) focus: Target,
    /// Четыре огня у арки, по биту на долю.
    pub(super) answer: u8,
    version: u32,
    /// Который такт спрашивает дятел.
    asked: Option<usize>,
    /// Сколько шагов подряд услышано с одним набором огней.
    heard: Option<(u32, usize)>,
    /// Дятел только что удивился.
    pub(super) startled: f32,
    hits: [u8; PHRASE_STEPS],
    bass_ends: Option<usize>,
    /// На какие листья уже наступали.
    pub(super) leaves: [bool; 4],
    pub(super) solo: bool,
    pub(super) muted: [bool; TRACKS],
    pub(super) variant: Variant,
    pub(super) concert: Option<Concert>,
    /// Концерт сыгран хотя бы раз, и открытка есть.
    pub(super) has_card: bool,
    /// Только что сыгранный концерт ещё не записан.
    pub(super) is_card_new: bool,
    pub(super) idle: f32,
    /// Место, которое только что пройдено, и сколько секунд ещё о нём говорить.
    pub(super) praise: Option<(Place, f32)>,
    /// Прогулка не сохраняется на диск.
    pub(super) is_unsaved: bool,
    sent: VecDeque<Sent>,
    sounding: [Option<Sounding>; TRACKS],
    /// Когда был слышен последний удар клюва и ответ.
    pub(super) pecked: f64,
    pub(super) answered: f64,
    pub(super) now: f64,
    pub(super) step: Option<usize>,
}

impl Default for Walk {
    fn default() -> Self {
        Self {
            is_on: false,
            request: None,
            is_loading: false,
            has_save: false,
            done: [false; Place::ALL.len()],
            panel: None,
            was_open: false,
            near: None,
            focus: Target::Close,
            answer: 0,
            version: 0,
            asked: None,
            heard: None,
            startled: 0.0,
            hits: [0; PHRASE_STEPS],
            bass_ends: None,
            leaves: [false; 4],
            solo: false,
            muted: [false; TRACKS],
            variant: Variant::A,
            concert: None,
            has_card: false,
            is_card_new: false,
            idle: 0.0,
            praise: None,
            is_unsaved: false,
            sent: VecDeque::new(),
            sounding: [None; TRACKS],
            pecked: f64::NEG_INFINITY,
            answered: f64::NEG_INFINITY,
            now: 0.0,
            step: None,
        }
    }
}

/// Для остальной игры.
impl Walk {
    /// Идёт ли прогулка по сценарию.
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn has_save(&self) -> bool {
        self.has_save
    }

    /// Просит начать прогулку. Экран сменится, когда будет готова земля.
    pub fn ask(&mut self, start: Start) {
        self.request = Some(start);
    }

    /// Прогулка готовится: кнопки выбора больше не отвечают.
    pub fn is_starting(&self) -> bool {
        self.request.is_some() || self.is_loading
    }

    /// Открыто задание или идёт концерт: стрелки и `Esc` заняты, герой стоит.
    pub fn is_busy(&self) -> bool {
        self.is_on && (self.panel.is_some() || self.was_open || self.concert.is_some())
    }

    /// Кнопка действия сейчас нужна прогулке, а не топору.
    pub fn takes_action(&self) -> bool {
        self.is_busy() || (self.is_on && self.near.is_some())
    }

    /// Место мира, куда идти дальше.
    pub fn goal(&self) -> Option<Vec2> {
        let place = self.next().filter(|_| self.is_on)?;
        Some(on_screen(place.stand()))
    }

    /// Куда идти дальше, сколько мест пройдено и сколько их всего.
    pub fn progress(&self) -> (&'static str, usize, usize) {
        let name = self.next().map_or("Гуляй дальше", Place::name);
        let count = self.done.iter().filter(|done| **done).count();
        (name, count, Place::ALL.len())
    }

    /// Места, где звук уже найден, для карты.
    pub fn pins(&self) -> Vec<Pin> {
        let places = Place::ALL.into_iter().filter(|_| self.is_on);
        let places = places.filter(|place| self.is_done(*place));
        places
            .map(|place| Pin {
                tile: tile_at(on_screen(place.stand())),
                track: place.track(),
                is_awake: true,
            })
            .collect()
    }
}

impl Walk {
    pub(super) fn new(is_on: bool, has_save: bool) -> Self {
        Self {
            is_on,
            has_save,
            ..Self::default()
        }
    }

    pub fn is_done(&self, place: Place) -> bool {
        self.done[place as usize]
    }

    pub(super) fn finish(&mut self, place: Place) {
        if !self.is_done(place) {
            self.done[place as usize] = true;
            self.praise = Some((place, PRAISE_SECONDS));
            self.idle = 0.0;
        }
    }

    /// Первое место, которое ещё не пройдено.
    pub fn next(&self) -> Option<Place> {
        Place::ALL.into_iter().find(|place| !self.is_done(*place))
    }

    /// Пропущенные места перед этим: их можно попробовать прямо здесь.
    pub fn missed(&self, before: Place) -> impl Iterator<Item = Place> {
        let places = Place::ALL.into_iter().take(before as usize);
        places.filter(|place| !self.is_done(*place))
    }

    /// Какую подсказку показать: 0 — слова, 1 — первая помощь, 2 — ещё и пример.
    pub fn hint(&self) -> usize {
        HINT_SECONDS.iter().filter(|at| self.idle > **at).count()
    }

    /// Игрок что-то пробует: подсказка подождёт.
    pub(super) fn touch(&mut self) {
        self.idle = 0.0;
    }

    pub(super) fn switch_lamp(&mut self, lamp: usize) {
        self.answer ^= 1 << lamp;
        self.version += 1;
        self.touch();
    }

    /// Дятел спрашивает: открыто его задание, и ответа ещё не было.
    pub(super) fn is_asking(&self) -> bool {
        self.panel == Some(Place::Arch) && !self.is_done(Place::Arch) && self.concert.is_none()
    }

    /// Насколько слышны дорожки в следующем такте.
    pub(super) fn gains(&self) -> [f32; TRACKS] {
        if let Some(concert) = &self.concert {
            return concert.gains(concert.bar.map_or(0, |bar| bar + 1));
        }
        if self.is_asking() {
            // Сначала целый такт слышен только дятел.
            return [if self.asked.is_none() {
                0.0
            } else {
                UNDER_THE_BIRD
            }; TRACKS];
        }
        let Some(place) = self.panel else {
            return [1.0; TRACKS];
        };
        std::array::from_fn(|track| {
            let is_silent = match place {
                Place::Palace => {
                    let is_snare = track == Track::Snare.index();
                    self.muted[track] || (is_snare && self.variant == Variant::A)
                }
                _ => self.solo && track != place.track().index(),
            };
            f32::from(u8::from(!is_silent))
        })
    }

    /// Шаг ушёл в звук. Возвращает, что прозвучит вместе с ним кроме песни.
    pub(super) fn send(&mut self, at: StepAt, song: &Song) -> Extra {
        let is_asking = self.is_asking();
        if at.step == 0 {
            self.asked = is_asking.then(|| self.asked.map_or(0, |bar| bar + 1));
            if let Some(concert) = &mut self.concert {
                concert.bar = Some(concert.bar.map_or(0, |bar| bar + 1));
            }
        }
        // До первого такта разговора клюв молчит: вопрос начинается с начала круга.
        let is_asking = is_asking && self.asked.is_some();
        let bar = self.concert.as_ref().map(|concert| concert.bar);
        let is_last = bar == Some(Some(BARS - 1)) && at.step == PHRASE_STEPS - 1;
        let is_beat = at.step.is_multiple_of(STEPS_PER_BEAT);
        let beat = at.step / STEPS_PER_BEAT;
        let notes = std::array::from_fn(|track| {
            let is_heard = song.is_open(track) && song.is_heard(track);
            if is_heard {
                *song.step(track, at.step)
            } else {
                Step::default()
            }
        });
        self.sent.push_back(Sent {
            at,
            notes,
            version: self.version,
            is_asking,
            is_last,
        });
        Extra {
            peck: is_asking && is_beat && has_beak(beat),
            answer: is_beat
                && self.answer >> beat & 1 == 1
                && !self.is_done(Place::Arch)
                && self.concert.is_none(),
            stop: is_last,
        }
    }

    /// Наступил момент `now`: шаги, до которых дошло время, становятся слышны.
    pub(super) fn hear(&mut self, now: f64) -> Vec<Event> {
        self.now = now;
        // Слишком далёкий шаг остался от прежнего звукового устройства.
        let latest = now + LOOKAHEAD + Delay::LONGEST;
        self.sent.retain(|sent| sent.at.seconds <= latest);
        let mut events = Vec::new();
        while let Some(sent) = self.sent.pop_front_if(|sent| sent.at.seconds <= now) {
            self.hear_step(sent, &mut events);
        }
        events
    }

    fn hear_step(&mut self, sent: Sent, events: &mut Vec<Event>) {
        let step = sent.at.step;
        self.step = Some(step);
        for (track, notes) in sent.notes.into_iter().enumerate() {
            if notes.keys != 0 {
                self.sounding[track] = Some(Sounding {
                    start: sent.at.seconds,
                    seconds: f64::from(notes.length) * step_seconds(sent.at.bpm),
                    step: notes,
                });
            }
        }
        let beat = step / STEPS_PER_BEAT;
        if step.is_multiple_of(STEPS_PER_BEAT) {
            if sent.is_asking && has_beak(beat) {
                self.pecked = sent.at.seconds;
            }
            if self.answer >> beat & 1 == 1 {
                self.answered = sent.at.seconds;
            }
        }
        self.check_places(step, &sent.notes);
        self.check_answer(&sent, events);
        if sent.is_last {
            self.concert = None;
            events.push(Event::Finished);
        }
    }

    fn check_places(&mut self, step: usize, notes: &[Step; TRACKS]) {
        let of = |track: Track| notes[track.index()];
        // Удар вернулся сам: тот же шаг слышен второй раз.
        if of(Track::Kick).keys != 0 {
            self.hits[step] = self.hits[step].saturating_add(1);
            if self.hits[step] >= 2 {
                self.finish(Place::Gate);
            }
        }
        if of(Track::Hat).keys != 0 {
            self.finish(Place::Ring);
        }
        // Важно услышать и то, где нота кончилась.
        if self.bass_ends == Some(step) {
            self.bass_ends = None;
            self.finish(Place::Alley);
        }
        let bass = of(Track::Bass);
        if bass.keys != 0 {
            self.bass_ends = Some((step + usize::from(bass.length)) % PHRASE_STEPS);
        }
        if keys_of(of(Track::Pad).keys).count() >= 2 {
            self.finish(Place::Garden);
        }
    }

    /// Ответ засчитывается по целому услышанному такту с одним и тем же набором огней.
    fn check_answer(&mut self, sent: &Sent, events: &mut Vec<Event>) {
        if self.is_done(Place::Arch) {
            return;
        }
        if sent.at.step == 0 {
            if let Some((version, PHRASE_STEPS)) = self.heard.take()
                && version == self.version
            {
                match judge(self.answer) {
                    Verdict::Silence => {}
                    Verdict::Together => self.startled = 1.0,
                    Verdict::Answer => {
                        self.finish(Place::Arch);
                        events.push(Event::Answered);
                        return;
                    }
                }
            }
            self.heard = sent.is_asking.then_some((sent.version, 1));
            return;
        }
        self.heard = self.heard.filter(|(version, count)| {
            sent.is_asking && *version == sent.version && *count == sent.at.step
        });
        if let Some((_, count)) = &mut self.heard {
            *count += 1;
        }
    }

    /// Музыка прервалась: неуслышанное пропало, а начатый такт разговора не считается.
    pub(super) fn forget_sound(&mut self) {
        self.sent.clear();
        self.sounding = [None; TRACKS];
        self.heard = None;
        self.bass_ends = None;
        self.asked = None;
        self.step = None;
    }

    pub fn sounding(&self, track: usize) -> Option<Sounding> {
        self.sounding[track]
    }

    /// Насколько ярко горит то, что показывает дорожку: пока нота тянется — ровно, потом гаснет.
    pub fn shine(&self, track: usize) -> f32 {
        const FADE: f64 = 0.25;
        self.sounding[track].map_or(0.0, |sounding| {
            let late = self.now - sounding.start - sounding.seconds;
            (1.0 - late.max(0.0) / FADE).clamp(0.0, 1.0) as f32
        })
    }

    /// Сколько секунд назад это было слышно, если меньше `within`.
    pub(super) fn since(&self, moment: f64, within: f64) -> bool {
        (0.0..within).contains(&(self.now - moment))
    }
}

/// Переносит огни арки в мелодию, только в пустые шаги. Отменяется одним нажатием.
pub fn move_answer(answer: u8, song: &mut Song) {
    let lead = Track::Lead.index();
    song.open(Place::Arch.sound());
    song.remember();
    for beat in (0..STEPS_PER_BEAT).filter(|beat| answer >> beat & 1 == 1) {
        let step = beat * STEPS_PER_BEAT;
        if !song.has(lead, step) {
            song.set_step(lead, step, super::panel::note(&[60], 1, true));
        }
    }
}

/// Деревянный тембр мелодии: источника в мире у него нет, его дарит сцена.
pub fn wood() -> usize {
    find("mushroom").expect("маримба есть в банке")
}

/// Откуда продолжать: у последнего пройденного места.
pub fn resume_at(done: &[bool; Place::ALL.len()]) -> Vec2 {
    let last = Place::ALL.into_iter().rfind(|place| done[*place as usize]);
    last.map_or(road::START, Place::stand)
}
