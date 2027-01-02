//! Проверки генератора и картинки для просмотра глазами.

use std::collections::HashSet;

use super::{
    canvas::{Cloth, Dye},
    *,
};
use crate::{weather::Daylight, world::Biome};

fn shots() -> impl Iterator<Item = Shot> {
    View::ALL.into_iter().flat_map(|view| {
        Clip::ALL.into_iter().flat_map(move |clip| {
            (0..clip.frames()).map(move |frame| Shot {
                clip,
                frame: frame as u8,
                view,
                breeze: 0,
                blinks: false,
            })
        })
    })
}

fn still(view: View) -> Shot {
    Shot {
        clip: Clip::Idle,
        frame: 0,
        view,
        breeze: 0,
        blinks: false,
    }
}

fn colors(sheet: &PixelSheet) -> HashSet<[u8; 4]> {
    let dots = sheet.rgba.as_chunks::<4>().0;
    dots.iter().filter(|dot| dot[3] == 255).copied().collect()
}

fn filled(layer: &Layer) -> usize {
    Layer::places()
        .filter(|at| layer.get(*at).is_some())
        .count()
}

fn scenes() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for daylight in [Daylight::Ray, Daylight::Cloud] {
        for biome in [Biome::Forest, Biome::Beach] {
            for lamp in [Vec2::ZERO, Vec2::X, Vec2::NEG_Y, Vec2::new(-1.0, 1.0)] {
                for spark in [Spark::None, Spark::Gold, Spark::Teal] {
                    let power = lamp.length().min(1.0);
                    let scene = Scene::new(daylight, biome).with_lamp(lamp, power);
                    scenes.push(scene.with_spark(spark));
                }
            }
        }
    }
    scenes
}

#[test]
fn heroes_use_a_small_palette() {
    for look in [Look::MINSTREL, Look::WIZARD, Look::MILA] {
        assert!((20..=28).contains(&look.dyes.count()));
        for shot in shots() {
            let sheet = picture(&look, shot, Scene::default(), Style::Classic);
            assert!(colors(&sheet).len() <= 28, "{shot:?}");
        }
    }
}

#[test]
fn every_direction_has_its_own_view() {
    for (index, view) in View::ALL.into_iter().enumerate() {
        let turn = std::f32::consts::FRAC_PI_4 * (index as f32 - 2.0);
        for shift in [-0.3, 0.0, 0.3] {
            assert_eq!(View::of(Vec2::from_angle(turn + shift)), view);
        }
    }
    for look in [Look::MINSTREL, Look::WIZARD, Look::MILA] {
        let seen: HashSet<_> = View::ALL
            .map(|view| {
                picture(&look, still(view), Scene::default(), Style::Classic)
                    .rgba
                    .clone()
            })
            .into();
        assert_eq!(seen.len(), View::ALL.len());
    }
}

#[test]
fn turning_left_mirrors_turning_right() {
    let pairs = [
        (View::FrontRight, View::FrontLeft),
        (View::Right, View::Left),
        (View::BackRight, View::BackLeft),
    ];
    for look in [Look::MINSTREL, Look::WIZARD, Look::MILA] {
        for (right, left) in pairs {
            assert_eq!(
                layer(&look, still(right)).mirrored(),
                *layer(&look, still(left))
            );
        }
    }
}

#[test]
fn eyes_are_seen_only_from_the_front() {
    // Нижний край радужки: такого цвета больше нет ни на чём.
    let eyes = |look: &Look, view: View| {
        let layer = layer(look, still(view));
        let iris = Dye::new(Cloth::Ink, 1);
        Layer::places()
            .filter(|at| layer.get(*at) == Some(iris))
            .count()
    };
    for look in [Look::MINSTREL, Look::WIZARD, Look::MILA] {
        for (view, count) in [
            (View::Front, 2),
            (View::FrontRight, 2),
            (View::Right, 1),
            (View::BackRight, 0),
            (View::Back, 0),
        ] {
            assert_eq!(eyes(&look, view), count, "{view:?}");
        }
    }
}

#[test]
fn every_part_fits_the_picture() {
    let looks = [
        Look::WIZARD,
        Look::MINSTREL,
        Look::MILA,
        Look::minstrel(3),
        Look::minstrel(9),
    ];
    for look in looks {
        for shot in shots() {
            for breeze in [-2, 0, 2] {
                let layer = layer(&look, Shot { breeze, ..shot });
                // Контуру нужна ещё одна точка снаружи.
                for at in Layer::places().filter(|at| layer.get(*at).is_some()) {
                    let inside = (1..WIDTH - 1).contains(&at.x) && (1..HEIGHT - 1).contains(&at.y);
                    assert!(inside, "{shot:?}, ветер {breeze}: {at}");
                }
            }
        }
    }
}

