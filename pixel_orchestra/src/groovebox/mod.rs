//! Грувбокс: шесть дорожек песни, у каждой свой звук, пять страниц настроек и 16 шагов.
//! Три вкладки — три способа играть: пэды ударных, клавиши синтов и гриф гитары. Сыгранное записывается в шаги.
//!
//! Ноты и ручки лежат в `Song`: это та же песня, что и в музыкальной сетке.

mod deck;
mod draw;
pub(crate) mod guitar;
mod help;
mod input;
mod layout;
mod sounds;
mod view;

pub use deck::Deck;
pub(crate) use input::PlayLive;
pub use input::uses;
pub use layout::TOGGLE;
pub use sounds::{SOUNDS, note_class};

use bevy::prelude::*;
use bevy_seedling::prelude::Audio;
use synth_engine::{Curve, MachineKind, ParamId, ParamInfo};

use crate::{
    items::Backpack,
    phrases::{Chord, Step, chord, keys_of},
    sequencer::{StepAt, step_seconds},
    song::{GUEST, PlaySong, Song, TRACKS, strum},
    state::GameState,
    synth::{
        CONCERT, Delay, PREVIEW_GATE, SendLive, Sounds, When,
        bank::{Track, find},
    },
};
use guitar::{Quality, Shape};
use layout::{Family, PADS, Page, Panel};

/// Пока музыка стоит, поворот ручки повторяет звук не чаще, чем раз в столько секунд.
const PREVIEW_SECONDS: f32 = 0.22;
/// Ближе этого к середине ручка «в обе стороны» встаёт точно на ноль.
const CENTER_SNAP: f32 = 0.015;
/// Сколько секунд звенит аккорд гитары, если не ударить снова.
const STRUM_SECONDS: f32 = 6.0;
/// С какой клавиши начинается пианино. Октава с «до» четвёртой посередине.
const PIANO_START: u8 = 48;
const LOWEST_PIANO: u8 = 12;
const HIGHEST_PIANO: u8 = 96;
/// Чем отзывается гость, пока на нём ничего не сыграли: мягкий септаккорд.
const GUEST_KEYS: [u8; 4] = [60, 64, 67, 71];

/// Цвет дорожки, символ палитры: один на кнопке прибора и на карте.
pub fn track_color(track: Track) -> char {
    sounds::SOUNDS[track.index()].color
}

/// Нота, которую прибор хочет сыграть или отпустить.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cue {
    when: When,
    pad: usize,
    /// Клавиша движка, со сдвигами звука и местности.
    pitch: u8,
    on: bool,
}

/// Клавиша, которую держат.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    finger: Finger,
    pad: usize,
    key: u8,
    /// Что начало звучать. Местность может смениться, пока клавишу держат, а отпустить надо то же самое.
    pitch: u8,
    /// Куда нота записана и когда её нажали, по слышимым часам.
    take: Option<Take>,
}

/// Записанная нота, длина которой станет известна, когда клавишу отпустят.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Take {
    pad: usize,
    step: usize,
    from: f64,
    bpm: u32,
}

/// Чем нажали клавишу пианино.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finger {
    Mouse,
    Keyboard(KeyCode),
}

/// Состояние прибора, номер звука — это номер дорожки песни или `GUEST`. От рендера и звукового устройства не зависит:
/// всё, что надо услышать, складывается в `outbox`.
#[derive(Resource)]
struct Groovebox {
    /// Выбранный звук.
    pad: usize,
    page: Page,
    /// Ручка, о которой сейчас рассказывает экран.
    shown: ParamId,
    /// Нота, которую сыграли последней: экран показывает её вместо ручки.
    shown_note: Option<u8>,
    /// Последний сыгранный аккорд каждого звука. Его ставят шаги и повторяет клавиша звука.
    chords: [Chord; TRACKS + 1],
    /// Дорожки, к которым возвращают вкладки «барабаны» и «синты».
    drum: usize,
    synth: usize,
    /// Открыта вкладка гитары, даже если на дорожке другой звук.
    wants_guitar: bool,
    /// Аккорд гитары, выбранный кнопкой, и его вид.
    root: Option<usize>,
    quality: Quality,
    /// Что прижато на грифе.
    shape: Shape,
    /// Струны, которые звенят после удара, и сколько им ещё осталось.
    ringing: Vec<(usize, u8)>,
    until_release: f32,
    piano_start: u8,
    held: Vec<Held>,
    recording: bool,
    /// Что делает движение с зажатой кнопкой: ставит шаги или убирает.
    stroke: Option<bool>,
    until_preview: f32,
    outbox: Vec<Cue>,
    /// Записанные ноты, которые только что отпустили.
    released: Vec<Take>,
}

