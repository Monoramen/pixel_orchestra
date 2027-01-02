//! Кадр мира без окна и видеокарты: по нему удобно проверять графику.
//! `cargo test save_ramon_pictures -- --ignored`, картинки лежат в `target/ramon/`.

use std::path::Path;

use bevy::prelude::*;

use super::{
    Area, Biome, CHUNK_SIZE, LOAD_RADIUS, Land, Lands, Location, TILE_SIZE, WorldMap, chunk_of,
    painted_land, tile_at, view, wildlife,
};
use crate::{
    art::{
        self,
        animals::{self, AnimalKind},
        beasts::{self, BEAST_SIZE},
        grand::{self, GRAND_SIZE},
        ground::{self, Swatch},
        painted,
        palette::{from_light, to_light},
        pixels::{PixelSheet, SPRITE_SIZE},
        plants::{self, PLANT_SIZE, Plant},
        shrubs::{self, SHRUB_SIZE, Shrub},
        skin::Skin,
        sources::{self, SOURCE_SIZE, View},
        style::Style,
    },
    camera::VIEW_SIZE,
    light::{self, Daytime, Glow, Hour},
    minstrel::{Minstrel, aura},
    nature::{self, Nature, Place},
    player::Player,
    synth::{SOURCES, bank::Track},
    traffic::moment::Moment,
    weather::{
        Sky, Weather, Year,
        falling::Falling,
        snow::{self, Dress},
    },
    world::{FLAME, generator::Generator, terrain::Terrain},
};

const SCALE: usize = 2;

mod pilot;

/// Холст игры. Точки мира переводятся в него от середины экрана.
struct Frame {
    middle: Vec2,
    /// Сколько точек картинки на точку мира. Все листы кадра одной плотности.
    detail: usize,
    /// Доли света: прозрачность смешивается так же, как на видеокарте.
    rgb: Vec<[f32; 3]>,
}

impl Frame {
    fn new(middle: Vec2) -> Self {
        Self::in_style(middle, Style::Classic)
    }

    fn in_style(middle: Vec2, style: Style) -> Self {
        let detail = style.detail();
        let dots = (VIEW_SIZE.x * VIEW_SIZE.y) as usize * detail * detail;
        Self {
            middle,
            detail,
            rgb: vec![[0.0; 3]; dots],
        }
    }

    /// Рисует кадр `index` из листа. `corner` — левый верхний угол в мире.
    fn sprite(&mut self, sheet: &PixelSheet, size: usize, index: usize, corner: Vec2, alpha: f32) {
        let half = VIEW_SIZE.as_vec2() / 2.0;
        let dense = self.detail as f32;
        let left = ((corner.x - self.middle.x + half.x) * dense).round() as i32;
        let top = ((self.middle.y - corner.y + half.y) * dense).round() as i32;
        let screen = VIEW_SIZE.as_ivec2() * self.detail as i32;
        let size = size * self.detail;
        for y in 0..sheet.height {
            for x in 0..size {
                let at = IVec2::new(left + x as i32, top + y as i32);
                if at.min_element() < 0 || at.cmpge(screen).any() {
                    continue;
                }
                let start = (y * sheet.width + index * size + x) * 4;
                let color = &sheet.rgba[start..start + 4];
                let part = f32::from(color[3]) / 255.0 * alpha;
                let dot = &mut self.rgb[(at.y * screen.x + at.x) as usize];
                for (old, new) in dot.iter_mut().zip(color) {
                    *old += (to_light(f32::from(*new) / 255.0) - *old) * part;
                }
            }
        }
    }

    fn save(&self, path: &Path) {
        let size = VIEW_SIZE.as_usizevec2() * self.detail;
        let scale = SCALE / self.detail;
        let mut file = format!("P6\n{} {}\n255\n", size.x * scale, size.y * scale).into_bytes();
        for y in 0..size.y * scale {
            for x in 0..size.x * scale {
                let dot = self.rgb[y / scale * size.x + x / scale];
                file.extend(dot.map(|light| (from_light(light) * 255.0).round() as u8));
            }
        }
        std::fs::write(path, file).unwrap();
    }
}

/// Лист в несколько рядов, разрезанный на отдельные кадры.
fn single_frames(sheet: &PixelSheet, side: usize) -> Vec<PixelSheet> {
    let columns = sheet.width / side;
    let cut = |index: usize| {
        let (left, top) = (index % columns * side, index / columns * side);
        let row = |y: usize| {
            let start = ((top + y) * sheet.width + left) * 4;
            &sheet.rgba[start..start + side * 4]
        };
        PixelSheet {
            width: side,
            height: side,
            rgba: (0..side).flat_map(row).copied().collect(),
        }
    };
    (0..columns * sheet.height / side).map(cut).collect()
}

/// Что герой делает перед снимком.
type Story = fn(&mut Nature, &mut Player, Place);

fn stand(nature: &mut Nature, player: &mut Player, place: Place) {
    nature.walk(player, place, Vec2::ZERO, 100);
}

fn estate() -> Generator {
    Generator::new(Location::Ramon, 42)
}

fn draw_world(sky: &Sky, style: Style, generator: Generator, middle: Vec2, story: Story) -> Frame {
    draw_glade(sky, style, generator, middle, story, 0.0, None)
}

