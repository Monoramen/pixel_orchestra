//! Пиксельные камеры. Мир рисуется в холст 960×540, холст целочисленно растягивается на всё окно,
//! а лишнее по краям обрезается. Интерфейс снимает отдельная камера: у него свой размер точки.

use bevy::{
    app::{HierarchyPropagatePlugin, Propagate},
    camera::{ImageRenderTarget, RenderTarget, visibility::RenderLayers},
    math::IRect,
    prelude::*,
    render::render_resource::TextureFormat,
    window::{PrimaryWindow, WindowMode},
};

use crate::{
    art::{GameArt, style::Style},
    player::Player,
    state::GameState,
};

/// Сколько точек мира помещается на холсте. Видна середина: сколько именно, решает размер окна.
pub const VIEW_SIZE: UVec2 = UVec2::new(960, 540);
/// Точки интерфейса: на столько рассчитаны все панели и меню. Окно показывает больше, см. [`Screen::area`].
pub const UI_SIZE: UVec2 = UVec2::new(320, 180);
/// Окно, если игра не на весь экран.
pub const WINDOW_SIZE: UVec2 = UVec2::new(1280, 720);
/// Меньше окно не сделать: точке интерфейса нужно хотя бы два пикселя экрана.
pub const MIN_WINDOW_SIZE: UVec2 = UVec2::new(640, 360);

/// У варианта 2 на точку мира приходится 2×2 своих, поэтому мельче мир не показываем.
const MIN_WORLD_SCALE: u32 = 2;
/// Мельче надписи не прочитать.
const MIN_UI_SCALE: u32 = 2;
/// Панели заняты сеткой и прибором, их середина левее середины холста на столько точек:
/// справа место кнопок в углу.
const PANEL_ASIDE: i32 = 14;

/// Слой, на котором лежит только готовый холст.
const CANVAS_LAYER: RenderLayers = RenderLayers::layer(1);
/// Слой интерфейса. Его получают все потомки [`UiCamera`].
const UI_LAYER: RenderLayers = RenderLayers::layer(2);

/// Камера, которая снимает мир в холст.
#[derive(Component)]
pub struct WorldCamera;

/// На сколько точек мира камера поднята над героем: на концерте виден весь фасад.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct Lift(pub f32);

/// Камера интерфейса, он состоит из её потомков.
#[derive(Component)]
pub struct UiCamera;

/// Камера, которая показывает холст в окне.
#[derive(Component)]
struct ScreenCamera;

/// Камера встала над героем. Всё, что зависит от её места, идёт после.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraFollow;

#[derive(Component)]
struct Canvas;

/// Холсты всех стилей: 960×540 и вдвое плотнее.
#[derive(Resource)]
struct Canvases([Handle<Image>; Style::ALL.len()]);

/// Игра на весь экран или в окне. Переключают `F11` и настройки.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullScreen(pub bool);

impl Default for FullScreen {
    fn default() -> Self {
        Self(true)
    }
}

/// Край окна, к которому прижаты потомки. Места у них обычные, из [`UI_SIZE`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub enum Corner {
    TopLeft,
    TopRight,
    Bottom,
    /// Не край, а место сетки и прибора: они отходят к середине окна, если кнопкам в углу хватает места.
    Panel,
}

impl Corner {
    /// Куда сдвигаться, ось Y вниз.
    fn way(self) -> IVec2 {
        match self {
            Self::TopLeft => IVec2::new(-1, -1),
            Self::TopRight => IVec2::new(1, -1),
            Self::Bottom => IVec2::new(0, 1),
            Self::Panel => IVec2::X,
        }
    }
}

/// Как мир и интерфейс лежат в окне. Считается в физических пикселях экрана,
/// иначе при масштабе Windows 125 % или 150 % пиксели игры станут неровными.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    window: UVec2,
    /// Пикселей экрана в точке мира.
    world: u32,
    /// Пикселей экрана в точке интерфейса.
    ui: u32,
}

impl Default for Screen {
    fn default() -> Self {
        Self::new(UI_SIZE, GameState::default())
    }
}

