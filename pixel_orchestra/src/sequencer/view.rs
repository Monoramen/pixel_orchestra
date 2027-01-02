//! Показ сетки поверх мира: одна картинка, которая перерисовывается, пока сетка открыта.
//! Только читает состояние, ничего не решает.

use bevy::prelude::*;
use bevy_seedling::prelude::Audio;

use super::{
    Finds, Sequencer,
    input::Focus,
    layout::{Button, HELP, PANEL, POCKET_SOURCE, TEMPO, TITLE, Target, View, estate_cell, number},
    transport::{LOOP_STEPS, STEPS_PER_BEAT},
};
use crate::{
    art::{GameArt, pixels::PixelSheet},
    camera::{Corner, Screen, UiCamera},
    groovebox::SOUNDS,
    items::Backpack,
    phrases::{PHRASES_PER_TRACK, Phrases, RUNGS},
    song::{Song, TRACKS, ramon::Arrangement, rung_key},
    state::GameState,
    synth::{Delay, SOURCES, bank::Track},
    ui::{
        Canvas, CellLook, NoteLook, UI_Z, bar, card, case, cell, draw_icon, empty_card, faint_hit,
        faint_note, font, icon_sheet, note_end, note_name, picture, play_button, ramp, rect,
        repaint, shade, step_notes, text_button,
    },
};

/// Сколько секунд светится сработавшая нота.
const FLASH_SECONDS: f64 = 0.12;

const TRACKS_HELP: &str = "Щелчок - удар, правая кнопка - тише. Бас и синты откроют ноты";
const NOTES_HELP: &str = "Щелчок - нота, потяни - длиннее, правая кнопка - тише";
const CLEAR_HELP: &str = "Стереть все свои ноты: да или нет";
/// На закрытой дорожке ноты не ставятся: надо сказать почему.
const CLOSED_HELP: &str = "Эта дорожка молчит: её инструмент ещё не найден";

/// Рассказ о том, что под мышью или в рамке.
fn help(target: Option<Target>, view: View) -> &'static str {
    match target {
        Some(Target::Button(Button::Slower | Button::Faster)) => "Темп сменится с начала круга",
        Some(Target::Button(Button::Edit)) => "Открыть звук выбранной дорожки в грувбоксе",
        Some(Target::Button(Button::UndoOrYes)) => "Вернуть, как было",
        Some(Target::Button(Button::ClearOrNo)) => "Стереть свои ноты со всех дорожек",
        Some(Target::Estate(_)) => "Слышна ли на дорожке партия трека",
        Some(Target::Instrument) => "Поставить этот инструмент на дорожку, ноты останутся",
        Some(Target::Card(_)) => "Положить найденную карточку на дорожку",
        Some(Target::Page { .. }) => "Карточки другого инструмента",
        _ if view == View::Notes => NOTES_HELP,
        _ => TRACKS_HELP,
    }
}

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
        Self {
            glass: empty_case(1),
            icons,
        }
    }

    /// Пустая панель меняется только вместе с размером окна.
    fn fit(&mut self, unit: i32) {
        if self.glass.unit() != unit {
            self.glass = empty_case(unit);
        }
    }
}

fn empty_case(unit: i32) -> Canvas {
    let mut glass = Canvas::dense(PANEL, unit);
    case(&mut glass, PANEL);
    glass
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_view)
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
    (screen, mut stage): (Res<Screen>, ResMut<Stage>),
    sequencer: Res<Sequencer>,
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    song: Res<Song>,
    backpack: Res<Backpack>,
    phrases: Res<Phrases>,
    focus: Res<Focus>,
    score: Option<Res<Arrangement>>,
    grid: Single<&Sprite, With<Grid>>,
    mut images: ResMut<Assets<Image>>,
) {
    stage.fit(screen.density());
    let current = sequencer.current();
    let scene = Scene {
        song: &song,
        score: score.as_deref().filter(|score| !score.is_silent()),
        finds: Finds {
            backpack: &backpack,
            phrases: &phrases,
        },
        sequencer: &sequencer,
        focus: &focus,
        step: current.map(|step| step.step),
        flash: current.is_some_and(|step| delay.heard(&clock) - step.seconds < FLASH_SECONDS),
    };
    if let Some(mut image) = images.get_mut(&grid.image) {
        repaint(&mut image, draw(&stage, &scene).into_sheet());
    }
}

struct Scene<'a> {
    song: &'a Song,
    /// Партия усадьбы, которая звучит вместе с песней.
    score: Option<&'a Arrangement>,
    finds: Finds<'a>,
    sequencer: &'a Sequencer,
    focus: &'a Focus,
    /// Шаг, который слышен сейчас.
    step: Option<usize>,
    /// Прошло совсем мало времени с начала шага: ноты вспыхивают.
    flash: bool,
}

