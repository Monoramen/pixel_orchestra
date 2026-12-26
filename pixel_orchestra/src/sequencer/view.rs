//! Показ сетки поверх мира: одна картинка, которая перерисовывается, пока сетка открыта.
//! Только читает состояние, ничего не решает.

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use super::{
    Finds, Sequencer,
    input::Focus,
    layout::{Button, PANEL, POCKET_LINE, POCKET_SOURCE, TOGGLE, Target, View, cap, tempo_mark},
    transport::{LOOP_STEPS, TEMPOS},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet},
    camera::{Corner, UiCamera},
    items::Backpack,
    phrases::{PHRASES_PER_TRACK, Phrases, RUNGS},
    song::{Song, TRACKS, rung_key},
    state::GameState,
    synth::{SOURCES, bank::Track, track_icon},
    ui::{
        Canvas, CellLook, Look, Medallion, NoteLook, UI_Z, bar, card, cell, draw_icon, empty_card,
        icon, icon_sheet, note_name, panel as draw_panel, picture, place, ramp, rect, round_button,
        shade, step_notes,
    },
};

/// Сколько секунд светится сработавшая нота.
const FLASH_SECONDS: f64 = 0.12;
/// Непрозрачность значка на кнопке, которой сейчас нечего делать.
const FADED: f32 = 0.35;

/// Колпачок волшебника: музыка идёт по сетке, как герой по тропе.
const CAP: [&str; 7] = [
    "......k....",
    ".....krk...",
    "....krrk...",
    "...krrrk...",
    "..kyyyyyk..",
    ".krrrrrrrk.",
    "..kkkkkkk..",
];

/// Стрелка кармана вправо, влево она отражена.
const ARROW: [&str; 7] = ["#...", "##..", "###.", "####", "###.", "##..", "#..."];

/// Всё, что видно только при открытой сетке.
#[derive(Component)]
struct GridPanel;

/// Сама картинка сетки.
#[derive(Component)]
struct Grid;

/// То, из чего рисуется каждый кадр и что не меняется.
#[derive(Resource)]
struct Stage {
    /// Пустая панель.
    glass: Canvas,
    icons: PixelSheet,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut glass = Canvas::new(PANEL);
        draw_panel(&mut glass, PANEL);
        Self { glass, icons }
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Sequencer), show_panel)
            .add_systems(OnExit(GameState::Sequencer), hide_panel)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Sequencer)));
    }
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let stage = Stage::new(icon_sheet(&art, &images));
    commands.entity(*camera).with_children(|screen| {
        screen.spawn(Corner::TopRight).with_children(|corner| {
            corner.spawn(round_button(&mut images, TOGGLE, 'v', Look::Rest, UI_Z));
            corner.spawn((icon(&art, Icon::Note), place(TOGGLE, UI_Z + 0.2)));
        });
        screen
            .spawn((
                GridPanel,
                Transform::from_xyz(0.0, 0.0, UI_Z),
                Visibility::Hidden,
            ))
            .with_children(|panel| {
                // Мир под панелью темнеет, а кнопки в углу остаются яркими.
                panel.spawn(shade(-0.5));
                let grid = picture(&mut images, stage.glass.clone(), 0.0);
                panel.spawn(Corner::Panel).with_child((Grid, grid));
            });
    });
    commands.insert_resource(stage);
}

fn show_panel(mut panel: Single<&mut Visibility, With<GridPanel>>) {
    **panel = Visibility::Inherited;
}

