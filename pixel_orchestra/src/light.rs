//! Тёплый вечер: мир чуть притемнён, а вокруг фонарей, предметов и героя светло.
//!
//! Облака и солнце — тоже этот слой: тень облака — обычный вечер, а в просветах теплее и светлее.
//!
//! Темнота — одна полупрозрачная картинка размером с холст. У каждой ступени свой цвет:
//! свет гаснет через оранжевый и бурый. Соседние ступени смешаны узором 4×4.

mod hour;

use std::sync::LazyLock;

use bevy::prelude::*;

use crate::{
    art::{GameArt, band_area, in_bands, layer, palette::overlay, pixels::dither, style::Style},
    camera::{CameraFollow, VIEW_SIZE, WorldCamera},
    state::GameState,
    weather::{Daylight, Shade, Sky},
    world::FLAME,
};

pub use hour::{Daytime, Hour};

/// Выше всего мира, ниже интерфейса.
pub const LIGHT_Z: f32 = 98.0;

/// Цвет и непрозрачность от ночи до места у самого огня, как в `docs/STYLE.md`.
const LEVELS: [([u8; 3], f32); 5] = [
    ([0x18, 0x10, 0x44], 0.50),
    ([0x3e, 0x12, 0x34], 0.36),
    ([0x8c, 0x2c, 0x14], 0.20),
    ([0xec, 0x74, 0x28], 0.13),
    ([0xff, 0xcc, 0x68], 0.13),
];
/// То же на краю облака, на солнце и в луче.
const EDGE_LEVELS: [([u8; 3], f32); 5] = [
    ([0x24, 0x14, 0x48], 0.36),
    ([0x40, 0x16, 0x38], 0.28),
    ([0x8c, 0x30, 0x18], 0.18),
    ([0xec, 0x74, 0x28], 0.13),
    ([0xff, 0xcc, 0x68], 0.13),
];
const SUN_LEVELS: [([u8; 3], f32); 5] = [
    ([0x50, 0x28, 0x3c], 0.20),
    ([0x6c, 0x34, 0x30], 0.18),
    ([0xa0, 0x4c, 0x24], 0.15),
    ([0xec, 0x84, 0x38], 0.13),
    ([0xff, 0xcc, 0x68], 0.13),
];
const RAY_LEVELS: [([u8; 3], f32); 5] = [
    ([0xd8, 0x90, 0x50], 0.14),
    ([0xdc, 0x94, 0x50], 0.14),
    ([0xe0, 0x98, 0x50], 0.14),
    ([0xf0, 0xa0, 0x50], 0.14),
    ([0xff, 0xcc, 0x68], 0.15),
];
/// Ступени темноты от середины экрана к краям и сколько добавляет каждая.
const EDGES: usize = 4;
const EDGE_ALPHA: f32 = 0.05;
/// Какую часть ступени занимает переходный узор.
const DITHER: f32 = 0.45;
/// Сколько секунд держится одна сила огня.
const FLICKER_SECONDS: f32 = 0.35;

/// Источник света. Место берётся из `Transform` с поправкой `offset`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    radius: f32,
    /// Самая яркая ступень от 0 до 1.
    power: f32,
    offset: Vec2,
    flickers: bool,
    /// Куда светит фара, как в [`Light`]. У остальных ноль.
    way: Vec2,
}

impl Glow {
    pub const LANTERN: Self = Self {
        radius: 78.0,
        power: 1.0,
        offset: FLAME,
        flickers: true,
        way: Vec2::ZERO,
    };
    /// Фонарь парка в усадьбе: горит ровно, место уже указано на высоте света.
    pub const LAMP: Self = Self {
        radius: 84.0,
        power: 1.0,
        offset: Vec2::ZERO,
        flickers: false,
        way: Vec2::ZERO,
    };
    /// Предмет слегка светится, чтобы его было легко заметить.
    pub const ITEM: Self = Self {
        radius: 26.0,
        power: 0.8,
        offset: Vec2::ZERO,
        flickers: false,
        way: Vec2::ZERO,
    };
    /// Огонёк, который надо собрать.
    pub const SPARK: Self = Self {
        radius: 18.0,
        power: 0.8,
        offset: Vec2::ZERO,
        flickers: false,
        way: Vec2::ZERO,
    };
    pub const HERO: Self = Self {
        radius: 44.0,
        power: 0.5,
        offset: Vec2::ZERO,
        flickers: false,
        way: Vec2::ZERO,
    };