impl Screen {
    /// Меню и панели занимают две трети окна, а на прогулке интерфейс ещё мельче и стоит по углам.
    pub fn new(window: UVec2, state: GameState) -> Self {
        let world = window.x.div_ceil(VIEW_SIZE.x);
        let world = world
            .max(window.y.div_ceil(VIEW_SIZE.y))
            .max(MIN_WORLD_SCALE);
        let whole = (window / UI_SIZE).min_element().max(1);
        let ui = if state == GameState::Explore {
            whole.div_ceil(2)
        } else {
            // Две трети с округлением до ближайшего.
            (2 * whole + 1) / 3
        };
        let ui = ui.max(MIN_UI_SCALE).min(whole);
        Self { window, world, ui }
    }

    /// На сколько точек интерфейса край окна дальше края [`UI_SIZE`], ось Y вниз.
    pub fn shift(&self, corner: Corner) -> IVec2 {
        let spare = (self.window / self.ui).saturating_sub(UI_SIZE) / 2;
        let mut spare = spare.as_ivec2();
        if corner == Corner::Panel {
            spare.x = spare.x.min(PANEL_ASIDE);
        }
        spare * corner.way()
    }

    /// Все точки интерфейса, которые видны в окне, даже частично. Середина та же, что у [`UI_SIZE`].
    pub fn area(&self) -> IRect {
        let half = self.window.map(|side| side.div_ceil(2).div_ceil(self.ui));
        let half = half.max(UI_SIZE / 2).as_ivec2();
        let middle = (UI_SIZE / 2).as_ivec2();
        IRect::from_corners(middle - half, middle + half)
    }

    /// Размер окна в физических пикселях.
    pub fn window(&self) -> UVec2 {
        self.window
    }

    /// Пикселей экрана в точке интерфейса.
    pub fn ui(&self) -> u32 {
        self.ui
    }

    /// Сколько пикселей картинки рисовать в точке интерфейса. Картинку крупнее растягивает видеокарта,
    /// и непременно целое число раз: иначе буквы станут неровными.
    pub fn density(&self) -> i32 {
        let whole = (1..=crate::ui::DENSEST as u32).rev();
        let mut whole = whole.filter(|unit| self.ui.is_multiple_of(*unit));
        match whole.next() {
            // Семь пикселей поровну не разделить: пусть лучше буквы будут неровными, чем грубыми.
            None | Some(1) => self.ui.min(crate::ui::DENSEST as u32) as i32,
            Some(unit) => unit as i32,
        }
    }

    /// Расстояние в мире — в точках интерфейса.
    pub fn from_world(&self, distance: Vec2) -> Vec2 {
        distance * self.world as f32 / self.ui as f32
    }

    /// Во сколько раз растянуть картинку размером с [`UI_SIZE`], чтобы она закрыла всё окно.
    pub fn cover(&self) -> f32 {
        let whole = self.window.x.div_ceil(UI_SIZE.x);
        let whole = whole.max(self.window.y.div_ceil(UI_SIZE.y));
        whole as f32 / self.ui as f32
    }

    /// Точка интерфейса под точкой окна, которая задана в физических пикселях от левого верхнего угла.
    fn ui_point(&self, point: Vec2) -> IVec2 {
        let corner = (self.window / 2).as_vec2() - (UI_SIZE / 2 * self.ui).as_vec2();
        ((point - corner) / self.ui as f32).floor().as_ivec2()
    }
}

/// Точка меню под курсором мыши. Бывает и за краем [`UI_SIZE`]: окно показывает больше.
pub fn cursor_on_canvas(window: &Window) -> Option<IVec2> {
    let screen = Screen::new(window.physical_size(), GameState::Menu);
    Some(screen.ui_point(window.physical_cursor_position()?))
}

/// Точка под курсором мыши для кнопок, прижатых к краю `corner`.
pub fn cursor_in_corner(window: &Window, state: GameState, corner: Corner) -> Option<IVec2> {
    let screen = Screen::new(window.physical_size(), state);
    let point = screen.ui_point(window.physical_cursor_position()?);
    Some(point - screen.shift(corner))
}