/// То же, но всё ближе `glade` пикселей от середины вырублено. С `minstrel` вместо волшебника музыкант.
fn draw_glade(
    sky: &Sky,
    style: Style,
    generator: Generator,
    middle: Vec2,
    story: Story,
    glade: f32,
    minstrel: Option<&Minstrel>,
) -> Frame {
    draw_scene(
        sky, style, generator, middle, story, glade, minstrel, None, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_scene(
    sky: &Sky,
    style: Style,
    generator: Generator,
    middle: Vec2,
    story: Story,
    glade: f32,
    minstrel: Option<&Minstrel>,
    pilot: Option<&[PixelSheet; 4]>,
    traffic: Option<&Moment>,
) -> Frame {
    let mut map = WorldMap::new(generator.start());
    let center = chunk_of(tile_at(middle));
    let coords: Vec<_> = (0..25)
        .map(|index| center + IVec2::new(index % 5, index / 5) - LOAD_RADIUS)
        .collect();
    for coord in &coords {
        map.insert(*coord, generator.chunk(*coord));
    }

    let mut lands = Lands::default();
    for coord in &coords {
        let area = Area::around(*coord, &map, &generator);
        let plants = view::ChunkLife::new(*coord, &area, &generator).plants;
        lands.0.insert(*coord, Land::new(*coord, &area, &plants));
    }
    let wood = lands.0.values().flat_map(|land| land.wood.keys());
    for tile in wood {
        if ((tile.as_vec2() + 0.5) * TILE_SIZE).distance(middle) < glade {
            map.fell(*tile);
        }
    }
    let place = Place {
        map: &map,
        lands: &lands,
    };
    let mut nature = Nature::default();
    let mut player = Player::new(middle);
    nature.set_weather(sky.wind(), sky.lying());
    nature.set_foliage(sky.foliage());
    nature.set_wet(sky.wet());
    player.set_wind(sky.wind());
    story(&mut nature, &mut player, place);
    let middle = player.pixel_position();

    // Сначала погода: круги от капель рисует природа.
    let mut falling = Falling::default();
    falling.set_foliage(sky.foliage());
    // Щепки и ветки за это время улеглись бы, а на поляне нужны в полёте.
    let settling = if glade > 0.0 { 0 } else { 240 };
    for _ in 0..settling {
        for drop in falling.advance(1.0 / 60.0, sky.air(), sky.wind(), Biome::Forest, middle) {
            if !nature.rain_on(drop, place) {
                falling.splash(drop);
            }
        }
        nature.walk(&mut player, place, Vec2::ZERO, 1);
    }

    println!("листьев в воздухе: {:?}", nature.falling_leaves());
    let mut frame = Frame::in_style(middle, style);
    // Слои размером с холст рисуются точками мира, а в варианте 2 сглаживаются.
    let dense = |layer: &PixelSheet| match style {
        Style::Classic => layer.clone(),
        Style::Painted => {
            let mut layer = layer.clone();
            painted::recolor(&mut layer.rgba);
            painted::enlarge(&layer)
        }
    };
    let (swatches, mut plants) = (ground::sheet(), art::plants_sheet(style));
    let dress =
        Dress::new(sky.lying(), sky.wind().length(), sky.time()).with_foliage(sky.foliage());
    plants.rgba = dress.draw(&plants.rgba, style.detail());
    let sources = single_frames(&art::sources_sheet(style), SOURCE_SIZE * style.detail());
    let creatures = single_frames(&art::animals_sheet(style), SPRITE_SIZE * style.detail());
    let mut lights = vec![Glow::HERO.shine(middle)];
    // Всё, что стоит на земле: низ, лист, сторона кадра, номер кадра, левый верхний угол.
    let mut standing = Vec::new();
    let mut shadows = Vec::new();
    let mut source_shadows = Vec::new();
    let grand_trees = PixelSheet {
        rgba: dress.draw_grand(&grand::sheet_in(sky.foliage()).rgba),
        ..grand::sheet()
    };
    let grand_trees = dense_twin(grand_trees, style);
    let shrubs = dense_twin(
        PixelSheet {
            rgba: dress.draw_shrubs(&shrubs::sheet_in(sky.foliage()).rgba),
            ..shrubs::sheet()
        },
        style,
    );
    let beasts = single_frames(
        &dense_twin(beasts::sheet(), style),
        BEAST_SIZE * style.detail(),
    );
    let mut flat_shadows = Vec::new();
    let mut grand_shadows = Vec::new();
    let mut fireflies = Vec::new();
    let corner = |bottom: Vec2| bottom + Vec2::new(PLANT_SIZE as f32 / -2.0, PLANT_SIZE as f32);
    for coord in coords {
        let area = Area::around(coord, &map, &generator);
        let terrain = Terrain::new(coord, |tile| area.ground(tile));
        let origin = coord * CHUNK_SIZE;
        let started = std::time::Instant::now();
        let picture = match style {
            Style::Classic => terrain.paint(&swatches, Swatch::Water),
            Style::Painted => painted_land::paint(&terrain, area.chunk_at(origin)).remove(0),
        };
        println!("земля чанка: {:?}", started.elapsed());
        let top_left = (origin + IVec2::Y * CHUNK_SIZE).as_vec2() * TILE_SIZE;
        frame.sprite(&picture, picture.width / style.detail(), 0, top_left, 1.0);
        let started = std::time::Instant::now();
        let paving = dense(&super::ramon::ground(coord));
        println!("мощение чанка: {:?}", started.elapsed());
        frame.sprite(&paving, picture.width / style.detail(), 0, top_left, 1.0);
        let chunk = area.chunk_at(origin);
        let mut life = view::ChunkLife::new(coord, &area, &generator);
        life.forget(|tile| map.is_felled(tile));
        for dweller in life.animals {
            let kind = dweller.kind;
            let mut animal = wildlife::settle(&dweller, true);
            if animal.has_flowers() {
                // Пчёлы успевают долететь до цветов.
                let far = Vec2::splat(1e6);
                (0..300).for_each(|_| animal.advance(1.0 / 60.0, far, 0.0, |_| true));
            }
            if !animal.is_out(&wildlife::outdoors(sky)) {
                continue;
            }
            let middle = wildlife::middle(&animal).truncate();
            if let Some([index, shadow]) = wildlife::beast_frames(&animal) {
                let half = Vec2::new(-0.5, 0.5) * BEAST_SIZE as f32;
                let below = wildlife::shadow_middle(&animal).truncate() + half;
                flat_shadows.push((&beasts[shadow], BEAST_SIZE, 0, below));
                let bottom = wildlife::floor(&animal);
                standing.push((bottom, &beasts[index], BEAST_SIZE, 0, middle + half));
                continue;
            }
            let index = animals::frame(kind, animal.pose());
            let top_left = middle + Vec2::new(-8.0, 8.0);
            let bottom = match kind {
                AnimalKind::Firefly => {
                    fireflies.push((index, top_left));
                    continue;
                }
                _ => wildlife::floor(&animal),
            };
            standing.push((bottom, &creatures[index], SPRITE_SIZE, 0, top_left));
        }
        let half = SHRUB_SIZE as f32 / 2.0;
        let shrub_corner = |bottom: Vec2| bottom + Vec2::new(-half, 2.0 * half);
        lights.extend(super::ramon::lamps(coord).map(|place| Glow::LAMP.shine(place)));
        for (bottom, shrub) in super::ramon::flowers(coord) {
            let corner = shrub_corner(bottom);
            if !shrub.is_low() {
                flat_shadows.push((&shrubs, SHRUB_SIZE, shrub.shadow().index(), corner));
            }
            let floor = bottom.y + view::SHRUB_DEPTH;
            standing.push((floor, &shrubs, SHRUB_SIZE, shrub.index(), corner));
        }
        for (tile, plant) in life.plants {
            let bottom = view::plant_bottom(tile, plant);
            if let Some(column) = grand::column(plant) {
                let side = GRAND_SIZE as f32;
                let corner = bottom + Vec2::new(-side / 2.0, side);
                grand_shadows.push(corner);
                standing.push((bottom.y + 2.0, &grand_trees, GRAND_SIZE, column, corner));
                continue;
            }
            if let Some(shrub) = Shrub::of(plant) {
                let corner = shrub_corner(bottom);
                flat_shadows.push((&shrubs, SHRUB_SIZE, shrub.shadow().index(), corner));
                standing.push((bottom.y + 2.0, &shrubs, SHRUB_SIZE, shrub.index(), corner));
                continue;
            }
            shadows.extend(view::plant_shadow(plant).map(|shadow| (shadow, corner(bottom))));
            standing.push((
                bottom.y + 2.0,
                &plants,
                PLANT_SIZE,
                plant.index(),
                corner(bottom),
            ));
            if plant == Plant::Lantern {
                let place = bottom + Vec2::Y * (PLANT_SIZE as f32 / 2.0);
                lights.push(Glow::LANTERN.waking(0.0).shine(place));
                assert_eq!(Glow::LANTERN.shine(place).center, place + FLAME);
            }
        }
        for item in &chunk.items {
            let place = item.position();
            let picture = |view| {
                let index = sources::frame(SOURCES[item.source].icon, view);
                &sources[index.expect("фонари лежат отдельно")]
            };
            let side = SOURCE_SIZE as f32;
            let top_left = place + Vec2::new(-side / 2.0, side - TILE_SIZE / 2.0);
            // Спящих хай-хэта и райда в траве и ракушках не видно.
            let hides = SOURCES[item.source].track() == Track::Hat;
            if !hides || !area.ground(item.tile).hides() {
                source_shadows.push((picture(View::Shadow), top_left));
                standing.push((place.y - 7.0, picture(View::Rest), SOURCE_SIZE, 0, top_left));
            }
            lights.push(Glow::ITEM.waking(0.0).shine(place));
        }
    }
    let size = VIEW_SIZE.as_usizevec2();
    let mut layer = PixelSheet {
        width: size.x,
        height: size.y,
        rgba: vec![0; size.x * size.y * 4],
    };
    let top_left = middle + VIEW_SIZE.as_vec2() * Vec2::new(-0.5, 0.5);
    let started = std::time::Instant::now();
    snow::paint(
        &map,
        &lands,
        sky.lying(),
        middle.as_ivec2(),
        &mut layer.rgba,
    );
    println!("снег: {:?}", started.elapsed());
    frame.sprite(&dense(&layer), size.x, 0, top_left, 1.0);
    let started = std::time::Instant::now();
    let hero_bottom = player.sprite_rect().min.y;
    nature::paint_ground(
        &nature,
        place,
        middle.as_ivec2(),
        hero_bottom,
        &mut layer.rgba,
    );
    println!("слой природы: {:?}", started.elapsed());
    let top_left = middle + VIEW_SIZE.as_vec2() * Vec2::new(-0.5, 0.5);
    frame.sprite(&dense(&layer), size.x, 0, top_left, 1.0);
    for (shadow, place) in shadows {
        frame.sprite(
            &plants,
            PLANT_SIZE,
            shadow.index(),
            place,
            view::SHADOW_OPACITY,
        );
    }
    if let Some(sheets) = pilot {
        for (index, sheet) in sheets.iter().enumerate() {
            let offset = [(-62., 4.), (-38., -16.), (38., -32.), (43., 2.)][index];
            let bottom = middle + Vec2::from(offset);
            let side = sheet.height as f32;
            let place = bottom + Vec2::new(-side / 2., side);
            standing.push((bottom.y + 2., sheet, sheet.height, 0, place));
            match index {
                0 => grand_shadows.push(place),
                1 => flat_shadows.push((&shrubs, SHRUB_SIZE, Shrub::WideShadow.index(), place)),
                2 => flat_shadows.push((&plants, PLANT_SIZE, Plant::NarrowShadow.index(), place)),
                _ => {}
            }
        }
    }
    for (sheet, size, index, place) in flat_shadows {
        frame.sprite(sheet, size, index, place, view::SHADOW_OPACITY);
    }
    for place in grand_shadows {
        let column = grand::shadow_column();
        frame.sprite(
            &grand_trees,
            GRAND_SIZE,
            column,
            place,
            view::SHADOW_OPACITY,
        );
    }
    for (shadow, place) in source_shadows {
        frame.sprite(shadow, SOURCE_SIZE, 0, place, view::SHADOW_OPACITY);
    }
    let hero = match minstrel {
        Some(minstrel) => (*minstrel.picture(&player.figure(), style)).clone(),
        None => player.picture(Skin::Wizard, style),
    };
    let [waves, sparks] = minstrel.map(Minstrel::aura).unwrap_or_default();
    let aura = middle
        + Vec2::new(-0.5, 0.5) * aura::SIZE as f32
        + Vec2::Y * (aura::center_above_ground() - 6.0);
    if minstrel.is_some() {
        frame.sprite(&dense(&waves), aura::SIZE as usize, 0, aura, 1.0);
    }
    // Сторона картинки в точках мира: у музыканта она больше, чем у волшебницы.
    let side = hero.width / style.detail();
    let half = side as f32 / 2.0;
    let feet = player.sprite_position().truncate();
    standing.push((
        player.floor(),
        &hero,
        side,
        0,
        feet + Vec2::new(-half, half),
    ));
    let landmarks;
    {
        let pictures = super::ramon::pictures().iter();
        landmarks = pictures
            .enumerate()
            .filter(|(index, _)| super::ramon::is_shown(*index, &map))
            .map(|(_, picture)| {
                let look = super::ramon::dress::Look::new(sky.foliage(), sky.lying());
                let mut sheet = picture.whole(look);
                if picture.hides_player(&player) {
                    let alphas = sheet.rgba.iter_mut().skip(3).step_by(4);
                    alphas.for_each(|alpha| *alpha = (f32::from(*alpha) * view::FADED) as u8);
                }
                (picture, dense(&sheet))
            })
            .collect::<Vec<_>>();
        for (picture, sheet) in &landmarks {
            for (index, (strip, floor)) in picture.strips().enumerate() {
                let corner = Vec2::new(strip.min.x, strip.max.y);
                standing.push((floor, sheet, strip.width() as usize, index, corner));
            }
        }
    }
    if let Some(traffic) = traffic {
        for (sheet, corner) in &traffic.shadows {
            frame.sprite(sheet, sheet.width, 0, *corner, view::SHADOW_OPACITY);
        }
        lights.extend(&traffic.lights);
        let cars = traffic.standing.iter();
        standing.extend(
            cars.map(|(floor, sheet, size, index, at)| (*floor, sheet, *size, *index, *at)),
        );
    }
    let daytime = traffic.map_or_else(Daytime::default, |traffic| Daytime::at(traffic.hour));
    standing.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, sheet, size, index, place) in standing {
        frame.sprite(sheet, size, index, place, 1.0);
    }

    nature::paint_front(&nature, middle.as_ivec2(), hero_bottom, &mut layer.rgba);
    let top_left = middle + VIEW_SIZE.as_vec2() * Vec2::new(-0.5, 0.5);
    frame.sprite(&dense(&layer), size.x, 0, top_left, 1.0);

    let started = std::time::Instant::now();
    falling.paint(middle.as_ivec2(), &mut layer.rgba);
    nature::paint_high(&nature, middle.as_ivec2(), &mut layer.rgba);
    println!("осадки: {:?}", started.elapsed());
    frame.sprite(&dense(&layer), size.x, 0, top_left, 1.0);

    let mut night = PixelSheet {
        width: VIEW_SIZE.x as usize,
        height: VIEW_SIZE.y as usize,
        rgba: vec![0; (VIEW_SIZE.x * VIEW_SIZE.y * 4) as usize],
    };
    let started = std::time::Instant::now();
    match style {
        Style::Classic => light::paint(
            &mut night.rgba,
            middle.as_ivec2(),
            &lights,
            sky.shade(),
            &daytime,
        ),
        Style::Painted => {
            light::paint_softly(
                &mut night.rgba,
                middle.as_ivec2(),
                &lights,
                sky.shade(),
                &daytime,
            );
        }
    }
    println!("свет: {:?}", started.elapsed());
    let top_left = middle + VIEW_SIZE.as_vec2() * Vec2::new(-0.5, 0.5);
    let width = night.width;
    let night = match style {
        Style::Classic => night,
        Style::Painted => painted::enlarge(&night),
    };
    frame.sprite(&night, width, 0, top_left, 1.0);
    if minstrel.is_some() {
        frame.sprite(&dense(&sparks), aura::SIZE as usize, 0, aura, 1.0);
    }
    for (index, place) in fireflies {
        frame.sprite(&creatures[index], SPRITE_SIZE, 0, place, 1.0);
    }
    frame
}

/// Лист, общий для двух вариантов рисунка, в плотности нужного.
fn dense_twin(sheet: PixelSheet, style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet,
        Style::Painted => painted::enlarge(&sheet),
    }
}

