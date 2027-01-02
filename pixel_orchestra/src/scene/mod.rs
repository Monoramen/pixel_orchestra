//! Прогулка «Вечерние окна»: от дальней калитки до дворца игрок собирает один такт из шести партий
//! и слышит его целиком. Сценарий — в `docs/scenario/SCENE_1.md`.
//!
//! Ноты и ручки лежат в `Song`, часы — в `Sequencer`: сетка, прибор и дорожки правят ту же песню.
//! На время прогулки музыка усадьбы молчит, а прежняя песня игрока отложена и потом возвращается.

mod panel;
mod road;
mod save;
mod story;
mod things;
mod view;

use std::path::PathBuf;

use bevy::{
    ecs::system::SystemParam, input::InputSystems, math::IRect, prelude::*, window::PrimaryWindow,
};
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    camera::{Corner, Lift, cursor_in_corner},
    controls::{Action, Controls},
    groovebox::{Deck, PlayLive},
    items::ActionButton,
    light::{Daytime, Hour},
    player::{MovePlayer, Player},
    sequencer::{SendSteps, Sequencer, StepDue, step_seconds},
    song::{PlaySong, Song, ramon::Arrangement},
    state::GameState,
    synth::{Delay, Sounds, When, bank::Track},
    transition::Transition,
    ui::{MenuKeys, contains},
    world::{WorldMap, is_loaded_around, on_screen, plan_at},
};
use panel::{Reply, Target};
use road::Spot;
use save::{Card, Keeper, Progress};
use story::{Concert, Event, Place};
pub use story::{Start, Walk};

/// Темп прогулки.
const BPM: u32 = 90;
/// Запас, чтобы первая проба не опоздала к звуковому потоку.
const SOON: f64 = 0.03;
/// Как долго звучит цветок, когда его слушают.
const FLOWER_SECONDS: f64 = 0.45;
/// На сколько точек поднимается камера у дворца и где это начинается.
const LIFT: f32 = 100.0;
const LIFT_FAR: f32 = 230.0;
/// Как часто можно писать на диск.
const SAVE_SECONDS: f32 = 1.0;

/// Что было до прогулки. Вернётся, когда игрок выберет обычную.
#[derive(Resource)]
struct Before {
    song: Song,
    tempo: usize,
    hour: Hour,
    ground: Vec2,
}

/// Черновик, пока вместо него играет открытка.
#[derive(Resource, Default)]
struct Draft(Option<(Song, usize)>);

pub struct ScenePlugin {
    /// Без папки прогулка помнится, пока игра открыта.
    pub folder: Option<PathBuf>,
}

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        let keeper = Keeper::load(self.folder.clone());
        app.insert_resource(Walk::new(false, keeper.progress.is_some()))
            .insert_resource(keeper)
            .init_resource::<Draft>()
            .init_resource::<Transition>()
            .add_plugins((view::ViewPlugin, things::ThingsPlugin))
            .add_systems(
                PreUpdate,
                // Раньше дорожек: их язычок лежит под панелью.
                use_mouse
                    .after(InputSystems)
                    .before(PlayLive)
                    .run_if(in_state(GameState::Explore).and_then(is_on)),
            )
            .add_systems(
                Update,
                (
                    begin.run_if(in_state(GameState::Places)),
                    steer
                        .before(MovePlayer)
                        .before(SendSteps)
                        .run_if(in_state(GameState::Explore).and_then(is_on)),
                    conduct
                        .after(PlaySong)
                        .run_if(not(in_state(GameState::Loading)).and_then(is_on)),
                    lift_camera.run_if(not(in_state(GameState::Loading))),
                ),
            )
            .add_systems(crate::ENTER_WORLD, start_music.run_if(is_on))
            .add_systems(OnExit(GameState::Explore), leave.run_if(is_on))
            .add_systems(OnEnter(GameState::Paused), forget.run_if(is_on))
            .add_systems(Last, keep.run_if(is_on));
    }
}

fn is_on(walk: Res<Walk>) -> bool {
    walk.is_on
}

