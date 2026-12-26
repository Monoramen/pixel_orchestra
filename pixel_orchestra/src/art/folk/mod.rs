//! Генератор персонажей: волшебник, музыкант и жители мира собираются из частей.
//!
//! Путь картинки: рецепт [`Look`] и поза [`Pose`] → слои из масок и лент → один рисунок красками →
//! свет меняет ступени красок и палитру → пиксели. Случайности в кадрах нет: `seed` выбирает только
//! рецепт, поэтому между кадрами ничего не дрожит.
//!
//! Готовое помнит [`Memory`]: маски разбираются один раз на кадр анимации, а не каждый кадр игры.

mod canvas;
mod draw;
mod dye;
mod finery;
mod instrument;
mod light;
mod look;
mod masks;
mod pose;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, LazyLock, Mutex},
};

use bevy::math::{IVec2, Vec2, Vec3};

pub use instrument::Instrument;
pub use light::{Scene, Spark};
pub use look::{Hair, Look, Neckwear, Wrap};
pub use pose::{Angle, Clip, DRAW_FRAMES, STRUM_FRAMES, View};

use super::{
    axe::Axe,
    hero::{Figure, HERO_SIZE},
    painted,
    palette::{self},
    pixels::PixelSheet,
    style::Style,
};
use canvas::{FLOOR, HEIGHT, Layer, WIDTH};
use pose::Pose;

/// Кадр 32×48 лежит посередине общей картинки героя 48×48.
const LEFT: i32 = (HERO_SIZE as i32 - WIDTH) / 2;
/// Быстрее этого по вертикали — взлёт или падение, медленнее — верх прыжка.
const TOP_OF_JUMP: f32 = 20.0;
/// Кадров дыхания в секунду.
const BREATH: f32 = 4.0;
/// Столько картинок хватает на все движения при нескольких видах света.
const REMEMBERED: usize = 2048;

/// Что снято: движение, номер кадра и сторона.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shot {
    pub clip: Clip,
    pub frame: u8,
    pub view: View,
    /// Ветер вдоль экрана, от −2 до 2.
    pub breeze: i8,
    pub blinks: bool,
}

impl Shot {
    /// Кадр для позы героя: поза общая у всех, а здесь из неё нужны сторона, фаза шага и прыжок.
    pub fn of(figure: &Figure) -> Self {
        let forward = figure.forward;
        let view = View::of(forward);
        let (clip, frame) = if figure.axe.is_some() && figure.going < 0.3 {
            let lean = (figure.chest - figure.hips).truncate().dot(forward);
            (Clip::Chop, (lean.round() + 1.0).clamp(0.0, 4.0) as usize)
        } else if figure.airborne {
            let frame = match figure.climb {
                climb if climb > TOP_OF_JUMP => 0,
                climb if climb < -TOP_OF_JUMP => 2,
                _ => 1,
            };
            (Clip::Jump, frame)
        } else if figure.going > 0.3 {
            let clip = if figure.run > 0.5 {
                Clip::Run
            } else {
                Clip::Walk
            };
            // Первой в таблице стоит дальняя нога, а спереди — та, что слева на экране.
            let other_leg = if view == View::Front || view.is_mirrored() {
                4
            } else {
                0
            };
            (clip, (figure.phase * 8.0) as usize + other_leg)
        } else {
            (Clip::Idle, (figure.clock * BREATH) as usize)
        };
        Self {
            clip,
            frame: (frame % clip.frames()) as u8,
            view,
            breeze: (figure.breeze.x * 2.4).round().clamp(-2.0, 2.0) as i8,
            blinks: figure.eyes_closed,
        }
    }

    /// Тот же персонаж на том же месте, но занят другим.
    pub fn doing(self, clip: Clip, frame: usize) -> Self {
        Self {
            clip,
            frame: (frame % clip.frames()) as u8,
            ..self
        }
    }

    fn pose(self) -> Pose {
        let mut pose = Pose::of(self.clip, usize::from(self.frame), self.view);
        pose.blow(f32::from(self.breeze), self.view);
        if self.blinks {
            pose.close_eyes();
        }
        pose
    }
}