impl Default for Groovebox {
    fn default() -> Self {
        Self {
            pad: 0,
            page: Page::Sound,
            shown: ParamId::Knob1,
            shown_note: None,
            chords: std::array::from_fn(|pad| match Track::ALL.get(pad) {
                Some(track) => chord(track.home_keys()),
                None => chord(&GUEST_KEYS),
            }),
            drum: Track::Kick.index(),
            synth: Track::Lead.index(),
            wants_guitar: false,
            root: None,
            quality: Quality::Major,
            shape: guitar::fingering(chord(Track::Lead.home_keys())),
            ringing: Vec::new(),
            until_release: 0.0,
            piano_start: PIANO_START,
            held: Vec::new(),
            recording: false,
            stroke: None,
            until_preview: 0.0,
            outbox: Vec::new(),
            released: Vec::new(),
        }
    }
}

fn machine(song: &Song, pad: usize) -> MachineKind {
    song.kit(pad).machine
}

/// Дорожку, которую ещё не открыли, выбрать нельзя, а её ручки, шаги и клавиши не отвечают.
impl Groovebox {
    /// Что сейчас есть на приборе.
    fn panel(&self, song: &Song) -> Panel {
        let family = self.family(song);
        Panel {
            family,
            no_guitar: family == Family::Guitar && !song.is_guitar(self.pad),
            guest: song.is_open(GUEST),
        }
    }

    fn family(&self, song: &Song) -> Family {
        match Track::ALL.get(self.pad) {
            Some(track) if track.is_drum() => Family::Drums,
            Some(_) if self.wants_guitar || song.is_guitar(self.pad) => Family::Guitar,
            _ => Family::Synths,
        }
    }

    /// Вкладка возвращает к своей дорожке. Гитару ищет среди открытых, а если её нет, предлагает поставить.
    fn open_family(&mut self, song: &Song, family: Family) {
        let melodic = [self.synth, 4, 5, 3];
        let pad = match family {
            Family::Drums => self.drum,
            Family::Guitar => {
                let found = melodic.into_iter().find(|pad| song.is_guitar(*pad));
                found.unwrap_or(Track::Lead.index())
            }
            Family::Synths => {
                let mut synths = melodic.into_iter().chain([GUEST]);
                let found = synths.find(|pad| song.is_open(*pad) && !song.is_guitar(*pad));
                found.unwrap_or(self.synth)
            }
        };
        self.select(song, pad);
        self.wants_guitar = family == Family::Guitar;
    }

    /// Ставит на мелодию электрогитару из банка вместе с её ручками. Ноты остаются.
    fn put_guitar(&mut self, song: &mut Song, playing: bool) {
        let guitar = find("electric_guitar").expect("гитара есть в банке");
        song.put_sound(guitar);
        self.pad = Track::Lead.index();
        self.synth = self.pad;
        self.open_page(Page::Sound);
        self.choose_chord(song, 0, playing);
    }

    /// Есть ли у выбранного звука шаги. У гостя их нет: ноты приходят из партии.
    fn has_steps(&self, song: &Song) -> bool {
        self.pad != GUEST && song.is_open(self.pad)
    }

