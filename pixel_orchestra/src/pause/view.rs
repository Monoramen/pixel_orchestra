//! Показ паузы: одна картинка поверх замершего мира, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Pause,
    layout::{Button, NOTE, NOTE_PITCH, PANEL, TITLE},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet},
    camera::UiCamera,
    sequencer::Sequencer,
    state::GameState,
    ui::{
        Canvas, ICON_ROOM, Tone, UI_Z, big_text_centered, board, draw_icon, icon_sheet, picture,
        plank, play_sign, point_at_plank, rect, shade,
    },
};

/// Выше кнопок в углу, ниже поляны.
const PAUSE_Z: f32 = UI_Z + 10.0;

#[derive(Component)]
struct PauseScreen;

#[derive(Component)]
struct PausePicture;

/// То, из чего рисуется каждый кадр и что не меняется.
#[derive(Resource)]
struct Stage {
    /// Пустая панель.
    board: Canvas,
    icons: PixelSheet,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut canvas = Canvas::new(PANEL);
        board(&mut canvas, PANEL);
        Self {
            board: canvas,
            icons,
        }
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Paused), show)
            .add_systems(OnExit(GameState::Paused), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Paused)));
    }
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let stage = Stage::new(icon_sheet(&art, &images));
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                PauseScreen,
                Transform::from_xyz(0.0, 0.0, PAUSE_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                screen.spawn((PausePicture, picture(&mut images, stage.board.clone(), 0.0)));
            });
    });
    commands.insert_resource(stage);
}

fn show(mut screen: Single<&mut Visibility, With<PauseScreen>>) {
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<PauseScreen>>) {
    **screen = Visibility::Hidden;
}

/// Время игры стоит, поэтому палочка движется по настоящему.
fn redraw(
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    sequencer: Res<Sequencer>,
    mut pause: ResMut<Pause>,
    shown: Single<&Sprite, With<PausePicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    pause.clock += time.delta_secs();
    let beat = pause.clock * sequencer.bpm() as f32 / 60.0;
    if let Some(mut image) = images.get_mut(&shown.image) {
        image.data = Some(draw(&stage, &pause, beat).rgba);
    }
}

fn draw(stage: &Stage, pause: &Pause, beat: f32) -> Canvas {
    let mut canvas = stage.board.clone();
    let title = if pause.is_asking {
        "ВЫЙТИ ИЗ ИГРЫ"
    } else {
        "ПАУЗА"
    };
    big_text_centered(&mut canvas, TITLE.x, TITLE.y, title, '|');
    if pause.is_asking {
        // Карточки помнит альбом, а песню игра пока не сохраняет.
        let note = ["НАЙДЕННЫЕ КАРТОЧКИ ОСТАНУТСЯ,", "ПРАВКИ ПЕСНИ ПРОПАДУТ"];
        for (line, text) in note.into_iter().enumerate() {
            canvas.text_centered(NOTE.x, NOTE.y + NOTE_PITCH * line as i32, text, 'w');
        }
    }
    for button in Button::shown(pause.is_asking) {
        draw_button(&mut canvas, stage, pause, *button);
    }
    point_at_plank(&mut canvas, pause.choice.focus().rect(), beat);
    canvas
}

fn draw_button(canvas: &mut Canvas, stage: &Stage, pause: &Pause, button: Button) {
    let look = pause.choice.look(button, pause.clock);
    let tone = match button {
        Button::Leave => Tone::Warning,
        _ => Tone::Usual,
    };
    let place = plank(canvas, button.rect(), button.name(), look, tone, ICON_ROOM);
    let corner = place.min + IVec2::new(4, 1);
    let icon = match button {
        Button::Resume => return play_sign(canvas, corner + 8),
        Button::Controls => return draw_key(canvas, corner),
        Button::Settings => Icon::Gear,
        Button::Home => Icon::Home,
        Button::Exit | Button::Leave => Icon::Exit,
        Button::Stay => Icon::Yes,
    };
    draw_icon(canvas, &stage.icons, icon, true, corner, 1.0);
}

/// Клавиша со стрелкой: значок управления 16×16.
fn draw_key(canvas: &mut Canvas, corner: IVec2) {
    let at = |x, y, width, height| rect(corner.x + x, corner.y + y, width, height);
    canvas.plate(at(1, 1, 14, 14), 'k');
    canvas.plate(at(2, 2, 12, 12), 'S');
    canvas.plate(at(2, 2, 12, 10), 'w');
    let arrow = ["..##..", ".####.", "######", "..##..", "..##.."];
    canvas.stencil(corner + IVec2::new(5, 4), &arrow, 'k');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        ui::font,
    };

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    #[test]
    fn every_label_is_in_the_font() {
        for button in [Button::shown(false), Button::shown(true)].concat() {
            assert!(button.name().chars().all(font::is_known), "{button:?}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_pause_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_pause_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/pause");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let stage = stage();
        let mut home = Pause::default();
        home.focus_on(Button::Home);
        let mut pressed = Pause::default();
        pressed.choice.press(Button::Resume);
        let mut exit = Pause::default();
        exit.ask(true);
        let mut leave = Pause::default();
        leave.ask(true);
        leave.focus_on(Button::Leave);
        let frames = [
            ("resume", Pause::default()),
            ("home", home),
            ("pressed", pressed),
            ("exit", exit),
            ("leave", leave),
        ];
        for (name, pause) in frames {
            // Фон темнее панели, как мир под ней.
            let mut canvas = Canvas::new(rect(0, 0, 320, 180));
            canvas.fill(canvas.area(), 'T');
            let picture = draw(&stage, &pause, 0.5);
            let corner = picture.area().min;
            canvas.paste(corner, &picture.into_sheet());
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