/// Готовит прогулку под окошком выбора: переносит героя, меняет песню и ждёт землю.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn begin(
    mut walk: ResMut<Walk>,
    before: Option<ResMut<Before>>,
    keeper: Res<Keeper>,
    map: Res<WorldMap>,
    mut score: Option<ResMut<Arrangement>>,
    mut song: ResMut<Song>,
    mut sequencer: ResMut<Sequencer>,
    mut sounds: ResMut<Sounds>,
    mut day: ResMut<Daytime>,
    mut player: Single<&mut Player>,
    mut transition: ResMut<Transition>,
    mut commands: Commands,
) {
    if let Some(start) = walk.request.take() {
        let was_on = walk.is_on;
        if was_on || start != Start::Free {
            sounds.hush();
        }
        if start == Start::Free {
            if let Some(mut before) = before.filter(|_| was_on) {
                let bpm = score.as_mut().and_then(|score| score.set_silent(false));
                *song = std::mem::take(&mut before.song);
                sequencer.rewind(bpm);
                sequencer.set_tempo(before.tempo);
                day.choose(before.hour);
                player.place(before.ground);
                commands.remove_resource::<Before>();
            }
            *walk = Walk::new(false, walk.has_save);
        } else {
            let blank = song.blank();
            let old = std::mem::replace(&mut *song, blank);
            if !was_on {
                commands.insert_resource(Before {
                    song: old,
                    tempo: sequencer.tempo(),
                    hour: day.hour(),
                    ground: player.ground(),
                });
            }
            if let Some(score) = &mut score {
                score.set_silent(true);
            }
            sequencer.rewind(Some(BPM));
            day.choose(Hour::Evening);
            song.give(story::wood());
            let progress = keeper.progress.as_ref();
            *walk = open_walk(progress.filter(|_| start == Start::Continue), &mut song);
            walk.has_card = keeper.card.is_some();
            if let Some(progress) = progress.filter(|_| start == Start::Continue) {
                sequencer.set_tempo(progress.tempo);
            }
            player.place(on_screen(story::resume_at(&walk.done)));
        }
        walk.is_loading = true;
        return;
    }
    if walk.is_loading && is_loaded_around(&map, player.pixel_position()) {
        walk.is_loading = false;
        transition.start(GameState::Explore);
    }
}

/// Новая прогулка или та, что записана.
fn open_walk(progress: Option<&Progress>, song: &mut Song) -> Walk {
    let mut walk = Walk::new(true, progress.is_some());
    if let Some(progress) = progress
        && song.lay_sheet(&progress.song)
    {
        walk.done = progress.done;
        walk.answer = progress.answer;
        walk.leaves = progress.leaves;
        walk.variant = progress.variant;
    }
    walk
}

