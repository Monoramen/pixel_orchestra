//! Песня: шесть дорожек по 16 шагов. Одна на всю игру: сетка и прибор показывают и правят её вместе.

mod beats;
mod edit;
mod history;
pub(crate) mod ramon;
mod strum;

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};
use synth_engine::{MachineKind, ParamId, TrackKit};

use crate::{
    phrases::{Chord, PHRASE_STEPS, Phrase, Phrases, Step, chord, keys_of},
    sequencer::{SendSteps, Sequencer, StepAt, StepDue, step_seconds},
    state::GameState,
    synth::{
        PREVIEW_GATE, Sounds, When,
        bank::{BANK, Track},
    },
};
pub use beats::{Beat, Beats, Pulse};
pub use edit::rung_key;
use history::History;
pub use strum::strum;

pub const TRACKS: usize = Track::ALL.len();
/// Номер гостя в приборе, сразу после дорожек: электропиано концерта. Шагов и звуков банка у него нет.
pub const GUEST: usize = TRACKS;

/// Сила тихой ноты. У громкой — единица.
const QUIET: f32 = 0.6;
/// Зазор в долях шага отделяет ноту от следующей такой же.
const GAP: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongTrack {
    /// Чей звук играет, место в `BANK`. `None` — дорожку ещё не открыли.
    source: Option<usize>,
    kit: TrackKit,
    steps: [Step; PHRASE_STEPS],
    /// Номер текущей MIDI-фразы. Ручная правка оставляет на дорожке свой такт.
    phrase: Option<usize>,
}

type Tracks = [SongTrack; TRACKS];

/// MIDI баса и пэда содержит ноты длиной всего в одну шестнадцатую.
/// Сохраняем длинное затухание, но ускоряем атаку, чтобы их было слышно.
fn initial_kit(sound: usize, ambient: bool) -> TrackKit {
    use synth_engine::{ParamId::*, ambient::Preset};
    let source = &BANK[sound];
    if !ambient {
        return source.kit();
    }
    match source.id {
        "bass" => Preset::Drone
            .track()
            .with(AmpAttack, 0.065)
            .with(AmpRelease, 1.1),
        "bass_synth" => Preset::Fifth.track().with(AmpAttack, 0.09),
        "synth" => Preset::Felt.track(),
        "mushroom" => Preset::Wood.track(),
        "robot_lead" => Preset::Bell.track(),
        "lantern" => Preset::Dusk.track().with(AmpAttack, 0.32),
        "sea_lantern" => Preset::Halo.track().with(AmpAttack, 0.38),
        "drop" => Preset::Drop.track(),
        "star" => Preset::Strings.track().with(AmpAttack, 0.3),
        _ if source.track.is_drum() => {
            let kit = source.kit();
            let level = Level.info(kit.machine).to_units(kit.params[Level.index()]);
            kit.with(Level, level - 12.0)
        }
        _ => source.kit(),
    }
}

/// Звук, у которого в песне только ручки: ноты ему отправляют другие.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Guest {
    kit: TrackKit,
    /// С чего он начинал: сюда ручки возвращаются.
    start: TrackKit,
}

#[derive(Resource, Debug)]
pub struct Song {
    pub(crate) ambient: bool,
    tracks: Tracks,
    guest: Option<Guest>,
    history: History<(Tracks, Option<Guest>)>,
    /// Ручка, которую сейчас крутят: весь поворот отменяется одним нажатием.
    turned: Option<(usize, ParamId)>,
    /// Сдвиг высоты от местности, в полутонах.
    shift: i8,
    /// Последний шаг, ноты которого уже отправлены в звук.
    sent: Option<usize>,
    /// Нота записана в шаг, который вот-вот наступит, и её уже слышно: один раз пропустить.
    skip: Vec<(usize, usize, u8)>,
    /// Дорожка, открытая в приборе: партия Рамони уступает ей место, даже если шагов ещё нет.
    edited: Option<usize>,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            ambient: false,
            tracks: Track::ALL.map(|track| SongTrack {
                source: None,
                kit: track.first_sound().kit(),
                steps: [Step::default(); PHRASE_STEPS],
                phrase: None,
            }),
            guest: None,
            history: History::default(),
            turned: None,
            shift: 0,
            sent: None,
            skip: Vec::new(),
            edited: None,
        }
    }
}

/// Нота, готовая к отправке.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Note {
    track: usize,
    /// Место в `BANK`.
    sound: usize,
    /// Клавиша со всеми сдвигами.
    pitch: u8,
    velocity: f32,
    /// На сколько секунд позже начала шага: рука ещё идёт по струнам.
    late: f64,
    /// Сколько секунд держать.
    seconds: f64,
}