fn hide_panel(mut panel: Single<&mut Visibility, With<GridPanel>>) {
    **panel = Visibility::Hidden;
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    stage: Res<Stage>,
    sequencer: Res<Sequencer>,
    clock: Res<Time<Audio>>,
    song: Res<Song>,
    backpack: Res<Backpack>,
    phrases: Res<Phrases>,
    focus: Res<Focus>,
    grid: Single<&Sprite, With<Grid>>,
    mut images: ResMut<Assets<Image>>,
) {
    let current = sequencer.current();
    let scene = Scene {
        song: &song,
        finds: Finds {
            backpack: &backpack,
            phrases: &phrases,
        },
        sequencer: &sequencer,
        focus: &focus,
        step: current.map(|step| step.step),
        flash: current.is_some_and(|step| clock.now().0 - step.seconds < FLASH_SECONDS),
    };
    if let Some(mut image) = images.get_mut(&grid.image) {
        image.data = Some(draw(&stage, &scene).rgba);
    }
}

struct Scene<'a> {
    song: &'a Song,
    finds: Finds<'a>,
    sequencer: &'a Sequencer,
    focus: &'a Focus,
    /// Шаг, который слышен сейчас.
    step: Option<usize>,
    /// Прошло совсем мало времени с начала шага: ноты вспыхивают.
    flash: bool,
}

impl Scene<'_> {
    /// Звучит ли шаг дорожки прямо сейчас.
    fn is_ringing(&self, track: usize, step: usize) -> bool {
        self.flash && self.step == Some(step) && self.song.has(track, step)
    }
}

fn draw(stage: &Stage, scene: &Scene) -> Canvas {
    let mut canvas = stage.glass.clone();
    for button in Button::all(scene.sequencer.view) {
        draw_button(&mut canvas, stage, scene, button);
    }
    for index in 0..TEMPOS.len() {
        let lit = index <= scene.sequencer.tempo();
        canvas.fill(tempo_mark(index), if lit { 'Y' } else { 'K' });
    }
    match scene.sequencer.view {
        View::Tracks => draw_tracks(&mut canvas, stage, scene),
        View::Notes => draw_notes(&mut canvas, scene),
    }
    draw_pocket(&mut canvas, stage, scene);
    if let Some(step) = scene.step {
        canvas.sprite(cap(step).min, &CAP);
    }
    if scene.focus.visible && !matches!(scene.focus.target, Target::Button(_)) {
        let area = scene.focus.target.rect();
        // Белая рамка с тёмной подкладкой видна и на светлой колонке.
        canvas.frame(area, 'k');
        canvas.frame(area.inflate(1), 'w');
    }
    canvas
}

fn draw_tracks(canvas: &mut Canvas, stage: &Stage, scene: &Scene) {
    for track in 0..TRACKS {
        draw_label(canvas, stage, scene, track);
        for step in 0..LOOP_STEPS {
            let look = if scene.song.is_open(track) {
                CellLook::open(step, scene.step)
            } else {
                CellLook::Closed
            };
            cell(canvas, Target::Cell { track, step }.rect(), look);
        }
    }
    // Ноты после всех клеток: длинные тянутся через соседние, а звучащие выглядывают за край.
    for track in (0..TRACKS).filter(|track| scene.song.is_open(*track)) {
        for step in 0..LOOP_STEPS {
            let ringing = scene.is_ringing(track, step);
            step_notes(canvas, scene.song, track, step, ringing, |step| {
                Target::Cell { track, step }.rect()
            });
        }
    }
}

/// Восемь высот одной дорожки.
fn draw_notes(canvas: &mut Canvas, scene: &Scene) {
    let (song, track) = (scene.song, scene.sequencer.track);
    for rung in 0..RUNGS.len() {
        let pitch = song.pitch(track, rung_key(track, rung));
        note_name(canvas, Target::Rung(rung).rect(), pitch);
        for step in 0..LOOP_STEPS {
            let area = Target::Note { rung, step }.rect();
            cell(canvas, area, CellLook::open(step, scene.step));
        }
    }
    for rung in 0..RUNGS.len() {
        for step in 0..LOOP_STEPS {
            let Some((key, length)) = song.visible_note(track, rung, step) else {
                continue;
            };
            let last = step + length - 1;
            let [first, last] = [step, last].map(|step| Target::Note { rung, step }.rect());
            let look = NoteLook {
                loud: song.step(track, step).loud,
                ringing: scene.is_ringing(track, step),
            };
            let ramp = ramp(Track::ALL[track], key, song.pitch(track, key));
            bar(canvas, first.union(last), ramp, look);
        }
    }
}