fn start_music(
    walk: Res<Walk>,
    clock: Res<Time<Audio>>,
    mut song: ResMut<Song>,
    mut sequencer: ResMut<Sequencer>,
) {
    if !song.is_empty() {
        song.set_gains(walk.gains());
        sequencer.play(clock.now().0);
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Stage<'w> {
    clock: Res<'w, Time<Audio>>,
    walk: ResMut<'w, Walk>,
    song: ResMut<'w, Song>,
    sequencer: ResMut<'w, Sequencer>,
    sounds: ResMut<'w, Sounds>,
    draft: ResMut<'w, Draft>,
    keeper: Res<'w, Keeper>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Stage<'_> {
    fn press(&mut self, target: Target) {
        self.walk.focus = target;
        let reply = panel::press(target, &mut self.walk, &mut self.song);
        self.answer(reply);
    }

    fn open(&mut self, place: Place) {
        let reply = panel::open(place, &mut self.walk, &mut self.song);
        self.answer(reply);
    }

    fn answer(&mut self, reply: Reply) {
        let now = self.clock.now().0;
        if let Some(heard) = &reply.heard {
            self.song.preview(heard, &mut self.sounds);
        }
        self.play_flowers(&reply.tune, now);
        if reply.concert {
            self.start_concert(false, now);
        } else if reply.replay {
            self.start_replay(now);
        } else if reply.play {
            self.play(now);
        }
        self.song.set_gains(self.walk.gains());
        if let Some(place) = reply.go {
            if let Some(open) = self.walk.panel {
                self.sequencer.edit(open.track().index());
            }
            self.next.set(place);
        }
    }

    fn play(&mut self, now: f64) {
        self.song.set_gains(self.walk.gains());
        self.sequencer.play(now);
    }

    /// Цветы играют тем же звуком, что и дорожка: слышно и бутон.
    fn play_flowers(&mut self, tune: &[(u8, f64)], now: f64) {
        let pad = Track::Pad.index();
        let Some(sound) = self.song.source(pad).filter(|_| !tune.is_empty()) else {
            return;
        };
        self.sounds.set_kit(pad as u8, self.song.kit(pad));
        for (key, late) in tune {
            let (pitch, start) = (self.song.pitch(pad, *key), now + SOON + late);
            let track = pad as u8;
            self.sounds
                .note_on(track, sound, pitch, 0.7, When::At(start));
            let end = When::At(start + FLOWER_SECONDS);
            self.sounds.note_off(track, pitch, end);
        }
    }

    /// Концерт начинается с первого такта, что бы ни играло до него.
    fn start_concert(&mut self, is_replay: bool, now: f64) {
        let Some(concert) = Concert::new(&self.song, is_replay) else {
            return;
        };
        self.sequencer.finish();
        self.sounds.hush();
        self.walk.forget_sound();
        self.walk.panel = Some(Place::Palace);
        self.walk.concert = Some(concert);
        self.play(now);
    }

    fn start_replay(&mut self, now: f64) {
        let Some(card) = &self.keeper.card else {
            return;
        };
        let mut song = self.song.blank();
        if !song.lay_sheet(&card.song) {
            return;
        }
        let old = std::mem::replace(&mut *self.song, song);
        self.draft.0 = Some((old, self.sequencer.tempo()));
        self.sequencer.finish();
        self.sequencer.set_tempo(card.tempo);
        self.start_concert(true, now);
        // В открытке пусто: играть нечего.
        if self.walk.concert.is_none() {
            self.return_draft();
        }
    }

    fn return_draft(&mut self) {
        if let Some((song, tempo)) = self.draft.0.take() {
            *self.song = song;
            self.sequencer.set_tempo(tempo);
        }
    }

    /// Прерывает концерт: он не засчитан, открытка прежняя.
    fn stop_concert(&mut self) {
        if self.walk.concert.take().is_some() {
            self.sequencer.finish();
            self.sounds.hush();
            self.walk.forget_sound();
            self.return_draft();
            self.song.set_gains(self.walk.gains());
        }
    }
}

/// Панель и предметы под рукой. Раньше героя: пока открыто задание, он стоит.
fn steer(
    time: Res<Time>,
    keys: MenuKeys,
    button: ActionButton,
    controls: Controls,
    deck: Option<Res<Deck>>,
    mut player: Single<&mut Player>,
    mut stage: Stage,
) {
    let has_deck = deck.is_some_and(|deck| deck.is_open());
    let walk = &mut *stage.walk;
    walk.was_open = walk.panel.is_some() || walk.concert.is_some();
    walk.idle += time.delta_secs();
    walk.startled = (walk.startled - time.delta_secs()).max(0.0);
    if let Some((_, left)) = &mut walk.praise {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            walk.praise = None;
        }
    }
    if walk.concert.is_some() {
        if keys.back_pressed() || has_deck {
            stage.stop_concert();
        }
        return;
    }
    // Снизу помещается что-то одно: дорожки или задание.
    if has_deck {
        walk.near = None;
        if walk.panel.is_some() {
            stage.press(Target::Close);
        }
        return;
    }
    if let Some(place) = walk.panel {
        walk.near = None;
        if keys.back_pressed() {
            stage.press(Target::Close);
        } else if keys.confirm_pressed() || controls.just_pressed(Action::Act) {
            let focus = walk.focus;
            stage.press(focus);
        } else if keys.just_pressed([KeyCode::Backspace], GamepadButton::RightThumb) {
            stage.song.undo();
            stage.walk.touch();
        } else if let Some(way) = keys.direction() {
            let next = panel::neighbor(walk.focus, way, place, walk, &stage.song);
            focus_on(&mut stage, next);
        }
        return;
    }
    let hero = plan_at(player.ground());
    let near = Spot::near(hero).filter(|_| !player.is_on_bridge());
    if walk.near != near {
        walk.near = near;
        walk.touch();
    }
    if let Some(Spot::Leaf(leaf)) = near
        && !player.is_airborne()
        && !std::mem::replace(&mut walk.leaves[leaf], true)
    {
        let step = LEAF_STEPS[leaf];
        if !stage.song.has(Track::Hat.index(), step) {
            toggle(&mut stage, Place::Ring, step);
        }
        return;
    }
    if !button.just_pressed() {
        return;
    }
    if near.is_some() {
        player.reach();
    }
    match near {
        Some(Spot::Plate(post)) => toggle(&mut stage, Place::Gate, panel::CLAMPS[post]),
        Some(Spot::Leaf(leaf)) => toggle(&mut stage, Place::Ring, LEAF_STEPS[leaf]),
        Some(Spot::Panel(place)) => stage.open(place),
        None => {}
    }
}

/// Шаги листьев в том порядке, в каком лежат фонари у `road`: слева раньше, справа позже.
const LEAF_STEPS: [usize; 4] = [2, 10, 6, 14];

fn toggle(stage: &mut Stage, place: Place, step: usize) {
    stage.walk.touch();
    let heard = panel::toggle_hit(place, step, &mut stage.song);
    stage.answer(Reply {
        heard,
        play: true,
        ..default()
    });
}

fn focus_on(stage: &mut Stage, target: Target) {
    if stage.walk.focus == target {
        return;
    }
    stage.walk.focus = target;
    stage.walk.touch();
    if let Some(heard) = panel::listen(target) {
        stage.song.preview(&heard, &mut stage.sounds);
    }
}

fn use_mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut last: Local<Option<IVec2>>,
    mut stage: Stage,
) {
    const AREA: IRect = panel::PANEL;
    let point = window.and_then(|window| cursor_in_corner(&window, *state.get(), Corner::Bottom));
    let is_moved = *last != point;
    *last = point;
    let Some(point) = point.filter(|point| contains(AREA, *point)) else {
        return;
    };
    let Some(place) = stage.walk.panel else {
        return;
    };
    let is_pressed = mouse.just_pressed(MouseButton::Left);
    if is_pressed {
        mouse.reset(MouseButton::Left);
    }
    if stage.walk.concert.is_some() {
        return;
    }
    let target = panel::target_at(point, place, &stage.walk, &stage.song);
    if let Some(target) = target {
        // Мышь выбирает молча: иначе она пела бы на ходу.
        if is_moved && stage.walk.focus != target {
            stage.walk.focus = target;
            stage.walk.touch();
        }
        if is_pressed {
            stage.press(target);
        }
    }
}

