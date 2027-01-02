//! Рисунок мини-карты: круг ночного стекла в золотой оправе. Без ECS.
//!
//! Оправа и значки нарисованы точками интерфейса, а земля мельче: её точка занимает целое число пикселей
//! экрана. Поэтому картинка рисуется сразу в пикселях экрана.

use bevy::math::{IRect, IVec2, Vec2};

use super::{
    land::{Land, Scale},
    marks::{FLAG_FOOT, Marks, eighth},
};
use crate::{
    art::{in_bands, palette, pixels::PixelSheet},
    items::Pin,
    ui::{Canvas, rect},
};

/// Слева от кнопок сетки и прибора. Сторона нечётная: герой стоит ровно посередине.
pub const AREA: IRect = rect(208, 4, 81, 81);
/// Радиус самой карты, без оправы в три точки.
const RADIUS: i32 = 37;
/// Откуда светит на оправу, ось Y вниз.
const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);
/// Флажок старта не выходит из круга дальше этого.
const FLAG_REACH: f32 = RADIUS as f32 - 3.5;

/// Ближе этого к старту, в точках карты, флажок закрыл бы героя и ничего нового не показал.
const FLAG_NEAR: i32 = 8;

/// Всё, что меняется на карте от кадра к кадру.
pub struct Scene<'a> {
    /// Сколько пикселей экрана занимает точка интерфейса.
    pub point: i32,
    pub land: Land<'a>,
    /// Где на карте герой.
    pub hero: Vec2,
    /// Куда он смотрит на карте, ось Y вверх.
    pub facing: Vec2,
    pub start: Vec2,
    /// Куда ведёт звёздочка.
    pub guide: Option<Vec2>,
}

impl Scene<'_> {
    fn scale(&self) -> Scale {
        self.land.small_scale(self.point)
    }

    pub fn seen(&self, pins: &[Pin]) -> Seen {
        Seen {
            point: self.point,
            hero: self.scale().dot(self.hero),
            way: eighth(self.facing),
            marks: [Some(self.start), self.guide].map(|place| Some(self.away(place?))),
            pins: pins.to_vec(),
        }
    }

    /// На сколько точек интерфейса место карты отстоит от героя, ось Y вниз.
    fn away(&self, place: Vec2) -> IVec2 {
        let scale = self.scale();
        let pixels = (scale.dot(place) - scale.dot(self.hero)) * scale.pixels;
        pixels.div_euclid(IVec2::splat(self.point))
    }
}

/// Оправа. Она всегда одна и та же, а рисуется дольше самой карты.
pub fn frame(point: i32) -> Canvas {
    let center = middle();
    let mut frame = Canvas::dense(AREA, point);
    frame.disc(center, RADIUS + 3, 'k');
    bronze(&mut frame, center);
    frame.disc(center, RADIUS + 1, 'k');
    frame
}

/// Что сейчас видно на карте: пока это прежнее, рисовать её заново незачем.
#[derive(PartialEq)]
pub struct Seen {
    point: i32,
    hero: IVec2,
    way: i32,
    marks: [Option<IVec2>; 2],
    pins: Vec<Pin>,
}

/// Картинка `AREA` в пикселях экрана. `frame` — оправа той же плотности.
pub fn draw(scene: &Scene, frame: &Canvas, pins: &[Pin]) -> PixelSheet {
    let center = middle();
    let marks = draw_marks(scene, pins);

    let (point, scale) = (scene.point, scene.scale());
    let size = AREA.size() * point;
    let middle = (center - AREA.min) * point;
    let hero = scale.dot(scene.hero);
    let night = palette::rgba('z').expect("цвет ночи есть в палитре");
    // Край земли считается в пикселях экрана, чтобы круг был гладким.
    let (half, edge) = (point as f32 / 2.0, (RADIUS as f32 + 0.5) * point as f32);
    let dot = |index: i32| -> [u8; 4] {
        let fine = IVec2::new(index % size.x, index / size.x);
        let coarse = fine / point;
        let start = ((coarse.y * AREA.width() + coarse.x) * 4) as usize;
        let mark: [u8; 4] = std::array::from_fn(|part| marks.rgba[start + part]);
        if mark[3] > 0 {
            return mark;
        }
        if (fine - middle).as_vec2().distance(Vec2::splat(half - 0.5)) > edge {
            let start = (index * 4) as usize;
            return std::array::from_fn(|part| frame.rgba[start + part]);
        }
        let away = (fine - middle).div_euclid(IVec2::splat(scale.pixels));
        scene.land.color(scale.level, hero + away).unwrap_or(night)
    };
    let mut rgba = vec![0; (size.x * size.y * 4) as usize];
    in_bands(&mut rgba, size.x as usize, |first_row, band| {
        let first = first_row as i32 * size.x;
        for (index, pixel) in band.chunks_mut(4).enumerate() {
            pixel.copy_from_slice(&dot(first + index as i32));
        }
    });
    PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba,
    }
}