/// Карточки одного источника выбранной дорожки.
fn draw_pocket(canvas: &mut Canvas, stage: &Stage, scene: &Scene) {
    let (song, finds) = (scene.song, scene.finds);
    let index = scene.sequencer.pocket(song);
    let source = &SOURCES[index];
    let (sound, track) = (source.sound(), source.track());

    canvas.fill(POCKET_LINE, 'K');
    let found = finds.backpack.has_any(index) || song.source(track.index()) == Some(sound);
    canvas.plate(POCKET_SOURCE, 'k');
    // Золотая рамка — этот инструмент сейчас на дорожке.
    if song.source(track.index()) == Some(sound) {
        canvas.frame(POCKET_SOURCE, 'y');
    }
    let tile = POCKET_SOURCE.inflate(-1);
    canvas.fill(tile, if found { 'd' } else { 'K' });
    let corner = tile.min + IVec2::Y * 2;
    draw_icon(canvas, &stage.icons, source.icon, found, corner, 1.0);

    for forward in [false, true] {
        let active = scene.sequencer.neighbor_page(song, forward).is_some();
        let center = Target::Page { forward }.rect().center();
        for (y, row) in ARROW.iter().enumerate() {
            let width = row.matches('#').count() as i32;
            let x = if forward {
                center.x - 2
            } else {
                center.x + 2 - width
            };
            let line = rect(x, center.y - 3 + y as i32, width, 1);
            canvas.fill(line, if active { 'l' } else { 'd' });
        }
    }

    for place in 0..PHRASES_PER_TRACK {
        let area = Target::Card(place).rect();
        if !finds.backpack.has(index, place) {
            empty_card(canvas, area);
            continue;
        }
        let phrase = &finds.phrases.of(track)[place];
        let pitch = |key| song.pitch_with(sound, key);
        let chosen = song.has_card(sound, phrase);
        card(canvas, area.min, track, phrase, pitch, chosen);
    }
}

/// Источник дорожки. На каждой её ноте плитка вспыхивает.
fn draw_label(canvas: &mut Canvas, stage: &Stage, scene: &Scene, track: usize) {
    let area = Target::Track(track).rect();
    let open = scene.song.is_open(track);
    let ringing = scene.step.is_some_and(|step| scene.is_ringing(track, step));
    let color = match (open, ringing) {
        (false, _) => 'K',
        (true, true) => 'Y',
        (true, false) => 'd',
    };
    let tile = rect(area.min.x + 1, area.min.y, 16, 16);
    canvas.plate(area, 'k');
    // Чьи карточки лежат в кармане.
    if open && track == scene.sequencer.track {
        canvas.frame(area, 'y');
    }
    canvas.fill(tile, color);
    let icon = track_icon(Track::ALL[track], scene.song.source(track));
    draw_icon(canvas, &stage.icons, icon, open, tile.min, 1.0);
}

fn button_icon(sequencer: &Sequencer, button: Button) -> Icon {
    match button {
        Button::PlayStop if sequencer.is_playing() => Icon::Stop,
        Button::PlayStop => Icon::Play,
        Button::Slower => Icon::Turtle,
        Button::Faster => Icon::Hare,
        Button::Done => Icon::Yes,
        Button::Edit => Icon::Edit,
        Button::UndoOrYes if sequencer.confirming_clear => Icon::Yes,
        Button::UndoOrYes => Icon::Undo,
        Button::ClearOrNo if sequencer.confirming_clear => Icon::No,
        Button::ClearOrNo => Icon::Broom,
    }
}

