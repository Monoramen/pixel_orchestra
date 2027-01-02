//! Единая палитра игры: тёплая винтажная гамма, тени уходят в сливовый и синий.
//! В пиксельных массивах цвет обозначен одним символом.

use bevy::color::Color;

/// Символ прозрачного пикселя.
pub const TRANSPARENT: char = '.';

/// Символ и цвет 0xRRGGBB. Русские буквы взяты только те, что не похожи на латинские.
pub const PALETTE: [(char, u32); 155] = [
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
    // Большие деревья усадьбы: промежуточные ступени дуба, они встают между цветами листвы.
    ('б', 0x345642),
    ('в', 0x52794b),
    ('г', 0x84a055),
    // Липа: свежая зелень.
    ('д', 0x355c40),
    ('ж', 0x4c7a44),
    ('з', 0x6a9848),
    ('и', 0x8fb352),
    ('й', 0xb6ca68),
    // Берёза: светлая, в желтизну.
    ('л', 0x47603f),
    ('п', 0x687f43),
    ('ф', 0x8b9c49),
    ('ц', 0xafb557),
    ('ч', 0xd0cb72),
    // Ель: холодная хвоя.
    ('ш', 0x1e343e),
    ('щ', 0x22433f),
    ('ъ', 0x2b564c),
    ('ы', 0x3c6c58),
    ('ь', 0x568568),
    ('э', 0x7ea680),
    // Промежуточные ступени осенней листвы.
    ('ю', 0x97463f),
    ('я', 0xc6734f),
    ('Э', 0xe6ae68),
    // Золотая листва берёзы, липы и дуба осенью, от тени к свету.
    ('[', 0x6b4a34),
    (']', 0x94693a),
    ('{', 0xb98a3f),
    ('}', 0xd2a94c),
    ('|', 0xe6c86c),
    // Кирпич на свету: шов, светлый, обычный, тёмный и пережжённый.
    ('Б', 0xc34c2d),
    ('Г', 0xec6d42),
    ('Д', 0xdc5e37),
    ('Ж', 0xd05533),
    ('И', 0xa9412a),
    // Он же на скошенной грани и в тени: светлый, тёмный, шов, пережжённый.
    ('Й', 0xb8482f),
    ('Л', 0x9a4031),
    ('П', 0x8c392e),
    ('Ф', 0x7a322b),
    ('Ц', 0x63281f),
    // Цоколь и его швы.
    ('(', 0xe3c3a2),
    (')', 0xb58f75),
    // Белый камень отделки в тени.
    ('Ч', 0xdccdab),
    ('Ш', 0xcab593),
    ('Щ', 0xa6937f),
    // Железная крыша, от света к тени.
    ('#', 0xa3a5b3),
    ('$', 0x84879a),
    ('*', 0x696c85),
    ('+', 0x52536d),
    ('=', 0x3f3d56),
    // Черепица.
    ('Ю', 0xc56d46),
    ('Я', 0x91463a),
    // Синеватая кровля дворца, ворот и корпусов: фальц, скат, дальше к тени.
    ('^', 0xbecbe2),
    ('~', 0x8fa1c0),
    ('!', 0x6c7c9b),
    ('@', 0x505f7e),
    ('<', 0x39465f),
    // Тёплый камень отделки: верх, южная, скошенная и восточная грани, глубокая тень.
    ('ё', 0xfdeadb),
    ('Ы', 0xf3d2b8),
    ('Ь', 0xdfb598),
    ('Ъ', 0xc59b81),
    ('Ё', 0x96705d),
    // Сливовый прибор: от углубления под клавишей до светлой маркировки.
    ('▁', 0x19162a),
    ('▂', 0x242038),
    ('▃', 0x332a45),
    ('▄', 0x453d5a),
    ('▅', 0x584f6d),
    ('▆', 0x8d849f),
    ('▇', 0xfff1d6),
    // Окна интерфейса: сливовое поле сверху и снизу, шапка, углубление.
    ('β', 0x393450),
    ('π', 0x2b2541),
    ('●', 0x58425a),
    ('△', 0x201d32),
    // Медная рамка окна: свет, медь, тень.
    ('σ', 0xe5ad65),
    ('δ', 0xa3613a),
    ('ε', 0x764637),
    // Кнопка и её кромка, выбранная золотая, мятная «играть».
    ('ζ', 0x554f6b),
    ('η', 0x423c57),
    ('θ', 0xae7746),
    ('λ', 0xffdc8c),
    ('μ', 0xf6b658),
    ('τ', 0x995329),
    ('ξ', 0x372136),
    ('◇', 0x95ecc2),
    ('ψ', 0x61cda0),
    // Приглушённая надпись, черта между строками, горячая отметка.
    ('Ψ', 0xc4bfd5),
    ('Δ', 0x5a536e),
    ('Λ', 0xff9662),
    // Кремовые ручки и клавиши: верх, низ, тень.
    ('Ξ', 0xf4e6cb),
    ('Σ', 0xd7bf9f),
    ('Ω', 0x967254),
    // Деревянные боковины приборов.
    ('□', 0xb46740),
    ('■', 0x8e4632),
    ('▲', 0x5e2a24),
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
