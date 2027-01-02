//! Музыкальная сетка: ставим ноты, а они звучат по кругу точно по аудиочасам.

mod input;
mod layout;
mod transport;
mod view;

pub use input::uses;
pub use layout::TOGGLE;
pub use transport::{
    LOOKAHEAD, LOOP_STEPS, STEPS_PER_BEAT, StepAt, TEMPOS, Transport, step_seconds,
};

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    items::Backpack,
    phrases::{Phrases, Step, chord},
    song::{Heard, Song, TRACKS, rung_key},
    state::GameState,
    synth::{Delay, SOURCES, bank::Track, sources_of},
    world::CurrentBiome,
};
use layout::{Button, Target, View};

/// Часы музыки и состояние сетки. Ноты лежат в `Song`. От рендера и звука не зависит.
#[derive(Resource, Default)]
pub struct Sequencer {
    transport: Transport,
    /// Музыку остановила пауза, а не ребёнок.
    interrupted: bool,
    /// Ждём ответа, точно ли стереть всё.
    confirming_clear: bool,
    /// Движение с зажатой кнопкой.
    stroke: Option<Stroke>,
    view: View,
    /// Дорожка, чьи ноты и карточки сейчас открыты.
    track: usize,
    /// Источник, чьи карточки листают в кармане, место в `SOURCES`. `None` — тот, что звучит на дорожке.
    page: Option<usize>,
    /// Дорожка, звук которой попросили открыть в приборе.
    edited: Option<usize>,
}

/// Что делает движение с зажатой кнопкой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stroke {
    /// Ставит удары или убирает.
    Paint(bool),
    /// Тянет ноту. Если её только нажали и отпустили, она уходит.
    Pull {
        rung: usize,
        /// Где нота начинается.
        start: usize,
        /// Где её взяли.
        from: usize,
        /// Нота появилась от этого же нажатия.
        is_new: bool,
        moved: bool,
    },
}

/// Находки, из которых складывается карман.
#[derive(Clone, Copy)]
struct Finds<'a> {
    backpack: &'a Backpack,
    phrases: &'a Phrases,
}

/// Скоро зазвучит шаг: по этому сообщению `song` отправляет свои ноты.
#[derive(Message, Clone, Copy)]
pub struct StepDue(pub StepAt);

/// Здесь отправляются сообщения `StepDue`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SendSteps;

/// Музыкой управляют и сетка, и прибор: часы у них общие.
impl Sequencer {
    pub fn is_playing(&self) -> bool {
        self.transport.is_playing()
    }

    pub fn toggle_play(&mut self, now: f64) {
        if self.is_playing() {
            self.transport.stop();
        } else {
            self.transport.start(now);
        }
    }

    /// Включает музыку. Если она уже играет, ритм не сбивается.
    pub fn play(&mut self, now: f64) {
        if !self.is_playing() {
            self.transport.start(now);
        }
    }

    /// Останавливает музыку до `resume`.
    pub fn interrupt(&mut self) {
        self.interrupted |= self.is_playing();
        self.transport.stop();
    }

    /// Если музыку остановил `interrupt`, она вступает с начала круга.
    pub fn resume(&mut self, now: f64) {
        if std::mem::take(&mut self.interrupted) {
            self.play(now);
        }
    }

    /// Другая прогулка: музыка стоит, темп обычный, а `bpm` задаёт её основу.
    pub(crate) fn rewind(&mut self, bpm: Option<u32>) {
        self.transport.stop();
        self.transport.set_tempo(None);
        self.transport.set_score_bpm(bpm);
        self.transport.set_score_shift(0);
        self.interrupted = false;
    }

    /// Ставит номер скорости в `TEMPOS`.
    pub(crate) fn set_tempo(&mut self, tempo: usize) {
        self.transport.set_tempo(Some(tempo));
    }

    /// Музыка доиграла: отправленное ещё прозвучит, нового не будет.
    pub(crate) fn finish(&mut self) {
        self.transport.stop();
    }