/// Добавляет к песне дятла и ответ, ведёт концерт и замечает, что игрок уже услышал.
fn conduct(mut due: MessageReader<StepDue>, delay: Res<Delay>, mut stage: Stage) {
    for StepDue(at) in due.read() {
        let extra = stage.walk.send(*at, &stage.song);
        let when = When::At(at.seconds);
        if extra.peck {
            stage.sounds.peck(1.0, when);
        }
        if extra.answer {
            let sound = Place::Arch.sound();
            let seconds = step_seconds(at.bpm);
            stage.sounds.play_note(sound, 60, 0.8, when, seconds);
        }
        if extra.stop {
            stage.sequencer.finish();
        }
    }
    let is_replay = stage.walk.concert.as_ref().map(|concert| concert.is_replay);
    let now = delay.heard(&stage.clock);
    for event in stage.walk.hear(now) {
        match event {
            Event::Answered => {
                story::move_answer(stage.walk.answer, &mut stage.song);
                if stage.walk.panel == Some(Place::Arch) {
                    stage.walk.focus = panel::first(Place::Arch, &stage.walk);
                }
            }
            Event::Finished => finish_concert(&mut stage, is_replay == Some(true)),
        }
    }
    let gains = stage.walk.gains();
    stage.song.set_gains(gains);
}

fn finish_concert(stage: &mut Stage, is_replay: bool) {
    if is_replay {
        stage.return_draft();
    } else {
        stage.walk.finish(Place::Palace);
        stage.walk.has_card = true;
        // Записывает `keep`: здесь хранилище открыто только для чтения.
        stage.walk.is_card_new = true;
    }
    stage.walk.focus = Target::Replay;
}

/// Открыли сетку, прибор, карту или паузу: недослушанный концерт не в счёт.
fn leave(mut stage: Stage) {
    stage.stop_concert();
}

fn forget(mut walk: ResMut<Walk>) {
    walk.forget_sound();
}

fn lift_camera(time: Res<Time>, walk: Res<Walk>, player: Single<&Player>, mut lift: ResMut<Lift>) {
    let is_near = || plan_at(player.ground()).distance(road::SLAB) < LIFT_FAR;
    let goal = if walk.is_on && is_near() { LIFT } else { 0.0 };
    let step = LIFT * time.delta_secs();
    let next = lift.0 + (goal - lift.0).clamp(-step, step);
    if next != lift.0 {
        lift.0 = next;
    }
}

/// Записывает прогулку, когда она изменилась, но не чаще раза в секунду.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn keep(
    time: Res<Time<Real>>,
    mut passed: Local<f32>,
    mut walk: ResMut<Walk>,
    song: Res<Song>,
    sequencer: Res<Sequencer>,
    draft: Res<Draft>,
    mut keeper: ResMut<Keeper>,
    mut exit: MessageReader<AppExit>,
) {
    *passed += time.delta_secs();
    let is_last = exit.read().next().is_some();
    // Пока играет открытка, в песне лежит она, а не черновик.
    if draft.0.is_some() {
        return;
    }
    let tempo = sequencer.tempo();
    if walk.is_card_new {
        walk.is_card_new = false;
        walk.is_unsaved = !keeper.keep_card(Card::new(&song, tempo));
    }
    if (*passed < SAVE_SECONDS && !is_last) || (song.is_empty() && walk.next() == Some(Place::Gate))
    {
        return;
    }
    *passed = 0.0;
    if let Some(is_written) = keeper.keep(Progress::new(&walk, &song, tempo)) {
        walk.is_unsaved = !is_written;
        walk.has_save = true;
    }
}

#[cfg(test)]
mod tests;
