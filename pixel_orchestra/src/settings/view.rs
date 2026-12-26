//! Показ настроек: одна картинка поверх поляны или замершего мира, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Settings,
    layout::{Button, HEADER, HINT, HINT_PITCH, PANEL, RIBBON, RIBBON_HALF, key_cap, pad_cap},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet, skin::Skin},
    camera::UiCamera,
    controls::{Action, Bindings, key_label, pad_label},
    player::Conductor,
    state::GameState,
    ui::{
        Canvas, Look, Medallion, UI_Z, draw_icon, font, icon_sheet, panel, picture, ribbon, shade,
        wand,
    },
};

/// Выше поляны и паузы, ниже круга перехода.
const SETTINGS_Z: f32 = UI_Z + 30.0;
/// В этом темпе дирижирует выбранный герой: музыка под настройками молчит.
const BEATS_PER_SECOND: f32 = 1.5;
/// Рамка клавиши, которая ждёт нажатия, моргает так часто.
const BLINKS_PER_SECOND: f32 = 2.0;

#[derive(Component)]
struct SettingsScreen;

#[derive(Component)]
struct SettingsPicture;

/// То, из чего рисуется каждый кадр и что не меняется, и дышащий герой.
#[derive(Resource)]
struct Stage {
    /// Пустая панель с лентой и заголовками столбцов.
    glass: Canvas,
    icons: PixelSheet,
    hero: Conductor,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut glass = Canvas::new(PANEL.union_point(RIBBON));
        panel(&mut glass, PANEL);
        ribbon(&mut glass, RIBBON, RIBBON_HALF, "НАСТРОЙКИ");
        let columns = [
            (key_cap(Action::Up), "КЛАВИША"),
            (pad_cap(Action::Up), "ГЕЙМПАД"),
        ];
        for (cap, name) in columns {
            glass.text_centered(cap.center().x, HEADER, name, 't');
        }
        Self {
            glass,
            icons,
            hero: Conductor::default(),
        }
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Settings), show)
            .add_systems(OnExit(GameState::Settings), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Settings)));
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
                SettingsScreen,
                Transform::from_xyz(0.0, 0.0, SETTINGS_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                let glass = picture(&mut images, stage.glass.clone(), 0.0);
                screen.spawn((SettingsPicture, glass));
            });
    });
    commands.insert_resource(stage);
}

fn show(mut screen: Single<&mut Visibility, With<SettingsScreen>>) {
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<SettingsScreen>>) {
    **screen = Visibility::Hidden;
}

/// Время игры стоит, поэтому здесь настоящее.
fn redraw(
    time: Res<Time<Real>>,
    skin: Res<Skin>,
    bindings: Res<Bindings>,
    mut stage: ResMut<Stage>,
    mut settings: ResMut<Settings>,
    shown: Single<&Sprite, With<SettingsPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    settings.clock += time.delta_secs();
    stage.hero.advance(time.delta_secs());
    if let Some(mut image) = images.get_mut(&shown.image) {
        image.data = Some(draw(&stage, &settings, *skin, &bindings).rgba);
    }
}