    fn info(&self, song: &Song, param: ParamId) -> &'static ParamInfo {
        param.info(machine(song, self.pad))
    }

    fn position(&self, song: &Song, param: ParamId) -> f32 {
        song.kit(self.pad).params[param.index()]
    }

    /// Играет последний аккорд звука и сам его отпускает.
    fn hit(&mut self, song: &Song, pad: usize) {
        if song.is_guitar(pad) {
            self.strum(song, pad, false);
            return;
        }
        for key in keys_of(self.chords[pad]) {
            let pitch = song.pitch(pad, key);
            for (when, on) in [(When::Now, true), (When::After(PREVIEW_GATE), false)] {
                self.outbox.push(Cue {
                    when,
                    pad,
                    pitch,
                    on,
                });
            }
        }
    }

    /// Удар по струнам. Аккорд звенит, пока не ударят снова.
    fn strum(&mut self, song: &Song, pad: usize, up: bool) {
        self.mute_strings();
        for (key, late) in strum(self.chords[pad], up) {
            let pitch = song.pitch(pad, key);
            self.ringing.push((pad, pitch));
            self.outbox.push(Cue {
                when: if late > 0.0 {
                    When::After(late)
                } else {
                    When::Now
                },
                pad,
                pitch,
                on: true,
            });
        }
        self.until_release = STRUM_SECONDS;
    }

    fn mute_strings(&mut self) {
        for (pad, pitch) in self.ringing.drain(..) {
            self.outbox.push(Cue {
                when: When::Now,
                pad,
                pitch,
                on: false,
            });
        }
    }

    /// Аккорд с кнопки: виден на грифе, звучит и готов лечь на шаги.
    fn choose_chord(&mut self, song: &Song, root: usize, playing: bool) {
        if !song.is_guitar(self.pad) {
            return;
        }
        self.root = Some(root);
        self.shape = guitar::shape(root, self.quality);
        self.chords[self.pad] = guitar::keys(self.shape);
        // Под музыку аккорд выбирают молча, чтобы не сбить ритм.
        if !playing {
            self.strum(song, self.pad, false);
        }
    }

    fn change_quality(&mut self, song: &Song, playing: bool) {
        self.quality = self.quality.next();
        self.choose_chord(song, self.root.unwrap_or(0), playing);
    }

    /// Дорожку, которую ещё не нашли, можно посмотреть, но она молчит.
    fn select(&mut self, song: &Song, pad: usize) {
        if pad == GUEST && !song.is_open(GUEST) {
            return;
        }
        if pad != self.pad {
            self.recording = false;
        }
        self.select_silently(pad);
        if song.is_guitar(pad) {
            self.root = None;
            self.shape = guitar::fingering(self.chords[pad]);
        }
        if song.is_open(pad) {
            self.hit(song, pad);
        }
    }

    /// Пэд ударных: ставит свою модель звука и сразу бьёт. Под запись удар ложится на шаг.
    fn press_model(&mut self, song: &mut Song, index: usize, current: Option<(StepAt, f64)>) {
        if !self.has_steps(song) {
            return;
        }
        if machine(song, self.pad) != PADS[index] {
            song.set_machine(self.pad, PADS[index]);
            if !self.page.params().contains(&self.shown) {
                self.show(self.page.params()[0]);
            }
        }
        self.hit(song, self.pad);
        self.record(song, self.pad, Track::ALL[self.pad].home_keys()[0], current);
    }

    fn record(
        &self,
        song: &mut Song,
        pad: usize,
        key: u8,
        current: Option<(StepAt, f64)>,
    ) -> Option<Take> {
        let (at, passed) = current.filter(|_| self.recording && pad != GUEST)?;
        Some(Take {
            pad,
            step: song.record(pad, key, at.step, passed),
            from: at.seconds + passed * step_seconds(at.bpm),
            bpm: at.bpm,
        })
    }

    /// Нажатие на кнопку звука. Уже выбранный меняется на следующий найденный инструмент дорожки.
    fn press_pad(&mut self, song: &mut Song, backpack: &Backpack, pad: usize, playing: bool) {
        if pad == self.pad
            && pad != GUEST
            && self.wants_guitar <= song.is_guitar(pad)
            && song.next_sound(backpack, pad, true).is_some()
        {
            self.change_sound(song, backpack, true, playing);
        } else {
            self.select(song, pad);
        }
    }

    /// Прибор открыли: выбранным должен быть звук, который уже найден.
    fn leave_closed_pad(&mut self, song: &Song) {
        if !song.is_open(self.pad)
            && let Some(open) = (0..=GUEST).find(|pad| song.is_open(*pad))
        {
            self.select_silently(open);
        }
    }

    /// Открыть прибор на этой дорожке, ничего не сыграв.
    fn select_silently(&mut self, pad: usize) {
        self.pad = pad;
        self.wants_guitar = false;
        match Track::ALL.get(pad) {
            Some(track) if track.is_drum() => self.drum = pad,
            Some(_) => self.synth = pad,
            None => {}
        }
    }

    /// Даёт послушать изменение, если музыка стоит.
    fn preview(&mut self, song: &Song, playing: bool) {
        if !playing && self.until_preview <= 0.0 && self.held.is_empty() {
            self.until_preview = PREVIEW_SECONDS;
            self.hit(song, self.pad);
        }
    }

    /// Поворачивает ручку выбранного звука. Без музыки сразу даёт послушать результат.
    fn turn(&mut self, song: &mut Song, param: ParamId, position: f32, playing: bool) {
        self.show(param);
        let info = self.info(song, param);
        let both_ways = info.min < 0.0 && info.max == -info.min;
        let position = if both_ways && (position - 0.5).abs() < CENTER_SNAP {
            0.5
        } else {
            position.clamp(0.0, 1.0)
        };
        if !song.is_open(self.pad) || position == self.position(song, param) {
            return;
        }
        song.turn(self.pad, param, position);
        self.preview(song, playing);
    }

    fn show(&mut self, param: ParamId) {
        self.shown = param;
        self.shown_note = None;
    }

    /// Поворот на одно деление: клавишей, колесом или геймпадом.
    fn nudge(&mut self, song: &mut Song, param: ParamId, direction: f32, playing: bool) {
        let info = self.info(song, param);
        let notch = match info.curve {
            Curve::Stepped => 1.0 / (info.max - info.min),
            Curve::Linear | Curve::Exponential => 0.05,
        };
        // Выбор из списка сначала встаёт точно на вариант.
        let from = match info.curve {
            Curve::Stepped => info.to_position(info.to_units(self.position(song, param))),
            Curve::Linear | Curve::Exponential => self.position(song, param),
        };
        self.turn(song, param, from + notch * direction, playing);
    }

    /// Возвращает ручку в начальное положение.
    fn reset(&mut self, song: &mut Song, param: ParamId, playing: bool) {
        song.finish_turn();
        self.turn(song, param, song.start_position(self.pad, param), playing);
        song.finish_turn();
    }

    fn open_page(&mut self, page: Page) {
        self.page = page;
        self.show(page.params()[0]);
    }

    /// Следующая или прошлая модель звука, по кругу. Гость свою не меняет.
    fn change_machine(&mut self, song: &mut Song, forward: bool, playing: bool) {
        if !self.has_steps(song) {
            return;
        }
        let all = MachineKind::ALL;
        let now = all.iter().position(|kind| *kind == machine(song, self.pad));
        let step = if forward { 1 } else { all.len() - 1 };
        song.set_machine(self.pad, all[(now.unwrap_or(0) + step) % all.len()]);
        self.open_page(Page::Sound);
        self.wants_guitar = false;
        self.preview(song, playing);
    }

    /// Следующий или прошлый найденный звук дорожки, по кругу. Ноты не меняются.
    fn change_sound(&mut self, song: &mut Song, backpack: &Backpack, forward: bool, playing: bool) {
        if self.pad == GUEST {
            return;
        }
        let Some(sound) = song.next_sound(backpack, self.pad, forward) else {
            return;
        };
        song.put_sound(sound);
        self.wants_guitar = false;
        self.preview(song, playing);
    }

    /// Нажимает клавишу пианино, `index` — её место от нуля.
    /// `current` — слышимый шаг и сколько его уже прошло, от 0 до 1.
    fn press_key(
        &mut self,
        song: &mut Song,
        finger: Finger,
        index: usize,
        current: Option<(StepAt, f64)>,
    ) {
        let key = match Track::ALL.get(self.pad) {
            // Ударным высота не нужна: любая буква бьёт в выбранный звук.
            Some(track) if track.is_drum() => track.home_keys()[0],
            _ => (self.piano_start + index as u8).min(127),
        };
        self.play_key(song, finger, key, current);
    }

    /// Прижимает струну и щиплет её.
    fn press_fret(
        &mut self,
        song: &mut Song,
        string: usize,
        fret: usize,
        current: Option<(StepAt, f64)>,
    ) {
        if song.is_guitar(self.pad) {
            self.play_key(song, Finger::Mouse, guitar::key(string, fret), current);
            self.shape = [None; guitar::STRINGS];
            self.shape[string] = Some(fret as u8);
        }
    }

    fn play_key(
        &mut self,
        song: &mut Song,
        finger: Finger,
        key: u8,
        current: Option<(StepAt, f64)>,
    ) {
        self.release_key(finger);
        self.mute_strings();
        let pad = self.pad;
        if !song.is_open(pad) {
            return;
        }
        // Клавиши, которые держат вместе, складываются в аккорд.
        let together = self.held.iter().any(|held| held.pad == pad);
        self.chords[pad] = if together { self.chords[pad] } else { 0 } | 1 << key;
        let pitch = song.pitch(pad, key);
        let take = self.record(song, pad, key, current);
        self.held.push(Held {
            finger,
            pad,
            key,
            pitch,
            take,
        });
        self.shown_note = Some(key);
        self.root = None;
        self.shape = guitar::fingering(self.chords[pad]);
        self.outbox.push(Cue {
            when: When::Now,
            pad,
            pitch,
            on: true,
        });
    }

    fn release_key(&mut self, finger: Finger) {
        while let Some(index) = self.held.iter().position(|held| held.finger == finger) {
            let Held {
                pad, pitch, take, ..
            } = self.held.remove(index);
            self.released.extend(take);
            // Ту же клавишу может держать другой палец.
            if !self.held.iter().any(|h| (h.pad, h.pitch) == (pad, pitch)) {
                self.outbox.push(Cue {
                    when: When::Now,
                    pad,
                    pitch,
                    on: false,
                });
            }
        }
    }

    fn release_all(&mut self) {
        self.mute_strings();
        while let Some(held) = self.held.first() {
            self.release_key(held.finger);
        }
    }

    /// Вся запись отменяется одним нажатием.
    fn toggle_recording(&mut self, song: &mut Song) {
        if !self.has_steps(song) {
            return;
        }
        self.recording = !self.recording;
        if self.recording {
            song.remember();
        }
    }

    fn shift_octave(&mut self, up: bool) {
        let start = if up {
            self.piano_start + 12
        } else {
            self.piano_start - 12
        };
        self.piano_start = start.clamp(LOWEST_PIANO, HIGHEST_PIANO);
    }

    /// Нажатие на шаг ставит то, что сыграли последним, а такое же убирает.
    /// Дальше движение делает то же самое с соседними.
    fn start_stroke(&mut self, song: &mut Song, step: usize, playing: bool) {
        if !self.has_steps(song) {
            return;
        }
        song.remember();
        let same = song.step(self.pad, step).keys == self.chords[self.pad];
        let drum = Track::ALL[self.pad].is_drum() && song.has(self.pad, step);
        self.stroke = Some(!same && !drum);
        if self.stroke == Some(true) {
            song.set_step(self.pad, step, Step::default());
            if !playing {
                self.hit(song, self.pad);
            }
        }
        self.paint(song, step);
    }

    fn paint(&mut self, song: &mut Song, step: usize) {
        match self.stroke {
            // Уже стоящие ноты движение не меняет.
            Some(true) if !song.has(self.pad, step) => {
                let note = Step {
                    keys: self.chords[self.pad],
                    length: 1,
                    loud: true,
                };
                song.set_step(self.pad, step, note);
            }
            Some(false) => song.set_step(self.pad, step, Step::default()),
            _ => {}
        }
    }
}

