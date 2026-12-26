//! Единая палитра игры: тёплая винтажная гамма, тени уходят в сливовый и синий.
//! В пиксельных массивах цвет обозначен одним символом.

use bevy::color::Color;

/// Символ прозрачного пикселя.
pub const TRANSPARENT: char = '.';

/// Символ и цвет 0xRRGGBB.
pub const PALETTE: [(char, u32); 64] = [
    ('k', 0x1b1626), // контур
    ('z', 0x2a2038), // ночь
    ('K', 0x40384f), // сланец
    ('d', 0x5f5a6a), // тёмно-серый
    ('m', 0x8f8a90), // серый
    ('l', 0xc4bdb4), // светло-серый
    ('w', 0xf5ecd6), // белый
    ('f', 0x234a44), // хвоя
    ('G', 0x3f7a4c), // тёмная трава
    ('g', 0x6fa050), // трава
    ('j', 0xa9c860), // светлая трава
    ('B', 0x4a2c30), // тёмное дерево
    ('b', 0x7f5040), // дерево
    ('t', 0xbd8a5c), // светлое дерево
    ('S', 0xd3ac70), // тёмный песок
    ('s', 0xeed7a0), // песок
    ('H', 0xc98a68), // тень кожи
    ('h', 0xefc19a), // кожа
    ('y', 0xf7cb52), // жёлтый
    ('Y', 0xdc942f), // янтарный
    ('o', 0xe8733c), // оранжевый
    ('r', 0xc8404a), // красный
    ('R', 0x7d2846), // вишнёвый
    ('p', 0xe89aa8), // розовый
    ('P', 0xa8589f), // пурпурный
    ('v', 0x5f3d80), // фиолетовый
    ('U', 0x2c4478), // тёмно-синий
    ('u', 0x4a78b8), // синий
    ('c', 0x6cb8c8), // голубой
    ('C', 0xb8e0d4), // светло-голубой
    ('e', 0x3fa894), // бирюзовый
    ('n', 0x266a70), // тёмно-бирюзовый
    // Приглушённые цвета мира: на них яркие предметы заметнее.
    // Трава, от тени к свету.
    ('0', 0x283a3e),
    ('1', 0x375848),
    ('2', 0x4c7450),
    ('3', 0x6d9058),
    ('4', 0xa3b268),
    // Тропинка.
    ('5', 0x543a3c),
    ('6', 0x7a5648),
    ('7', 0xa07a58),
    ('8', 0xb99068),
    ('9', 0xdcba86),
    // Песок.
    ('A', 0x6b5148),
    ('D', 0x94745a),
    ('E', 0xb89a70),
    ('F', 0xd0b683),
    ('I', 0xe8d8aa),
    // Вода.
    ('J', 0x223a5c),
    ('L', 0x2c5070),
    ('M', 0x3c6c80),
    ('N', 0x62a09c),
    ('O', 0xbcdcc0),
    // Листва.
    ('Q', 0x1a1a2a),
    ('T', 0x2a4440),
    ('V', 0x41694a),
    ('W', 0x67894f),
    ('X', 0xa3b45c),
    // Осенняя листва: тень берётся из `Q` и `B`.
    ('Z', 0x7a3640),
    ('%', 0xb05a4a),
    ('&', 0xd98e5e),
    // Камень.
    ('q', 0x4a4456),
    ('x', 0x746d78),
    ('i', 0xa39b98),
    ('a', 0xd2c9b8),
];

/// Цвет символа в RGBA или `None`, если такого символа нет в палитре.
pub fn rgba(symbol: char) -> Option<[u8; 4]> {
    if symbol == TRANSPARENT {
        return Some([0; 4]);
    }
    let (_, color) = PALETTE.iter().find(|(key, _)| *key == symbol)?;
    let [_, red, green, blue] = color.to_be_bytes();
    Some([red, green, blue, 255])
}

