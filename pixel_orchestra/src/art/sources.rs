//! Источники в мире: инструменты из `assets/instruments/`, уменьшенные до роста героя.
//! Листы из них собирает `tools/instruments.py`: покой, звучание и тень, ряд на источник.
//! Значки для сетки, полки и меню — те же картинки, но 16×16, они лежат в `icons`.

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::Image,
};

use super::{icons::Icon, pixels::PixelSheet};

/// Сторона кадра в точках мира. Источник стоит на нижнем крае посередине.
pub const SOURCE_SIZE: usize = 32;

/// Кадр источника, место в его ряду.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Rest,
    /// Звучит: палочки подняты, тарелка отскочила, клавиши и огоньки горят.
    Sing,
    /// Тень на земле, рисуется отдельно: когда источник подпрыгивает, она остаётся.
    Shadow,
}

pub const SOURCE_COLUMNS: usize = 3;

/// Чей это ряд. Порядок — как `ROWS` в `tools/instruments.py`.
const ICONS: [Icon; 10] = [
    Icon::Kick,
    Icon::Crash,
    Icon::Snare,
    Icon::Cowbell,
    Icon::Hat,
    Icon::Ride,
    Icon::Bass,
    Icon::BassSynth,
    Icon::Synth,
    Icon::Guitar,
];

/// Номер кадра в листе. У фонаря его нет: он нарисован вместе с растениями.
pub fn frame(icon: Icon, view: View) -> Option<usize> {
    let row = ICONS.iter().position(|of| *of == icon)?;
    Some(row * SOURCE_COLUMNS + view as usize)
}

/// Лист варианта 1: пиксель на точку мира.
pub fn sheet() -> PixelSheet {
    decode(include_bytes!("../../assets/sources/classic.png"))
}

/// Лист варианта 2: вдвое плотнее.
pub fn painted_sheet() -> PixelSheet {
    decode(include_bytes!("../../assets/sources/painted.png"))
}

pub(crate) fn decode(bytes: &[u8]) -> PixelSheet {
    let image = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .expect("вшитый лист инструментов читается");
    PixelSheet {
        width: image.width() as usize,
        height: image.height() as usize,
        rgba: image.data.expect("у прочитанной картинки есть точки"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SOURCES;

    #[test]
    fn icons_stand_in_the_same_order() {
        for (place, icon) in ICONS.into_iter().enumerate() {
            assert_eq!(icon.index(), place);
        }
    }

    #[test]
    fn every_source_except_lanterns_has_a_picture() {
        for source in &SOURCES {
            let found = frame(source.icon, View::Rest).is_some();
            assert_eq!(found, !source.is_lantern(), "{}", source.id);
        }
        for (sheet, side) in [(sheet(), SOURCE_SIZE), (painted_sheet(), SOURCE_SIZE * 2)] {
            let size = (sheet.width / side, sheet.height / side);
            assert_eq!(size, (SOURCE_COLUMNS, ICONS.len()));
            assert_eq!(sheet.rgba.len(), sheet.width * sheet.height * 4);
        }
    }
}
