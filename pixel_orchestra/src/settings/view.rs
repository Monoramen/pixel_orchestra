//! Показ настроек: одна картинка поверх поляны или замершего мира, перерисовывается каждый кадр.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    Settings, Tab,
    layout::{
        Button, DIVIDER, HEADER, HERO_NAME, HERO_STAGE, HINT, HINT_PITCH, PANEL, SPEAKER, STORY,
        STORY_PITCH, STYLE_LABEL, STYLE_NOTE, TITLE, VOLUME_LABEL, VOLUME_NOTE, WINDOW_LABEL,
        WINDOW_NOTE, bar, key_cap, pad_cap,
    },
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet, skin::Skin, style::Style},
    camera::{FullScreen, UiCamera},
    controls::{Action, Bindings, key_label, pad_label},
    player::Conductor,
    state::GameState,
    synth::Loudness,
    ui::{
        Canvas, Look, Tone, UI_Z, big_text, big_text_centered, board, draw_icon, font, icon_sheet,
        picture, plank, point_at_plank, rect, shade,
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
    /// Пустое окно с заголовком.
    board: Canvas,
    icons: PixelSheet,
    hero: Conductor,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut canvas = Canvas::new(PANEL);
        board(&mut canvas, PANEL);
        big_text_centered(&mut canvas, TITLE.x, TITLE.y, "НАСТРОЙКИ", '|');
        canvas.fill(DIVIDER, 'б');
        Self {
            board: canvas,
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
                let board = picture(&mut images, stage.board.clone(), 0.0);
                screen.spawn((SettingsPicture, board));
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

/// Всё, что игрок настраивает.
#[derive(SystemParam)]
struct Chosen<'w> {
    tab: Res<'w, Tab>,
    skin: Res<'w, Skin>,
    style: Res<'w, Style>,
    full_screen: Res<'w, FullScreen>,
    loudness: Res<'w, Loudness>,
    bindings: Res<'w, Bindings>,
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
}

/// Время игры стоит, поэтому здесь настоящее.
fn redraw(
    time: Res<Time<Real>>,
    chosen: Chosen,
    mut stage: ResMut<Stage>,
    mut settings: ResMut<Settings>,
    shown: Single<&Sprite, With<SettingsPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    settings.clock += time.delta_secs();
    stage.hero.advance(time.delta_secs());
    let values = Values {
        tab: *chosen.tab,
        skin: *chosen.skin,
        style: *chosen.style,
        full_screen: chosen.full_screen.0,
        level: chosen.loudness.level(),
        bindings: &chosen.bindings,
    };
    if let Some(mut image) = images.get_mut(&shown.image) {
        image.data = Some(draw(&stage, &settings, values).rgba);
    }
}

fn draw(stage: &Stage, settings: &Settings, values: Values) -> Canvas {
    let mut canvas = stage.board.clone();
    let beat = settings.clock * BEATS_PER_SECOND;
    match values.tab {
        Tab::Hero => draw_stage(&mut canvas, stage, settings, values.skin, beat),
        Tab::Graphics => draw_graphics_labels(&mut canvas, values.bindings),
        Tab::Sound => {
            label(&mut canvas, VOLUME_LABEL, "ГРОМКОСТЬ");
            draw_icon(&mut canvas, &stage.icons, Icon::Speaker, true, SPEAKER, 1.0);
            canvas.text(VOLUME_NOTE, "СТРЕЛКИ МЕНЯЮТ ГРОМКОСТЬ", 'l');
        }
        Tab::Controls => draw_controls_labels(&mut canvas, settings, values.bindings),
    }
    for button in Button::shown(values.tab) {
        draw_button(&mut canvas, stage, settings, values, button, beat);
    }
    // Палочка поверх строк, иначе её закрыла бы следующая.
    match settings.choice.focus() {
        // У карточки вместо палочки светлая рамка: слева от неё другая карточка.
        Button::Hero(_) => {}
        focus => point_at_plank(&mut canvas, focus.rect(), beat),
    }
    canvas
}

fn draw_button(
    canvas: &mut Canvas,
    stage: &Stage,
    settings: &Settings,
    values: Values,
    button: Button,
    beat: f32,
) {
    let look = settings.choice.look(button, settings.clock);
    let open_if = |is_open| if is_open { Tone::Open } else { Tone::Usual };
    let (name, tone) = match button {
        Button::Tab(tab) => (tab.name(), open_if(tab == values.tab)),
        Button::Style(Style::Classic) => ("ВАРИАНТ 1", open_if(values.style == Style::Classic)),
        Button::Style(Style::Painted) => ("ВАРИАНТ 2", open_if(values.style == Style::Painted)),
        Button::FullScreen if values.full_screen => ("ДА", Tone::Open),
        Button::FullScreen => ("НЕТ", Tone::Usual),
        Button::Reset => ("СБРОС", Tone::Warning),
        Button::Done => ("НАЗАД", Tone::Usual),
        Button::Hero(skin) => {
            return draw_hero(canvas, stage, skin, skin == values.skin, look, beat);
        }
        Button::Bind(action) => {
            let is_focused = look != Look::Rest;
            return draw_row(canvas, settings, values.bindings, action, is_focused);
        }
        Button::Volume => return draw_volume(canvas, values.level, look != Look::Rest),
    };
    plank(canvas, button.rect(), name, look, tone, 0);
}

fn label(canvas: &mut Canvas, at: IVec2, text: &str) {
    big_text(canvas, at, text, 'w');
}

fn draw_graphics_labels(canvas: &mut Canvas, bindings: &Bindings) {
    label(canvas, STYLE_LABEL, "РИСУНОК МИРА");
    label(canvas, WINDOW_LABEL, "ВЕСЬ ЭКРАН");
    let key = key_label(bindings.key(Action::Style)).unwrap_or("-");
    canvas.text(STYLE_NOTE, &format!("НА ПРОГУЛКЕ - {key}"), 'l');
    canvas.text(WINDOW_NOTE, "ВЕЗДЕ - F11", 'l');
}

fn draw_controls_labels(canvas: &mut Canvas, settings: &Settings, bindings: &Bindings) {
    let columns = [
        (key_cap(Action::Up), "КЛАВИША"),
        (pad_cap(Action::Up), "ГЕЙМПАД"),
    ];
    for (cap, name) in columns {
        canvas.text_centered(cap.center().x, HEADER, name, '|');
    }
    let hint = match settings.waiting {
        Some(action) if action.is_move() || bindings.pad(action).is_none() => {
            ["НАЖМИ КЛАВИШУ", "ESC - ОТМЕНА"]
        }
        Some(_) => ["НАЖМИ КНОПКУ", "ESC - ОТМЕНА"],
        None => ["СТРЕЛКИ И ENTER", "РАБОТАЮТ ВСЕГДА"],
    };
    for (line, text) in hint.into_iter().enumerate() {
        let color = if settings.waiting.is_some() { '|' } else { 'l' };
        canvas.text_centered(HINT.x, HINT.y + HINT_PITCH * line as i32, text, color);
    }
}

/// Герой вдвое крупнее, его имя и что он умеет. Показан тот, на чью карточку смотрят.
fn draw_stage(canvas: &mut Canvas, stage: &Stage, settings: &Settings, chosen: Skin, beat: f32) {
    let skin = match settings.choice.focus() {
        Button::Hero(focused) => focused,
        _ => chosen,
    };
    canvas.plate(HERO_STAGE, 'k');
    canvas.fill(HERO_STAGE.inflate(-1), 'z');
    let (hero, _) = stage.hero.picture(skin, beat);
    let hero = doubled(&hero);
    let size = IVec2::new(hero.width as i32, hero.height as i32);
    let corner = HERO_STAGE.center() - size / 2 - IVec2::Y * 8;
    let feet = Vec2::new(HERO_NAME.x as f32, (corner.y + size.y) as f32 - 8.0);
    canvas.halo(feet, Vec2::new(44.0, 14.0), '|', 0.5);
    canvas.paste(corner, &hero);
    big_text_centered(canvas, HERO_NAME.x, HERO_NAME.y, name(skin), '|');

    for (line, (text, is_title)) in story(skin).into_iter().enumerate() {
        let color = if is_title { '|' } else { 'w' };
        canvas.text(STORY + IVec2::Y * STORY_PITCH * line as i32, text, color);
    }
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

/// Карточка героя. Тот, кем играют, стоит на свету и отмечен галочкой.
fn draw_hero(
    canvas: &mut Canvas,
    stage: &Stage,
    skin: Skin,
    is_chosen: bool,
    look: Look,
    beat: f32,
) {
    let area = Button::Hero(skin).rect();
    canvas.plate(area, 'k');
    let rim = match (look, is_chosen) {
        (Look::Rest, true) => '|',
        (Look::Rest, false) => 'б',
        _ => 'w',
    };
    canvas.plate(area.inflate(-1), rim);
    canvas.fill(area.inflate(-2), if is_chosen { 'v' } else { 'K' });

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

fn name(skin: Skin) -> &'static str {
    match skin {
        Skin::Wizard => "ВОЛШЕБНИЦА",
        Skin::Minstrel => "МУЗЫКАНТ",
    }
}

/// Строки о герое и заголовки среди них.
fn story(skin: Skin) -> [(&'static str, bool); 8] {
    match skin {
        Skin::Wizard => [
            ("ИНСТРУМЕНТ", true),
            ("ДИРИЖЁРСКАЯ", false),
            ("ПАЛОЧКА", false),
            ("", false),
            ("УМЕЕТ", true),
            ("ДИРИЖИРОВАТЬ", false),
            ("ОРКЕСТРОМ", false),
            ("НА ПОЛЯНЕ", false),
        ],
        Skin::Minstrel => [
            ("ИНСТРУМЕНТ", true),
            ("ЛЮТНЯ", false),
            ("", false),
            ("УМЕЕТ", true),
            ("ИГРАТЬ В ТАКТ", false),
            ("И СЛЫШАТЬ", false),
            ("СПЯЩИЕ", false),
            ("ИНСТРУМЕНТЫ", false),
        ],
    }
}

/// Горят все ступени до нынешней.
fn draw_volume(canvas: &mut Canvas, level: usize, is_focused: bool) {
    for index in 0..Loudness::COUNT {
        let area = bar(index);
        if is_focused && index == level {
            canvas.frame(area.inflate(2), 'w');
        }
        canvas.fill(area, 'k');
        let inside = area.inflate(-1);
        let (body, light, shade) = if index <= level {
            ('|', 's', ']')
        } else {
            ('б', '2', 'T')
        };
        canvas.fill(inside, body);
        let (corner, size) = (inside.min, inside.size());
        canvas.fill(rect(corner.x, corner.y, size.x, 1), light);
        canvas.fill(rect(corner.x, inside.max.y - 1, size.x, 1), shade);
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
        canvas.plate(row, 'б');
    }
    let text = IVec2::new(row.min.x + 5, row.center().y - font::HEIGHT / 2);
    let color = if is_focused { '|' } else { 'w' };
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
        art::{icons, palette, pixels::with_silhouettes},
        controls::Input,
        settings::layout::STORY_WIDTH,
        ui::big_width,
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
        let stories = Skin::ALL.into_iter().flat_map(story);
        for (text, _) in stories {
            assert!(font::width(text) <= STORY_WIDTH, "{text}");
            assert!(text.chars().all(font::is_known), "{text}");
        }
        assert!(Skin::ALL.map(name).iter().all(|name| big_width(name) <= 96));
        for tab in Tab::ALL {
            let room = Button::Tab(tab).rect().width() - 10;
            assert!(big_width(tab.name()) <= room, "{tab:?}");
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
        }
    }

    #[test]
    fn picture_shows_every_chosen_value() {
        let stage = stage();
        let bindings = Bindings::default();
        let picture = |values: Values| {
            let settings = Settings::new(GameState::Menu, values.tab, Skin::Wizard);
            draw(&stage, &settings, values).rgba
        };
        let usual = |tab| values(tab, &bindings);
        let hero = usual(Tab::Hero);
        let graphics = usual(Tab::Graphics);
        let sound = usual(Tab::Sound);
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
            (sound, Values { level: 1, ..sound }),
        ];
        for (before, after) in changed {
            assert!(picture(before) != picture(after), "{:?}", before.tab);
        }
        let controls = usual(Tab::Controls);
        let mut waiting = Settings::new(GameState::Menu, Tab::Controls, Skin::Wizard);
        waiting.waiting = Some(Action::Jump);
        assert!(draw(&stage, &waiting, controls).rgba != picture(controls));
    }

    #[test]
    fn number_of_lit_bars_follows_the_loudness() {
        for level in 0..Loudness::COUNT {
            let mut canvas = Canvas::new(PANEL);
            draw_volume(&mut canvas, level, false);
            let lit = |index: &usize| {
                let local = bar(*index).center() - PANEL.min;
                let start = ((local.y * PANEL.width() + local.x) * 4) as usize;
                canvas.rgba[start..start + 4] == palette::rgba('|').unwrap()
            };
            assert_eq!((0..Loudness::COUNT).filter(lit).count(), level + 1);
        }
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
            (
                "graphics",
                at(Button::Tab(Tab::Sound)),
                Tab::Graphics,
                &usual,
            ),
            (
                "style",
                at(Button::Style(Style::Painted)),
                Tab::Graphics,
                &usual,
            ),
            ("sound", at(Button::Volume), Tab::Sound, &usual),
            ("long", at(Button::Done), Tab::Controls, &long),
            ("row", at(Button::Bind(Action::Up)), Tab::Controls, &usual),
            ("reset", at(Button::Reset), Tab::Controls, &usual),
            ("waiting", waiting, Tab::Controls, &usual),
        ];
        for (name, settings, tab, bindings) in frames {
            // Фон темнее панели, как мир под ней.
            let mut canvas = Canvas::new(rect(0, 0, 320, 180));
            canvas.fill(canvas.area(), 'T');
            let picture = draw(&stage, &settings, values(tab, bindings));
            let corner = picture.area().min;
            canvas.paste(corner, &picture.into_sheet());
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
