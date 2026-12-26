//! Рисунок карты: круг ночного стекла в бронзовой оправе. Без ECS.
//!
//! Оправа и значки нарисованы точками интерфейса, а земля мельче: тайл занимает целое число пикселей экрана,
//! около половины точки. Поэтому картинка рисуется сразу в пикселях экрана.

use std::f32::consts::FRAC_PI_4;

use bevy::math::{IRect, IVec2, Vec2};

use super::atlas::Atlas;
use crate::{
    art::{palette, pixels::PixelSheet},
    groovebox::track_color,
    items::Pin,
    ui::{Canvas, rect},
};

/// Слева от кнопок сетки и прибора. Сторона нечётная: герой стоит ровно посередине.
pub const AREA: IRect = rect(232, 4, 49, 49);
/// Радиус самой карты, без оправы в три точки.
const RADIUS: i32 = 21;
/// Откуда светит на оправу, ось Y вниз.
const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);
/// Флажок старта не выходит из круга дальше этого.
const FLAG_REACH: f32 = RADIUS as f32 - 3.5;

/// Ближе этого к старту, в точках карты, флажок закрыл бы героя и ничего нового не показал.
const FLAG_NEAR: i32 = 8;

/// `#` — цвет значка, остальные символы — из палитры.
const AWAKE: [&str; 5] = [".kkk.", "k###k", "k#w#k", "k###k", ".kkk."];
const ASLEEP: [&str; 5] = [".....", "..k..", ".kPk.", "..k..", "....."];
const FLAG: [&str; 7] = [
    ".kkkk..", ".ksook.", ".ksoook", ".ksook.", ".kskk..", ".ksk...", "..k....",
];
/// Стрелка героя на север и на северо-восток, остальные получаются поворотом.
const ARROWS: [[&str; 5]; 2] = [
    ["..#..", ".###.", ".###.", "##.##", "....."],
    [".####", "..###", "...##", "....#", "....."],
];

/// Сколько пикселей экрана занимают точка интерфейса и тайл.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grain {
    point: i32,
    tile: i32,
}

impl Grain {
    /// В точке интерфейса `point` пикселей. В ней не больше 2×2 тайлов: дальше герой не видел.
    pub fn new(point: u32) -> Self {
        let point = point as i32;
        Self {
            point,
            tile: (point + 1) / 2,
        }
    }

    /// Точка карты, в которую попадает тайл в `away` от героя. Ось Y мира вверх, а холста вниз.
    fn on_map(self, away: IVec2) -> IVec2 {
        let pixels = IVec2::new(away.x, -away.y) * self.tile;
        pixels.div_euclid(IVec2::splat(self.point))
    }
}

/// Всё, что меняется на карте от кадра к кадру.
pub struct Scene<'a> {
    pub grain: Grain,
    pub atlas: &'a Atlas,
    pub hero: IVec2,
    /// Куда смотрит герой, ось Y вверх.
    pub facing: Vec2,
    pub start: IVec2,
    /// Куда ведёт звёздочка.
    pub guide: Option<IVec2>,
}

/// Картинка `AREA` в пикселях экрана.
pub fn draw(scene: &Scene, pins: impl Iterator<Item = Pin>) -> PixelSheet {
    let center = middle();
    let mut frame = Canvas::new(AREA);
    frame.disc(center, RADIUS + 3, 'k');
    bronze(&mut frame, center);
    frame.disc(center, RADIUS + 1, 'k');
    let marks = draw_marks(scene, pins);

    let Grain { point, tile } = scene.grain;
    let size = AREA.size() * point;
    let hero = (center - AREA.min) * point;
    let dot = |index: i32| -> [u8; 4] {
        let fine = IVec2::new(index % size.x, index / size.x);
        let coarse = fine / point;
        let start = ((coarse.y * AREA.width() + coarse.x) * 4) as usize;
        let of = |canvas: &Canvas| std::array::from_fn(|part| canvas.rgba[start + part]);
        let mark: [u8; 4] = of(&marks);
        if mark[3] > 0 {
            return mark;
        }
        if !is_inside(coarse + AREA.min - center) {
            return of(&frame);
        }
        let away = (fine - hero).div_euclid(IVec2::splat(tile));
        let tile = scene.hero + away * IVec2::new(1, -1);
        let color = scene.atlas.at(tile).unwrap_or('z');
        palette::rgba(color).expect("цвет есть в палитре")
    };
    PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba: (0..size.x * size.y).flat_map(dot).collect(),
    }
}