impl Song {
    pub(crate) fn ambient() -> Self {
        Self {
            ambient: true,
            ..Self::default()
        }
    }

    pub(crate) fn start_playlist(&mut self, phrases: &Phrases) {
        for track in Track::ALL {
            self.take_card(track.first_sound_index(), &phrases.of(track)[0]);
            self.tracks[track.index()].phrase = Some(0);
        }
    }

    fn advance_playlist(&mut self, phrases: &Phrases) {
        for (track, row) in Track::ALL.into_iter().zip(&mut self.tracks) {
            let Some(index) = row.phrase else { continue };
            let list = phrases.of(track);
            if row.steps != list[index].steps {
                row.phrase = None;
                continue;
            }
            let next = (index + 1) % list.len();
            row.steps = list[next].steps;
            row.phrase = Some(next);
        }
    }

    /// Песня, в которой открыты все дорожки: для проверки без прогулки.
    pub fn all_open() -> Self {
        let mut song = Self::default();
        for track in Track::ALL {
            song.open(track.first_sound_index());
        }
        song
    }

    /// Находка открывает дорожку своего звука. Уже открытую не меняет.
    pub fn open(&mut self, sound: usize) -> bool {
        let track = &mut self.tracks[BANK[sound].track.index()];
        if track.source.is_some() {
            return false;
        }
        track.source = Some(sound);
        track.kit = initial_kit(sound, self.ambient);
        true
    }

    /// Новая карточка: открывает дорожку, а если та пуста, ложится на неё со своим звуком.
    /// Дорожку с нотами не меняет. Возвращает, легла ли карточка.
    pub fn take_card(&mut self, sound: usize, phrase: &Phrase) -> bool {
        let track = BANK[sound].track.index();
        let opened = self.open(sound);
        if !self.is_track_empty(track) {
            return false;
        }
        if !opened {
            self.remember();
        }
        self.lay_card(sound, phrase);
        true
    }

    /// Пускает в прибор гостя с такими ручками.
    pub fn invite(&mut self, kit: TrackKit) {
        self.guest = Some(Guest { kit, start: kit });
    }

    pub fn is_open(&self, track: usize) -> bool {
        if track == GUEST {
            self.guest.is_some()
        } else {
            self.source(track).is_some()
        }
    }

    /// Чей звук играет на дорожке, место в `BANK`. У гостя его нет.
    pub fn source(&self, track: usize) -> Option<usize> {
        self.tracks.get(track)?.source
    }

    /// Какую дорожку сейчас слушают в приборе.
    pub fn set_edited(&mut self, track: Option<usize>) {
        self.edited = track;
    }

    pub fn edited(&self) -> Option<usize> {
        self.edited
    }

    /// Играет ли дорожка на гитаре: её аккорды звучат боем по струнам.
    pub fn is_guitar(&self, track: usize) -> bool {
        self.is_open(track) && self.kit(track).machine == MachineKind::Guitar
    }

    pub fn kit(&self, track: usize) -> &TrackKit {
        match &self.guest {
            Some(guest) if track == GUEST => &guest.kit,
            _ => &self.tracks[track].kit,
        }
    }

    fn kit_mut(&mut self, track: usize) -> &mut TrackKit {
        match &mut self.guest {
            Some(guest) if track == GUEST => &mut guest.kit,
            _ => &mut self.tracks[track].kit,
        }
    }

    pub fn step(&self, track: usize, step: usize) -> &Step {
        &self.tracks[track].steps[step]
    }

    pub fn has(&self, track: usize, step: usize) -> bool {
        self.step(track, step).keys != 0
    }

    pub fn is_empty(&self) -> bool {
        (0..TRACKS).all(|track| self.is_track_empty(track))
    }

    pub fn is_track_empty(&self, track: usize) -> bool {
        (0..PHRASE_STEPS).all(|step| !self.has(track, step))
    }
}

