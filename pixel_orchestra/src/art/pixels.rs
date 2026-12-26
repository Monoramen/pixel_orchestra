//! Сборка листа спрайтов из строк, где каждый символ — пиксель палитры.

use bevy::math::IVec2;

use super::palette;

/// Сторона спрайта и тайла в пикселях.
pub const SPRITE_SIZE: usize = 16;

/// Один спрайт 16×16: строки сверху вниз.
pub type Sprite16 = [&'static str; SPRITE_SIZE];

/// Спрайт из символов, готовый к правке. Высота любая, строки сверху вниз.
pub type Symbols = Vec<Vec<char>>;

const PATTERN: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// Порог узора 4×4 в этой точке, от 0 до 1. Им смешиваются соседние ступени цвета.
pub fn dither(at: IVec2) -> f32 {
    let cell = at.rem_euclid(IVec2::splat(4));
    PATTERN[cell.y as usize][cell.x as usize] / 16.0
}

/// Лист спрайтов в формате RGBA, 8 бит на канал.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PixelSheet {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn symbols(rows: &[&str]) -> Symbols {
    rows.iter().map(|row| row.chars().collect()).collect()
}

/// Меняет чёрный контур сверху и слева на тёмный оттенок соседнего цвета:
/// спрайт выглядит освещённым и не таким плоским.
pub fn soft_outline(sprite: &Symbols) -> Symbols {
    let at = |x: isize, y: isize| {
        let row = usize::try_from(y).ok().and_then(|y| sprite.get(y))?;
        usize::try_from(x).ok().and_then(|x| row.get(x)).copied()
    };
    let empty = |symbol: Option<char>| symbol.is_none_or(|symbol| symbol == palette::TRANSPARENT);
    let mut soft = sprite.clone();
    for (y, row) in soft.iter_mut().enumerate() {
        for (x, symbol) in row.iter_mut().enumerate() {
            let (x, y) = (x as isize, y as isize);
            if *symbol != 'k' || !(empty(at(x, y - 1)) || empty(at(x - 1, y))) {
                continue;
            }
            let inside = [at(x, y + 1), at(x + 1, y), at(x + 1, y + 1)]
                .into_iter()
                .flatten()
                .find(|near| !['k', palette::TRANSPARENT].contains(near));
            if let Some(near) = inside {
                *symbol = palette::outline(near);
            }
        }
    }
    soft
}

/// Добавляет под лист второй ряд: те же спрайты силуэтами. Заливка ночная, край к свету
/// лиловый: ненайденный предмет угадывается, а не пропадает.
pub fn with_silhouettes(mut sheet: PixelSheet) -> PixelSheet {
    let color = |symbol| palette::rgba(symbol).expect("цвет силуэта есть в палитре");
    let (inside, edge) = (color('z'), color('P'));
    let filled = |x: usize, y: usize| sheet.rgba[(y * sheet.width + x) * 4 + 3] > 0;
    let mut row = Vec::with_capacity(sheet.rgba.len());
    for y in 0..sheet.height {
        for x in 0..sheet.width {
            let lit = y == 0 || x % SPRITE_SIZE == 0 || !filled(x, y - 1) || !filled(x - 1, y);
            row.extend(match filled(x, y) {
                false => [0; 4],
                true if lit => edge,
                true => inside,
            });
        }
    }
    sheet.rgba.extend(row);
    sheet.height *= 2;
    sheet
}

/// Раскладывает спрайты одного размера слева направо, сверху вниз.
///
/// Паникует при ошибке в пиксельном массиве: массивы вшиты в код и проверяются тестами.
pub fn build_sheet(sprites: &[Symbols], columns: usize) -> PixelSheet {
    assert!(
        columns > 0 && !sprites.is_empty() && sprites.len().is_multiple_of(columns),
        "лист должен состоять из полных рядов"
    );
    let sprite_size = (sprites[0][0].len(), sprites[0].len());
    let width = columns * sprite_size.0;
    let height = sprites.len() / columns * sprite_size.1;
    let mut rgba = Vec::with_capacity(width * height * 4);

    for (row_index, sprite_row) in sprites.chunks(columns).enumerate() {
        for y in 0..sprite_size.1 {
            for (column, sprite) in sprite_row.iter().enumerate() {
                let place = format!("ряд {row_index}, колонка {column}, строка {y}");
                assert_eq!(sprite.len(), sprite_size.1, "высота: {place}");
                assert_eq!(sprite[y].len(), sprite_size.0, "ширина строки: {place}");
                for symbol in &sprite[y] {
                    let color = palette::rgba(*symbol)
                        .unwrap_or_else(|| panic!("нет цвета «{symbol}» в палитре: {place}"));
                    rgba.extend(color);
                }
            }
        }
    }
    PixelSheet {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_sprites_side_by_side() {
        let sheet = build_sheet(
            &["k", "w"].map(|symbol| symbols(&[symbol.repeat(16).as_str(); 16])),
            2,
        );
        assert_eq!((sheet.width, sheet.height), (32, 16));
        assert_eq!(sheet.rgba.len(), 32 * 16 * 4);
        assert_eq!(sheet.rgba[..4], palette::rgba('k').unwrap());
        assert_eq!(sheet.rgba[16 * 4..17 * 4], palette::rgba('w').unwrap());
    }

    #[test]
    fn silhouettes_repeat_the_shape_under_the_sheet() {
        let mut sprite = symbols(&["................"; 16]);
        for (x, y) in [(2, 4), (3, 4), (2, 5), (3, 5)] {
            sprite[y][x] = 'r';
        }
        let sheet = with_silhouettes(build_sheet(&[sprite], 1));
        assert_eq!((sheet.width, sheet.height), (16, 32));
        let at = |x: usize, y: usize| Some(sheet.rgba[(y * 16 + x) * 4..][..4].try_into().unwrap());
        assert_eq!(at(3, 5), palette::rgba('r'));
        assert_eq!(at(3, 16 + 4), palette::rgba('P'));
        assert_eq!(at(3, 16 + 5), palette::rgba('z'));
        assert_eq!(at(4, 16 + 5), palette::rgba(palette::TRANSPARENT));
    }

    #[test]
    fn only_the_lit_side_of_the_outline_gets_color() {
        let soft = soft_outline(&symbols(&["kkkk", "kggk", "kggk", "kkkk"]));
        assert_eq!(soft, symbols(&["fffk", "fggk", "fggk", "kkkk"]));
    }
}