fn draw(stage: &Stage, settings: &Settings, skin: Skin, bindings: &Bindings) -> Canvas {
    let mut canvas = stage.glass.clone();
    let beat = settings.clock * BEATS_PER_SECOND;
    let nod = i32::from(beat.fract() < 0.3);
    for button in Button::all() {
        let look = settings.choice.look(button, settings.clock);
        let is_focused = look != Look::Rest;
        let (medallion, icon) = match button {
            Button::Hero(one) => {
                draw_hero(&mut canvas, stage, one, one == skin, look, beat);
                continue;
            }
            Button::Bind(action) => {
                draw_row(&mut canvas, settings, bindings, action, is_focused);
                continue;
            }
            Button::Reset => (Medallion::small(button.center(), 'U'), Icon::Undo),
            Button::Done => (Medallion::main(button.center()), Icon::Yes),
        };
        let place = medallion.draw(&mut canvas, look);
        draw_icon(&mut canvas, &stage.icons, icon, true, place - 8, 1.0);
        if is_focused {
            medallion.point_at(&mut canvas, beat);
        }
    }
    draw_name(&mut canvas, settings, skin);
    // Палочка поверх строк, иначе её закрыла бы следующая.
    if let focus @ Button::Bind(_) = settings.choice.focus() {
        let row = focus.rect();
        wand(
            &mut canvas,
            IVec2::new(row.min.x - 2, row.center().y - 3 + nod),
        );
    }
    let hint = match settings.waiting {
        Some(action) if action.is_move() || bindings.pad(action).is_none() => {
            ["НАЖМИ КЛАВИШУ", "ESC - ОТМЕНА"]
        }
        Some(_) => ["НАЖМИ КНОПКУ", "ESC - ОТМЕНА"],
        None => ["СТРЕЛКИ И ENTER", "РАБОТАЮТ ВСЕГДА"],
    };
    for (line, text) in hint.into_iter().enumerate() {
        let color = if settings.waiting.is_some() { 'y' } else { 'l' };
        canvas.text_centered(HINT.x, HINT.y + HINT_PITCH * line as i32, text, color);
    }
    canvas
}

/// Карточка героя. Тот, кем играют, стоит на свету, дирижирует и отмечен галочкой.
fn draw_hero(
    canvas: &mut Canvas,
    stage: &Stage,
    skin: Skin,
    is_chosen: bool,
    look: Look,
    beat: f32,
) {
    let area = Button::Hero(skin).rect();
    if look != Look::Rest {
        canvas.frame(area.inflate(2), 's');
    }
    canvas.plate(area, 'k');
    canvas.plate(area.inflate(-1), if is_chosen { 'y' } else { 'b' });
    canvas.fill(area.inflate(-2), 'k');
    let inside = area.inflate(-3);
    canvas.fill(inside, if is_chosen { 'v' } else { 'K' });

    let (hero, _) = stage.hero.picture(skin, if is_chosen { beat } else { 0.0 });
    let down = i32::from(look == Look::Pressed);
    // Поля картинки прозрачные, сам герой в карточку помещается.
    let corner = area.center() - IVec2::new(hero.width as i32, hero.height as i32) / 2;
    canvas.paste(corner + IVec2::Y * down, &hero);
    if is_chosen {
        let corner = IVec2::new(area.max.x - 13, area.min.y - 4);
        draw_icon(canvas, &stage.icons, Icon::Yes, true, corner, 1.0);
    }
}

/// Имя одно на все карточки, под средней: рядом они бы не поместились.
fn draw_name(canvas: &mut Canvas, settings: &Settings, chosen: Skin) {
    let (skin, color) = match settings.choice.focus() {
        Button::Hero(focused) if focused != chosen => (focused, 'l'),
        _ => (chosen, 's'),
    };
    let area = Button::Hero(Skin::Cat).rect();
    canvas.text_centered(area.center().x, area.max.y + 4, name(skin), color);
}

fn name(skin: Skin) -> &'static str {
    match skin {
        Skin::Wizard => "ВОЛШЕБНИК",
        Skin::Cat => "КОТ",
        Skin::Minstrel => "МУЗЫКАНТ",
    }
}