/// Крошечный сдвиг холста в физических пикселях. При нечётном увеличении середина пикселя экрана
/// попадала бы ровно на границу точек плотного холста, и они выходили бы неровными.
const OFF_THE_EDGE: f32 = 0.1;

pub struct PixelCameraPlugin;

impl Plugin for PixelCameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FullScreen>();
        // Окна на экране ещё нет: оно сразу появится таким, каким было в прошлый раз.
        let full = *app.world().resource::<FullScreen>();
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
        for mut window in windows.iter_mut(world) {
            window.mode = mode(full, MonitorSelection::Primary);
        }
        app.init_resource::<Screen>()
            .init_resource::<Lift>()
            .add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate))
            .add_systems(Startup, spawn_cameras)
            .add_systems(
                Update,
                (
                    toggle_full_screen,
                    change_window.run_if(resource_changed::<FullScreen>),
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                (
                    change_canvas.run_if(resource_exists_and_changed::<GameArt>),
                    (fit_to_window, pin_corners).chain(),
                    follow_player.run_if(not(in_state(GameState::Loading))),
                )
                    .in_set(CameraFollow)
                    .before(TransformSystems::Propagate),
            );
    }
}

fn mode(full: FullScreen, monitor: MonitorSelection) -> WindowMode {
    if full.0 {
        WindowMode::BorderlessFullscreen(monitor)
    } else {
        WindowMode::Windowed
    }
}

fn toggle_full_screen(keyboard: Res<ButtonInput<KeyCode>>, mut full: ResMut<FullScreen>) {
    if keyboard.just_pressed(KeyCode::F11) {
        full.0 = !full.0;
    }
}

fn change_window(full: Res<FullScreen>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    // При запуске окно уже такое, как нужно.
    if full.0 == (window.mode != WindowMode::Windowed) {
        return;
    }
    window.mode = mode(*full, MonitorSelection::Current);
    if !full.0 {
        window
            .resolution
            .set_physical_resolution(WINDOW_SIZE.x, WINDOW_SIZE.y);
    }
}

fn spawn_cameras(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let canvases = Style::ALL.map(|style| {
        let size = VIEW_SIZE * style.detail() as u32;
        let format = TextureFormat::Rgba8UnormSrgb;
        images.add(Image::new_target_texture(size.x, size.y, format, None))
    });
    let canvas = canvases[Style::Classic as usize].clone();
    commands.insert_resource(Canvases(canvases));

    commands.spawn((
        WorldCamera,
        Camera2d,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderTarget::Image(canvas.clone().into()),
        Msaa::Off,
    ));
    let sprite = Sprite {
        custom_size: Some(VIEW_SIZE.as_vec2()),
        ..Sprite::from_image(canvas)
    };
    commands.spawn((Canvas, sprite, CANVAS_LAYER));
    commands.spawn((
        ScreenCamera,
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        Msaa::Off,
        CANVAS_LAYER,
    ));
    commands.spawn((
        UiCamera,
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Msaa::Off,
        Propagate(UI_LAYER),
    ));
}

/// Снимает мир в холст нужной плотности. Точек мира в кадре столько же.
fn change_canvas(
    art: Res<GameArt>,
    canvases: Res<Canvases>,
    camera: Single<(&mut RenderTarget, &mut Projection), With<WorldCamera>>,
    mut canvas: Single<&mut Sprite, With<Canvas>>,
) {
    let image = &canvases.0[art.style as usize];
    if canvas.image == *image {
        return;
    }
    canvas.image = image.clone();
    let (mut target, mut projection) = camera.into_inner();
    *target = RenderTarget::Image(ImageRenderTarget {
        handle: image.clone(),
        scale_factor: art.style.detail() as f32,
    });
    // Замену холста камера замечает только вместе с изменением проекции.
    projection.set_changed();
}

/// Где в окне середина картинки, от 0 до 1. При нечётном размере окна его центр попадает
/// между пикселями экрана, а середина картинки должна лежать ровно на границе пикселя. Ось Y вверх.
fn middle(window: UVec2) -> Vec2 {
    let below = UVec2::new(window.x / 2, window.y.div_ceil(2));
    below.as_vec2() / window.max(UVec2::ONE).as_vec2()
}