    /// Ровный свет такого радиуса и силы от 0 до 1: место уже указано.
    pub fn lit(radius: f32, power: f32) -> Self {
        Self {
            radius,
            power,
            ..Self::LAMP
        }
    }

    /// Луч по земле: `way` — направление на экране, `long` — длина на ровном месте.
    pub fn beam(way: Vec2, long: f32, power: f32) -> Self {
        Self {
            way: (way * FLAT).normalize_or_zero(),
            ..Self::lit(long, power)
        }
    }

    /// Свет источника, который проснулся на долю `awake`: спящий светит вполсилы.
    /// У фонаря меньше круг, у остальных слабее свет.
    pub fn waking(mut self, awake: f32) -> Self {
        let part = 0.5 + 0.5 * awake.clamp(0.0, 1.0);
        if self.flickers {
            self.radius *= part;
        } else {
            self.power *= part;
        }
        self
    }

    /// Тот же свет, но круг на `by` пикселей шире.
    pub fn wider(mut self, by: f32) -> Self {
        self.radius += by;
        self
    }

    /// Тот же свет, но место источника на `down` пикселей ниже.
    pub fn from_below(mut self, down: f32) -> Self {
        self.offset.y += down;
        self
    }

    /// Свет, когда его источник стоит в точке `place`.
    pub(crate) fn shine(self, place: Vec2) -> Light {
        Light {
            center: place + self.offset,
            radius: self.radius,
            power: self.power,
            way: self.way,
        }
    }
}

/// Земля на экране сжата по высоте вдвое: так она снова становится ровной.
const FLAT: Vec2 = Vec2::new(1.0, 2.0);

/// Круг света в пикселях мира или луч фары.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Light {
    pub center: Vec2,
    pub radius: f32,
    pub power: f32,
    /// Направление луча на ровной земле. Ноль — светит во все стороны.
    pub way: Vec2,
}

impl Light {
    /// Сила света в точке мира: снаружи круга и луча ноль или меньше.
    fn at(&self, place: Vec2) -> f32 {
        /// Ширина луча у самой фары и на сколько он расходится с каждой точкой пути.
        const START: f32 = 9.0;
        const SPREAD: f32 = 0.36;
        let from = place - self.center;
        if self.way == Vec2::ZERO {
            return (1.0 - from.length_squared() / (self.radius * self.radius)) * self.power;
        }
        let from = from * FLAT;
        let along = from.dot(self.way);
        let side = from.perp_dot(self.way) / (START + SPREAD * along.max(0.0));
        if along < 0.0 || side.abs() >= 1.0 {
            return 0.0;
        }
        (1.0 - along / self.radius) * (1.0 - side * side).sqrt() * self.power
    }
}

#[derive(Component)]
struct Darkness;

pub struct LightPlugin;

impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Daytime>()
            .add_systems(OnExit(GameState::Loading), spawn_darkness)
            .add_systems(
                PostUpdate,
                light_up
                    .after(CameraFollow)
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

fn spawn_darkness(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<WorldCamera>>,
) {
    let darkness = layer(&mut images);
    commands.entity(*camera).with_children(|screen| {
        screen.spawn((Darkness, darkness, Transform::from_xyz(0.0, 0.0, LIGHT_Z)));
    });
}

/// С чем нарисована темнота: середина экрана, огни, облака, стиль и время суток.
type Drawn = (IVec2, Vec<Light>, Shade, Style, Daytime);

/// Перерисовывает темноту, только когда сдвинулись камера или облака либо изменился свет.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn light_up(
    time: Res<Time>,
    art: Res<GameArt>,
    camera: Single<&Transform, With<WorldCamera>>,
    glows: Query<(&Glow, &Transform)>,
    sky: Res<Sky>,
    mut daytime: ResMut<Daytime>,
    darkness: Single<&Sprite, With<Darkness>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<Drawn>>,
) {
    if daytime.is_changing() {
        daytime.advance(time.delta_secs());
    }
    let center = camera.translation.truncate();
    let beat = (time.elapsed_secs() / FLICKER_SECONDS) as i32;
    let lights: Vec<_> = glows
        .iter()
        .map(|(glow, transform)| {
            let mut light = glow.shine(transform.translation.truncate());
            // Соседние фонари мерцают не в такт.
            if glow.flickers && (beat + light.center.x as i32 / 16).rem_euclid(3) == 0 {
                light.radius -= 2.0;
            }
            light
        })
        .filter(|light| {
            let reach = VIEW_SIZE.as_vec2() / 2.0 + light.radius;
            (light.center - center).abs().cmplt(reach).all()
        })
        .collect();

    let now = (
        center.as_ivec2(),
        lights,
        sky.shade(),
        art.style,
        daytime.clone(),
    );
    if drawn.as_ref() == Some(&now) {
        return;
    }
    if let Some(mut image) = images.get_mut(&darkness.image)
        && let Some(rgba) = &mut image.data
    {
        match art.style {
            Style::Classic => paint(rgba, now.0, &now.1, now.2, &now.4),
            Style::Painted => paint_softly(rgba, now.0, &now.1, now.2, &now.4),
        }
        *drawn = Some(now);
    }
}

