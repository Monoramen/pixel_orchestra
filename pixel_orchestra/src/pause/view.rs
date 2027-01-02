//! Показ паузы: одна картинка поверх замершего мира, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Pause,
    layout::{Button, NOTE, NOTE_PITCH},
};
use crate::{
    camera::{Screen, UiCamera},
    sequencer::Sequencer,
    state::GameState,
    ui::{
        Canvas, Print, Tone, UI_Z, draw_close, picture, plank, point_at_plank, rect, repaint,
        shade, window,
    },
};

/// Выше кнопок в углу, ниже главного экрана.
const PAUSE_Z: f32 = UI_Z + 10.0;

#[derive(Component)]
struct PauseScreen;

#[derive(Component)]
struct PausePicture;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Paused), show)
            .add_systems(OnExit(GameState::Paused), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Paused)));
    }
}

fn spawn_view(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                PauseScreen,
                Transform::from_xyz(0.0, 0.0, PAUSE_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                let empty = Canvas::new(rect(0, 0, 320, 180));
                screen.spawn((PausePicture, picture(&mut images, empty, 0.0)));
            });
    });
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
    sequencer: Res<Sequencer>,
    mut pause: ResMut<Pause>,
    screen: Res<Screen>,
    shown: Single<&Sprite, With<PausePicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    pause.clock += time.delta_secs();
    let beat = pause.clock * sequencer.bpm() as f32 / 60.0;
    if let Some(mut image) = images.get_mut(&shown.image) {
        repaint(
            &mut image,
            draw(&pause, beat, screen.density()).into_sheet(),
        );
    }
}

fn draw(pause: &Pause, beat: f32, unit: i32) -> Canvas {
    let mut canvas = Canvas::dense(rect(0, 0, 320, 180), unit);
    let page = pause.page;
    let area = page.window();
    let title = if pause.is_asking() {
        "Выйти из игры?"
    } else {
        "Пауза"
    };
    window(&mut canvas, area, title);
    if pause.is_asking() {
        // Карточки помнит альбом, а песню игра пока не сохраняет.
        let note = ["Карточки останутся,", "правки песни пропадут"];
        for (line, text) in note.into_iter().enumerate() {
            let y = area.min.y + NOTE + NOTE_PITCH * line as i32;
            Print::Text.write(&mut canvas, IVec2::new(area.min.x + 10, y), text, 'Ψ');
        }
    }
    for button in page.shown() {
        let look = pause.choice.look(button);
        let tone = match button {
            Button::Close => {
                draw_close(&mut canvas, area, look);
                continue;
            }
            Button::Leave => Tone::Warning,
            _ => Tone::Usual,
        };
        plank(&mut canvas, page.rect(button), button.name(), look, tone, 0);
    }
    let focus = pause.choice.focus();
    if focus != Button::Close && !pause.is_asking() {
        point_at_plank(&mut canvas, page.rect(focus), beat);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pause::layout::Page;
    use crate::ui::snapshot;

    #[test]
    fn every_label_is_in_the_font() {
        for button in [Page::Menu, Page::Asking].map(Page::shown).concat() {
            assert!(Print::Big.knows(button.name()), "{button:?}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_pause_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_pause_pictures() {
        let mut home = Pause::default();
        home.focus_on(Button::Home);
        let mut pressed = Pause::default();
        pressed.choice.press(Button::Resume);
        let mut exit = Pause::default();
        exit.ask();
        let mut leave = Pause::default();
        leave.ask();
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
            let picture = draw(&pause, 0.5, snapshot::UNIT);
            snapshot::save(&format!("pause/{name}"), picture.area(), 'Q', &[picture]);
        }
    }
}
