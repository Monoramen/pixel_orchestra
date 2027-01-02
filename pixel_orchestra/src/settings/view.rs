//! Показ настроек: одна картинка поверх главного экрана или замершего мира, перерисовывается каждый кадр.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    Settings, Tab,
    layout::{
        Button, HERO_BUTTON, HERO_NAME, HERO_PLACE, HINT, WINDOW, key_cap, line, pad_cap, stop,
        wish_arrow, wish_line,
    },
    wish::Wish,
};
use crate::{
    art::{pixels::PixelSheet, skin::Skin, style::Style},
    camera::{FullScreen, Screen, UiCamera},
    controls::{Action, Bindings, key_label, pad_label},
    player::Conductor,
    song::ramon::composer::Wishes,
    state::GameState,
    synth::Loudness,
    ui::{
        Canvas, Look, Print, Tone, UI_Z, arrow, card_plate, draw_close, font, picture, rect,
        repaint, shade, small_plank, window,
    },
};

/// Выше главного экрана и паузы, ниже круга перехода.
const SETTINGS_Z: f32 = UI_Z + 30.0;
/// В этом темпе дирижирует выбранный герой: музыка под настройками молчит.
const BEATS_PER_SECOND: f32 = 1.5;
/// Рамка клавиши, которая ждёт нажатия, моргает так часто.
const BLINKS_PER_SECOND: f32 = 2.0;

#[derive(Component)]
struct SettingsScreen;

#[derive(Component)]
struct SettingsPicture;

/// Дышащий герой на карточках.
#[derive(Resource, Default)]
struct Stage(Conductor);

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Settings), show)
            .add_systems(OnExit(GameState::Settings), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Settings)));
    }
}

fn spawn_view(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    commands.init_resource::<Stage>();
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                SettingsScreen,
                Transform::from_xyz(0.0, 0.0, SETTINGS_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                let empty = Canvas::new(rect(0, 0, 320, 180));
                screen.spawn((SettingsPicture, picture(&mut images, empty, 0.0)));
            });
    });
}

fn show(mut screen: Single<&mut Visibility, With<SettingsScreen>>) {
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<SettingsScreen>>) {
    **screen = Visibility::Hidden;
}

/// Всё, что игрок настраивает.
#[derive(SystemParam)]
struct Chosen<'w> {
    tab: Res<'w, Tab>,
    skin: Res<'w, Skin>,
    style: Res<'w, Style>,
    full_screen: Res<'w, FullScreen>,
    loudness: Res<'w, Loudness>,
    bindings: Res<'w, Bindings>,
    wishes: Res<'w, Wishes>,
}

/// То же для рисования, без ECS.
#[derive(Clone, Copy)]
struct Values<'a> {
    tab: Tab,
    skin: Skin,
    style: Style,
    full_screen: bool,
    level: usize,
    bindings: &'a Bindings,
    wishes: Wishes,
}

/// Время игры стоит, поэтому здесь настоящее.
fn redraw(
    time: Res<Time<Real>>,
    chosen: Chosen,
    mut stage: ResMut<Stage>,
    mut settings: ResMut<Settings>,
    screen: Res<Screen>,
    shown: Single<&Sprite, With<SettingsPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    settings.clock += time.delta_secs();
    stage.0.advance(time.delta_secs());
    let values = Values {
        tab: *chosen.tab,
        skin: *chosen.skin,
        style: *chosen.style,
        full_screen: chosen.full_screen.0,
        level: chosen.loudness.level(),
        bindings: &chosen.bindings,
        wishes: *chosen.wishes,
    };
    if let Some(mut image) = images.get_mut(&shown.image) {
        let canvas = draw(&stage, &settings, values, screen.density());
        repaint(&mut image, canvas.into_sheet());
    }
}

fn draw(stage: &Stage, settings: &Settings, values: Values, unit: i32) -> Canvas {
    let mut canvas = Canvas::dense(rect(0, 0, 320, 180), unit);
    window(&mut canvas, WINDOW, "Настройки");
    match values.tab {
        Tab::Hero | Tab::Composer => {}
        Tab::Graphics => draw_graphics_labels(&mut canvas, values.bindings),
        Tab::Controls => draw_hint(&mut canvas, settings, values.bindings),
    }
    for button in Button::shown(values.tab) {
        draw_button(&mut canvas, stage, settings, values, button);
    }
    canvas
}