/// Рисует темноту для экрана с серединой в `center`.
pub(crate) fn paint(
    rgba: &mut [u8],
    center: IVec2,
    lights: &[Light],
    shade: Shade,
    daytime: &Daytime,
) {
    let colors = daytime.mix(&COLORS);
    let half = VIEW_SIZE.as_vec2() / 2.0;
    let width = VIEW_SIZE.x as usize;
    // Узор виден только у границ ступеней, остальное ровное.
    let step =
        |value: f32, blend: f32, count: usize| ((value + blend).max(0.0) as usize).min(count - 1);
    let brightest = (LEVELS.len() - 1) as f32;
    in_bands(rgba, width, |first, band| {
        let (corner, size) = band_area(center, first, band);
        let shine = shine(corner, size, lights);
        for (row, line) in band.chunks_exact_mut(width * 4).enumerate() {
            let y = corner.y + size.y - 1 - row as i32;
            let up = (half.y - (first + row) as f32 - 0.5) / half.y;
            for (column, pixel) in line.chunks_exact_mut(4).enumerate() {
                // Узор привязан к миру: при ходьбе он не ползёт по земле.
                let world = IVec2::new(corner.x + column as i32, y);
                let blend = 0.5 + (dither(world) - 0.5) * DITHER;
                let across = (column as f32 + 0.5 - half.x) / half.x;
                let edge = (across * across + up * up) * 1.9 - 0.75;
                let light = step(shine[row * width + column] * brightest, blend, LEVELS.len());
                let edge = step(edge, blend, EDGES);
                let place = (shade.at(world) as usize * EDGES + edge) * LEVELS.len() + light;
                pixel.copy_from_slice(&colors[place]);
            }
        }
    });
}

/// Цвет и непрозрачность в темноте, на краю света и у огня.
type Fade = [([u8; 3], f32); 3];
/// Вариант 2: в луче, на солнце и в тени облака. Тени холодные, свет тёплый.
const SOFT_SKIES: [Fade; 3] = [
    [
        ([0xe8, 0xf4, 0xb0], 0.09),
        ([0xff, 0xe4, 0x98], 0.10),
        ([0xff, 0xcc, 0x70], 0.14),
    ],
    [
        ([0x10, 0x30, 0x50], 0.10),
        ([0x50, 0x48, 0x48], 0.06),
        ([0xff, 0xcc, 0x70], 0.15),
    ],
    [
        ([0x08, 0x1a, 0x40], 0.40),
        ([0x3c, 0x2c, 0x44], 0.20),
        ([0xff, 0xb8, 0x60], 0.16),
    ],
];
/// Ступеней так много, что границ между ними не видно и узор не нужен.
const SOFT_LIGHTS: usize = 24;
const SOFT_EDGES: usize = 12;
const SOFT_SKY: usize = 16;

/// Цвет слоя: небо от луча до облака, край экрана, свет ламп.
static SOFT_COLORS: LazyLock<[Vec<[u8; 4]>; Hour::ALL.len()]> =
    LazyLock::new(|| Hour::ALL.map(soft_colors));

