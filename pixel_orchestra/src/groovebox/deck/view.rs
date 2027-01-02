//! Показ дорожек: одна картинка у нижнего края. Пока панель открыта, рисуется каждый кадр.

use bevy::prelude::*;

use super::{
    super::{Groovebox, sounds::SOUNDS},
    Deck,
    layout::{HELP, LANES, PANEL, Target, cell, lane, right},
};
use crate::{
    camera::{Corner, Screen, UiCamera},
    phrases::keys_of,
    sequencer::{LOOP_STEPS, Sequencer},
    song::{
        Song, TRACKS,
        ramon::{Arrangement, PartNote},
    },
    state::GameState,
    synth::{Delay, Fast, Output, bank::Track},
    ui::{
        self, Canvas, CellLook, UI_Z, case, faint_hit, faint_note, font, picture, pitch_ramp,
        play_button, rect, repaint, text_button,
    },
};

const DECK_Z: f32 = UI_Z + 0.5;
/// С такой задержкой, в секундах, играть вживую уже мешает.
const LATE: f64 = 0.06;
/// Обычная подсказка. Над кнопкой её сменяет рассказ о самой кнопке.
const HELP_TEXT: &str = "1-6 дорожка   Z-/ ноты   R запись   Backspace отмена   стрелки идти";

/// На закрытой дорожке клавиши молчат: надо сказать почему.
const MUTE_TEXT: &str = "Эта дорожка молчит: её инструмент ещё не найден";

fn help(hover: Option<Target>, fast: Fast) -> &'static str {
    match hover {
        Some(Target::Fast) if fast == Fast::Refused => "Это устройство быстро не умеет или занято",
        Some(Target::Fast) => "Меньше задержка, но другие программы замолчат",
        Some(Target::Record) => "Сыгранное ляжет на выбранную дорожку поверх остального",
        Some(Target::Clear) => "Убрать свои ноты с выбранной дорожки",
        Some(Target::Octave(_)) => "Играть ниже или выше на октаву",
        Some(Target::Output) => "Задержка звука. Нажми, чтобы сменить устройство",
        Some(Target::Estate(_)) => "Слышна ли на дорожке партия трека",
        _ => HELP_TEXT,
    }
}

#[derive(Component)]
struct DeckPicture;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let empty = picture(&mut images, Canvas::new(PANEL), DECK_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::Bottom)
            .with_child((DeckPicture, empty, Visibility::Hidden));
    });
}

struct Scene<'a> {
    unit: i32,
    groovebox: &'a Groovebox,
    song: &'a Song,
    score: Option<&'a Arrangement>,
    /// Шаг, который слышен.
    step: Option<usize>,
    playing: bool,
    hover: Option<Target>,
    output: &'a str,
    fast: Fast,
    delay: f64,
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
    deck: Res<Deck>,
    groovebox: Res<Groovebox>,
    song: Res<Song>,
    score: Option<Res<Arrangement>>,
    sequencer: Res<Sequencer>,
    (output, delay): (Res<Output>, Res<Delay>),
    shown: Option<Single<(&Sprite, &mut Visibility), With<DeckPicture>>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(shown) = shown else {
        return;
    };
    let (sprite, mut visibility) = shown.into_inner();
    if *state.get() != GameState::Explore || !deck.is_open {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let Some(mut image) = images.get_mut(&sprite.image) else {
        return;
    };
    let canvas = draw(&Scene {
        unit: screen.density(),
        groovebox: &groovebox,
        song: &song,
        score: score.as_deref(),
        step: sequencer.current().map(|step| step.step),
        playing: sequencer.is_playing(),
        hover: deck.hover,
        output: output.name(),
        fast: output.fast(),
        delay: delay.seconds(),
    });
    repaint(&mut image, canvas.into_sheet());
}