/// Всё, что лежит поверх земли, на прозрачной картинке.
fn draw_marks(scene: &Scene, pins: impl Iterator<Item = Pin>) -> Canvas {
    let mut canvas = Canvas::new(AREA);
    // Проснувшиеся поверх спящих.
    let (awake, asleep): (Vec<_>, Vec<_>) = pins
        .filter(|pin| scene.atlas.at(pin.tile).is_some())
        .partition(|pin| pin.is_awake);
    for pin in asleep.into_iter().chain(awake) {
        let away = scene.grain.on_map(pin.tile - scene.hero);
        let rows = if pin.is_awake { &AWAKE } else { &ASLEEP };
        stamp(&mut canvas, away, rows, track_color(pin.track));
    }
    flag(&mut canvas, scene.grain.on_map(scene.start - scene.hero));
    arrow(&mut canvas, middle(), scene.facing);
    if let Some(tile) = scene.guide {
        star(&mut canvas, scene.grain.on_map(tile - scene.hero));
    }
    canvas
}

fn star(canvas: &mut Canvas, away: IVec2) {
    let away = away.as_vec2().clamp_length_max(FLAG_REACH).round();
    if away.length_squared() > 16.0 {
        let rows = [
            "...k...", "..kyk..", ".kyyyk.", "kyy#yyk", ".kyyyk.", "..kyk..", "...k...",
        ];
        stamp(canvas, away.as_ivec2(), &rows, 'w');
    }
}

fn middle() -> IVec2 {
    AREA.min + AREA.size() / 2
}

/// Так же круг рисует `Canvas::disc`.
fn is_inside(away: IVec2) -> bool {
    away.as_vec2().length() <= RADIUS as f32 + 0.5
}

/// Оправа как у панели: сверху свет, снизу тень.
fn bronze(canvas: &mut Canvas, center: IVec2) {
    let radius = RADIUS + 2;
    for y in -radius..=radius {
        for x in -radius..=radius {
            let away = Vec2::new(x as f32, y as f32);
            if away.length() <= radius as f32 + 0.5 {
                let color = match away.normalize_or_zero().dot(LIGHT) {
                    light if light > 0.6 => 'S',
                    light if light > -0.4 => 't',
                    _ => 'b',
                };
                canvas.dot(center + IVec2::new(x, y), color);
            }
        }
    }
}

/// Значок с серединой в `away` от героя. Всё, что вышло за круг, обрезается.
fn stamp(canvas: &mut Canvas, away: IVec2, rows: &[&str], main: char) {
    let half = rows.len() as i32 / 2;
    for (y, row) in rows.iter().enumerate() {
        for (x, symbol) in row.chars().enumerate() {
            let at = away + IVec2::new(x as i32, y as i32) - half;
            if symbol != '.' && is_inside(at) {
                canvas.dot(middle() + at, if symbol == '#' { main } else { symbol });
            }
        }
    }
}

/// Издалека флажок стоит у края круга и показывает, куда возвращаться.
fn flag(canvas: &mut Canvas, away: IVec2) {
    if away.abs().max_element() < FLAG_NEAR {
        return;
    }
    // Древко стоит на самом месте старта, поэтому рисунок сдвинут вверх и вправо.
    let place = (away + IVec2::new(1, -3)).as_vec2();
    let place = place.clamp_length_max(FLAG_REACH).round();
    stamp(canvas, place.as_ivec2(), &FLAG, 'o');
}