fn soft_colors(hour: Hour) -> Vec<[u8; 4]> {
    let between = |(a, thick_a): ([u8; 3], f32), (b, thick_b): ([u8; 3], f32), part: f32| {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        let color = std::array::from_fn(|channel| {
            mix(f32::from(a[channel]), f32::from(b[channel])).round() as u8
        });
        (color, mix(thick_a, thick_b))
    };
    // Место `part` от 0 до 1 на ломаной из трёх точек.
    let along = |points: [([u8; 3], f32); 3], part: f32| {
        let place = part * 2.0;
        let first = usize::from(place >= 1.0);
        between(points[first], points[first + 1], place - first as f32)
    };
    let part = |index: usize, count: usize| index as f32 / (count - 1) as f32;
    let mut colors = Vec::with_capacity(SOFT_SKY * SOFT_EDGES * SOFT_LIGHTS);
    for sky in 0..SOFT_SKY {
        for edge in 0..SOFT_EDGES {
            for light in 0..SOFT_LIGHTS {
                let light = part(light, SOFT_LIGHTS);
                let skies = SOFT_SKIES.map(|fade| along(fade, light));
                let (color, alpha) = along(skies, part(sky, SOFT_SKY));
                let (color, alpha) = hour.tint((color, alpha), light);
                let vignette = if hour == Hour::Day { 0.08 } else { 0.24 };
                let dark = vignette * part(edge, SOFT_EDGES) * (1.0 - light);
                colors.push(overlay(color, alpha + dark));
            }
        }
    }
    colors
}

/// Темнота варианта 2: без узора, края экрана уходят в тень плавно.
pub(crate) fn paint_softly(
    rgba: &mut [u8],
    center: IVec2,
    lights: &[Light],
    shade: Shade,
    daytime: &Daytime,
) {
    let colors = daytime.mix(&SOFT_COLORS);
    let half = VIEW_SIZE.as_vec2() / 2.0;
    let step = |value: f32, count: usize| {
        ((value.max(0.0) * (count - 1) as f32 + 0.5) as usize).min(count - 1)
    };
    let width = VIEW_SIZE.x as usize;
    in_bands(rgba, width, |first, band| {
        let (corner, size) = band_area(center, first, band);
        let shine = shine(corner, size, lights);
        for (row, line) in band.chunks_exact_mut(width * 4).enumerate() {
            let y = corner.y + size.y - 1 - row as i32;
            let up = (half.y - (first + row) as f32 - 0.5) / half.y;
            for (column, pixel) in line.chunks_exact_mut(4).enumerate() {
                let across = (column as f32 + 0.5 - half.x) / half.x;
                let edge = step((across * across + up * up) * 0.75 - 0.35, SOFT_EDGES);
                let light = step(shine[row * width + column], SOFT_LIGHTS);
                let sky = shade.softly(IVec2::new(corner.x + column as i32, y));
                let sky = step(sky, SOFT_SKY);
                let place = (sky * SOFT_EDGES + edge) * SOFT_LIGHTS + light;
                pixel.copy_from_slice(&colors[place]);
            }
        }
    });
}

/// Сколько света от ламп в каждом пикселе куска мира, от 0 до 1, строки сверху вниз.
/// `corner` — левый нижний пиксель куска.
fn shine(corner: IVec2, size: IVec2, lights: &[Light]) -> Vec<f32> {
    let mut shine = vec![0.0_f32; (size.x * size.y) as usize];
    for lamp in lights {
        // Лампа светит только внутри своего круга, остальной экран не трогаем.
        let from = lamp.center - lamp.radius - corner.as_vec2();
        let to = lamp.center + lamp.radius - corner.as_vec2();
        let from = from.floor().as_ivec2().clamp(IVec2::ZERO, size);
        let to = to.ceil().as_ivec2().clamp(IVec2::ZERO, size);
        for y in from.y..to.y {
            let row = (size.y - 1 - y) * size.x;
            for x in from.x..to.x {
                let light = lamp.at((corner + IVec2::new(x, y)).as_vec2() + 0.5);
                let dot = &mut shine[(row + x) as usize];
                *dot = dot.max(light);
            }
        }
    }
    shine
}

/// Цвет слоя для каждого времени суток: небо в порядке [`Daylight`], край экрана, свет.
static COLORS: LazyLock<[Vec<[u8; 4]>; Hour::ALL.len()]> = LazyLock::new(|| {
    let skies: [_; Daylight::COUNT] = [RAY_LEVELS, SUN_LEVELS, EDGE_LEVELS, LEVELS];
    Hour::ALL.map(|hour| skies.iter().flat_map(|sky| colors_of(sky, hour)).collect())
});