/// Всё, что лежит поверх земли, на прозрачной картинке.
fn draw_marks(scene: &Scene, pins: &[Pin]) -> Canvas {
    let mut canvas = Canvas::new(AREA);
    let mut marks = Marks {
        canvas: &mut canvas,
        is_seen: |dot| is_inside(dot - middle()),
    };
    // Проснувшиеся поверх спящих.
    let (awake, asleep): (Vec<_>, Vec<_>) = pins
        .iter()
        .map(|pin| (scene.land.place_of_tile(pin.tile), *pin))
        .filter(|(place, _)| scene.land.is_open(*place))
        .partition(|(_, pin)| pin.is_awake);
    for (place, pin) in asleep.into_iter().chain(awake) {
        marks.source(middle() + scene.away(place), pin);
    }
    // Издалека флажок стоит у края круга и показывает, куда возвращаться.
    let start = scene.away(scene.start);
    if start.abs().max_element() >= FLAG_NEAR {
        marks.flag(middle() + at_the_edge(start + FLAG_FOOT));
    }
    marks.arrow(middle(), scene.facing);
    if let Some(place) = scene.guide {
        let away = at_the_edge(scene.away(place));
        if away.length_squared() > 16 {
            marks.star(middle() + away);
        }
    }
    canvas
}

fn at_the_edge(away: IVec2) -> IVec2 {
    let away = away.as_vec2().clamp_length_max(FLAG_REACH);
    away.round().as_ivec2()
}

fn middle() -> IVec2 {
    AREA.min + AREA.size() / 2
}

/// Внутри ли круга точка со значком.
fn is_inside(away: IVec2) -> bool {
    away.as_vec2().length() <= RADIUS as f32 + 0.5
}