#[test]
fn frames_of_one_clip_keep_the_proportions() {
    let looks = [Look::MINSTREL, Look::WIZARD];
    for (look, view) in looks
        .into_iter()
        .flat_map(|look| View::ALL.map(|view| (look, view)))
    {
        for clip in [Clip::Idle, Clip::Walk, Clip::Run, Clip::Listen] {
            let sizes = (0..clip.frames())
                .map(|frame| filled(&layer(&look, still(view).doing(clip, frame))) as f32);
            let sizes: Vec<_> = sizes.collect();
            let (low, high) = sizes.iter().fold((f32::MAX, 0.0_f32), |(low, high), size| {
                (low.min(*size), high.max(*size))
            });
            assert!(high / low < 1.15, "{view:?} {clip:?}: {low}…{high}");
        }
    }
}

#[test]
fn light_changes_colors_but_not_the_shape() {
    for view in View::ALL {
        let plain = picture(
            &Look::MINSTREL,
            still(view),
            Scene::default(),
            Style::Classic,
        );
        let mut seen = HashSet::new();
        for scene in scenes() {
            let sheet = picture(&Look::MINSTREL, still(view), scene, Style::Classic);
            let alphas = |sheet: &PixelSheet| -> Vec<u8> {
                sheet.rgba.iter().skip(3).step_by(4).copied().collect()
            };
            assert_eq!(alphas(&sheet), alphas(&plain), "{scene:?}");
            assert!(colors(&sheet).len() <= 28);
            seen.insert(sheet.rgba.clone());
        }
        assert_eq!(seen.len(), scenes().len(), "каждый свет виден");
    }
}

#[test]
fn lit_side_follows_the_lamp() {
    let brightness = |way: Vec2| {
        let scene = Scene::default().with_lamp(way, 1.0);
        let sheet = picture(&Look::MINSTREL, still(View::Back), scene, Style::Classic);
        let sum = |from: usize, to: usize| -> u32 {
            let rows = sheet.rgba.chunks(HERO_SIZE * 4).take(18);
            let dots = rows.flat_map(|row| row[from * 4..to * 4].as_chunks::<4>().0);
            dots.map(|dot| dot[..3].iter().map(|part| u32::from(*part)).sum::<u32>())
                .sum()
        };
        sum(0, 24) as f32 / sum(24, 48) as f32
    };
    assert!(brightness(Vec2::NEG_X) > brightness(Vec2::X) * 1.05);
}

#[test]
fn seed_gives_the_same_person_and_other_seeds_give_others() {
    let mut people = HashSet::new();
    for seed in 0..64 {
        assert_eq!(Look::minstrel(seed), Look::minstrel(seed));
        assert!(Look::minstrel(seed).instrument.is_some());
        assert!(Look::villager(seed).instrument.is_none());
        people.insert(Look::minstrel(seed));
        people.insert(Look::villager(seed));
    }
    assert!(people.len() > 110, "{}", people.len());
}

#[test]
fn part_can_be_changed_alone() {
    let guitarist = Look {
        instrument: Some(Instrument::Guitar),
        ..Look::MINSTREL
    };
    let (old, new) = (
        layer(&Look::MINSTREL, still(View::Front)),
        layer(&guitarist, still(View::Front)),
    );
    // Выше плеч ничего не изменилось.
    assert_ne!(old, new);
    let above = Layer::places().filter(|at| at.y < 15);
    assert!(above.into_iter().all(|at| old.get(at) == new.get(at)));
}