fn draw_button(
    canvas: &mut Canvas,
    stage: &Stage,
    settings: &Settings,
    values: Values,
    button: Button,
) {
    let look = settings.choice.look(button);
    let open_if = |is_open| if is_open { Tone::Open } else { Tone::Usual };
    let (name, tone) = match button {
        Button::Style(Style::Classic) => ("Вариант 1", open_if(values.style == Style::Classic)),
        Button::Style(Style::Painted) => ("Вариант 2", open_if(values.style == Style::Painted)),
        Button::FullScreen if values.full_screen => ("Да", Tone::Open),
        Button::FullScreen => ("Нет", Tone::Usual),
        Button::Reset => ("Сброс", Tone::Warning),
        Button::Tab(tab) => return draw_tab(canvas, tab, tab == values.tab, look),
        Button::Close => return draw_close(canvas, WINDOW, look),
        Button::Hero(skin) => {
            let beat = settings.clock * BEATS_PER_SECOND;
            return draw_hero(canvas, stage, skin, skin == values.skin, look, beat);
        }
        Button::Bind(action) => {
            let is_focused = look != Look::Rest;
            return draw_row(canvas, settings, values.bindings, action, is_focused);
        }
        Button::Wish(wish) => {
            let value = wish.value(&values.wishes);
            return draw_wish(canvas, wish, &value, look != Look::Rest);
        }
        Button::Volume => return draw_volume(canvas, values.level, look != Look::Rest),
    };
    small_plank(canvas, button.rect(), name, look, tone);
}

/// Вкладка: у открытой золотая черта, выбранная стрелками подсвечена.
fn draw_tab(canvas: &mut Canvas, tab: Tab, is_open: bool, look: Look) {
    let area = Button::Tab(tab).rect();
    if look != Look::Rest {
        canvas.plate(rect(area.min.x + 1, area.min.y, area.width() - 2, 13), 'ζ');
    }
    let color = match (is_open, look) {
        (true, _) => 'λ',
        (_, Look::Rest) => 'Ψ',
        _ => '▇',
    };
    let y = area.min.y + 3 + i32::from(look == Look::Pressed);
    Print::Text.write_centered(canvas, area.center().x, y, tab.name(), color);
    let (height, color) = if is_open { (2, 'μ') } else { (1, 'Δ') };
    let bottom = area.max.y - height;
    canvas.fill(rect(area.min.x, bottom, area.width(), height), color);
}

fn draw_graphics_labels(canvas: &mut Canvas, bindings: &Bindings) {
    let key = key_label(bindings.key(Action::Style)).unwrap_or("-");
    let lines = [
        ("Рисунок мира", format!("На прогулке — {key}")),
        ("Весь экран", "Везде — F11".into()),
        ("Громкость", "Вбок: тише, громче".into()),
    ];
    for (index, (name, note)) in lines.into_iter().enumerate() {
        draw_line(canvas, line(index as i32), (6, 15), name, &note);
    }
}

/// Название, пояснение под ним и черта. `tops` — верх названия и на сколько ниже пояснение.
fn draw_line(canvas: &mut Canvas, area: IRect, tops: (i32, i32), name: &str, note: &str) {
    let at = area.min + IVec2::new(2, tops.0);
    Print::Big.write_shaded(canvas, at, name, '▇');
    Print::Text.write(canvas, at + IVec2::Y * tops.1, note, 'Ψ');
    let bottom = area.max.y - 1;
    canvas.fill(rect(area.min.x, bottom, area.width(), 1), '▄');
}

/// Строка сочинителя: значение между двумя стрелками.
fn draw_wish(canvas: &mut Canvas, wish: Wish, value: &str, is_focused: bool) {
    draw_line(canvas, wish_line(wish), (3, 13), wish.name(), wish.note());
    let area = Button::Wish(wish).rect();
    card_plate(canvas, area, is_focused);
    let color = if is_focused { 'λ' } else { '▇' };
    let top = area.center().y - Print::Text.height() / 2;
    Print::Text.write_centered(canvas, area.center().x, top, value, color);
    for forward in [false, true] {
        let color = if is_focused { 'λ' } else { 'Ψ' };
        arrow(canvas, wish_arrow(wish, forward), forward, color);
    }
}

fn draw_hint(canvas: &mut Canvas, settings: &Settings, bindings: &Bindings) {
    let (hint, color) = match settings.waiting {
        Some(action) if action.is_move() || bindings.pad(action).is_none() => {
            ("Нажми клавишу. Esc — отмена", 'λ')
        }
        Some(_) => ("Нажми кнопку. Esc — отмена", 'λ'),
        None => ("Стрелки и Enter работают всегда", 'Ψ'),
    };
    Print::Text.write(canvas, HINT, hint, color);
}