    pub fn slower(&mut self) {
        self.transport.slower();
    }

    pub fn faster(&mut self) {
        self.transport.faster();
    }

    /// Номер скорости в `TEMPOS`.
    pub fn tempo(&self) -> usize {
        self.transport.tempo()
    }

    /// Ударов в минуту.
    pub fn bpm(&self) -> u32 {
        self.transport.current_bpm()
    }

    /// Темп, который выбран кнопками: играющая музыка перейдёт на него с начала круга.
    pub fn chosen_bpm(&self) -> u32 {
        self.transport.chosen_bpm()
    }

    /// Темп партитуры до поправки игрока. Смена вступает с первого шага круга.
    pub(crate) fn set_score_bpm(&mut self, bpm: Option<u32>) {
        self.transport.set_score_bpm(bpm);
    }

    /// Тональность партитуры: на сколько полутонов сдвинуть и её, и карточки игрока.
    pub(crate) fn set_score_shift(&mut self, shift: i8) {
        self.transport.set_score_shift(shift);
    }

    /// Сдвиг высоты от местности и тональности, в полутонах.
    pub fn shift(&self) -> i8 {
        self.transport.current_shift()
    }

    /// Когда зазвучит ближайший шаг: звуки мира ждут его, чтобы попасть в ритм.
    pub fn next_step(&self, now: f64) -> Option<f64> {
        self.transport.next_after(now)
    }

    /// Прибор откроется на этой дорожке.
    pub(crate) fn edit(&mut self, track: usize) {
        self.edited = Some(track);
    }

    /// Дорожка, с которой карандаш открывает прибор. Второй раз не отдаётся.
    pub fn take_edited(&mut self) -> Option<usize> {
        self.edited.take()
    }

    /// Шаг, который слышен сейчас.
    pub fn current(&self) -> Option<StepAt> {
        self.transport.current()
    }
}

/// Обычная нота ударных, которую ставит нажатие.
fn hit() -> Step {
    Step {
        keys: chord(Track::Kick.home_keys()),
        length: 1,
        loud: true,
    }
}

impl Sequencer {
    /// Нажатие. Возвращает то, что надо сразу сыграть. Закрытые дорожки не отвечают.
    fn press(&mut self, target: Target, song: &mut Song, finds: Finds, now: f64) -> Option<Heard> {
        if self.confirming_clear {
            self.confirming_clear = false;
            if target == Target::Button(Button::UndoOrYes) {
                song.clear();
            }
            return None;
        }
        match target {
            Target::Button(button) => {
                self.press_button(button, song, now);
                None
            }
            Target::Track(track) => {
                self.choose(track, song);
                song.is_open(track).then(|| Heard::track(track))
            }
            Target::Estate(track) => {
                song.toggle_estate_part(track);
                None
            }
            Target::Cell { track, step } => {
                self.choose(track, song);
                if !can_paint(song, track) {
                    return None;
                }
                song.remember();
                self.stroke = Some(Stroke::Paint(!song.has(track, step)));
                self.paint(track, step, song)
            }
            Target::Rung(rung) => Some(self.heard(rung, true)),
            Target::Note { rung, step } => self.take_note(rung, step, song),
            Target::Card(index) => self.put_card(index, song, finds),
            Target::Instrument => self.change_sound(song, finds.backpack),
            Target::Page { forward } => {
                self.page = self.neighbor_page(song, forward).or(self.page);
                None
            }
        }
    }

    fn press_button(&mut self, button: Button, song: &mut Song, now: f64) {
        match button {
            Button::PlayStop => self.toggle_play(now),
            Button::Slower => self.slower(),
            Button::Faster => self.faster(),
            Button::Done => self.show_tracks(),
            Button::Edit => self.edited = song.is_open(self.track).then_some(self.track),
            Button::UndoOrYes => song.undo(),
            Button::ClearOrNo => self.confirming_clear = !song.is_empty(),
            // Экран меняет `input`.
            Button::Close => {}
        }
    }