pub struct GrooveboxPlugin;

impl Plugin for GrooveboxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Groovebox>()
            .add_plugins((input::InputPlugin, view::ViewPlugin, deck::DeckPlugin))
            // Ноты с клавиатуры не ждут остального кадра. Ручки движок получил ещё в прошлом.
            .add_systems(
                PreUpdate,
                (finish_takes, send_sounds)
                    .chain()
                    .after(input::PlayLive)
                    .before(SendLive)
                    .run_if(not(in_state(GameState::Loading))),
            )
            .add_systems(
                Update,
                (fade, finish_takes, send_sounds)
                    .chain()
                    .after(input::HandleInput)
                    // Сначала новые положения ручек, потом ноты.
                    .after(PlaySong)
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

/// Записанная нота тянется столько, сколько держали клавишу.
fn finish_takes(
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    mut groovebox: ResMut<Groovebox>,
    mut song: ResMut<Song>,
) {
    if groovebox.released.is_empty() {
        return;
    }
    let now = delay.heard(&clock);
    for take in groovebox.released.drain(..) {
        song.stretch(take.pad, take.step, now - take.from, take.bpm);
    }
}

fn fade(time: Res<Time>, mut groovebox: ResMut<Groovebox>) {
    groovebox.until_preview -= time.delta_secs();
    groovebox.until_release -= time.delta_secs();
    if groovebox.until_release <= 0.0 && !groovebox.ringing.is_empty() {
        groovebox.mute_strings();
    }
}

fn send_sounds(song: Res<Song>, mut groovebox: ResMut<Groovebox>, mut sounds: ResMut<Sounds>) {
    if groovebox.outbox.is_empty() {
        return;
    }
    sounds.hurry();
    for cue in groovebox.outbox.drain(..) {
        let Cue {
            when,
            pad,
            pitch,
            on,
        } = cue;
        // Атаку, которую игрок накрутил сам, слышно такой, какая она есть.
        let attack = ParamId::AmpAttack;
        let is_usual = song.kit(pad).params[attack.index()] == song.start_position(pad, attack);
        let sharpen = |sounds: &mut Sounds, track| {
            if on && is_usual {
                sounds.sharpen(track, song.kit(pad), when);
            }
        };
        if pad == GUEST {
            if on {
                sounds.press(CONCERT, pitch, 1.0, when);
            } else {
                sounds.note_off(CONCERT, pitch, when);
            }
            sharpen(&mut sounds, CONCERT);
            continue;
        }
        match song.source(pad) {
            Some(sound) if on => sounds.note_on(pad as u8, sound, pitch, 1.0, when),
            _ => sounds.note_off(pad as u8, pitch, when),
        }
        sharpen(&mut sounds, pad as u8);
    }
}

#[cfg(test)]
mod tests;