/// Музыкант играет на старте: `cargo test save_minstrel -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_minstrel_world() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/minstrel");
    std::fs::create_dir_all(&folder).unwrap();
    let generator = estate();
    let start = WorldMap::new(generator.start()).start_position();
    let minstrel = Minstrel::playing();
    let sky = Sky::settled(Weather::Sun);
    for style in Style::ALL {
        let frame = draw_glade(&sky, style, generator, start, stand, 0.0, Some(&minstrel));
        frame.save(&folder.join(format!("world_{style:?}.ppm")));
    }
}

/// Улицы с машинами днём, вечером и ночью: `cargo test save_traffic -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_traffic_in_the_world() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/traffic");
    std::fs::create_dir_all(&folder).unwrap();
    let sky = Sky::settled(Weather::Sun);
    std::thread::scope(|scope| {
        for (name, x, y, hour) in [
            ("world-evening", -4683.0, -2814.0, Hour::Evening),
            ("world-night", -2600.0, -2260.0, Hour::Night),
            ("world-day", -2600.0, -2260.0, Hour::Day),
        ] {
            let (sky, folder) = (&sky, &folder);
            scope.spawn(move || {
                let middle = super::ramon::on_screen(Vec2::new(x, y));
                let moment = Moment::find(middle, hour, sky.wind(), |car| match hour {
                    Hour::Day => car.is_pushing,
                    Hour::Night => car.is_braking(),
                    _ => car.blinker().is_some(),
                });
                let (style, world) = (Style::Classic, estate());
                let moment = Some(&moment);
                draw_scene(sky, style, world, middle, stand, 0.0, None, None, moment)
                    .save(&folder.join(format!("{name}.ppm")));
            });
        }
    });
}