/// Правки. Перед каждой, кроме поворота ручки, надо вызвать `remember`, если её должна вернуть отмена.
impl Song {
    pub fn remember(&mut self) {
        self.turned = None;
        self.history.remember((self.tracks, self.guest));
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Возвращает прежние ноты и звук. Дорожки, открытые с тех пор, остаются открытыми.
    pub fn undo(&mut self) {
        self.turned = None;
        if let Some((tracks, guest)) = self.history.undo() {
            self.guest = guest;
            for (now, before) in self.tracks.iter_mut().zip(tracks) {
                if before.source.is_some() {
                    *now = before;
                }
            }
        }
    }

    pub fn set_step(&mut self, track: usize, step: usize, value: Step) {
        self.tracks[track].steps[step] = value;
    }

    pub fn clear(&mut self) {
        if !self.is_empty() {
            self.remember();
            for track in &mut self.tracks {
                track.steps = [Step::default(); PHRASE_STEPS];
            }
        }
    }

    pub fn clear_track(&mut self, track: usize) {
        if track != GUEST && !self.is_track_empty(track) {
            self.remember();
            self.tracks[track].steps = [Step::default(); PHRASE_STEPS];
        }
    }

    /// Ставит ручку. Повороты одной ручки подряд отменяются вместе.
    pub fn turn(&mut self, track: usize, param: ParamId, position: f32) {
        if self.turned != Some((track, param)) {
            self.remember();
            self.turned = Some((track, param));
        }
        self.kit_mut(track).params[param.index()] = position;
    }

    /// Ручку отпустили: следующий поворот отменяется отдельно.
    pub fn finish_turn(&mut self) {
        self.turned = None;
    }

    pub fn set_machine(&mut self, track: usize, machine: MachineKind) {
        self.remember();
        self.kit_mut(track).set_machine(machine);
        // Своя модель звука возвращается такой, какой была в банке.
        if let Some(sound) = self.source(track) {
            let own = initial_kit(sound, self.ambient);
            if own.machine == machine {
                let knobs = machine.knobs().len();
                self.kit_mut(track).params[..knobs].copy_from_slice(&own.params[..knobs]);
            }
        }
    }

    /// Начальное положение ручки: как в банке, а у другой машины — обычное.
    pub fn start_position(&self, track: usize, param: ParamId) -> f32 {
        if let (GUEST, Some(guest)) = (track, &self.guest) {
            return guest.start.params[param.index()];
        }
        let sound = self
            .source(track)
            .unwrap_or_else(|| Track::ALL[track].first_sound_index());
        let mut start = initial_kit(sound, self.ambient);
        let machine = self.kit(track).machine;
        if start.machine != machine {
            start.set_machine(machine);
        }
        start.params[param.index()]
    }

    /// Записывает сыгранную ноту в ближайший шаг. `passed` — сколько шага уже прошло, от 0 до 1.
    pub fn record(&mut self, track: usize, key: u8, step: usize, passed: f64) {
        let step = if passed < 0.5 {
            step
        } else {
            let next = (step + 1) % PHRASE_STEPS;
            if self.sent != Some(next) {
                self.skip.push((track, next, key));
            }
            next
        };
        let step = &mut self.tracks[track].steps[step];
        step.keys |= 1 << key;
        step.length = step.length.max(1);
        step.loud = true;
    }
}

/// Сколько шагов на самом деле тянется нота: до своего конца или до следующей на той же клавише.
/// Отпускание прошлой ноты не должно оборвать следующую.
fn held_steps(steps: &[Step; PHRASE_STEPS], step: usize, key: u8) -> usize {
    let length = usize::from(steps[step].length);
    (1..length)
        .find(|after| steps[(step + after) % PHRASE_STEPS].keys >> key & 1 == 1)
        .unwrap_or(length)
}

pub fn velocity(loud: bool) -> f32 {
    if loud { 1.0 } else { QUIET }
}

/// Клавиша со сдвигами звука и местности. Ударным высота не важна.
fn shifted(sound: usize, key: u8, shift: i8) -> u8 {
    let preset = &BANK[sound];
    if preset.track.is_drum() {
        return key;
    }
    key.saturating_add_signed(preset.shift + shift).min(127)
}

/// Что дать послушать сразу после нажатия.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub track: usize,
    pub keys: Chord,
    pub loud: bool,
}

impl Heard {
    /// Обычный звук дорожки.
    pub fn track(track: usize) -> Self {
        Self {
            track,
            keys: chord(Track::ALL[track].home_keys()),
            loud: true,
        }
    }
}

/// Звучание.
impl Song {
    /// Сколько шагов звучит клавиша, нажатая в этом шаге.
    pub fn held_steps(&self, track: usize, step: usize, key: u8) -> usize {
        held_steps(&self.tracks[track].steps, step, key)
    }

    /// Какая клавиша движка прозвучит вместо записанной: у звука и у местности свои сдвиги.
    pub fn pitch(&self, track: usize, key: u8) -> u8 {
        if track == GUEST {
            return key.saturating_add_signed(self.shift).min(127);
        }
        let sound = self.source(track);
        self.pitch_with(sound.unwrap_or(Track::ALL[track].first_sound_index()), key)
    }

    /// То же для звука банка, который сейчас может и не стоять на дорожке.
    pub fn pitch_with(&self, sound: usize, key: u8) -> u8 {
        shifted(sound, key, self.shift)
    }