    /// Показывает карточки дорожки, а у баса и синтов ещё и восемь высот.
    fn choose(&mut self, track: usize, song: &Song) {
        if !song.is_open(track) {
            return;
        }
        if self.track != track {
            self.track = track;
            self.page = None;
        }
        if !Track::ALL[track].is_drum() {
            self.view = View::Notes;
        }
    }

    fn show_tracks(&mut self) {
        self.view = View::Tracks;
        self.stroke = None;
    }

    /// Сетку открыли: карман показывает дорожку, которая уже найдена.
    fn open(&mut self, song: &Song) {
        if !song.is_open(self.track) {
            self.track = (0..TRACKS).find(|track| song.is_open(*track)).unwrap_or(0);
        }
    }

    /// Сетку закрыли: недоделанное движение и вопрос пропадают.
    fn close(&mut self) {
        self.show_tracks();
        self.confirming_clear = false;
        self.page = None;
    }

    /// Продолжает движение по клеткам. Возвращает новый удар.
    fn paint(&mut self, track: usize, step: usize, song: &mut Song) -> Option<Heard> {
        let Some(Stroke::Paint(on)) = self.stroke else {
            return None;
        };
        if !can_paint(song, track) || song.has(track, step) == on {
            return None;
        }
        song.set_step(track, step, if on { hit() } else { Step::default() });
        on.then(|| Heard::track(track))
    }

    /// Кнопку отпустили. Нота, которую взяли и не потянули, уходит.
    fn release(&mut self, song: &mut Song) {
        if let Some(Stroke::Pull {
            rung,
            start,
            is_new: false,
            moved: false,
            ..
        }) = self.stroke.take()
        {
            song.remove_note(self.track, rung, start);
        }
    }

    /// Громко или тихо. Возвращает ноту с новой силой.
    fn toggle_loud(&mut self, target: Target, song: &mut Song) -> Option<Heard> {
        if std::mem::take(&mut self.confirming_clear) {
            return None;
        }
        let (track, step) = match target {
            Target::Cell { track, step } if song.is_open(track) => (track, step),
            Target::Note { rung, step } => (self.track, song.note_start(self.track, rung, step)?),
            _ => return None,
        };
        song.toggle_loud(track, step);
        let step = song.step(track, step);
        (step.keys != 0).then_some(Heard {
            track,
            keys: step.keys,
            loud: step.loud,
        })
    }
}

/// Восемь высот.
impl Sequencer {
    fn heard(&self, rung: usize, loud: bool) -> Heard {
        Heard {
            track: self.track,
            keys: chord(&[rung_key(self.track, rung)]),
            loud,
        }
    }

    /// Берётся за ноту в клетке, а в пустой клетке ставит новую.
    fn take_note(&mut self, rung: usize, step: usize, song: &mut Song) -> Option<Heard> {
        let old = song.note_start(self.track, rung, step);
        self.stroke = Some(Stroke::Pull {
            rung,
            start: old.unwrap_or(step),
            from: step,
            is_new: old.is_none(),
            moved: false,
        });
        if old.is_some() {
            return None;
        }
        song.add_note(self.track, rung, step);
        Some(self.heard(rung, song.step(self.track, step).loud))
    }

    /// Тянет взятую ноту так, чтобы она кончалась в этом шаге.
    fn pull(&mut self, step: usize, song: &mut Song) {
        let Some(Stroke::Pull {
            rung,
            start,
            from,
            is_new,
            moved,
        }) = &mut self.stroke
        else {
            return;
        };
        if !*moved && step == *from {
            return;
        }
        // Новую ноту и её длину отменяет одно нажатие.
        if !*moved && !*is_new {
            song.remember();
        }
        *moved = true;
        let length = (step + 1).saturating_sub(*start);
        let length = song.fit_length(self.track, *rung, *start, length);
        song.set_length(self.track, *start, length);
    }