fn draw(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(PANEL, scene.unit);
    case(&mut canvas, PANEL);
    draw_buttons(&mut canvas, scene);
    for index in 0..LANES {
        draw_lane(&mut canvas, scene, index);
    }
    for step in 0..LOOP_STEPS {
        if let Some(score) = scene.score {
            for note in score.part(step, scene.step) {
                draw_part(&mut canvas, step, note);
            }
        }
    }
    for track in 0..TRACKS {
        for step in 0..LOOP_STEPS {
            draw_own(&mut canvas, scene, track, step);
        }
    }
    let is_mute = scene.hover.is_none() && !scene.song.is_open(scene.groovebox.pad);
    let text = if is_mute {
        MUTE_TEXT
    } else {
        help(scene.hover, scene.fast)
    };
    canvas.text(HELP, text, 'Ψ');
    canvas
}

fn draw_buttons(canvas: &mut Canvas, scene: &Scene) {
    let is_lit = |target| scene.hover == Some(target);
    let mut put = |target: Target, text: &str, color| {
        text_button(canvas, target.rect(), text, color, is_lit(target));
    };
    let is_recording = scene.groovebox.recording;
    put(
        Target::Record,
        "Запись",
        if is_recording { 'Λ' } else { '▇' },
    );
    let undo = if scene.song.can_undo() { 'w' } else { 'm' };
    put(Target::Undo, "Отмена", undo);
    put(Target::Clear, "Стереть", 'w');
    put(Target::Octave(false), "-", 'w');
    put(Target::Octave(true), "+", 'w');
    put(Target::Close, "X", 'w');
    put(Target::Output, "", 'w');
    let fast = match scene.fast {
        Fast::Off => 'w',
        Fast::On => 'e',
        Fast::Refused => 'o',
    };
    put(Target::Fast, "Быстро", fast);

    let is_lit = is_lit(Target::PlayStop);
    play_button(canvas, Target::PlayStop.rect(), scene.playing, is_lit);
    draw_output(canvas, scene);
}

/// Куда идёт звук и насколько он опаздывает.
fn draw_output(canvas: &mut Canvas, scene: &Scene) {
    let area = Target::Output.rect();
    let y = area.center().y - font::HEIGHT / 2;
    let delay = format!("{:.0} мс", scene.delay * 1000.0);
    let left = area.max.x - 4 - font::width(&delay);
    let color = if scene.delay > LATE { 'o' } else { 'e' };
    canvas.text(IVec2::new(left, y), &delay, color);
    let room = left - area.min.x - 8;
    let mut name = scene.output.to_string();
    while font::width(&name) > room {
        name.pop();
    }
    canvas.text(IVec2::new(area.min.x + 4, y), name.trim_end(), 'w');
}

fn draw_lane(canvas: &mut Canvas, scene: &Scene, index: usize) {
    let area = lane(index);
    let y = area.center().y - font::HEIGHT / 2;
    let is_open = index < TRACKS && scene.song.is_open(index);
    if index < TRACKS && index == scene.groovebox.pad {
        let color = if scene.groovebox.recording { 'r' } else { 'ε' };
        canvas.fill(rect(area.min.x, area.min.y, 38, area.height()), color);
    }
    let (name, color) = match SOUNDS.get(index).filter(|_| index < TRACKS) {
        Some(sound) if is_open => (sound.name, 'w'),
        Some(sound) => (sound.name, 'm'),
        None => ("СОЛО", 'l'),
    };
    canvas.text(IVec2::new(area.min.x + 2, y), name, color);
    for step in 0..LOOP_STEPS {
        let area = cell(index, step);
        let face = IRect::from_corners(area.min, area.max - IVec2::X);
        ui::cell(canvas, face, CellLook::open(step, scene.step));
    }
    if index < TRACKS && scene.score.is_some() {
        let target = Target::Estate(index);
        let is_on = scene.song.has_estate_part(index);
        let color = match (scene.hover == Some(target), is_on) {
            (true, _) => 'w',
            (false, true) => 'l',
            (false, false) => 'm',
        };
        let text = if is_on { "Вкл" } else { "Нет" };
        canvas.text_centered(target.rect().center().x, y, text, color);
    }
}

/// Высота своей ноты, как у бледной: две октавы на шесть точек, дальше — по кругу.
fn height(key: u8) -> i32 {
    i32::from(key % 24) * 6 / 24
}