/// Герой на мосту, под ним и на его ступенях: `cargo test save_bridge_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_bridge_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
    std::fs::create_dir_all(&folder).unwrap();
    let cross: Story = |_, player, place| {
        for _ in 0..70 {
            player.walk(place.map, player.along(Vec2::X), 1.0 / 60.0);
        }
    };
    let sky = Sky::settled(Weather::Sun);
    std::thread::scope(|scope| {
        for (name, x, y, story) in [
            ("bridge-over", 1210, 928, cross),
            ("bridge-under", 1290, 935, stand as Story),
            ("bridge-behind", 1270, 965, stand),
            ("bridge-stair", 1385, 928, stand),
        ] {
            let (sky, folder) = (&sky, &folder);
            scope.spawn(move || {
                let middle = super::ramon::on_screen(Vec2::new(x as f32, y as f32));
                draw_world(sky, Style::Classic, estate(), middle, story)
                    .save(&folder.join(format!("{name}.ppm")));
            });
        }
    });
}

#[test]
#[ignore = "пишет файлы"]
fn save_ramon_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
    std::fs::create_dir_all(&folder).unwrap();
    let sky = Sky::settled(Weather::Sun);
    let places = [
        ("gate", 136, 30),
        ("yard", 131, 412),
        ("palace", 136, 700),
        ("terrace", 136, 1080),
        ("grotto", 136, 1250),
        ("terrace-west", -40, 885),
        ("stair-east", 256, 1215),
        ("long-stairs", 136, 1480),
        ("slope-road", 520, 1230),
        ("services", -400, 470),
        ("suite", 544, 60),
        ("workshop", -400, 480),
        ("passage", -190, 620),
        ("lawn", 136, -430),
        ("park", 110, -1381),
        ("park-edge", -560, -2050),
        ("park-gate", 137, -110),
        ("park-west", -560, -1408),
        ("park-south", 110, -2200),
        ("park-wall", -330, -2150),
        ("park-east", 690, -1379),
        ("park-corner", 620, -2320),
        ("park-corner-west", -610, -2050),
        ("beds", -206, -505),
        ("west-street", -640, -700),
        ("alley", 136, -640),
        ("school-street", 1200, -300),
        ("january-13", -860, -450),
        ("first-school", 1090, -1270),
        ("cafe", -1250, -1000),
        ("education-center", 1560, -1650),
        ("square", -1000, 700),
        ("water-tower", -1350, -1000),
        ("ravine", -300, 1700),
        ("factory", 20, 2840),
        ("bridge", 1300, 880),
        ("forest", 1100, 1500),
        ("border", 136, -3150),
    ];
    // Кадры друг от друга не зависят, а в каждом много счёта.
    std::thread::scope(|scope| {
        for part in places.chunks(places.len().div_ceil(6)) {
            let (sky, folder) = (&sky, &folder);
            scope.spawn(move || {
                for (name, x, y) in part {
                    let plan = Vec2::new(*x as f32, *y as f32);
                    let middle = super::ramon::on_screen(plan);
                    draw_world(sky, Style::Classic, estate(), middle, stand)
                        .save(&folder.join(format!("{name}.ppm")));
                }
            });
        }
    });
    // Вариант 2 и герой в проёме ворот.
    for (name, style, y) in [
        ("painted", Style::Painted, 44.5),
        ("painted-park", Style::Painted, -20.0),
        ("arch", Style::Classic, 7.5),
    ] {
        let middle = super::iso::to_screen(Vec2::new(8.5, y) * TILE_SIZE);
        draw_world(&sky, style, estate(), middle, stand).save(&folder.join(format!("{name}.ppm")));
    }
}