impl Scene<'_> {
    fn help(&self) -> &'static str {
        if self.sequencer.confirming_clear {
            return CLEAR_HELP;
        }
        let framed = self.focus.visible.then_some(self.focus.target);
        let target = framed.or(self.focus.hover);
        if let Some(Target::Track(track) | Target::Cell { track, .. }) = target
            && !self.song.is_open(track)
        {
            return CLOSED_HELP;
        }
        help(target, self.sequencer.view)
    }

    /// Звучит ли шаг дорожки прямо сейчас.
    fn is_ringing(&self, track: usize, step: usize) -> bool {
        self.flash && self.step == Some(step) && self.song.has(track, step)
    }
}

fn draw(stage: &Stage, scene: &Scene) -> Canvas {
    let mut canvas = stage.glass.clone();
    let view = scene.sequencer.view;
    for button in Button::all(view) {
        draw_button(&mut canvas, scene, button);
    }
    let tempo = format!("{} BPM", scene.sequencer.chosen_bpm());
    let middle = |area: IRect| area.center().y - font::HEIGHT / 2;
    canvas.text_centered(TEMPO.center().x, middle(TEMPO), &tempo, 'w');
    for step in 0..LOOP_STEPS {
        draw_number(&mut canvas, scene, step);
    }
    match view {
        View::Tracks => draw_tracks(&mut canvas, scene),
        View::Notes => draw_notes(&mut canvas, scene),
    }
    draw_pocket(&mut canvas, stage, scene);
    canvas.text(HELP, scene.help(), 'Ψ');
    if scene.focus.visible {
        let area = scene.focus.target.rect();
        // Белая рамка с тёмной подкладкой видна и на светлой колонке.
        canvas.frame(area, 'k');
        canvas.frame(area.inflate(1), 'w');
    }
    canvas
}

/// Номер шага. У слышимого он на жёлтой плашке, начала долей ярче остальных.
fn draw_number(canvas: &mut Canvas, scene: &Scene, step: usize) {
    let area = number(step);
    let color = if scene.step == Some(step) {
        canvas.fill(area, 'λ');
        'ξ'
    } else if step.is_multiple_of(STEPS_PER_BEAT) {
        '▇'
    } else {
        '▆'
    };
    let text = (step + 1).to_string();
    canvas.text_centered(area.center().x, area.min.y + 1, &text, color);
}