fn draw_button(canvas: &mut Canvas, stage: &Stage, scene: &Scene, button: Button) {
    let target = Target::Button(button);
    let look = if scene.focus.visible && scene.focus.target == target {
        Look::Selected { turn: 0.0 }
    } else {
        Look::Rest
    };
    let light = if button == Button::PlayStop { 'G' } else { 'v' };
    let center = Medallion::small(target.rect().center(), light).draw(canvas, look);
    let asking = scene.sequencer.confirming_clear;
    let idle = match button {
        // Кнопка отмены бледнеет, когда отменять нечего.
        Button::UndoOrYes => !asking && !scene.song.can_undo(),
        // Пока спрашиваем об очистке, яркая галочка только одна.
        Button::Done => asking,
        Button::Edit => asking || !scene.song.is_open(scene.sequencer.track),
        _ => false,
    };
    let icon = button_icon(scene.sequencer, button);
    let alpha = if idle { FADED } else { 1.0 };
    draw_icon(canvas, &stage.icons, icon, true, center - 8, alpha);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        phrases::{Phrases, Step, chord},
        ui::{CARD_SIZE, card, contains},
    };

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    fn focus(target: Target, visible: bool) -> Focus {
        Focus { target, visible }
    }

    /// Песня из первых звуков дорожек и фраз с этими номерами.
    fn song(cards: &[usize]) -> Song {
        let phrases = Phrases::built_in();
        let mut song = Song::default();
        for (track, card) in Track::ALL.into_iter().zip(cards) {
            song.take_card(track.first_sound_index(), &phrases.of(track)[*card]);
        }
        song
    }

    fn picture_of(song: &Song, step: Option<usize>, focus: &Focus) -> Canvas {
        picture_in(&Sequencer::default(), song, step, focus)
    }

    fn picture_in(
        sequencer: &Sequencer,
        song: &Song,
        step: Option<usize>,
        focus: &Focus,
    ) -> Canvas {
        let mut backpack = Backpack::default();
        for (source, count) in [(0, 2), (6, 6), (7, 1), (8, 3), (10, 4)] {
            (0..count).for_each(|phrase| _ = backpack.add(source, phrase));
        }
        let scene = Scene {
            song,
            finds: Finds {
                backpack: &backpack,
                phrases: &Phrases::built_in(),
            },
            sequencer,
            focus,
            step,
            flash: step.is_some(),
        };
        draw(&stage(), &scene)
    }

    /// Открыты восемь высот дорожки.
    fn notes_of(track: Track) -> Sequencer {
        Sequencer {
            view: View::Notes,
            track: track.index(),
            ..default()
        }
    }

    fn changed(one: &Canvas, other: &Canvas) -> Vec<IVec2> {
        let dots = one.rgba.chunks(4).zip(other.rgba.chunks(4)).enumerate();
        dots.filter(|(_, (one, other))| one != other)
            .map(|(index, _)| {
                let index = index as i32;
                PANEL.min + IVec2::new(index % PANEL.width(), index / PANEL.width())
            })
            .collect()
    }

    #[test]
    fn note_changes_only_the_cells_it_sounds_in() {
        let hidden = focus(Target::Track(0), false);
        let mut song = Song::all_open();
        let empty = picture_of(&song, None, &hidden);
        let track = Track::Lead.index();
        let note = Step {
            keys: chord(&[60, 61, 76]),
            length: 3,
            loud: true,
        };
        song.set_step(track, 14, note);
        let dots = changed(&empty, &picture_of(&song, None, &hidden));
        let cells = [14, 15].map(|step| Target::Cell { track, step }.rect());
        let area = cells[0].union(cells[1]);
        assert!(!dots.is_empty() && dots.iter().all(|dot| contains(area, *dot)));
        for cell in cells {
            assert!(dots.iter().any(|dot| contains(cell, *dot)));
        }
    }

    #[test]
    fn notes_of_a_closed_track_are_hidden() {
        let hidden = focus(Target::Track(0), false);
        let mut song = Song::default();
        let empty = picture_of(&song, None, &hidden);
        let note = Step {
            keys: chord(&[60]),
            length: 1,
            loud: true,
        };
        song.set_step(0, 0, note);
        assert!(changed(&empty, &picture_of(&song, None, &hidden)).is_empty());
    }

    #[test]
    fn focus_is_visible_on_every_target() {
        let song = song(&[0, 1, 2, 3]);
        let plain = picture_of(&song, Some(4), &focus(Target::Track(0), false));
        for target in Target::all(View::Tracks) {
            let focused = picture_of(&song, Some(4), &focus(target, true));
            assert!(changed(&plain, &focused).len() > 30, "{target:?}");
        }
        let notes = notes_of(Track::Bass);
        let plain = picture_in(&notes, &song, Some(4), &focus(Target::Card(0), false));
        for target in Target::all(View::Notes) {
            let focused = picture_in(&notes, &song, Some(4), &focus(target, true));
            assert!(changed(&plain, &focused).len() > 30, "{target:?}");
        }
    }

    #[test]
    fn long_note_fills_its_row_to_the_end_of_the_bar() {
        let hidden = focus(Target::Card(0), false);
        let notes = notes_of(Track::Lead);
        let mut song = Song::all_open();
        let empty = picture_in(&notes, &song, None, &hidden);
        let track = Track::Lead.index();
        song.add_note(track, 3, 13);
        song.set_length(track, 13, 9);
        let dots = changed(&empty, &picture_in(&notes, &song, None, &hidden));
        let cells = [13, 14, 15].map(|step| Target::Note { rung: 3, step }.rect());
        let area = cells[0].union(cells[2]);
        // Кнопка отмены стала яркой, всё остальное — внутри ноты.
        let undo = Target::Button(Button::UndoOrYes).rect();
        let inside = |dot: &IVec2| contains(area, *dot) || contains(undo, *dot);
        assert!(dots.iter().all(inside));
        for cell in cells {
            assert!(dots.contains(&cell.center()));
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_grid_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_grid_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/grid");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let save = |name: &str, canvas: Canvas| {
            let size = canvas.area().size();
            let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        };

        let hidden = focus(Target::Track(0), false);
        save("empty", picture_of(&Song::default(), None, &hidden));
        save(
            "found",
            picture_of(&song(&[3, 1, 1, 0, 1]), Some(6), &hidden),
        );
        save(
            "full",
            picture_of(&song(&[5, 5, 2, 5, 2, 4]), Some(8), &hidden),
        );
        let cell = Target::Cell { track: 1, step: 6 };
        let full = song(&[0, 1, 3, 3, 3, 2]);
        save("focus_cell", picture_of(&full, Some(6), &focus(cell, true)));
        let play = Target::Button(Button::PlayStop);
        save("focus_button", picture_of(&full, None, &focus(play, true)));

        for (name, track) in [("notes_bass", Track::Bass), ("notes_lead", Track::Lead)] {
            let picture = picture_in(&notes_of(track), &full, Some(4), &hidden);
            save(name, picture);
        }
        // Аккорды, тихая и длинная ноты, нота мимо восьми высот.
        let mut chords = song(&[0, 0, 0, 0, 0, 1]);
        let pad = Track::Pad.index();
        chords.toggle_loud(pad, 0);
        let foreign = Step {
            keys: chord(&[66]),
            length: 1,
            loud: true,
        };
        chords.set_step(pad, 15, foreign);
        let note = Target::Note { rung: 4, step: 9 };
        let picture = picture_in(&notes_of(Track::Pad), &chords, None, &focus(note, true));
        save("notes_pad", picture);

        let phrases = Phrases::built_in();
        let mut canvas = Canvas::new(rect(0, 0, 240, 164));
        canvas.fill(canvas.area(), 'z');
        for (row, track) in Track::ALL.into_iter().enumerate() {
            for (column, phrase) in phrases.of(track).iter().enumerate() {
                let place = IVec2::new(column as i32, row as i32) * (CARD_SIZE + 4) + 4;
                card(&mut canvas, place, track, phrase, |key| key, column == 1);
            }
        }
        save("cards", canvas);
    }
}
