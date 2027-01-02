//! Большая карта на экране: открывается на `M`, её двигают, приближают и закрывают.
//!
//! Земля и туман — спрайты, растянутые в целое число раз: видеокарта двигает их сама.
//! Значки и подписи рисуются точками интерфейса поверх них.

use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*, window::PrimaryWindow};

use super::{
    Estate, Known, Shown,
    atlas::Atlas,
    chart::{BAR, Scene, Tool, View},
    land::{FOG_CELL, FOG_SIZE, Fog, Land},
};
use crate::{
    art::{palette, pixels::PixelSheet},
    camera::{CameraFollow, Corner, Screen, UI_SIZE, UiCamera, cursor_in_corner},
    controls::{Action, Bindings, Controls, Input, key_label},
    items::Wakes,
    player::Player,
    state::GameState,
    transition::Transition,
    ui::{Canvas, UI_Z, backdrop, contains, place, repaint},
    world::{
        House, WorldMap, is_loaded_around,
        survey::{self, LEVELS, SIZE},
        tile_at,
    },
};

/// Карта лежит под всем остальным интерфейсом.
const MAP_Z: f32 = UI_Z - 4.0;
/// Карта едет на столько точек интерфейса в секунду.
const PAN_SPEED: f32 = 240.0;
/// Там, где героя ещё не было, усадьба видна сквозь сумерки.
const FOG_ALPHA: f32 = 0.62;
/// Дальше стольких тайлов от героя прежняя карта леса не показывается: картинка была бы слишком велика.
const FOREST_REACH: i32 = 1000;
/// Курсор находит дом, даже если не дотянул до него столько точек интерфейса.
const HOUSE_REACH: f32 = 2.0;
/// Сдвинули мышь дальше — значит, карту тянут, а не нажимают. Тоже в точках интерфейса.
const CLICK_REACH: f32 = 2.0;
/// Полоска пустоты вокруг увиденного.
const MARGIN: i32 = 6;

#[derive(Component)]
struct Root;

#[derive(Component)]
struct LandPicture;

#[derive(Component)]
struct FogPicture;

#[derive(Component)]
struct MarksPicture;

/// Одна картинка, но не другая: иначе система не смогла бы менять обе.
type Only<One, Other> = (With<One>, Without<Other>);

/// Открытая карта.
#[derive(Resource)]
struct Chart {
    view: View,
    /// Где лежит картинка земли, в точках карты.
    area: IRect,
    /// Картинка земли: у усадьбы их три, по числу размеров.
    land: [Handle<Image>; LEVELS],
    /// Кнопка рамки под курсором.
    hover: Option<Tool>,
    /// Дом под курсором: нажатие перенесёт к нему.
    house: Option<House>,
    /// Где нажали на карту, пока её не потянули.
    press: Option<Vec2>,
}

/// Герой уже стоит на новом месте, и карта ждёт, пока земля вокруг него загрузится.
#[derive(Resource)]
struct Travel;

/// Рисунки усадьбы в памяти видеокарты. Срубленное дерево их обновляет.
#[derive(Resource, Default)]
pub struct EstateImages(Option<[Handle<Image>; LEVELS]>);