fn draw_tracks(canvas: &mut Canvas, scene: &Scene) {
    for track in 0..TRACKS {
        draw_label(canvas, scene, track);
        for step in 0..LOOP_STEPS {
            let look = if scene.song.is_open(track) {
                CellLook::open(step, scene.step)
            } else {
                CellLook::Closed
            };
            cell(canvas, Target::Cell { track, step }.rect(), look);
        }
    }
    if let Some(score) = scene.score {
        draw_estate(canvas, scene, score);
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

/// Партия усадьбы: на дорожках песни под своими нотами, мелодия и остальные голоса — отдельной строкой.
fn draw_estate(canvas: &mut Canvas, scene: &Scene, score: &Arrangement) {
    let area = |track: Option<usize>, step| match track {
        Some(track) => Target::Cell { track, step }.rect(),
        None => estate_cell(step),
    };
    let row = estate_cell(0);
    let y = row.center().y - font::HEIGHT / 2;
    canvas.text(IVec2::new(TITLE.x, y), "СОЛО", 'l');
    for step in 0..LOOP_STEPS {
        cell(canvas, area(None, step), CellLook::open(step, scene.step));
    }
    for step in 0..LOOP_STEPS {
        for note in score.part(step, scene.step) {
            let first = area(note.track, step);
            if note.track.is_some_and(|track| Track::ALL[track].is_drum()) {
                faint_hit(canvas, first);
            } else {
                let right = note_end(step, note.length, |step| area(note.track, step));
                faint_note(canvas, first, right, note.key);
            }
        }
    }
}

/// Восемь высот одной дорожки.
fn draw_notes(canvas: &mut Canvas, scene: &Scene) {
    let (song, track) = (scene.song, scene.sequencer.track);
    canvas.text(TITLE, SOUNDS[track].name, 'w');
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

/// Название дорожки и выключатель партии усадьбы. На каждой своей ноте название вспыхивает.
fn draw_label(canvas: &mut Canvas, scene: &Scene, track: usize) {
    let area = Target::Track(track).rect();
    let switch = Target::Estate(track).rect();
    let y = area.center().y - font::HEIGHT / 2;
    let is_open = scene.song.is_open(track);
    // Чьи карточки лежат в кармане.
    if is_open && track == scene.sequencer.track {
        canvas.fill(area.union(switch), 'ε');
    }
    let is_ringing = scene.step.is_some_and(|step| scene.is_ringing(track, step));
    let color = match (is_open, is_ringing) {
        (false, _) => 'm',
        (true, true) => 'y',
        (true, false) => 'w',
    };
    canvas.text(IVec2::new(TITLE.x, y), SOUNDS[track].name, color);
    if scene.score.is_some() {
        let is_on = scene.song.has_estate_part(track);
        let color = match (scene.focus.hover == Some(Target::Estate(track)), is_on) {
            (true, _) => 'w',
            (false, true) => 'l',
            (false, false) => 'm',
        };
        let text = if is_on { "Вкл" } else { "Нет" };
        canvas.text_centered(switch.center().x, y, text, color);
    }
}

fn button_text(sequencer: &Sequencer, button: Button) -> &'static str {
    let asking = sequencer.confirming_clear;
    match button {
        Button::PlayStop => "",
        Button::Slower => "-",
        Button::Faster => "+",
        Button::Done => "К дорожкам",
        Button::Edit => "Грувбокс",
        Button::UndoOrYes if asking => "Да",
        Button::UndoOrYes => "Отмена",
        Button::ClearOrNo if asking => "Нет",
        Button::ClearOrNo => "Стереть",
        Button::Close => "X",
    }
}

fn draw_button(canvas: &mut Canvas, scene: &Scene, button: Button) {
    let target = Target::Button(button);
    let asking = scene.sequencer.confirming_clear;
    let color = match button {
        // Пока спрашиваем об очистке, яркие только ответы.
        Button::UndoOrYes if asking => 'o',
        Button::ClearOrNo => 'w',
        _ if asking => 'm',
        Button::UndoOrYes if !scene.song.can_undo() => 'm',
        Button::Edit if !scene.song.is_open(scene.sequencer.track) => 'm',
        _ => 'w',
    };
    let is_lit = scene.focus.hover == Some(target);
    if button == Button::PlayStop {
        let playing = scene.sequencer.is_playing();
        play_button(canvas, target.rect(), playing, is_lit);
        return;
    }
    let text = button_text(scene.sequencer, button);
    text_button(canvas, target.rect(), text, color, is_lit);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::snapshot::{self, UNIT};
    use crate::{
        art::{icons, pixels::with_silhouettes},
        phrases::{Phrases, Step, chord},
        ui::{CARD_SIZE, card, contains},
    };

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    fn focus(target: Target, visible: bool) -> Focus {
        Focus {
            target,
            visible,
            hover: None,
        }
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

    fn picture_of(unit: i32, song: &Song, step: Option<usize>, focus: &Focus) -> Canvas {
        picture_in(unit, &Sequencer::default(), song, step, focus)
    }

    fn picture_in(
        unit: i32,
        sequencer: &Sequencer,
        song: &Song,
        step: Option<usize>,
        focus: &Focus,
    ) -> Canvas {
        picture_with(unit, None, sequencer, song, step, focus)
    }

    fn picture_with(
        unit: i32,
        score: Option<&Arrangement>,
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
            score,
            finds: Finds {
                backpack: &backpack,
                phrases: &Phrases::built_in(),
            },
            sequencer,
            focus,
            step,
            flash: step.is_some(),
        };
        let mut stage = stage();
        stage.fit(unit);
        draw(&stage, &scene)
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
        let empty = picture_of(1, &song, None, &hidden);
        let track = Track::Lead.index();
        let note = Step {
            keys: chord(&[60, 61, 76]),
            length: 3,
            loud: true,
        };
        song.set_step(track, 14, note);
        let dots = changed(&empty, &picture_of(1, &song, None, &hidden));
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
        let empty = picture_of(1, &song, None, &hidden);
        let note = Step {
            keys: chord(&[60]),
            length: 1,
            loud: true,
        };
        song.set_step(0, 0, note);
        assert!(changed(&empty, &picture_of(1, &song, None, &hidden)).is_empty());
    }

    #[test]
    fn focus_is_visible_on_every_target() {
        let song = song(&[0, 1, 2, 3]);
        let plain = picture_of(1, &song, Some(4), &focus(Target::Track(0), false));
        for target in Target::all(View::Tracks) {
            let focused = picture_of(1, &song, Some(4), &focus(target, true));
            assert!(changed(&plain, &focused).len() > 30, "{target:?}");
        }
        let notes = notes_of(Track::Bass);
        let plain = picture_in(1, &notes, &song, Some(4), &focus(Target::Card(0), false));
        for target in Target::all(View::Notes) {
            let focused = picture_in(1, &notes, &song, Some(4), &focus(target, true));
            assert!(changed(&plain, &focused).len() > 30, "{target:?}");
        }
    }

    #[test]
    fn long_note_fills_its_row_to_the_end_of_the_bar() {
        let hidden = focus(Target::Card(0), false);
        let notes = notes_of(Track::Lead);
        let mut song = Song::all_open();
        let empty = picture_in(1, &notes, &song, None, &hidden);
        let track = Track::Lead.index();
        song.add_note(track, 3, 13);
        song.set_length(track, 13, 9);
        let dots = changed(&empty, &picture_in(1, &notes, &song, None, &hidden));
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

    #[test]
    fn every_text_is_known_and_fits() {
        let views = [View::Tracks, View::Notes];
        let helps = views.into_iter().flat_map(|view| {
            let targets = Target::all(view).map(Some).chain([None]);
            targets.map(move |target| help(target, view))
        });
        for text in helps.chain([CLEAR_HELP, CLOSED_HELP]) {
            assert!(text.chars().all(font::is_known), "{text}");
            assert!(HELP.x + font::width(text) < PANEL.max.x - 4, "{text}");
        }
        for confirming_clear in [false, true] {
            let sequencer = Sequencer {
                confirming_clear,
                ..default()
            };
            for button in Button::all(View::Notes) {
                let text = button_text(&sequencer, button);
                let room = Target::Button(button).rect().width();
                assert!(
                    font::width(text) + 4 <= room,
                    "{text}: {}",
                    font::width(text)
                );
            }
        }
        for (track, sound) in SOUNDS.iter().enumerate().take(TRACKS) {
            let end = TITLE.x + font::width(sound.name);
            assert!(end <= Target::Estate(track).rect().min.x);
        }
        assert!(TITLE.x + font::width("СОЛО") < estate_cell(0).min.x);
        assert!(font::width("Вкл") <= Target::Estate(0).rect().width());
        assert!(font::width("200 BPM") <= TEMPO.width());
    }

    #[test]
    fn the_estate_is_seen_and_its_switch_too() {
        let hidden = focus(Target::Track(0), false);
        let (sequencer, score) = (Sequencer::default(), Arrangement::default());
        let mut song = Song::all_open();
        let draw = |score, song: &Song| picture_with(1, score, &sequencer, song, None, &hidden);
        let on = draw(Some(&score), &song);
        assert!(!changed(&draw(None, &song), &on).is_empty());
        song.toggle_estate_part(4);
        let switch = Target::Estate(4).rect();
        let dots = changed(&on, &draw(Some(&score), &song));
        assert!(dots.iter().any(|dot| contains(switch, *dot)));
    }

    /// Кадры для просмотра глазами: `cargo test save_grid_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_grid_pictures() {
        let save = |name: &str, canvas: Canvas| {
            snapshot::save(&format!("grid/{name}"), canvas.area(), 'z', &[canvas]);
        };

        let hidden = focus(Target::Track(0), false);
        save("empty", picture_of(UNIT, &Song::default(), None, &hidden));
        save(
            "found",
            picture_of(UNIT, &song(&[3, 1, 1, 0, 1]), Some(6), &hidden),
        );
        let (score, full) = (Arrangement::default(), song(&[5, 5, 2, 5, 2, 4]));
        let with_estate = |sequencer: &Sequencer, song: &Song, step| {
            picture_with(UNIT, Some(&score), sequencer, song, step, &hidden)
        };
        save("full", with_estate(&default(), &full, Some(8)));
        save("estate", with_estate(&default(), &Song::all_open(), None));
        let asking = Sequencer {
            confirming_clear: true,
            ..default()
        };
        save("asking", with_estate(&asking, &full, None));
        let cell = Target::Cell { track: 1, step: 6 };
        let full = song(&[0, 1, 3, 3, 3, 2]);
        save(
            "focus_cell",
            picture_of(UNIT, &full, Some(6), &focus(cell, true)),
        );
        let play = Target::Button(Button::PlayStop);
        save(
            "focus_button",
            picture_of(UNIT, &full, None, &focus(play, true)),
        );

        for (name, track) in [("notes_bass", Track::Bass), ("notes_lead", Track::Lead)] {
            let picture = picture_in(UNIT, &notes_of(track), &full, Some(4), &hidden);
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
        let picture = picture_in(
            UNIT,
            &notes_of(Track::Pad),
            &chords,
            None,
            &focus(note, true),
        );
        save("notes_pad", picture);

        let phrases = Phrases::built_in();
        let mut canvas = Canvas::dense(rect(0, 0, 240, 164), UNIT);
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