fn draw_part(canvas: &mut Canvas, step: usize, note: PartNote) {
    let index = note.track.unwrap_or(TRACKS);
    let area = cell(index, step);
    if note.track.is_some_and(|track| Track::ALL[track].is_drum()) {
        faint_hit(canvas, area);
    } else {
        faint_note(canvas, area, right(index, step, note.length), note.key);
    }
}

/// Своя нота: цветная и толще.
fn draw_own(canvas: &mut Canvas, scene: &Scene, track: usize, step: usize) {
    let note = scene.song.step(track, step);
    let kind = Track::ALL[track];
    let area = cell(track, step);
    if kind.is_drum() {
        if note.keys != 0 {
            canvas.fill(rect(area.min.x + 1, area.min.y + 1, 6, 6), 'k');
            canvas.fill(rect(area.min.x + 2, area.min.y + 2, 4, 4), 'y');
        }
        return;
    }
    for key in keys_of(note.keys) {
        let length = scene.song.held_steps(track, step, key) as f64;
        let width = right(track, step, length) - 2 - area.min.x;
        let [_, body, top, _] = pitch_ramp(scene.song.pitch(track, key));
        let bar = rect(area.min.x, area.max.y - 3 - height(key), width, 2);
        canvas.fill(IRect::from_corners(bar.min, bar.max + 1), 'k');
        canvas.fill(bar, body);
        canvas.fill(rect(bar.min.x, bar.min.y, width, 1), top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrases::Phrases;
    use crate::ui::snapshot;

    fn scene_song() -> Song {
        let phrases = Phrases::built_in();
        let mut song = Song::all_open();
        for track in [Track::Snare, Track::Bass, Track::Lead] {
            for (step, note) in phrases.of(track)[0].steps.iter().enumerate() {
                song.set_step(track.index(), step, *note);
            }
        }
        song
    }

    #[test]
    fn every_letter_is_known_and_help_fits() {
        let all = Target::all().map(|target| help(Some(target), Fast::On));
        let all = all.chain([help(Some(Target::Fast), Fast::Refused)]);
        for text in all.chain([MUTE_TEXT]) {
            assert!(text.chars().all(font::is_known), "{text}");
            assert!(HELP.x + font::width(text) < PANEL.max.x - 4, "{text}");
        }
        assert!(font::width("СОЛО") <= 38);
        for (target, text) in [
            (Target::Record, "Запись"),
            (Target::Undo, "Отмена"),
            (Target::Fast, "Быстро"),
            (Target::Clear, "Стереть"),
            (Target::Estate(0), "Вкл"),
        ] {
            assert!(
                font::width(text) + 2 <= target.rect().width(),
                "{text}: {}",
                font::width(text)
            );
        }
    }

    #[test]
    fn own_notes_and_the_estate_are_both_seen() {
        let (groovebox, song) = (Groovebox::default(), scene_song());
        let score = Arrangement::default();
        let mut scene = Scene {
            unit: 1,
            groovebox: &groovebox,
            song: &song,
            score: None,
            step: None,
            playing: true,
            hover: None,
            output: "",
            fast: Fast::Off,
            delay: 0.0,
        };
        let own = draw(&scene).rgba;
        scene.score = Some(&score);
        let both = draw(&scene).rgba;
        assert_ne!(own, both);
        let empty = Song::all_open();
        scene.song = &empty;
        assert_ne!(draw(&scene).rgba, both);
    }

    /// Кадры для просмотра глазами: `cargo test save_deck_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_deck_pictures() {
        let song = scene_song();
        let score = Arrangement::default();
        let mut groovebox = Groovebox::default();
        groovebox.select_silently(4);
        for (name, recording, output, delay) in [
            ("listen", false, "Системное", 0.212),
            ("record", true, "SPEAKERS (REALTEK(R) AUDIO)", 0.005),
        ] {
            groovebox.recording = recording;
            let picture = draw(&Scene {
                unit: snapshot::UNIT,
                groovebox: &groovebox,
                song: &song,
                score: Some(&score),
                step: Some(6),
                playing: recording,
                hover: recording.then_some(Target::Output),
                output,
                fast: if recording { Fast::On } else { Fast::Off },
                delay,
            });
            snapshot::save(&format!("deck/{name}"), PANEL, 'v', &[picture]);
        }
    }
}