impl EstateImages {
    /// Рисунок изменился: при следующем открытии карты он загрузится снова.
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

/// Кнопки, которыми карту приближают. Остальное, что нужно карте, — действия ходьбы.
pub fn uses(input: Input) -> bool {
    match input {
        Input::Key(key) => CLOSER.contains(&key) || FARTHER.contains(&key),
        Input::Pad(button) => button == PAD_CLOSER || button == PAD_FARTHER,
    }
}

const CLOSER: [KeyCode; 2] = [KeyCode::Equal, KeyCode::NumpadAdd];
const FARTHER: [KeyCode; 2] = [KeyCode::Minus, KeyCode::NumpadSubtract];
const PAD_CLOSER: GamepadButton = GamepadButton::RightTrigger;
const PAD_FARTHER: GamepadButton = GamepadButton::LeftTrigger;

pub struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EstateImages>()
            .init_resource::<Transition>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(OnEnter(GameState::Map), open)
            .add_systems(OnExit(GameState::Map), close)
            .add_systems(
                Update,
                (
                    toggle.run_if(in_state(GameState::Explore).or_else(in_state(GameState::Map))),
                    (use_buttons, use_mouse)
                        .run_if(in_state(GameState::Map).and_then(resource_exists::<Chart>)),
                    arrive.run_if(resource_exists::<Travel>),
                ),
            )
            // Рисунок усадьбы мог появиться, когда карта уже открыта.
            .add_systems(
                PreUpdate,
                open.run_if(in_state(GameState::Map).and_then(resource_added::<Estate>)),
            )
            .add_systems(
                PostUpdate,
                (show_land, show_marks)
                    .run_if(in_state(GameState::Map).and_then(resource_exists::<Chart>))
                    .after(CameraFollow),
            );
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let fog = images.add(fog_picture(&Fog::default()).into_image());
    let marks = Canvas::new(Screen::default().area());
    let marks = images.add(marks.into_sheet().into_image());
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn((
                Root,
                Transform::from_xyz(0.0, 0.0, MAP_Z),
                Visibility::Hidden,
            ))
            .with_children(|root| {
                root.spawn(backdrop('z', 0.0));
                root.spawn((LandPicture, Sprite::default(), Transform::default()));
                root.spawn((FogPicture, Sprite::from_image(fog), Transform::default()));
                root.spawn((
                    MarksPicture,
                    Sprite::from_image(marks),
                    Transform::default(),
                ));
            });
    });
}

/// Кнопка карты и `Esc`. Мини-карту можно и нажать.
fn toggle(
    controls: Controls,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    travel: Option<Res<Travel>>,
    mut next: ResMut<NextState<GameState>>,
) {
    // Там, куда перенёсся герой, земли ещё нет: мир покажет `arrive`.
    if travel.is_some() {
        return;
    }
    let state = *state.get();
    let is_open = state == GameState::Map;
    let clicked = !is_open
        && mouse.is_some_and(|mouse| mouse.just_pressed(MouseButton::Left))
        && window
            .and_then(|window| cursor_in_corner(&window, state, Corner::TopRight))
            .is_some_and(|point| contains(super::AREA, point));
    if clicked || controls.just_pressed(Action::Map) || (is_open && controls.back_pressed()) {
        next.set(if is_open {
            GameState::Explore
        } else {
            GameState::Map
        });
    }
}

/// Где лежит сама карта, в пикселях экрана: окно без полос рамки сверху и снизу.
fn room(window: &Window) -> UVec2 {
    let size = window.physical_size();
    let bars = 2 * BAR as u32 * Screen::new(size, GameState::Map).ui();
    UVec2::new(size.x, size.y.saturating_sub(bars).max(1))
}

pub(super) fn hint(key: &str) -> String {
    format!("{key} - закрыть   колесо - ближе   дом - перенестись")
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn open(
    mut commands: Commands,
    known: Known,
    player: Single<&Player>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut kept: ResMut<EstateImages>,
    mut images: ResMut<Assets<Image>>,
    root: Single<&mut Visibility, With<Root>>,
    fog: Single<(&mut Sprite, &mut Visibility), Only<FogPicture, Root>>,
) {
    let land = known.land();
    let hero = land.place(player.pixel_position());
    let (area, land_images) = match land {
        Land::Tiles(atlas) => {
            let (area, sheet) = forest(atlas, tile_at(player.pixel_position()));
            let image = images.add(sheet.into_image());
            (area, std::array::from_fn(|_| image.clone()))
        }
        Land::Estate(survey, _) => {
            if let Some(survey) = survey {
                kept.0.get_or_insert_with(|| {
                    let load = |level| images.add(survey.level(level).clone().into_image());
                    std::array::from_fn(load)
                });
            }
            let area = IRect::from_corners(IVec2::ZERO, SIZE);
            (area, kept.0.clone().unwrap_or_default())
        }
    };
    let (sprite, mut is_foggy) = fog.into_inner();
    *is_foggy = Visibility::Hidden;
    if let Land::Estate(_, fog) = land {
        *is_foggy = Visibility::Inherited;
        if let Some(mut image) = images.get_mut(&sprite.image) {
            repaint(&mut image, fog_picture(fog));
        }
    }
    let window = window.map_or(UVec2::new(1280, 720), |window| room(&window));
    commands.insert_resource(Chart {
        view: View::new(land.scales(window), area.as_rect(), window, hero),
        area,
        land: land_images,
        hover: None,
        house: None,
        press: None,
    });
    *root.into_inner() = Visibility::Inherited;
}

fn close(mut commands: Commands, mut root: Single<&mut Visibility, With<Root>>) {
    **root = Visibility::Hidden;
    commands.remove_resource::<Chart>();
    commands.remove_resource::<Travel>();
}

/// Открывает мир, когда вокруг нового места всё загрузилось.
fn arrive(player: Single<&Player>, map: Res<WorldMap>, mut transition: ResMut<Transition>) {
    if !transition.is_running() && is_loaded_around(&map, player.pixel_position()) {
        transition.start(GameState::Explore);
    }
}

/// Увиденный лес одной картинкой: где она лежит на карте и сама она. Стороны чётные.
fn forest(atlas: &Atlas, hero: IVec2) -> (IRect, PixelSheet) {
    let tiles = atlas.bounds(hero, FOREST_REACH).inflate(MARGIN);
    let size = (tiles.size() + 1) / 2 * 2;
    let low = IVec2::new(tiles.min.x, -tiles.max.y);
    let area = IRect::from_corners(low, low + size);
    let land = Land::Tiles(atlas);
    let rgba = (0..size.x * size.y).flat_map(|index| {
        let dot = low + IVec2::new(index % size.x, index / size.x);
        land.color(0, dot).unwrap_or([0; 4])
    });
    let sheet = PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba: rgba.collect(),
    };
    (area, sheet)
}