/// Кварталы от усадьбы до улицы Ленина, 9: `cargo test save_town_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_town_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
    std::fs::create_dir_all(&folder).unwrap();
    let sky = Sky::settled(Weather::Sun);
    std::thread::scope(|scope| {
        for (name, x, y) in [
            ("town-mosina", -2600, -2300),
            ("town-square", -4300, -3700),
            ("town-vlksm", -8000, -4800),
            ("town-crossing", -12720, -5960),
            ("town-lenina-9", -12640, -6690),
            ("town-pyaterochka", -3330, -2480),
            ("town-magnit", -5480, -5400),
            ("town-center", -3640, -2960),
            ("town-flats", -2690, -3060),
            ("town-church", -3690, -2110),
            ("town-towers", -2960, -3430),
            ("town-towers-north", -2760, -2980),
            ("town-market", -5000, -4480),
            ("town-mosina-16", -1180, -2760),
            ("town-lenina-9-fence", -12330, -6620),
            ("corner-9-2", -12400, -6400),
            ("corner-9-2-yard", -12180, -6400),
            ("corner-works", -12800, -6900),
            ("corner-works-south", -12720, -7180),
            ("corner-south", -12300, -7300),
            ("corner-manor", -12100, -6080),
            ("corner-villa", -12950, -5850),
            ("corner-half", -12480, -5640),
            ("corner-orange", -11900, -5600),
            ("town-country", -8300, -5330),
            ("town-yards", -7600, -5600),
            ("yards-line", -11000, -5860),
            ("yards-line-north", -10700, -5560),
        ] {
            let (sky, folder) = (&sky, &folder);
            scope.spawn(move || {
                let middle = super::ramon::on_screen(Vec2::new(x as f32, y as f32));
                draw_world(sky, Style::Classic, estate(), middle, stand)
                    .save(&folder.join(format!("{name}.ppm")));
            });
        }
    });
}