type OnScreen<'w, 's, T, Other> =
    Single<'w, 's, &'static mut Projection, (With<T>, Without<Other>, Without<WorldCamera>)>;

fn fit_to_window(
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    mut screen: ResMut<Screen>,
    mut world: OnScreen<ScreenCamera, UiCamera>,
    mut ui: OnScreen<UiCamera, ScreenCamera>,
    canvas: Single<(&mut Transform, &Sprite), With<Canvas>>,
    canvases: Res<Canvases>,
) {
    let size = window.physical_size();
    screen.set_if_neq(Screen::new(size, *state.get()));
    let middle = middle(size);
    let scale = |pixels: u32| window.scale_factor() / pixels as f32;
    fit(&mut world, scale(screen.world), middle);
    fit(&mut ui, scale(screen.ui), middle);

    let (mut canvas, sprite) = canvas.into_inner();
    let is_dense = sprite.image == canvases.0[Style::Painted as usize];
    let shift = if is_dense { OFF_THE_EDGE } else { 0.0 } / screen.world as f32;
    canvas.set_if_neq(Transform::from_xyz(shift, shift, 0.0));
}

/// `scale` — точек картинки в логическом пикселе окна.
fn fit(projection: &mut Mut<Projection>, scale: f32, middle: Vec2) {
    if let Projection::Orthographic(current) = &**projection
        && (current.scale != scale || current.viewport_origin != middle)
        && let Projection::Orthographic(changed) = &mut **projection
    {
        changed.scale = scale;
        changed.viewport_origin = middle;
    }
}

fn pin_corners(screen: Res<Screen>, mut corners: Query<(&Corner, &mut Transform)>) {
    for (corner, mut transform) in &mut corners {
        let shift = screen.shift(*corner).as_vec2();
        transform.set_if_neq(Transform::from_xyz(shift.x, -shift.y, 0.0));
    }
}