fn fog_picture(fog: &Fog) -> PixelSheet {
    let [red, green, blue, _] = palette::rgba('z').expect("цвет ночи есть в палитре");
    let dusk = palette::overlay([red, green, blue], FOG_ALPHA);
    // За краем усадьбы туман не нужен: там и так ночь, и был бы виден его прямой угол.
    let cells = fog.cells().enumerate().map(|(index, is_open)| {
        let cell = IVec2::new(index as i32 % FOG_SIZE.x, index as i32 / FOG_SIZE.x);
        let middle = (cell.as_vec2() + 0.5) * FOG_CELL as f32;
        is_open || survey::is_beyond(middle)
    });
    PixelSheet {
        width: FOG_SIZE.x as usize,
        height: FOG_SIZE.y as usize,
        rgba: cells
            .flat_map(|is_clear| if is_clear { [0; 4] } else { dusk })
            .collect(),
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_buttons(
    time: Res<Time>,
    controls: Controls,
    keyboard: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    screen: Res<Screen>,
    known: Known,
    player: Single<&Player>,
    mut chart: ResMut<Chart>,
) {
    let way = controls.direction() * Vec2::new(1.0, -1.0);
    if way != Vec2::ZERO {
        let points = way * PAN_SPEED * time.delta_secs();
        chart.view.pan(points * screen.ui() as f32);
    }
    let pressed = |button| gamepads.iter().any(|pad| pad.just_pressed(button));
    let closer = keyboard.any_just_pressed(CLOSER) || pressed(PAD_CLOSER);
    if closer || keyboard.any_just_pressed(FARTHER) || pressed(PAD_FARTHER) {
        let hero = known.land().place(player.pixel_position());
        chart.view.zoom_to(closer, hero);
    }
}

/// Колесо приближает то, что под курсором, с зажатой кнопкой карту тянут, а нажатие на дом
/// переносит к нему героя. На рамке — крестик и масштаб.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    known: Known,
    travel: Option<Res<Travel>>,
    mut player: Single<&mut Player>,
    mut chart: ResMut<Chart>,
    mut next: ResMut<NextState<GameState>>,
    mut last: Local<Option<Vec2>>,
    mut commands: Commands,
) {
    let Some(window) = window else {
        return;
    };
    let size = room(&window);
    if chart.view.window() != size {
        chart.view.fit(known.land().scales(size), size);
    }
    if travel.is_some() {
        return;
    }
    let point = window.physical_cursor_position();
    let window = window.physical_size();
    let point = point.map(|point| point - (window / 2).as_vec2());
    let screen = Screen::new(window, GameState::Map);
    let tool = point.and_then(|point| {
        let point = (point / screen.ui() as f32).floor() + UI_SIZE.as_vec2() / 2.0;
        Tool::at(point.as_ivec2(), screen.area())
    });
    if chart.hover != tool {
        chart.hover = tool;
    }
    if let Some(tool) = tool
        && mouse.just_pressed(MouseButton::Left)
    {
        let hero = known.land().place(player.pixel_position());
        match tool {
            Tool::Close => next.set(GameState::Explore),
            Tool::Closer | Tool::Farther => chart.view.zoom_to(tool == Tool::Closer, hero),
        }
    }
    let ui = screen.ui() as f32;
    // Полосы рамки — не карта.
    let on_map = point.filter(|point| tool.is_none() && 2.0 * point.y.abs() < size.y as f32);
    let house = on_map.filter(|_| known.is_estate.is_some());
    let house = house.and_then(|point| {
        let gap = HOUSE_REACH * ui / chart.view.scale().zoom();
        House::near(chart.view.under(point), gap)
    });
    if chart.house != house {
        chart.house = house;
    }
    if mouse.just_pressed(MouseButton::Left) {
        chart.press = on_map;
    }
    if let (Some(from), Some(to)) = (chart.press, point)
        && from.distance(to) > CLICK_REACH * ui
    {
        chart.press = None;
    }
    if mouse.just_released(MouseButton::Left)
        && chart.press.take().is_some()
        && let Some(door) = house.and_then(House::door)
    {
        player.place(door);
        commands.insert_resource(Travel);
        return;
    }
    if let (Some(from), Some(to)) = (*last, point)
        && from != to
        && mouse.pressed(MouseButton::Left)
        && !mouse.just_pressed(MouseButton::Left)
    {
        chart.view.pan(from - to);
    }
    *last = point;
    if scroll.delta.y != 0.0 {
        let point = point.unwrap_or_default();
        chart.view.zoom(scroll.delta.y > 0.0, point);
    }
}

fn show_land(
    chart: Res<Chart>,
    screen: Res<Screen>,
    mut land: Single<(&mut Sprite, &mut Transform), Only<LandPicture, FogPicture>>,
    mut fog: Single<(&mut Sprite, &mut Transform), Only<FogPicture, LandPicture>>,
) {
    let scale = chart.view.scale();
    let ui = screen.ui() as f32;
    // Левый верхний угол встаёт на целый пиксель экрана.
    let low = chart.view.on_screen(chart.area.min.as_vec2());
    let put = |sprite: &mut Sprite, transform: &mut Transform, size: Vec2, z: f32| {
        let middle = (low + size / 2.0) / ui;
        sprite.custom_size = Some(size / ui);
        *transform = Transform::from_xyz(middle.x, -middle.y, z);
    };
    let size = chart.area.size().as_vec2() * scale.zoom();
    let (sprite, transform) = &mut *land;
    let image = &chart.land[scale.level];
    if sprite.image != *image {
        sprite.image = image.clone();
    }
    put(sprite, transform, size, 0.1);
    let (sprite, transform) = &mut *fog;
    let size = (FOG_SIZE * FOG_CELL).as_vec2() * scale.zoom();
    put(sprite, transform, size, 0.2);
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn show_marks(
    chart: Res<Chart>,
    screen: Res<Screen>,
    shown: Shown,
    bindings: Res<Bindings>,
    wakes: Res<Wakes>,
    map: Res<WorldMap>,
    travel: Option<Res<Travel>>,
    mut marks: Single<(&mut Sprite, &mut Transform), With<MarksPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let land = shown.known.land();
    let key = key_label(bindings.key(Action::Map)).unwrap_or("ESC");
    let hint = match travel {
        Some(_) => "Переносимся...".into(),
        None => hint(key),
    };
    let scene = Scene {
        view: &chart.view,
        screen: &screen,
        land,
        hero: land.place(shown.player.pixel_position()),
        facing: land.way(shown.player.facing()),
        start: land.place(map.start_position()),
        guide: shown.guide(&map, &wakes),
        hint: &hint,
        hover: chart.hover,
        house: chart.house.map(House::corners),
    };
    let canvas = scene.draw(wakes.pins().chain(shown.found()));
    let area = canvas.area();
    let (sprite, transform) = &mut *marks;
    sprite.custom_size = Some(area.size().as_vec2());
    **transform = place(area, 0.3);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        repaint(&mut image, canvas.into_sheet());
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{
        art::GameArt,
        items::ItemsPlugin,
        minimap::MinimapPlugin,
        player::PlayerPlugin,
        state::StatePlugin,
        world::{Ramon, drawn_map::parse, estate_around, on_screen, plan_at, survey::landmarks},
    };

    /// Открытая карта усадьбы. Вокруг героя ничего не загружено.
    fn open_map() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .init_resource::<Time<bevy_seedling::prelude::Audio>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(parse(&["@......."]))
            .insert_resource(crate::phrases::Phrases::built_in())
            .init_resource::<Assets<Image>>()
            .insert_resource(GameArt::default())
            .add_plugins((PlayerPlugin, ItemsPlugin, MinimapPlugin));
        let world = app.world_mut();
        world.spawn((UiCamera, Transform::default(), Visibility::default()));
        world.spawn((Window::default(), PrimaryWindow));
        app.update();
        for state in [GameState::Menu, GameState::Map] {
            let world = app.world_mut();
            world.resource_mut::<NextState<GameState>>().set(state);
            app.update();
            // Позже экрана загрузки: рисунок усадьбы здесь не нужен.
            app.insert_resource(Ramon);
        }
        app
    }

    fn move_to(app: &mut App, place: Vec2) {
        let point = app.world().resource::<Chart>().view.on_screen(place);
        let world = app.world_mut();
        let mut windows = world.query::<&mut Window>();
        let mut window = windows.single_mut(world).unwrap();
        let middle = (window.physical_size() / 2).as_vec2();
        window.set_physical_cursor_position(Some((middle + point).as_dvec2()));
    }

    /// Нажимает в одном месте карты и отпускает в другом.
    fn press(app: &mut App, from: Vec2, to: Vec2) {
        move_to(app, from);
        let button = MouseButton::Left;
        let mouse = |app: &mut App, change: fn(&mut ButtonInput<MouseButton>, MouseButton)| {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            change(&mut mouse, button);
        };
        mouse(app, |mouse, button| mouse.press(button));
        app.update();
        mouse(app, |_, _| {});
        move_to(app, to);
        app.update();
        mouse(app, |mouse, button| mouse.release(button));
        app.update();
        mouse(app, |_, _| {});
    }

    fn hero(app: &mut App) -> Vec2 {
        let world = app.world_mut();
        let mut players = world.query::<&Player>();
        players.single(world).unwrap().ground()
    }

    #[test]
    fn press_on_a_house_carries_the_hero_and_the_map_waits_for_the_land() {
        let mut app = open_map();
        let (palace, _) = landmarks()[0];
        let before = hero(&mut app);

        // Карту потянули за дворец: это не нажатие.
        press(&mut app, palace, palace + Vec2::X * 200.0);
        assert_eq!(hero(&mut app), before);
        // Там, где домов нет, ничего не происходит.
        let lawn = survey::place(on_screen(Vec2::new(136.0, -400.0)));
        assert_eq!(House::near(lawn, 20.0), None);
        press(&mut app, lawn, lawn);
        assert_eq!(hero(&mut app), before);

        press(&mut app, palace, palace);
        let after = hero(&mut app);
        assert_ne!(after, before);
        assert!(
            House::near(survey::place(after), 40.0).is_some(),
            "{}",
            plan_at(after)
        );

        // Земли под героем ещё нет: карту не закрыть.
        let world = app.world_mut();
        let mut keyboard = world.resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::KeyM);
        app.update();
        app.update();
        let state = *app.world().resource::<State<GameState>>().get();
        assert_eq!(state, GameState::Map);
        assert!(!app.world().resource::<Transition>().is_running());

        let mut map = app.world_mut().resource_mut::<WorldMap>();
        estate_around(&mut map, after);
        app.update();
        assert!(app.world().resource::<Transition>().is_running());
        assert!(
            !app.world()
                .resource::<WorldMap>()
                .is_rect_blocked(Rect::from_center_half_size(
                    after + Vec2::Y,
                    Vec2::new(5.0, 3.0)
                ))
        );
    }
}
