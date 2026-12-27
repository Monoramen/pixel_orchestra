//! Большая карта на экране: открывается на `M`, её двигают, приближают и закрывают.
//!
//! Земля и туман — спрайты, растянутые в целое число раз: видеокарта двигает их сама.
//! Значки и подписи рисуются точками интерфейса поверх них.

use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*, window::PrimaryWindow};

use super::{
    Estate, Known, Shown,
    atlas::Atlas,
    chart::{Scene, View},
    land::{FOG_CELL, FOG_SIDE, Fog, Land},
};
use crate::{
    art::{palette, pixels::PixelSheet},
    camera::{CameraFollow, Corner, Screen, UiCamera, cursor_in_corner},
    controls::{Action, Bindings, Controls, Input, key_label},
    items::Wakes,
    player::Player,
    state::GameState,
    ui::{Canvas, UI_Z, backdrop, contains, place, repaint},
    world::{
        WorldMap,
        survey::{self, LEVELS, SIDE},
        tile_at,
    },
};

/// Карта лежит под кнопками сетки и прибора: они работают и здесь.
const MAP_Z: f32 = UI_Z - 4.0;
/// Карта едет на столько точек интерфейса в секунду.
const PAN_SPEED: f32 = 240.0;
/// Там, где героя ещё не было, усадьба видна сквозь сумерки.
const FOG_ALPHA: f32 = 0.62;
/// Дальше стольких тайлов от героя прежняя карта леса не показывается: картинка была бы слишком велика.
const FOREST_REACH: i32 = 1000;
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
}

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
    mut next: ResMut<NextState<GameState>>,
) {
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

fn window_size(window: &Window) -> UVec2 {
    window.physical_size()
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
            let area = IRect::new(0, 0, SIDE, SIDE);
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
    let window = window.map_or(UVec2::new(1280, 720), |window| window_size(&window));
    commands.insert_resource(Chart {
        view: View::new(land.scales(window), area.as_rect(), window, hero),
        area,
        land: land_images,
    });
    *root.into_inner() = Visibility::Inherited;
}

fn close(mut commands: Commands, mut root: Single<&mut Visibility, With<Root>>) {
    **root = Visibility::Hidden;
    commands.remove_resource::<Chart>();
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
        let cell = IVec2::new(index as i32 % FOG_SIDE, index as i32 / FOG_SIDE);
        let middle = (cell.as_vec2() + 0.5) * FOG_CELL as f32;
        is_open || survey::is_beyond(middle)
    });
    PixelSheet {
        width: FOG_SIDE as usize,
        height: FOG_SIDE as usize,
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

/// Колесо приближает то, что под курсором, а с зажатой кнопкой карту тянут.
fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    known: Known,
    mut chart: ResMut<Chart>,
    mut last: Local<Option<Vec2>>,
) {
    let Some(window) = window else {
        return;
    };
    let size = window_size(&window);
    if chart.view.window() != size {
        chart.view.fit(known.land().scales(size), size);
    }
    let point = window.physical_cursor_position();
    let point = point.map(|point| point - (size / 2).as_vec2());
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
    let size = Vec2::splat((FOG_SIDE * FOG_CELL) as f32 * scale.zoom());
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
    mut marks: Single<(&mut Sprite, &mut Transform), With<MarksPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let land = shown.known.land();
    let key = key_label(bindings.key(Action::Map)).unwrap_or("ESC");
    let hint = format!("{key} - ЗАКРЫТЬ   КОЛЕСО - БЛИЖЕ И ДАЛЬШЕ");
    let scene = Scene {
        view: &chart.view,
        screen: &screen,
        land,
        hero: land.place(shown.player.pixel_position()),
        facing: land.way(shown.player.facing()),
        start: land.place(map.start_position()),
        guide: shown.guide(&map, &wakes),
        hint: &hint,
    };
    let canvas = scene.draw(wakes.pins());
    let area = canvas.area();
    let (sprite, transform) = &mut *marks;
    sprite.custom_size = Some(area.size().as_vec2());
    **transform = place(area, 0.3);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        repaint(&mut image, canvas.into_sheet());
    }
}