fn doubled(sheet: &PixelSheet) -> PixelSheet {
    let (width, height) = (sheet.width * 2, sheet.height * 2);
    let dots = (0..width * height).flat_map(|index| {
        let from = (index / width / 2 * sheet.width + index % width / 2) * 4;
        sheet.rgba[from..from + 4].iter().copied()
    });
    PixelSheet {
        width,
        height,
        rgba: dots.collect(),
    }
}

/// Карточка героя: имя, сам герой вдвое крупнее и кнопка. Тот, кем играют, дирижирует.
fn draw_hero(
    canvas: &mut Canvas,
    stage: &Stage,
    skin: Skin,
    is_chosen: bool,
    look: Look,
    beat: f32,
) {
    let area = Button::Hero(skin).rect();
    card_plate(canvas, area, look != Look::Rest);
    let middle = area.center().x;
    let title = name(skin);
    let color = if is_chosen { 'λ' } else { '▇' };

    let place = area.min + HERO_PLACE;
    canvas.halo(
        place.as_vec2() + Vec2::Y * 32.0,
        Vec2::new(34.0, 12.0),
        if is_chosen { 'μ' } else { 'ζ' },
        0.6,
    );
    let (hero, _) = stage.0.picture(skin, if is_chosen { beat } else { 0.0 });
    let hero = doubled(&hero);
    // Поля картинки прозрачные, сам герой на своё место помещается.
    let corner = place - IVec2::new(hero.width as i32, hero.height as i32) / 2;
    canvas.paste(corner, &hero);

    // Высокий герой макушкой достаёт до имени, поэтому имя пишется поверх.
    Print::Title.write_centered_shaded(canvas, middle, area.min.y + HERO_NAME, title, color);
    let button = IRect::from_corners(area.min + HERO_BUTTON.min, area.min + HERO_BUTTON.max);
    let (label, tone) = if is_chosen {
        ("Выбрано", Tone::Open)
    } else {
        ("Выбрать", Tone::Usual)
    };
    small_plank(canvas, button, label, look, tone);
}

fn name(skin: Skin) -> &'static str {
    match skin {
        Skin::Wizard => "Волшебница",
        Skin::Minstrel => "Музыкант",
        Skin::Street => "Странник",
    }
}