fn arrow(canvas: &mut Canvas, center: IVec2, facing: Vec2) {
    let dots: Vec<_> = arrow_dots(facing).map(|dot| center + dot).collect();
    for dot in &dots {
        for side in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            canvas.dot(dot + side, 'k');
        }
    }
    for dot in dots {
        canvas.dot(dot, 'w');
    }
}

/// Точки стрелки вокруг середины, ось Y вниз.
fn arrow_dots(facing: Vec2) -> impl Iterator<Item = IVec2> {
    // Восьмые доли круга от севера по часовой стрелке.
    let part = (facing.x.atan2(facing.y) / FRAC_PI_4).round() as i32;
    let part = part.rem_euclid(8);
    let turn = move |at: IVec2| (0..part / 2).fold(at, |at, _| IVec2::new(-at.y, at.x));
    let rows = ARROWS[(part % 2) as usize];
    rows.into_iter().enumerate().flat_map(move |(y, row)| {
        row.match_indices('#')
            .map(move |(x, _)| turn(IVec2::new(x as i32, y as i32) - 2))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::UI_SIZE,
        groovebox, sequencer,
        synth::{SOURCES, bank::Track},
        world::around_start,
    };

    /// Монитор 2560×1440: в точке ровно 2×2 тайла.
    const GRAIN: Grain = Grain { point: 4, tile: 2 };

    /// Цвет картинки в точке интерфейса `away` от середины.
    fn dot(picture: &PixelSheet, away: IVec2) -> &[u8] {
        let at = (middle() + away - AREA.min) * GRAIN.point;
        let index = (at.y as usize * picture.width + at.x as usize) * 4;
        &picture.rgba[index..index + 4]
    }

    fn color(symbol: char) -> [u8; 4] {
        palette::rgba(symbol).unwrap()
    }

    fn scene(atlas: &Atlas, start: IVec2) -> Scene<'_> {
        Scene {
            grain: GRAIN,
            atlas,
            hero: IVec2::ZERO,
            facing: Vec2::Y,
            start,
            guide: None,
        }
    }

    fn opened() -> Atlas {
        let mut atlas = Atlas::default();
        atlas.look_around(&around_start(42, 3), IVec2::ZERO, |_| false);
        atlas
    }

    #[test]
    fn map_is_round_and_covers_no_buttons() {
        for other in [sequencer::TOGGLE, groovebox::TOGGLE] {
            assert!(AREA.intersect(other).is_empty());
        }
        let screen = rect(0, 0, UI_SIZE.x as i32, UI_SIZE.y as i32);
        assert_eq!(AREA.intersect(screen), AREA);
        let canvas = draw(&scene(&opened(), IVec2::ZERO), std::iter::empty());
        let edge = AREA.width() / 2;
        assert_eq!(dot(&canvas, IVec2::new(edge, edge))[3], 0);
        for side in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            assert_eq!(dot(&canvas, side * edge)[3], 255);
        }
    }

    #[test]
    fn every_mark_stands_on_its_tile_at_any_size() {
        let atlas = opened();
        for point in 1..=8 {
            let grain = Grain::new(point);
            assert!(
                grain.tile * 2 >= grain.point,
                "дальше 2×2 тайлов в точке герой не видел"
            );
            let scene = Scene {
                grain,
                ..scene(&atlas, IVec2::ZERO)
            };
            let picture = draw(&scene, std::iter::empty());
            assert_eq!(picture.width, AREA.width() as usize * point as usize);
            for away in [IVec2::new(9, 0), IVec2::new(-13, 7), IVec2::new(4, -16)] {
                // Первый пиксель тайла лежит в той точке, куда встал бы значок.
                let first = IVec2::new(away.x, -away.y) * grain.tile;
                let center = (middle() - AREA.min) * grain.point;
                let coarse = (center + first) / grain.point - (middle() - AREA.min);
                assert_eq!(grain.on_map(away), coarse);
                let at = center + first;
                let index = (at.y as usize * picture.width + at.x as usize) * 4;
                let land = color(atlas.at(away).unwrap());
                assert_eq!(picture.rgba[index..index + 4], land, "{point}, {away}");
            }
        }
    }

    #[test]
    fn north_is_up_and_unknown_land_hides_its_sources() {
        let atlas = opened();
        let pin = |tile, is_awake| Pin {
            tile,
            track: Track::Bass,
            is_awake,
        };
        let place = IVec2::new(-12, 16);
        let far = IVec2::new(0, 38);
        assert_eq!(atlas.at(far), None);
        let pins = [pin(place, true), pin(far, true)];
        let canvas = draw(&scene(&atlas, IVec2::new(0, -90)), pins.into_iter());
        let bass = color(track_color(Track::Bass));
        assert_eq!(dot(&canvas, IVec2::new(-7, -8)), bass);
        assert_eq!(dot(&canvas, IVec2::new(1, -19)), color('z'));

        let asleep = draw(
            &scene(&atlas, IVec2::new(0, -90)),
            [pin(place, false)].into_iter(),
        );
        assert_ne!(dot(&asleep, IVec2::new(-7, -8)), bass);
    }

    #[test]
    fn flag_of_the_start_stays_in_the_circle() {
        let atlas = Atlas::default();
        for way in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y, IVec2::ONE] {
            let canvas = draw(&scene(&atlas, way * 500), std::iter::empty());
            let orange = canvas.rgba.chunks(4).filter(|dot| *dot == color('o'));
            let dots = 7 * (GRAIN.point * GRAIN.point) as usize;
            assert_eq!(orange.count(), dots, "{way}");
        }
        let near = draw(&scene(&atlas, IVec2::X), std::iter::empty());
        assert!(near.rgba.chunks(4).all(|dot| dot != color('o')));
    }

    #[test]
    fn arrow_points_where_the_hero_looks() {
        for part in 0..8 {
            let angle = part as f32 * FRAC_PI_4;
            let facing = Vec2::new(angle.sin(), angle.cos());
            // У стрелки больше всего точек впереди середины, а острие дальше всех.
            let screen = facing * Vec2::new(1.0, -1.0);
            let tip = arrow_dots(facing)
                .map(|dot| dot.as_vec2())
                .max_by(|a, b| a.dot(screen).total_cmp(&b.dot(screen)));
            assert!(tip.unwrap().normalize().dot(screen) > 0.99, "{part}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_minimap_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_minimap_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/minimap");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let map = around_start(42, 6);
        let start = crate::world::tile_at(map.start_position());
        let pins = || {
            let spots = map.chunks().flat_map(|(_, chunk)| chunk.sources());
            spots.map(|spot| Pin {
                tile: spot.tile,
                track: SOURCES[spot.source].track(),
                is_awake: (spot.tile - start).abs().max_element() < 14,
            })
        };
        // Куда герой дошёл от старта и куда смотрит.
        let ways = [
            ("start", IVec2::ZERO, Vec2::NEG_Y),
            ("east", IVec2::new(40, 0), Vec2::X),
            ("west", IVec2::new(-40, 0), Vec2::NEG_X),
            ("north", IVec2::new(0, 40), Vec2::Y),
            ("south", IVec2::new(0, -40), Vec2::NEG_Y),
            ("corner", IVec2::new(30, 30), Vec2::ONE),
        ];
        for (name, way, facing) in ways {
            let mut atlas = Atlas::default();
            for part in 0..=40 {
                atlas.look_around(&map, start + way * part / 40, |_| false);
            }
            let hero = start + way;
            let scene = Scene {
                grain: Grain::new(3),
                atlas: &atlas,
                hero,
                facing,
                start,
                guide: None,
            };
            let whole = rect(0, 0, 155, 155);
            let mut screen = Canvas::new(whole);
            screen.fill(whole, '2');
            screen.paste(IVec2::splat(4), &draw(&scene, pins()));
            let mut file = b"P6\n155 155\n255\n".to_vec();
            file.extend(screen.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