/// Усадьба и лист деревьев по временам года: `cargo test save_season_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_season_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/seasons");
    std::fs::create_dir_all(&folder).unwrap();
    let ring = super::ramon::ring();
    let days = [
        ("1-summer", 0.5, Weather::Sun),
        ("1-wilting", 0.86, Weather::Sun),
        ("2-turning", 1.3, Weather::Sun),
        ("3-falling", 1.65, Weather::Sun),
        ("3-windy", 1.65, Weather::Wind),
        ("4-bare", 2.2, Weather::Sun),
        ("5-snow", 2.2, Weather::Snow),
        ("6-buds", 3.25, Weather::Sun),
        ("7-fresh", 3.55, Weather::Sun),
    ];
    std::thread::scope(|scope| {
        for (name, moment, weather) in days {
            let folder = &folder;
            scope.spawn(move || {
                let sky = Sky::settled(weather).with_year(Year::at(moment));
                for (place, x, y) in [
                    ("park", 110, -1381),
                    ("forest", 1100, 1500),
                    ("alley", 136, -640),
                    ("palace", 136, 700),
                    ("gate", 136, 30),
                    ("ring", ring.x, ring.y),
                    ("tower", -1366, -1010),
                    ("yard", -7600, -5600),
                ] {
                    let middle = super::ramon::on_screen(Vec2::new(x as f32, y as f32));
                    draw_world(&sky, Style::Classic, estate(), middle, stand)
                        .save(&folder.join(format!("{place}-{name}.ppm")));
                }
                let started = std::time::Instant::now();
                let (trees, bushes) = (
                    grand::sheet_in(sky.foliage()),
                    shrubs::sheet_in(sky.foliage()),
                );
                println!("листва {name}: {:?}", started.elapsed());
                let dress = Dress::new(sky.lying(), 0.0, 0.0).with_foliage(sky.foliage());
                for (sheet, rgba, file) in [
                    (&trees, dress.draw_grand(&trees.rgba), "trees"),
                    (&bushes, dress.draw_shrubs(&bushes.rgba), "bushes"),
                ] {
                    let mut out =
                        format!("P6\n{} {}\n255\n", sheet.width, sheet.height).into_bytes();
                    for dot in rgba.chunks_exact(4) {
                        out.extend(if dot[3] == 0 {
                            [109, 144, 88]
                        } else {
                            [dot[0], dot[1], dot[2]]
                        });
                    }
                    std::fs::write(folder.join(format!("{file}-{name}.ppm")), out).unwrap();
                }
            });
        }
    });
}

/// Усадьба под дождём и после него: `cargo test save_puddle_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_puddle_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/puddles");
    std::fs::create_dir_all(&folder).unwrap();
    let walk: Story = |nature, player, place| {
        nature.walk(player, place, Vec2::new(0.9, 0.45), 60);
    };
    let back: Story = |nature, player, place| {
        nature.walk(player, place, Vec2::new(-0.9, -0.45), 95);
        println!("хлюпнуло: {}", nature.water_steps());
    };
    let ring = super::ramon::ring();
    let started = std::time::Instant::now();
    super::ramon::puddles::Puddles::new(IVec2::ZERO);
    println!("лужи чанка: {:?}", started.elapsed());
    std::thread::scope(|scope| {
        for (name, dry) in [("1-rain", 0.0), ("2-after", 35.0)] {
            let folder = &folder;
            scope.spawn(move || {
                let mut sky = Sky::settled(Weather::Rain);
                sky.clear_up(dry);
                for (place, x, y, story) in [
                    ("alley", 136, -640, walk),
                    ("splash", 136, -640, back),
                    ("gate", 136, 30, walk),
                    ("ring", ring.x, ring.y, walk),
                    ("palace", 136, 620, walk),
                ] {
                    let middle = super::ramon::on_screen(Vec2::new(x as f32, y as f32));
                    draw_world(&sky, Style::Classic, estate(), middle, story)
                        .save(&folder.join(format!("{place}-{name}.ppm")));
                }
            });
        }
    });
}

fn fell_and_wait(nature: &mut Nature, player: &mut Player, place: Place, frames: usize) {
    nature.walk(player, place, Vec2::X, 10);
    let hero = player.ground();
    nature.fell_tree(tile_at(hero) - IVec2::X, hero + Vec2::NEG_X * 40.0, place);
    player.swing();
    nature.walk(player, place, Vec2::ZERO, frames);
}

/// Удар топором во все стороны по кадрам: `cargo test save_axe_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_axe_pictures() {
    use crate::art::skin::Skin;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/axe");
    std::fs::create_dir_all(&folder).unwrap();
    let mut rows = ["........"; 8];
    rows[4] = "...@....";
    let map = crate::world::drawn_map::parse(&rows);
    for (skin, style) in Skin::ALL
        .into_iter()
        .flat_map(|skin| Style::ALL.map(|style| (skin, style)))
    {
        let side = skin.side() * style.detail();
        let width = side * 9;
        let mut rgb = [76, 116, 80].repeat(width * side * 4);
        let ways = [Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y];
        for (row, way) in ways.into_iter().enumerate() {
            let mut player = Player::new(map.start_position());
            for frame in 0..65 {
                player.walk(&map, if frame < 20 { way } else { Vec2::ZERO }, 1.0 / 60.0);
                if frame == 25 {
                    player.swing();
                }
                let shots = [27, 31, 35, 37, 38, 39, 40, 48, 62];
                let Some(column) = shots.iter().position(|shot| *shot == frame) else {
                    continue;
                };
                let picture = player.picture(skin, style);
                for (index, dot) in picture.rgba.chunks_exact(4).enumerate() {
                    let (x, y) = (index % side + column * side, index / side + row * side);
                    let alpha = u16::from(dot[3]);
                    for (old, new) in rgb[(y * width + x) * 3..][..3].iter_mut().zip(dot) {
                        let mixed = u16::from(*new) * alpha + u16::from(*old) * (255 - alpha);
                        *old = (mixed / 255) as u8;
                    }
                }
            }
        }
        let mut file = format!("P6\n{width} {}\n255\n", side * 4).into_bytes();
        file.extend(rgb);
        std::fs::write(folder.join(format!("{skin:?}_{style:?}.ppm")), file).unwrap();
    }
}

/// Вырубленная поляна в двух рисунках: `cargo test save_felling_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_felling_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/world");
    std::fs::create_dir_all(&folder).unwrap();
    let generator = estate();
    let forest = super::ramon::on_screen(Vec2::new(1100.0, 1500.0));
    for style in Style::ALL {
        let sky = Sky::settled(Weather::Sun);
        let frame = draw_glade(&sky, style, generator, forest, stand, 70.0, None);
        frame.save(&folder.join(format!("felling_{style:?}.ppm").to_lowercase()));
        // Дерево падает вправо: в воздухе, сразу после удара о землю и потом.
        let stories: [Story; 3] = [
            |nature, player, place| fell_and_wait(nature, player, place, 30),
            |nature, player, place| fell_and_wait(nature, player, place, 48),
            |nature, player, place| fell_and_wait(nature, player, place, 110),
        ];
        for (index, story) in stories.into_iter().enumerate() {
            let frame = draw_glade(&sky, style, generator, forest, story, 70.0, None);
            frame.save(&folder.join(format!("debris_{style:?}_{index}.ppm").to_lowercase()));
        }
    }
}