fn draw_row(
    canvas: &mut Canvas,
    settings: &Settings,
    bindings: &Bindings,
    action: Action,
    is_focused: bool,
) {
    let row = Button::Bind(action).rect();
    let is_waiting = settings.waiting == Some(action);
    if is_focused {
        canvas.plate(row, 'v');
    }
    let text = IVec2::new(row.min.x + 5, row.center().y - font::HEIGHT / 2);
    let color = if is_focused { 's' } else { 'l' };
    canvas.text(text, action.name(), color);

    let is_lit = (settings.clock * BLINKS_PER_SECOND).fract() < 0.5;
    let mut cap = |area: IRect, label: Option<&str>| {
        let middle = IVec2::new(area.center().x, area.center().y - font::HEIGHT / 2);
        let Some(label) = label else {
            canvas.text_centered(middle.x, middle.y, "-", 'm');
            return;
        };
        canvas.plate(area, 'k');
        let top = area.inflate(-1);
        if is_waiting {
            canvas.fill(top, if is_lit { 'y' } else { 'Y' });
            canvas.text_centered(middle.x, middle.y, "...", 'k');
            return;
        }
        canvas.fill(top, 's');
        canvas.fill(
            IRect::new(top.min.x, top.max.y - 1, top.max.x, top.max.y),
            'S',
        );
        canvas.text_centered(middle.x, middle.y - 1, label, 'k');
    };
    cap(key_cap(action), key_label(bindings.key(action)));
    if action.is_move() {
        let area = pad_cap(action);
        let top = area.center().y - font::HEIGHT / 2;
        canvas.text_centered(area.center().x, top, "СТИК", 'm');
    } else {
        cap(pad_cap(action), bindings.pad(action).and_then(pad_label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        controls::Input,
        ui::rect,
    };

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    #[test]
    fn every_label_fits_its_place() {
        let mut keys: Vec<_> = Action::ALL.map(|action| action.name()).into();
        assert!(keys.iter().all(|name| font::width(name) < 82 - 5));
        keys.clear();
        for key in ["L SHIFT", "R SHIFT", "NUM 0", "ПРОБЕЛ", "R CTRL"] {
            assert!(font::width(key) <= key_cap(Action::Up).width() - 4, "{key}");
        }
        assert!(font::width("SELECT") <= pad_cap(Action::Up).width() - 4);
        let mut names = Skin::ALL.into_iter().map(name);
        assert!(names.all(|name| font::width(name) <= 104));
    }

    #[test]
    fn picture_shows_the_chosen_hero_and_the_waiting_row() {
        let stage = stage();
        let settings = Settings::new(GameState::Menu, Skin::Wizard);
        let bindings = Bindings::default();
        let wizard = draw(&stage, &settings, Skin::Wizard, &bindings);
        let cat = draw(&stage, &settings, Skin::Cat, &bindings);
        assert!(wizard.rgba != cat.rgba);
        let mut waiting = Settings::new(GameState::Menu, Skin::Wizard);
        waiting.waiting = Some(Action::Jump);
        assert!(draw(&stage, &waiting, Skin::Wizard, &bindings).rgba != wizard.rgba);
    }

    /// Кадры для просмотра глазами: `cargo test save_settings_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_settings_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/settings");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let stage = stage();
        let at = |button| {
            let mut settings = Settings::new(GameState::Menu, Skin::Wizard);
            settings.focus_on(button);
            settings.clock = 0.1;
            settings
        };
        let usual = Bindings::default();
        let mut long = Bindings::default();
        let keys = [
            KeyCode::ControlRight,
            KeyCode::ShiftLeft,
            KeyCode::ShiftRight,
            KeyCode::ControlLeft,
            KeyCode::Numpad8,
            KeyCode::KeyQ,
            KeyCode::KeyJ,
            KeyCode::KeyG,
            KeyCode::KeyN,
            KeyCode::KeyR,
            KeyCode::KeyY,
            KeyCode::Semicolon,
        ];
        for (action, key) in Action::ALL.into_iter().zip(keys) {
            long.bind(action, Input::Key(key));
        }
        let mut waiting = at(Button::Bind(Action::Jump));
        waiting.waiting = Some(Action::Jump);
        let frames = [
            ("hero", at(Button::Hero(Skin::Wizard)), Skin::Wizard, &usual),
            ("cat", at(Button::Done), Skin::Cat, &long),
            ("minstrel", at(Button::Done), Skin::Minstrel, &usual),
            ("row", at(Button::Bind(Action::Up)), Skin::Cat, &usual),
            ("reset", at(Button::Reset), Skin::Wizard, &usual),
            ("waiting", waiting, Skin::Wizard, &usual),
        ];
        for (name, settings, skin, bindings) in frames {
            // Фон темнее панели, как мир под ней.
            let mut canvas = Canvas::new(rect(0, 0, 320, 180));
            canvas.fill(canvas.area(), 'T');
            let picture = draw(&stage, &settings, skin, bindings);
            let corner = picture.area().min;
            canvas.paste(corner, &picture.into_sheet());
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
