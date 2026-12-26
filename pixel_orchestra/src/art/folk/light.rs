//! Свет на готовом рисунке. Рисунок хранит только краски, а здесь решается, что из них освещено
//! и каким цветом. Меняются лишь ступени красок и палитра, поэтому точки остаются точками,
//! полутонов на краях нет, а цветов столько же, сколько было.

use bevy::math::{IVec2, Vec2};

use super::{
    canvas::{Cloth, Dye, Layer, OUTLINE},
    dye::Dyes,
};
use crate::{art::painted::Rgb, weather::Daylight, world::Biome};

/// Вспышка от ноты: на сильную долю золотая, на слабую бирюзовая.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spark {
    None,
    Gold,
    Teal,
}

/// Чем освещён персонаж. Значений немного, поэтому картинки можно помнить.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scene {
    /// Откуда светит на экране, ось Y вниз: −1, 0 или 1 по каждой оси.
    from: (i8, i8),
    /// Насколько близко лампа: 0 — её нет, 2 — рядом.
    lamp: u8,
    daylight: Daylight,
    biome: Biome,
    spark: Spark,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new(Daylight::Edge, Biome::Forest)
    }
}

impl Scene {
    /// Свет неба падает сверху слева, как во всём мире.
    pub fn new(daylight: Daylight, biome: Biome) -> Self {
        Self {
            from: (-1, -1),
            lamp: 0,
            daylight,
            biome,
            spark: Spark::None,
        }
    }

    /// Рядом лампа. `way` — направление к ней, ось Y вверх, `power` — от 0 до 1.
    pub fn with_lamp(self, way: Vec2, power: f32) -> Self {
        let lamp = (power * 2.0).round().clamp(0.0, 2.0) as u8;
        if lamp == 0 {
            return self;
        }
        // Восемь сторон: граница между ними — под углом 22,5 градуса.
        let side = |part: f32| (part * 1.3).round().clamp(-1.0, 1.0) as i8;
        let way = way.normalize_or(Vec2::Y);
        Self {
            from: (side(way.x), -side(way.y)),
            lamp,
            ..self
        }
    }

    pub fn with_spark(self, spark: Spark) -> Self {
        Self { spark, ..self }
    }

    pub(super) fn from(self) -> IVec2 {
        IVec2::new(self.from.0.into(), self.from.1.into())
    }

    /// Палитра в этом свете: тени принимают цвет земли вокруг, свет — цвет солнца, лампы или ноты.
    pub(super) fn tint(self, dyes: Dyes) -> Dyes {
        let ground = match self.biome {
            Biome::Forest => 0x1f5548,
            Biome::Beach => 0x4a5a98,
        };
        let (sky, strength) = match self.daylight {
            Daylight::Ray => (0xffe49a, 0.16),
            Daylight::Sun => (0xffd890, 0.08),
            Daylight::Edge => (0xffffff, 0.0),
            Daylight::Cloud => (0x8088c0, 0.12),
        };
        let lamp = 0.09 * f32::from(self.lamp);
        let spark = match self.spark {
            Spark::None => None,
            Spark::Gold => Some(0xffd45c),
            Spark::Teal => Some(0x7cf0dc),
        };
        dyes.changed(|tone, color| {
            // Насколько ступень ловит свет.
            let catches = [0.0, 0.25, 0.6, 1.0][usize::from(tone)];
            let color = mix(color, ground, 0.14 * (1.0 - catches));
            let color = mix(color, sky, strength * catches);
            let color = mix(color, 0xffb858, lamp * catches);
            spark.map_or(color, |spark| mix(color, spark, 0.42 * catches * catches))
        })
    }
}

fn mix(from: Rgb, to: Rgb, part: f32) -> Rgb {
    let (a, b) = (from.to_be_bytes(), to.to_be_bytes());
    Rgb::from_be_bytes(std::array::from_fn(|index| {
        let (a, b) = (f32::from(a[index]), f32::from(b[index]));
        (a + (b - a) * part).round() as u8
    }))
}

/// Край к свету на ступень светлее, противоположный — темнее. Середину освещают сами маски.
pub(super) fn shine(layer: &Layer, from: IVec2) -> Layer {
    let mut lit = layer.clone();
    let is_open = |at: IVec2| layer.get(at).is_none();
    let (aside, above) = (IVec2::new(from.x, 0), IVec2::new(0, from.y));
    for at in Layer::places() {
        let Some(dye) = layer.get(at) else {
            continue;
        };
        let is_dark = aside != IVec2::ZERO
            && (is_open(at - aside) || is_open(at - aside * 2) && dye.cloth != Cloth::Skin)
            || above != IVec2::ZERO && is_open(at - above);
        let is_bright = aside != IVec2::ZERO && is_open(at + aside) || is_open(at + from);
        lit.put(at, dye.lit(i32::from(is_bright) - i32::from(is_dark)));
    }
    lit
}

/// Контур снаружи: со стороны света он цвета самой вещи, с теневой — общий тёмный.
pub(super) fn outline(layer: &Layer, from: IVec2) -> Layer {
    let mut whole = layer.clone();
    for at in Layer::places().filter(|at| layer.get(*at).is_none()) {
        let ways = [IVec2::Y, IVec2::X, IVec2::NEG_X, IVec2::NEG_Y];
        let near = ways
            .into_iter()
            .filter_map(|way| Some((way, layer.get(at + way)?)));
        let edges = near.map(|(way, dye)| {
            // Точка контура лежит к свету от вещи, если сама вещь — в сторону от него.
            let is_lit = way.dot(from) < 0;
            if is_lit {
                Dye::new(dye.cloth, 0)
            } else {
                OUTLINE
            }
        });
        let edge = edges.reduce(|a, b| if a == OUTLINE { a } else { b });
        if let Some(edge) = edge {
            whole.put(at, edge);
        }
    }
    whole
}