/// Животные усадьбы крупно, следы на снегу и птицы на верхушках:
/// `cargo test save_wildlife -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_wildlife() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/wildlife");
    std::fs::create_dir_all(&folder).unwrap();
    let grass = ground::sheet();
    let sheet = beasts::sheet();
    let rows = sheet.height / BEAST_SIZE;
    let frames = single_frames(&sheet, BEAST_SIZE);
    // По три вида на кадр, у каждого семь рядов.
    let kinds = rows / 7;
    for (page, first) in (0..kinds).step_by(3).enumerate() {
        let mut frame = Frame::new(Vec2::ZERO);
        for index in 0..40 {
            let corner = Vec2::new(
                (index % 8 * 128) as f32 - 480.0,
                270.0 - (index / 8 * 128) as f32,
            );
            frame.sprite(&grass, 128, Swatch::Grass as usize, corner, 1.0);
        }
        for kind in first..(first + 3).min(kinds) {
            for row in 0..7 {
                for side in 0..beasts::HEADINGS {
                    let picture = &frames[(kind * 7 + row) * beasts::HEADINGS + side];
                    let corner = Vec2::new(
                        ((kind - first) * 320 + side * 39) as f32 - 478.0,
                        150.0 - (row * 42) as f32,
                    );
                    frame.sprite(picture, BEAST_SIZE, 0, corner, 1.0);
                }
            }
        }
        frame.save(&folder.join(format!("beasts{page}.ppm")));
    }

    let walk: Story = |nature, player, place| {
        for way in [
            Vec2::X,
            Vec2::NEG_Y,
            Vec2::new(-1.0, -0.5),
            Vec2::new(-1.0, 0.8),
        ] {
            nature.walk(player, place, way, 50);
        }
    };
    let estate = estate();
    let map = WorldMap::new(estate.start());
    let start = chunk_of(estate.start());
    let near = (0..400).map(|index| start + IVec2::new(index % 20, index / 20) - 10);
    let bird = near
        .flat_map(|coord| {
            view::ChunkLife::new(coord, &Area::around(coord, &map, &estate), &estate).animals
        })
        .find(|life| life.kind == AnimalKind::Magpie)
        .unwrap();
    let on_top = bird.tile.as_vec2() * TILE_SIZE + Vec2::Y * 60.0;
    // Кто поселился недалеко от ворот: голуби на крыше, лиса у норы, стрекоза у лужи.
    let home = |kind: AnimalKind| {
        let near = (0..29 * 29).map(|index| start + IVec2::new(index % 29, index / 29) - 14);
        let mut lives = near.flat_map(|coord| {
            view::ChunkLife::new(coord, &Area::around(coord, &map, &estate), &estate).animals
        });
        let life = lives.find(|life| {
            // Пчёл лучше видно на клумбе, а не под деревьями.
            life.kind == kind && (kind != AnimalKind::Bee || life.blooms.len() > 8)
        });
        let life = life.unwrap();
        let up = life.roost.map_or(0.0, |roost| roost.top);
        life.tile.as_vec2() * TILE_SIZE + Vec2::Y * up
    };
    let after_rain = {
        let mut sky = Sky::settled(Weather::Rain);
        sky.clear_up(12.0);
        sky
    };
    std::thread::scope(|scope| {
        for (name, kind) in [
            ("roof", AnimalKind::Pigeon),
            ("den", AnimalKind::Fox),
            ("bees", AnimalKind::Bee),
            ("puddle", AnimalKind::Dragonfly),
            ("snails", AnimalKind::Snail),
        ] {
            let (home, after_rain, folder) = (&home, &after_rain, &folder);
            scope.spawn(move || {
                let sky = match kind {
                    AnimalKind::Dragonfly | AnimalKind::Snail => after_rain.clone(),
                    _ => Sky::settled(Weather::Sun),
                };
                let middle = home(kind) - Vec2::Y * 24.0;
                draw_world(&sky, Style::Classic, estate, middle, stand)
                    .save(&folder.join(format!("home_{name}.ppm")));
            });
        }
    });
    let lawn = super::ramon::on_screen(Vec2::new(136.0, -430.0));
    let shots = [
        ("tops", Weather::Sun, &estate, on_top, stand as Story),
        ("lawn", Weather::Sun, &estate, lawn, walk),
        ("snow", Weather::Snow, &estate, lawn, walk),
    ];
    std::thread::scope(|scope| {
        for (name, weather, generator, middle, story) in shots {
            let folder = &folder;
            scope.spawn(move || {
                let sky = Sky::settled(weather);
                draw_world(&sky, Style::Classic, *generator, middle, story)
                    .save(&folder.join(format!("{name}.ppm")));
            });
        }
    });
}

/// Ворота, аллея и лес под каждой погодой: `cargo test save_weather_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_weather_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/weather");
    std::fs::create_dir_all(&folder).unwrap();
    println!("{}", folder.canonicalize().unwrap().display());
    let [gate, alley, forest] = [(136.0, 30.0), (136.0, -640.0), (1100.0, 1500.0)]
        .map(|(x, y)| super::ramon::on_screen(Vec2::new(x, y)));
    for weather in Weather::ALL {
        let sky = Sky::settled(weather);
        for (name, place) in [("gate", gate), ("alley", alley), ("forest", forest)] {
            let story: Story = |nature, player, place| {
                nature.walk(player, place, Vec2::new(0.9, -0.4), 60);
            };
            for style in Style::ALL {
                let frame = draw_world(&sky, style, estate(), place, story);
                let file = format!("{style:?}_{weather:?}_{name}.ppm").to_lowercase();
                frame.save(&folder.join(file));
            }
        }
    }
}