/// Ползунок: до нынешней ступени золотой.
fn draw_volume(canvas: &mut Canvas, level: usize, is_focused: bool) {
    let (first, last) = (stop(0), stop(Loudness::COUNT - 1));
    let knob = stop(level);
    let groove = rect(first.x - 4, first.y - 2, last.x - first.x + 9, 5);
    canvas.plate(groove, 'k');
    canvas.fill(groove.inflate(-1), '△');
    let lit = rect(first.x - 3, first.y - 1, knob.x - first.x + 4, 3);
    canvas.fill(lit, 'μ');
    for index in 0..Loudness::COUNT {
        let at = stop(index);
        let color = if index <= level { 'λ' } else { 'Δ' };
        canvas.fill(rect(at.x, at.y + 5, 1, 3), color);
    }
    canvas.disc(knob, 6, 'k');
    canvas.disc(knob, 5, if is_focused { 'λ' } else { 'Σ' });
    canvas.disc(knob, 3, if is_focused { '▇' } else { 'Ξ' });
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
        canvas.plate(row, '▄');
    } else {
        canvas.fill(rect(row.min.x, row.max.y - 1, row.width(), 1), '▃');
    }
    let text = IVec2::new(row.min.x + 2, row.min.y + 3);
    let color = if is_focused { 'λ' } else { '▇' };
    Print::Text.write(canvas, text, action.name(), color);

    let is_lit = (settings.clock * BLINKS_PER_SECOND).fract() < 0.5;
    let mut cap = |area: IRect, label: Option<&str>, is_key: bool| {
        let middle = IVec2::new(area.center().x, area.center().y - font::HEIGHT / 2);
        let Some(label) = label else {
            canvas.text_centered(middle.x, middle.y, "-", 'Δ');
            return;
        };
        if is_waiting {
            canvas.plate(area, 'k');
            canvas.fill(area.inflate(-1), if is_lit { 'λ' } else { 'μ' });
            canvas.text_centered(middle.x, middle.y, "...", 'ξ');
            return;
        }
        if !is_key {
            // Кнопка геймпада — просто надпись: клавиша главная.
            canvas.text_centered(middle.x, middle.y, label, 'Ψ');
            return;
        }
        canvas.plate(area, 'k');
        let top = area.inflate(-1);
        canvas.fill(top, 'ζ');
        canvas.fill(rect(top.min.x, top.min.y, top.width(), 1), '▆');
        canvas.fill(rect(top.min.x, top.max.y - 1, top.width(), 1), 'η');
        canvas.text_centered(middle.x, middle.y, label, '▇');
    };
    cap(key_cap(action), key_label(bindings.key(action)), true);
    if action.is_move() {
        let middle = pad_cap(action).center();
        canvas.text_centered(middle.x, middle.y - font::HEIGHT / 2, "Стик", 'Ψ');
    } else {
        cap(
            pad_cap(action),
            bindings.pad(action).and_then(pad_label),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Input;
    use crate::ui::snapshot;

    #[test]
    fn every_label_fits_its_place() {
        for name in Action::ALL.map(Action::name) {
            assert!(Print::Text.width(name) <= 61, "{name}");
        }
        for key in ["L SHIFT", "R SHIFT", "NUM 0", "Пробел", "R CTRL"] {
            assert!(font::width(key) <= key_cap(Action::Up).width() - 4, "{key}");
        }
        assert!(font::width("SELECT") <= pad_cap(Action::Up).width() - 4);
        let room = Button::Hero(Skin::Wizard).rect().width() - 8;
        assert!(
            Skin::ALL
                .map(name)
                .iter()
                .all(|name| Print::Title.width(name) <= room)
        );
        for wish in Wish::ALL {
            assert!(Print::Big.width(wish.name()) <= 130);
            assert!(Print::Text.width(wish.note()) <= 130, "{wish:?}");
            assert!(Print::Text.knows(wish.note()));
        }
        for tab in Tab::ALL {
            let room = Button::Tab(tab).rect().width() - 10;
            assert!(Print::Text.width(tab.name()) <= room, "{tab:?}");
        }
    }

    fn values(tab: Tab, bindings: &Bindings) -> Values<'_> {
        Values {
            tab,
            skin: Skin::Wizard,
            style: Style::Classic,
            full_screen: true,
            level: 3,
            bindings,
            wishes: Wishes::default(),
        }
    }

    #[test]
    fn picture_shows_every_chosen_value() {
        let stage = Stage::default();
        let bindings = Bindings::default();
        let picture = |values: Values| {
            let settings = Settings::new(GameState::Menu, values.tab, Skin::Wizard);
            draw(&stage, &settings, values, 1).rgba
        };
        let usual = |tab| values(tab, &bindings);
        let hero = usual(Tab::Hero);
        let graphics = usual(Tab::Graphics);
        let changed = [
            (
                hero,
                Values {
                    skin: Skin::Minstrel,
                    ..hero
                },
            ),
            (
                graphics,
                Values {
                    style: Style::Painted,
                    ..graphics
                },
            ),
            (
                graphics,
                Values {
                    full_screen: false,
                    ..graphics
                },
            ),
            (
                graphics,
                Values {
                    level: 1,
                    ..graphics
                },
            ),
        ];
        for (before, after) in changed {
            assert!(picture(before) != picture(after), "{:?}", before.tab);
        }
        let controls = usual(Tab::Controls);
        let mut waiting = Settings::new(GameState::Menu, Tab::Controls, Skin::Wizard);
        waiting.waiting = Some(Action::Jump);
        assert!(draw(&stage, &waiting, controls, 1).rgba != picture(controls));
    }

    /// Кадры для просмотра глазами: `cargo test save_settings_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_settings_pictures() {
        let stage = Stage::default();
        let at = |button| {
            let mut settings = Settings::new(GameState::Menu, Tab::Graphics, Skin::Wizard);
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
            ("hero", at(Button::Hero(Skin::Wizard)), Tab::Hero, &usual),
            (
                "minstrel",
                at(Button::Hero(Skin::Minstrel)),
                Tab::Hero,
                &usual,
            ),
            ("street", at(Button::Hero(Skin::Street)), Tab::Hero, &usual),
            (
                "graphics",
                at(Button::Tab(Tab::Hero)),
                Tab::Graphics,
                &usual,
            ),
            (
                "style",
                at(Button::Style(Style::Painted)),
                Tab::Graphics,
                &usual,
            ),
            ("sound", at(Button::Volume), Tab::Graphics, &usual),
            (
                "composer",
                at(Button::Wish(Wish::Key)),
                Tab::Composer,
                &usual,
            ),
            ("long", at(Button::Close), Tab::Controls, &long),
            ("row", at(Button::Bind(Action::Up)), Tab::Controls, &usual),
            ("reset", at(Button::Reset), Tab::Controls, &usual),
            ("waiting", waiting, Tab::Controls, &usual),
        ];
        for (name, settings, tab, bindings) in frames {
            // Фон темнее панели, как мир под ней.
            let picture = draw(&stage, &settings, values(tab, bindings), snapshot::UNIT);
            snapshot::save(&format!("settings/{name}"), picture.area(), 'Q', &[picture]);
        }
    }
}