/// Держит игрока в центре: у мира нет края.
fn follow_player(
    player: Single<&Player>,
    lift: Res<Lift>,
    mut camera: Single<&mut Transform, With<WorldCamera>>,
) {
    let place = player.pixel_position() + Vec2::Y * lift.0.round();
    camera.translation = place.extend(camera.translation.z);
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [UVec2; 9] = [
        MIN_WINDOW_SIZE,
        WINDOW_SIZE,
        UVec2::new(1366, 768),
        UVec2::new(1920, 1009),
        UVec2::new(1920, 1080),
        UVec2::new(2560, 1440),
        UVec2::new(3440, 1440),
        UVec2::new(3840, 2160),
        UVec2::new(901, 1333),
    ];

    #[test]
    fn window_follows_both_the_key_and_the_settings() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(FullScreen(false))
            .add_systems(
                Update,
                (
                    toggle_full_screen,
                    change_window.run_if(resource_changed::<FullScreen>),
                )
                    .chain(),
            );
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow));
        let window = window.id();
        let is_full = |app: &App| {
            let window = app.world().get::<Window>(window).unwrap();
            window.mode != WindowMode::Windowed
        };
        app.update();
        assert!(!is_full(&app));
        app.world_mut().resource_mut::<FullScreen>().0 = true;
        app.update();
        assert!(is_full(&app), "из настроек");
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::F11);
        app.update();
        assert!(!is_full(&app), "клавишей");
        let window = app.world().get::<Window>(window).unwrap();
        assert_eq!(window.physical_size(), WINDOW_SIZE);
    }

    #[test]
    fn world_covers_the_whole_window() {
        for window in WINDOWS {
            let screen = Screen::new(window, GameState::Explore);
            assert!(
                (VIEW_SIZE * screen.world).cmpge(window).all(),
                "{window}: {screen:?}"
            );
        }
        // На обычном мониторе холст виден целиком.
        let screen = Screen::new(UVec2::new(1920, 1080), GameState::Explore);
        assert_eq!((screen.world, screen.ui), (2, 3));
    }

    #[test]
    fn interface_fits_the_window_and_is_smaller_on_a_walk() {
        for window in WINDOWS {
            let walk = Screen::new(window, GameState::Explore);
            let menu = Screen::new(window, GameState::Menu);
            assert!((UI_SIZE * menu.ui).cmple(window).all(), "{window}");
            assert!(walk.ui <= menu.ui, "{window}");
            for screen in [walk, menu] {
                let covered = UI_SIZE.as_vec2() * screen.cover() * screen.ui as f32;
                assert!(covered.cmpge(window.as_vec2()).all(), "{window}");
            }
        }
        for (height, menu, walk) in [
            (360, 2, 2),
            (720, 3, 2),
            (1080, 4, 3),
            (1440, 5, 4),
            (2160, 8, 6),
        ] {
            let window = UVec2::new(height * 16 / 9, height);
            let scale = |state| Screen::new(window, state).ui;
            assert_eq!(
                (scale(GameState::Menu), scale(GameState::Explore)),
                (menu, walk)
            );
        }
    }

    #[test]
    fn visible_area_covers_the_window_and_has_nothing_extra() {
        for window in WINDOWS {
            for state in [GameState::Explore, GameState::Menu] {
                let screen = Screen::new(window, state);
                let size = screen.area().size().as_uvec2();
                assert_eq!(size % 2, UVec2::ZERO);
                assert!((size * screen.ui).cmpge(window).all(), "{window}");
                let extra = (size * screen.ui).saturating_sub(window);
                assert!(extra.max_element() <= 2 * screen.ui + 1, "{window}");
            }
        }
    }

    #[test]
    fn panel_moves_to_the_middle_but_never_reaches_the_buttons() {
        for window in WINDOWS {
            let screen = Screen::new(window, GameState::Sequencer);
            let panel = screen.shift(Corner::Panel);
            assert!(panel.x <= screen.shift(Corner::TopRight).x && panel.y == 0);
        }
    }

    #[test]
    fn corners_stay_inside_the_window() {
        for window in WINDOWS {
            let screen = Screen::new(window, GameState::Explore);
            let half = (UI_SIZE / 2).as_ivec2();
            for corner in [Corner::TopLeft, Corner::TopRight, Corner::Bottom] {
                let edge = (screen.shift(corner) + half * corner.way()) * screen.ui as i32;
                let far = (window / 2).as_ivec2() - edge.abs();
                assert!(far.min_element() >= 0, "{window}, {corner:?}");
                let gaps = far.cmplt(IVec2::splat(2 * screen.ui as i32));
                assert!(gaps.y && (gaps.x || corner == Corner::Bottom), "{window}");
            }
        }
    }

    #[test]
    fn picture_starts_exactly_at_a_pixel_of_the_screen() {
        for window in [UVec2::new(1281, 721), UVec2::new(1366, 767)] {
            let pixels = middle(window) * window.as_vec2();
            assert!((pixels - pixels.round()).abs().max_element() < 0.001);
        }
    }

    #[test]
    fn cursor_is_mapped_to_points_of_the_interface() {
        let screen = Screen::new(UVec2::new(1300, 720), GameState::Menu);
        let at = |x, y| screen.ui_point(Vec2::new(x, y));
        // Холст 320×180 по три пикселя стоит посередине окна.
        assert_eq!(at(170.0, 90.0), IVec2::ZERO);
        assert_eq!(at(1129.0, 629.0), IVec2::new(319, 179));
        assert_eq!(at(169.0, 100.0).x, -1);
        assert_eq!(at(1130.0, 100.0).x, 320);
    }

    #[test]
    fn corner_of_the_window_is_the_corner_of_the_pinned_picture() {
        let screen = Screen::new(UVec2::new(1920, 1080), GameState::Explore);
        let right = screen.ui_point(Vec2::new(1919.0, 0.0)) - screen.shift(Corner::TopRight);
        assert_eq!(right, IVec2::new(319, 0));
        let left = screen.ui_point(Vec2::ZERO) - screen.shift(Corner::TopLeft);
        assert_eq!(left, IVec2::ZERO);
    }
}