/// Тёмный оттенок цвета: им обводится освещённый край спрайта вместо чёрного контура.
pub fn outline(symbol: char) -> char {
    match symbol {
        'g' | 'j' | 'G' => 'f',
        'y' | 'Y' | 't' | 'S' | 's' | 'H' | 'h' | 'b' => 'B',
        'o' | 'r' | 'p' | 'P' => 'R',
        'u' | 'c' | 'C' => 'U',
        'e' => 'n',
        'w' | 'l' | 'm' => 'd',
        _ => 'k',
    }
}

/// Цвет для закраски фигур.
///
/// Паникует, если символа нет в палитре: символы вшиты в код.
pub fn color(symbol: char) -> Color {
    let [red, green, blue, alpha] =
        rgba(symbol).unwrap_or_else(|| panic!("нет цвета «{symbol}» в палитре"));
    Color::srgba_u8(red, green, blue, alpha)
}

/// Доля света от 0 до 1 для значения канала от 0 до 1. Видеокарта смешивает цвета именно так.
pub fn to_light(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Обратное к `to_light`.
pub fn from_light(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// Цвет полупрозрачного слоя, который на видеокарте выглядит так же, как `color` с `alpha`
/// в графическом редакторе. Без поправки тёмный слой получается заметно светлее.
///
/// Точно совпадают два тона, `SHADE` и `BRIGHT`, остальные цвета мира близки к ним.
pub fn overlay(color: [u8; 3], alpha: f32) -> [u8; 4] {
    const SHADE: f32 = 0.25;
    const BRIGHT: f32 = 0.7;
    let color = color.map(|channel| f32::from(channel) / 255.0);
    let wanted = |tone: f32, channel: f32| to_light(tone * (1.0 - alpha) + channel * alpha);
    let range = to_light(BRIGHT) - to_light(SHADE);
    let kept = color.map(|channel| (wanted(BRIGHT, channel) - wanted(SHADE, channel)) / range);
    let kept = kept.iter().sum::<f32>() / 3.0;
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [red, green, blue] = color.map(|channel| {
        let light = (wanted(SHADE, channel) - to_light(SHADE) * kept) / (1.0 - kept);
        byte(from_light(light.max(0.0)))
    });
    [red, green, blue, byte(1.0 - kept)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn symbols_and_colors_are_unique() {
        let symbols: HashSet<_> = PALETTE.iter().map(|(symbol, _)| symbol).collect();
        let colors: HashSet<_> = PALETTE.iter().map(|(_, color)| color).collect();
        assert_eq!(symbols.len(), PALETTE.len());
        assert_eq!(colors.len(), PALETTE.len());
        assert!(!symbols.contains(&TRANSPARENT));
    }

    #[test]
    fn overlay_looks_as_planned_on_the_colors_of_the_world() {
        let night = ([0x18, 0x10, 0x44], 0.5);
        let fire = ([0xff, 0xcc, 0x68], 0.13);
        for (color, alpha) in [night, fire] {
            let [red, green, blue, layer] = overlay(color, alpha);
            let layer = f32::from(layer) / 255.0;
            for symbol in "123456789TVWXBZ%&qxiDEFJLMN".chars() {
                let ground = rgba(symbol).unwrap();
                for (channel, over) in [red, green, blue].into_iter().enumerate() {
                    let part = |byte: u8| f32::from(byte) / 255.0;
                    let ground = part(ground[channel]);
                    let wanted = ground * (1.0 - alpha) + part(color[channel]) * alpha;
                    let light = to_light(ground) * (1.0 - layer) + to_light(part(over)) * layer;
                    let error = (from_light(light) - wanted).abs() * 255.0;
                    assert!(error < 13.0, "{symbol}, канал {channel}: {error}");
                }
            }
        }
    }

    #[test]
    fn converts_symbols_to_rgba() {
        assert_eq!(rgba('k'), Some([0x1b, 0x16, 0x26, 255]));
        assert_eq!(rgba(TRANSPARENT), Some([0, 0, 0, 0]));
        assert_eq!(rgba('?'), None);
    }
}