#[test]
fn ready_picture_is_remembered() {
    // Редкий рецепт: таблица общая, и другие тесты могли бы её как раз очистить.
    let draw = || {
        picture(
            &Look::villager(777),
            still(View::Right),
            Scene::default(),
            Style::Painted,
        )
    };
    let sheet = draw();
    assert_eq!(sheet.width, HERO_SIZE * 2);
    assert_eq!(*sheet, *draw());
    let started = std::time::Instant::now();
    for _ in 0..1000 {
        draw();
    }
    assert!(
        started.elapsed().as_millis() < 100,
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn mila_waits_and_dances_in_all_directions() {
    for view in View::ALL {
        let mut motions = Vec::new();
        for clip in [Clip::Idle, Clip::Wait, Clip::Dance] {
            let frames: HashSet<_> = (0..clip.frames())
                .map(|i| {
                    picture(
                        &Look::MILA,
                        still(view).doing(clip, i),
                        Scene::default(),
                        Style::Classic,
                    )
                    .rgba
                    .clone()
                })
                .collect();
            assert!(frames.len() >= 3, "{view:?} {clip:?}");
            assert!(!motions.contains(&frames), "{view:?} {clip:?}");
            motions.push(frames);
        }
    }
}

/// Сырые кадры 48×48, сначала по сторонам View::ALL, затем по времени.
/// Тень остаётся на земле при прыжке, поэтому сохраняем её отдельно.
#[test]
#[ignore = "пишет файлы"]
fn save_mila_frames() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mila");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("shadow.rgba"), shadow(Style::Classic).rgba).unwrap();
    for clip in [
        Clip::Idle,
        Clip::Walk,
        Clip::Run,
        Clip::Jump,
        Clip::Wait,
        Clip::Dance,
        Clip::Play,
    ] {
        let mut bytes = Vec::new();
        for view in View::ALL {
            for frame in 0..clip.frames() {
                let shot = still(view).doing(clip, frame);
                let sheet = picture(&Look::MILA, shot, Scene::default(), Style::Classic);
                for pixel in sheet.rgba.as_chunks::<4>().0 {
                    bytes.extend_from_slice(if pixel[3] == 255 { pixel } else { &[0; 4] });
                }
            }
        }
        std::fs::write(folder.join(format!("{clip:?}.rgba")), bytes).unwrap();
    }
}

/// Картинка из одинаковых клеток на цвете травы.
struct Board {
    columns: usize,
    rgb: Vec<u8>,
}

impl Board {
    fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rgb: [0x3c, 0x5c, 0x4a].repeat(columns * rows * HERO_SIZE * HERO_SIZE),
        }
    }

    fn put(&mut self, column: usize, row: usize, sheet: &PixelSheet) {
        for (index, dot) in sheet.rgba.as_chunks::<4>().0.iter().enumerate() {
            let x = column * HERO_SIZE + index % HERO_SIZE;
            let y = row * HERO_SIZE + index / HERO_SIZE;
            let start = (y * self.columns * HERO_SIZE + x) * 3;
            let alpha = u16::from(dot[3]);
            for (old, new) in self.rgb[start..start + 3].iter_mut().zip(dot) {
                *old = ((u16::from(*new) * alpha + u16::from(*old) * (255 - alpha)) / 255) as u8;
            }
        }
    }

    /// Точки увеличены в `scale` раз без сглаживания.
    fn save(&self, name: &str, scale: usize) {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/minstrel");
        std::fs::create_dir_all(&folder).unwrap();
        let width = self.columns * HERO_SIZE;
        let height = self.rgb.len() / 3 / width;
        let mut file = format!("P6\n{} {}\n255\n", width * scale, height * scale).into_bytes();
        for y in 0..height * scale {
            for x in 0..width * scale {
                let start = (y / scale * width + x / scale) * 3;
                file.extend(&self.rgb[start..start + 3]);
            }
        }
        std::fs::write(folder.join(format!("{name}_x{scale}.ppm")), file).unwrap();
    }
}

/// Музыкант, все его движения, свет и другие персонажи: `cargo test save_minstrel -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_minstrel_pictures() {
    let mut base = Board::new(View::ALL.len(), 1);
    for (column, view) in View::ALL.into_iter().enumerate() {
        let sheet = picture(
            &Look::MINSTREL,
            still(view),
            Scene::default(),
            Style::Classic,
        );
        base.put(column, 0, &sheet);
    }
    for scale in [1, 4, 8] {
        base.save("base", scale);
    }

    for view in View::ALL {
        let mut board = Board::new(12, Clip::ALL.len());
        for (row, clip) in Clip::ALL.into_iter().enumerate() {
            for frame in 0..clip.frames() {
                let shot = still(view).doing(clip, frame);
                let sheet = picture(&Look::MINSTREL, shot, Scene::default(), Style::Classic);
                board.put(frame, row, &sheet);
            }
        }
        board.save(&format!("clips_{view:?}"), 1);
        board.save(&format!("clips_{view:?}"), 4);
    }

    let scenes = scenes();
    let mut board = Board::new(12, scenes.len() / 12);
    for (index, scene) in scenes.iter().enumerate() {
        let shot = still(View::Front).doing(Clip::Play, 5);
        let sheet = picture(&Look::MINSTREL, shot, *scene, Style::Classic);
        board.put(index % 12, index / 12, &sheet);
    }
    board.save("light", 4);

    let views = [
        View::Front,
        View::FrontRight,
        View::Right,
        View::BackRight,
        View::Back,
    ];
    let mut board = Board::new(16, 2 * views.len());
    for seed in 0..16 {
        for (half, look) in [Look::minstrel(seed), Look::villager(seed)]
            .into_iter()
            .enumerate()
        {
            for (row, view) in views.into_iter().enumerate() {
                let sheet = picture(&look, still(view), Scene::default(), Style::Classic);
                board.put(seed as usize, half * views.len() + row, &sheet);
            }
        }
    }
    board.save("family", 3);
}