/// Оправа как у панели: сверху свет, снизу тень.
fn bronze(canvas: &mut Canvas, center: IVec2) {
    let radius = RADIUS + 2;
    let area = IRect::from_center_half_size(center, IVec2::splat(radius + 1));
    canvas.paint(area, |point| {
        let away = point - center.as_vec2() - 0.5;
        let light = away.normalize_or_zero().dot(LIGHT);
        (away.length() <= radius as f32 + 0.5).then_some(match light {
            light if light > 0.6 => 'λ',
            light if light > -0.4 => 'σ',
            _ => 'δ',
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::UI_SIZE,
        groovebox::{self, track_color},
        minimap::{
            atlas::Atlas,
            land::{FOG_SIGHT, Fog},
        },
        sequencer,
        synth::{SOURCES, bank::Track},
        world::{
            drawn_map::meadow,
            survey::{Survey, landmarks},
        },
    };

    /// Монитор 2560×1440: в точке ровно 2×2 тайла.
    const POINT: i32 = 4;

    fn drawn(scene: &Scene, pins: impl Iterator<Item = Pin>) -> PixelSheet {
        draw(scene, &frame(scene.point), &pins.collect::<Vec<_>>())
    }

    /// Цвет картинки в точке интерфейса `away` от середины.
    fn dot(picture: &PixelSheet, away: IVec2) -> &[u8] {
        let at = (middle() + away - AREA.min) * POINT;
        let index = (at.y as usize * picture.width + at.x as usize) * 4;
        &picture.rgba[index..index + 4]
    }

    fn color(symbol: char) -> [u8; 4] {
        palette::rgba(symbol).unwrap()
    }

    fn scene(atlas: &Atlas, start: IVec2) -> Scene<'_> {
        let land = Land::Tiles(atlas);
        Scene {
            point: POINT,
            land,
            hero: land.place_of_tile(IVec2::ZERO),
            facing: Vec2::Y,
            start: land.place_of_tile(start),
            guide: None,
        }
    }

    fn opened() -> Atlas {
        let mut atlas = Atlas::default();
        atlas.look_around(&meadow(3), IVec2::ZERO, |_| false);
        atlas
    }

    #[test]
    fn map_is_round_and_covers_no_buttons() {
        for other in [sequencer::TOGGLE, groovebox::TOGGLE] {
            assert!(AREA.intersect(other).is_empty());
        }
        let screen = rect(0, 0, UI_SIZE.x as i32, UI_SIZE.y as i32);
        assert_eq!(AREA.intersect(screen), AREA);
        let canvas = drawn(&scene(&opened(), IVec2::ZERO), std::iter::empty());
        let edge = AREA.width() / 2;
        assert_eq!(dot(&canvas, IVec2::new(edge, edge))[3], 0);
        for side in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            // Край сглажен, поэтому самые дальние точки чуть прозрачные.
            assert!(dot(&canvas, side * edge)[3] > 200);
        }
    }

    #[test]
    fn every_mark_stands_on_its_tile_at_any_size() {
        let atlas = opened();
        for point in 1..=8 {
            let scene = Scene {
                point,
                ..scene(&atlas, IVec2::ZERO)
            };
            let tile = scene.scale().pixels;
            assert!(
                tile * 2 >= point,
                "дальше 2×2 тайлов в точке герой не видел"
            );
            let picture = drawn(&scene, std::iter::empty());
            assert_eq!(picture.width, AREA.width() as usize * point as usize);
            for away in [IVec2::new(9, 0), IVec2::new(-13, 7), IVec2::new(4, -16)] {
                // Первый пиксель тайла лежит в той точке, куда встал бы значок.
                let first = IVec2::new(away.x, -away.y) * tile;
                let center = (middle() - AREA.min) * point;
                let coarse = (center + first) / point - (middle() - AREA.min);
                assert_eq!(scene.away(scene.land.place_of_tile(away)), coarse);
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
        let canvas = drawn(&scene(&atlas, IVec2::new(0, -90)), pins.into_iter());
        let bass = color(track_color(Track::Bass));
        assert_eq!(dot(&canvas, IVec2::new(-7, -8)), bass);
        assert_eq!(dot(&canvas, IVec2::new(1, -19)), color('z'));

        let asleep = drawn(
            &scene(&atlas, IVec2::new(0, -90)),
            [pin(place, false)].into_iter(),
        );
        assert_ne!(dot(&asleep, IVec2::new(-7, -8)), bass);
    }

    #[test]
    fn flag_of_the_start_stays_in_the_circle() {
        let atlas = Atlas::default();
        for way in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y, IVec2::ONE] {
            let canvas = drawn(&scene(&atlas, way * 500), std::iter::empty());
            let orange = canvas.rgba.chunks(4).filter(|dot| *dot == color('o'));
            let dots = 7 * (POINT * POINT) as usize;
            assert_eq!(orange.count(), dots, "{way}");
        }
        let near = drawn(&scene(&atlas, IVec2::X), std::iter::empty());
        assert!(near.rgba.chunks(4).all(|dot| dot != color('o')));
    }

    #[test]
    fn small_map_of_the_estate_never_shows_the_fog() {
        let fog = Fog::default();
        for point in 2..=12 {
            let zoom = Land::Estate(None, &fog).small_scale(point).zoom();
            let reach = (RADIUS + 1) as f32 * point as f32 / zoom;
            assert!((90.0..FOG_SIGHT).contains(&reach), "{point}: {reach}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_minimap_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_minimap_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/minimap");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let map = meadow(6);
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
            let land = Land::Tiles(&atlas);
            let scene = Scene {
                point: 3,
                land,
                hero: land.place_of_tile(hero),
                facing,
                start: land.place_of_tile(start),
                guide: None,
            };
            save(&folder, name, &drawn(&scene, pins()));
        }
        // Усадьба: у ворот, у дворца, в парке и у грота.
        let survey = Survey::new();
        let fog = Fog::default();
        let land = Land::Estate(Some(&survey), &fog);
        let names = landmarks().into_iter();
        for (index, (place, _)) in names.enumerate() {
            for point in [3, 4, 6] {
                let scene = Scene {
                    point,
                    land,
                    hero: place + Vec2::new(0.0, 30.0),
                    facing: Vec2::ONE,
                    start: landmarks()[1].0,
                    guide: None,
                };
                let name = format!("ramon-{index}-{point}");
                let frame = frame(point);
                let time = std::time::Instant::now();
                let picture = draw(&scene, &frame, &[]);
                println!("{name}: {:?}", time.elapsed());
                save(&folder, &name, &picture);
            }
        }
    }

    fn save(folder: &std::path::Path, name: &str, sheet: &PixelSheet) {
        let whole = rect(0, 0, sheet.width as i32 + 8, sheet.height as i32 + 8);
        let mut screen = Canvas::new(whole);
        screen.fill(whole, '2');
        screen.paste(IVec2::splat(4), sheet);
        let mut file = format!("P6 {} {} 255\n", whole.width(), whole.height()).into_bytes();
        file.extend(screen.rgba.chunks(4).flat_map(|dot| &dot[..3]));
        std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
    }
}