/// Рисунки красками и готовые картинки. Рисование — чистая функция, поэтому помнить её можно
/// одной таблицей на всю игру.
#[derive(Default)]
struct Memory {
    layers: HashMap<(Look, Shot), Arc<Layer>>,
    sheets: HashMap<(Look, Shot, Scene, Style), Arc<PixelSheet>>,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn remember<K: Hash + Eq, V>(
    table: impl Fn(&mut Memory) -> &mut HashMap<K, Arc<V>>,
    key: K,
    make: impl FnOnce() -> V,
) -> Arc<V> {
    let lock = || MEMORY.lock().expect("рисование под замком не паникует");
    if let Some(ready) = table(&mut lock()).get(&key) {
        return ready.clone();
    }
    // Рисуем без замка: внутри нужна та же память.
    let made = Arc::new(make());
    let mut memory = lock();
    let table = table(&mut memory);
    if table.len() >= REMEMBERED {
        table.clear();
    }
    table.insert(key, made.clone());
    made
}

fn layer(look: &Look, shot: Shot) -> Arc<Layer> {
    remember(
        |memory| &mut memory.layers,
        (*look, shot),
        || draw::draw(look, &shot.pose(), shot.view),
    )
}

/// Картинка кадра 48×48 точек мира вместе с тенью под ногами. В прыжке тени нет: она на земле.
pub fn picture(look: &Look, shot: Shot, scene: Scene, style: Style) -> Arc<PixelSheet> {
    remember(
        |memory| &mut memory.sheets,
        (*look, shot, scene, style),
        || finish(&layer(look, shot), look, shot, scene, style),
    )
}

/// Персонаж с топором. Топор движется плавно, поэтому каждый кадр на готовое тело кладутся руки.
pub fn chopping(look: &Look, figure: &Figure, axe: &Axe, scene: Scene, style: Style) -> PixelSheet {
    let shot = Shot::of(figure).doing(Clip::Chop, usize::from(Shot::of(figure).frame));
    let body = layer(look, shot);
    // Кисти держат топорище на высоте груди, а она у маленького ниже.
    let down = look.build.short() as f32;
    let axe = &axe.lowered(down);
    let hands = figure
        .arms
        .map(|arm| arm.map(|place| place - Vec3::Z * down));
    let arms = draw::arms_with_axe(look, &shot.pose(), shot.view, hands, axe);
    // Со спины и на замахе топор за головой, при ударе — перед телом.
    let is_behind = matches!(shot.view.angle(), Angle::HalfBack | Angle::Back) || axe.way.z > 0.6;
    let (mut whole, over) = if is_behind {
        (arms, &*body)
    } else {
        ((*body).clone(), &arms)
    };
    whole.cover(over);
    let mut sheet = finish(&whole, look, shot, scene, style);
    axe.paint_trail(&mut sheet);
    sheet
}

/// Точка картинки, где кисть, поднятая справа на экране: в ней палочка дирижёра.
pub fn raised_hand(look: &Look, shot: Shot) -> IVec2 {
    draw::raised_hand(look, &shot.pose()) + IVec2::X * LEFT
}

/// Одна тень, без персонажа.
pub fn shadow(style: Style) -> PixelSheet {
    let mut sheet = empty();
    cast_shadow(&mut sheet);
    dense(sheet, style)
}

fn finish(layer: &Layer, look: &Look, shot: Shot, scene: Scene, style: Style) -> PixelSheet {
    let lit = light::outline(&light::shine(layer, scene.from()), scene.from());
    let dyes = scene.tint(look.dyes);
    let mut sheet = empty();
    for at in Layer::places() {
        if let Some(dye) = lit.get(at) {
            let start = start_of(at + IVec2::X * LEFT);
            sheet.rgba[start..start + 4].copy_from_slice(&painted::rgba(dyes.color(dye)));
        }
    }
    if shot.clip != Clip::Jump {
        cast_shadow(&mut sheet);
    }
    dense(sheet, style)
}

fn empty() -> PixelSheet {
    PixelSheet {
        width: HERO_SIZE,
        height: HERO_SIZE,
        rgba: vec![0; HERO_SIZE * HERO_SIZE * 4],
    }
}

fn start_of(at: IVec2) -> usize {
    (at.y as usize * HERO_SIZE + at.x as usize) * 4
}

/// Вариант 2 вдвое плотнее: лесенки срезаны, но новых цветов и полутонов нет.
fn dense(sheet: PixelSheet, style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet,
        Style::Painted => painted::enlarge(&sheet),
    }
}

/// Тень на земле: узкая густая полоса у подошв и бледный овал вправо от света.
fn cast_shadow(sheet: &mut PixelSheet) {
    let [red, green, blue, _] = palette::rgba('z').expect("цвет тени есть в палитре");
    let floor = FLOOR as f32;
    let spots = [
        (Vec2::new(24.5, floor), Vec2::new(8.0, 1.6), 190),
        (Vec2::new(27.0, floor - 0.5), Vec2::new(9.5, 3.0), 120),
    ];
    for at in (FLOOR - 4..HEIGHT).flat_map(|y| (0..HERO_SIZE as i32).map(move |x| IVec2::new(x, y)))
    {
        let point = at.as_vec2() + 0.5;
        let spot = spots
            .iter()
            .find(|(middle, size, _)| ((point - middle) / size).length_squared() <= 1.0);
        let start = start_of(at);
        let dot = &mut sheet.rgba[start..start + 4];
        if let Some((.., alpha)) = spot
            && dot[3] == 0
        {
            dot.copy_from_slice(&[red, green, blue, *alpha]);
        }
    }
}