/// Цвет слоя для каждой ступени темноты у краёв и каждой ступени света.
fn colors_of(levels: &[([u8; 3], f32); LEVELS.len()], hour: Hour) -> Vec<[u8; 4]> {
    let color = |edge: usize, light: usize| {
        let lit = light as f32 / (levels.len() - 1) as f32;
        let (color, alpha) = hour.tint(levels[light], lit);
        let step = if hour == Hour::Day {
            EDGE_ALPHA / 3.0
        } else {
            EDGE_ALPHA
        };
        // У огня край экрана не темнее середины.
        overlay(color, alpha + step * edge as f32 * (1.0 - lit))
    };
    let places = (0..EDGES).flat_map(|edge| (0..levels.len()).map(move |light| (edge, light)));
    places.map(|(edge, light)| color(edge, light)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Непрозрачность в точке `away` от середины экрана, ось Y вверх.
    fn at(rgba: &[u8], away: IVec2) -> u8 {
        let place = VIEW_SIZE.as_ivec2() / 2 + away * IVec2::new(1, -1);
        rgba[(place.y * VIEW_SIZE.x as i32 + place.x) as usize * 4 + 3]
    }

    fn alpha(center: IVec2, lights: &[Light], away: IVec2) -> u8 {
        let mut rgba = vec![0; (VIEW_SIZE.x * VIEW_SIZE.y * 4) as usize];
        paint(
            &mut rgba,
            center,
            lights,
            Shade::overcast(),
            &Daytime::default(),
        );
        at(&rgba, away)
    }

    fn corner() -> IVec2 {
        VIEW_SIZE.as_ivec2() / IVec2::new(-2, 2)
    }

    #[test]
    fn lamp_makes_the_night_lighter_only_around_itself() {
        let center = IVec2::new(-500, 300);
        let (place, below) = (IVec2::new(40, 30), IVec2::new(40, -30));
        let lamp = Light {
            center: (center + place).as_vec2(),
            radius: 30.0,
            power: 1.0,
            way: Vec2::ZERO,
        };
        let night = alpha(center, &[], place);
        assert!(alpha(center, &[lamp], place) < night / 2);
        assert_eq!(alpha(center, &[lamp], below), alpha(center, &[], below));
    }

    #[test]
    fn soft_night_is_lighter_near_the_lamp_and_darker_at_the_edges() {
        let mut rgba = vec![0; (VIEW_SIZE.x * VIEW_SIZE.y * 4) as usize];
        let lamp = Light {
            center: Vec2::new(40.0, 30.0),
            radius: 30.0,
            power: 1.0,
            way: Vec2::ZERO,
        };
        let daytime = Daytime::default();
        paint_softly(&mut rgba, IVec2::ZERO, &[lamp], Shade::overcast(), &daytime);
        let night = at(&rgba, IVec2::new(-40, 0));
        assert!(at(&rgba, IVec2::new(40, 30)) < night);
        assert!((night + 1..220).contains(&at(&rgba, corner())));
    }

    #[test]
    fn beam_shines_only_ahead_and_gets_wider() {
        let beam = Glow::beam(Vec2::new(1.0, -0.5), 100.0, 1.0).shine(Vec2::ZERO);
        let at = |x: f32, y: f32| beam.at(Vec2::new(x, y));
        assert!(at(20.0, -10.0) > at(50.0, -25.0) && at(50.0, -25.0) > 0.0);
        assert!(at(-5.0, 2.5) <= 0.0 && at(80.0, -40.0) <= 0.0);
        // Поперёк луча: у фары там темно, дальше уже светло.
        let beside = Vec2::new(1.0, 0.5) * 10.0;
        assert!(at(beside.x, beside.y) <= 0.0);
        assert!(at(40.0 + beside.x, -20.0 + beside.y) > 0.0);
    }

    #[test]
    fn sleeping_lamp_is_half_as_big_and_an_item_half_as_bright() {
        let lamp = Glow::LANTERN;
        assert_eq!(lamp.waking(0.0).radius, lamp.radius / 2.0);
        assert_eq!(lamp.waking(0.0).power, lamp.power);
        assert_eq!(Glow::ITEM.waking(0.0).power, Glow::ITEM.power / 2.0);
        assert_eq!(lamp.waking(1.0), lamp);
    }

    #[test]
    fn corners_are_darker_but_never_black() {
        let corner = alpha(IVec2::ZERO, &[], corner());
        assert!(corner > alpha(IVec2::ZERO, &[], IVec2::ZERO));
        assert!(corner < 220);
    }
}