    /// Делает ноту длиннее или короче на шаг: клавишами и геймпадом.
    fn stretch(&mut self, target: Target, longer: bool, song: &mut Song) {
        if std::mem::take(&mut self.confirming_clear) {
            return;
        }
        let Target::Note { rung, step } = target else {
            return;
        };
        let Some(start) = song.note_start(self.track, rung, step) else {
            return;
        };
        let Some((_, now)) = song.visible_note(self.track, rung, start) else {
            return;
        };
        let wanted = if longer { now + 1 } else { now - 1 };
        let length = song.fit_length(self.track, rung, start, wanted);
        if length != now {
            song.remember();
            song.set_length(self.track, start, length);
        }
    }
}

/// Карман.
impl Sequencer {
    /// Источник, чьи карточки сейчас видны, место в `SOURCES`.
    fn pocket(&self, song: &Song) -> usize {
        let track = Track::ALL[self.track];
        let sound = song.source(self.track);
        self.page
            .or_else(|| sources_of(track).find(|source| Some(SOURCES[*source].sound()) == sound))
            .or_else(|| sources_of(track).next())
            .expect("у каждой дорожки есть источник")
    }

    /// Соседний источник той же дорожки. За последним никого нет.
    fn neighbor_page(&self, song: &Song, forward: bool) -> Option<usize> {
        let now = self.pocket(song);
        let mut sources = sources_of(Track::ALL[self.track]);
        if forward {
            sources.find(|source| *source > now)
        } else {
            sources.rfind(|source| *source < now)
        }
    }

    /// Ставит на дорожку инструмент, который показан в кармане, а если он уже играет — следующий.
    /// Ноты остаются. Пока музыка стоит, сразу даёт послушать звук.
    fn change_sound(&mut self, song: &mut Song, backpack: &Backpack) -> Option<Heard> {
        let shown = SOURCES[self.pocket(song)].sound();
        let sound = if song.source(self.track) == Some(shown) {
            song.next_sound(backpack, self.track, true)?
        } else {
            let found = song.found_sounds(backpack, self.track);
            found.contains(&shown).then_some(shown)?
        };
        song.put_sound(sound);
        self.page = None;
        (!self.is_playing()).then(|| Heard::track(self.track))
    }

    /// Кладёт карточку на дорожку. Пока музыка стоит, сразу даёт послушать звук.
    fn put_card(&mut self, index: usize, song: &mut Song, finds: Finds) -> Option<Heard> {
        let source = self.pocket(song);
        if !finds.backpack.has(source, index) {
            return None;
        }
        let phrase = &finds.phrases.of(Track::ALL[self.track])[index];
        song.put_card(SOURCES[source].sound(), phrase);
        (!self.is_playing()).then(|| Heard::track(self.track))
    }
}

/// Удары ставят прямо на дорожке, а мелодию — на восьми высотах.
fn can_paint(song: &Song, track: usize) -> bool {
    song.is_open(track) && Track::ALL[track].is_drum()
}

pub struct SequencerPlugin;

impl Plugin for SequencerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sequencer>()
            .init_resource::<Delay>()
            .add_message::<StepDue>()
            .add_plugins((input::InputPlugin, view::ViewPlugin))
            // Музыка не смолкает, когда сетка закрыта: под неё можно гулять.
            .add_systems(
                Update,
                (follow_biome, announce_steps)
                    .chain()
                    .in_set(SendSteps)
                    .after(input::HandleInput)
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

fn follow_biome(biome: Res<CurrentBiome>, mut sequencer: ResMut<Sequencer>) {
    if biome.is_changed() {
        sequencer.transport.set_biome(biome.0);
    }
}

fn announce_steps(
    mut sequencer: ResMut<Sequencer>,
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    mut messages: MessageWriter<StepDue>,
) {
    let due = sequencer.transport.advance(clock.now().0);
    sequencer.transport.hear(delay.heard(&clock));
    messages.write_batch(due.into_iter().map(StepDue));
}

#[cfg(test)]
mod tests;