    /// Даёт послушать ноты на дорожке.
    pub fn preview(&self, heard: &Heard, sounds: &mut Sounds) {
        let Heard { track, keys, loud } = *heard;
        let Some(sound) = self.source(track) else {
            return;
        };
        // Звук мог только что смениться, а смена машины после ноты её оборвала бы.
        sounds.set_kit(track as u8, self.kit(track));
        for key in keys_of(keys) {
            let pitch = self.pitch(track, key);
            sounds.note_on(track as u8, sound, pitch, velocity(loud), When::Now);
            sounds.note_off(track as u8, pitch, When::After(PREVIEW_GATE));
        }
    }

    /// Ноты шага. Вызывается один раз, когда шаг пора отправлять.
    fn take_step(&mut self, at: StepAt) -> Vec<Note> {
        self.sent = Some(at.step);
        let mut notes = Vec::new();
        for (track, SongTrack { source, steps, .. }) in self.tracks.iter().enumerate() {
            let step = steps[at.step];
            let Some(sound) = *source else {
                continue;
            };
            let up = self.is_guitar(track) && strum::goes_up(at.step);
            for (key, late) in strum(step.keys, up) {
                let late = if self.is_guitar(track) { late } else { 0.0 };
                if self.skip.contains(&(track, at.step, key)) {
                    continue;
                }
                let mut length = held_steps(steps, at.step, key);
                if self.tracks[track].phrase.is_some() {
                    length = length.min(PHRASE_STEPS - at.step);
                }
                notes.push(Note {
                    track,
                    sound,
                    pitch: shifted(sound, key, at.shift),
                    velocity: velocity(step.loud),
                    late,
                    seconds: (length as f64 - GAP) * step_seconds(at.bpm),
                });
            }
        }
        self.skip.retain(|(_, skipped, _)| *skipped != at.step);
        notes
    }

    /// Удары шага для показа. Нота, которую только что сыграли сами, тоже считается.
    fn beats(&self, at: StepAt) -> impl Iterator<Item = Beat> {
        let step_length = step_seconds(at.bpm);
        (0..TRACKS)
            .filter(move |track| self.is_open(*track))
            .filter_map(move |track| {
                let step = self.step(track, at.step);
                let held = |key| self.held_steps(track, at.step, key);
                let longest = keys_of(step.keys).map(held).max()?;
                Some(Beat {
                    track,
                    start: at.seconds,
                    step: step_length,
                    length: longest as f64 * step_length,
                    loud: step.loud,
                })
            })
    }
}

/// Здесь настройки и ноты песни уходят в очередь звуков, а `Beats` узнаёт, что слышно в этом кадре.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlaySong;

pub struct SongPlugin;

impl Plugin for SongPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Song>()
            .init_resource::<Sounds>()
            .init_resource::<Beats>()
            .add_systems(
                Update,
                play_song
                    .in_set(PlaySong)
                    .after(SendSteps)
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

fn play_song(
    mut arrangement: Option<ResMut<ramon::Arrangement>>,
    phrases: Option<Res<Phrases>>,
    sequencer: Res<Sequencer>,
    clock: Res<Time<Audio>>,
    mut due: MessageReader<StepDue>,
    mut song: ResMut<Song>,
    mut sounds: ResMut<Sounds>,
    mut beats: ResMut<Beats>,
) {
    song.shift = sequencer.shift();
    sounds.set_tempo(sequencer.bpm() as f32);
    if let Some(score) = arrangement.as_deref_mut() {
        score.prepare(&song, &mut sounds);
    } else {
        for track in 0..TRACKS {
            sounds.set_kit(track as u8, song.kit(track));
        }
    }
    for StepDue(step) in due.read() {
        // После задержки кадра транспорт может пропустить крайние шаги такта.
        if song.sent.is_some_and(|last| step.step < last)
            && let Some(phrases) = &phrases
        {
            song.advance_playlist(phrases);
        }
        if let Some(score) = arrangement.as_deref_mut() {
            if step.step == 0 {
                score.start_bar(&song, &mut sounds);
            }
            score.play(*step, &mut sounds, &mut beats);
        }
        song.beats(*step).for_each(|beat| beats.send(beat));
        for note in song.take_step(*step) {
            let track = note.track as u8;
            let start = When::At(step.seconds + note.late);
            sounds.note_on(track, note.sound, note.pitch, note.velocity, start);
            let end = When::At(step.seconds + note.seconds);
            sounds.note_off(track, note.pitch, end);
        }
    }
    beats.advance(clock.now().0);
}

#[cfg(test)]
mod tests;