/// Новые кадры крупно на траве: рисунок удобно проверять без поиска по миру.
#[test]
#[ignore = "пишет файлы"]
fn save_flora_and_animals() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/world");
    std::fs::create_dir_all(&folder).unwrap();
    let mut frame = Frame::new(Vec2::ZERO);
    let grass = ground::sheet();
    for index in 0..6 {
        let corner = Vec2::new(
            (index % 3 * 128) as f32 - 160.0,
            90.0 - (index / 3 * 128) as f32,
        );
        frame.sprite(&grass, 128, Swatch::Grass as usize, corner, 1.0);
    }
    let plants = plants::sheet();
    let first = Plant::Fern.index();
    for index in first..Plant::WideShadow.index() {
        let place = index - first;
        let corner = Vec2::new(
            (place % 7 * 45) as f32 - 160.0,
            104.0 - (place / 7 * 36) as f32,
        );
        frame.sprite(&plants, PLANT_SIZE, index, corner, 1.0);
    }
    for (index, creature) in single_frames(&animals::sheet(), SPRITE_SIZE)
        .iter()
        .enumerate()
    {
        let corner = Vec2::new(
            (index % 18 * 17) as f32 - 156.0,
            -18.0 - (index / 18 * 17) as f32,
        );
        frame.sprite(creature, SPRITE_SIZE, 0, corner, 1.0);
    }
    frame.save(&folder.join("flora.ppm"));

    let mut frame = Frame::new(Vec2::ZERO);
    for index in 0..6 {
        let ground = [Swatch::Grass, Swatch::Sand][index / 3];
        let corner = Vec2::new(
            (index % 3 * 128) as f32 - 160.0,
            90.0 - (index / 3 * 90) as f32,
        );
        frame.sprite(&grass, 128, ground as usize, corner, 1.0);
    }
    let forest = [
        Plant::BigTree,
        Plant::Spruce,
        Plant::SpruceSecond,
        Plant::SmallSpruce,
        Plant::Linden,
        Plant::LindenSecond,
        Plant::SmallLinden,
    ];
    let shore = [
        Plant::Birch,
        Plant::Pine,
        Plant::PineSecond,
        Plant::LymeGrass,
        Plant::LymeGrassSecond,
        Plant::Seaweed,
        Plant::SeaweedSecond,
    ];
    for (row, line) in [forest, shore].into_iter().enumerate() {
        for (column, plant) in line.into_iter().enumerate() {
            let corner = Vec2::new((column * 45) as f32 - 160.0, 70.0 - (row * 90) as f32);
            frame.sprite(&plants, PLANT_SIZE, plant.index(), corner, 1.0);
        }
    }
    frame.save(&folder.join("trees.ppm"));

    // Источники на траве и на песке: сверху молчат, снизу поют.
    let mut frame = Frame::new(Vec2::ZERO);
    for index in 0..6 {
        let ground = [Swatch::Grass, Swatch::Sand][index / 3];
        let corner = Vec2::new(
            (index % 3 * 128) as f32 - 160.0,
            90.0 - (index / 3 * 90) as f32,
        );
        frame.sprite(&grass, 128, ground as usize, corner, 1.0);
    }
    let pictures = single_frames(&sources::sheet(), SOURCE_SIZE);
    let shown = SOURCES.iter().filter(|source| !source.is_lantern());
    for (index, source) in shown.enumerate() {
        // Лесные и пляжные источники чередуются.
        let (column, beach) = (index / 2, index % 2);
        for (row, view) in [View::Rest, View::Sing].into_iter().enumerate() {
            let corner = Vec2::new(
                (column * 60) as f32 - 140.0,
                86.0 - (beach * 90 + row * 42) as f32,
            );
            for (view, alpha) in [(View::Shadow, view::SHADOW_OPACITY), (view, 1.0)] {
                let picture = &pictures[sources::frame(source.icon, view).unwrap()];
                frame.sprite(picture, SOURCE_SIZE, 0, corner, alpha);
            }
        }
    }
    frame.save(&folder.join("sources.ppm"));
}

/// Рисунок варианта 2 крупно: все растения и герой со всех сторон.
#[test]
#[ignore = "пишет файлы"]
fn save_painted_sheets() {
    use crate::art::painted::{Paint, ground as land, plants as painted};
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/painted");
    std::fs::create_dir_all(&folder).unwrap();
    let save = |name: &str, columns: usize, frames: &[PixelSheet]| {
        let side = frames[0].width;
        let size = IVec2::new(
            (columns * side) as i32,
            (frames.len().div_ceil(columns) * side) as i32,
        );
        let mut paint = Paint::new(size);
        for y in 0..size.y {
            for x in 0..size.x {
                let tone = land::SWATCHES.grass.at(IVec2::new(x, y));
                paint.put(x, y, land::GRASS[tone as usize]);
                let (column, row) = (x as usize / side, y as usize / side);
                let Some(frame) = frames.get(row * columns + column) else {
                    continue;
                };
                let start = ((y as usize % side) * side + x as usize % side) * 4;
                let dot = &frame.rgba[start..start + 4];
                if dot[3] == 255 {
                    paint.put(x, y, u32::from_be_bytes([0, dot[0], dot[1], dot[2]]));
                }
            }
        }
        let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
        file.extend(paint.into_sheet().rgba.chunks(4).flat_map(|dot| &dot[..3]));
        std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
    };
    save(
        "plants",
        10,
        &single_frames(&painted::sheet(), PLANT_SIZE * 2),
    );

    let rows = ["........"; 8];
    let mut rows = rows;
    rows[3] = "...@....";
    let map = super::drawn_map::parse(&rows);
    let mut heroes = Vec::new();
    let ways = [
        Vec2::NEG_Y,
        Vec2::ONE * -0.7,
        Vec2::NEG_X,
        Vec2::new(-0.7, 0.7),
        Vec2::Y,
    ];
    let ways = ways
        .into_iter()
        .chain([Vec2::ONE * 0.7, Vec2::X, Vec2::new(0.7, -0.7)]);
    for way in ways.clone() {
        let mut player = Player::new(map.start_position());
        for _ in 0..20 {
            player.walk(&map, way * 0.4, 1.0 / 60.0);
        }
        for _ in 0..60 {
            player.walk(&map, Vec2::ZERO, 1.0 / 60.0);
        }
        heroes.push(player.picture(Skin::Wizard, Style::Painted));
    }
    for way in ways {
        let mut player = Player::new(map.start_position());
        for _ in 0..34 {
            player.walk(&map, way, 1.0 / 60.0);
        }
        heroes.push(player.picture(Skin::Wizard, Style::Painted));
    }
    save("hero", 8, &heroes);
}
