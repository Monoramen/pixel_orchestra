//! Вариант 2: рисунок вдвое плотнее мира. Своя палитра, у каждой формы тёмный край и свет сверху слева.
//!
//! Главное (земля, деревья, камни, герой) нарисовано заново, а животные и источники
//! берутся из варианта 1 и сглаживаются [`enlarge`].

pub mod flora;
pub mod ground;
pub mod hero;
pub mod plants;

use bevy::math::{IVec2, Vec2};

use super::{palette, pixels::PixelSheet};

/// Во сколько раз картинка плотнее мира.
pub const DETAIL: usize = 2;

/// Цвет 0xRRGGBB.
pub type Rgb = u32;
/// Ступени от тени к свету.
pub type Ramp = [Rgb];

pub const LEAVES: [Rgb; 7] = [
    0x0d1f24, 0x14352f, 0x1d5035, 0x2f6e38, 0x4d8f3c, 0x82b447, 0xbdd564,
];
pub const AUTUMN: [Rgb; 7] = [
    0x26101c, 0x4c1a22, 0x7c2b25, 0xab4527, 0xd4692e, 0xef9a41, 0xfbcb6b,
];
pub const BIRCH_LEAVES: [Rgb; 7] = [
    0x16292a, 0x28492f, 0x456b33, 0x6b8f38, 0x97b242, 0xc6d058, 0xeceb8c,
];
pub const LINDEN_LEAVES: [Rgb; 7] = [
    0x12272a, 0x1f4531, 0x346233, 0x528236, 0x7da43e, 0xafc64f, 0xdcdf7c,
];
/// Хвоя ели холоднее сосновой.
pub const SPRUCE_NEEDLES: [Rgb; 7] = [
    0x0a1a28, 0x0e2c36, 0x144143, 0x1d594e, 0x2f755a, 0x55956a, 0x93bd80,
];
pub const NEEDLES: [Rgb; 7] = [
    0x0b1c26, 0x103035, 0x17473f, 0x236148, 0x397d50, 0x639e58, 0x9dc06a,
];
pub const WOOD: [Rgb; 7] = [
    0x220e14, 0x43191a, 0x6b2d1f, 0x944627, 0xb96435, 0xd98a4c, 0xf2b777,
];
pub const PINE_WOOD: [Rgb; 7] = [
    0x220e14, 0x4a1c1c, 0x7d3421, 0xb0522a, 0xd87a3a, 0xf0a457, 0xfcd08a,
];
pub const LINDEN_WOOD: [Rgb; 7] = [
    0x1a1420, 0x322831, 0x4d3f43, 0x6b5955, 0x8b766a, 0xad9782, 0xcfbb9f,
];
pub const MOSS: [Rgb; 5] = [0x2c3a1c, 0x475821, 0x6b7a2a, 0x96a138, 0xc4c654];
pub const ROCK: [Rgb; 7] = [
    0x14121c, 0x28242c, 0x413a3e, 0x5f554f, 0x837661, 0xaa9c7c, 0xd1c6a0,
];

/// Откуда светит на картинке, ось Y вниз.
pub(super) const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);

/// Ступень `tone`: за краями берётся крайняя.
pub fn tone(ramp: &Ramp, tone: f32) -> Rgb {
    ramp[(tone.max(0.0) as usize).min(ramp.len() - 1)]
}

pub fn rgba(color: Rgb) -> [u8; 4] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue, 255]
}

/// Картинка, на которой можно рисовать и за краями: лишнее обрезается. Ось Y вниз.
#[derive(Clone)]
pub struct Paint {
    pub size: IVec2,
    dots: Vec<Option<Rgb>>,
}

impl Paint {
    pub fn new(size: IVec2) -> Self {
        Self {
            size,
            dots: vec![None; (size.x * size.y) as usize],
        }
    }

    fn place(&self, x: i32, y: i32) -> Option<usize> {
        let inside = (0..self.size.x).contains(&x) && (0..self.size.y).contains(&y);
        inside.then_some((y * self.size.x + x) as usize)
    }

    pub fn put(&mut self, x: i32, y: i32, color: Rgb) {
        if let Some(place) = self.place(x, y) {
            self.dots[place] = Some(color);
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.dots[self.place(x, y)?]
    }

    /// Рисует поверх уже нарисованного, а пустое не трогает.
    pub fn put_over(&mut self, x: i32, y: i32, color: Rgb) {
        if self.get(x, y).is_some() {
            self.put(x, y, color);
        }
    }

    /// Точки прямоугольника вокруг `center`: сама точка и её середина.
    pub fn around(center: Vec2, half: Vec2) -> impl Iterator<Item = (i32, i32, Vec2)> {
        let from = (center - half).floor().as_ivec2();
        let to = (center + half).ceil().as_ivec2();
        (from.y..=to.y).flat_map(move |y| {
            (from.x..=to.x).map(move |x| (x, y, Vec2::new(x as f32 + 0.5, y as f32 + 0.5)))
        })
    }

    /// Овал. `color` получает место внутри него, от −1 до 1 по каждой оси.
    pub fn ellipse(&mut self, center: Vec2, half: Vec2, color: impl Fn(Vec2) -> Option<Rgb>) {
        for (x, y, point) in Self::around(center, half) {
            let part = (point - center) / half;
            if part.length_squared() <= 1.0
                && let Some(color) = color(part)
            {
                self.put(x, y, color);
            }
        }
    }

    /// Линия с меняющейся толщиной.
    pub fn stroke(&mut self, (a, wide_a): (Vec2, f32), (b, wide_b): (Vec2, f32), color: Rgb) {
        let half = (b - a).abs() / 2.0 + wide_a.max(wide_b);
        for (x, y, point) in Self::around((a + b) / 2.0, half) {
            let line = b - a;
            let part = ((point - a).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let far = (point - a - line * part).length();
            if far <= wide_a + (wide_b - wide_a) * part {
                self.put(x, y, color);
            }
        }
    }

    /// Остроконечный лист: тёмный край, жилка, половина к свету ярче.
    /// `root` — черешок, `way` — куда смотрит кончик.
    pub fn leaf(&mut self, root: Vec2, way: Vec2, size: Vec2, light: f32, ramp: &Ramp) {
        let middle = root + way * size.x / 2.0;
        // Вторая половина листа отвёрнута от света.
        let lit_side = way.perp().dot(LIGHT).signum();
        for (x, y, point) in Self::around(middle, Vec2::splat(size.max_element() / 2.0 + 1.5)) {
            let from_root = point - root;
            let along = from_root.dot(way) / size.x;
            let across = from_root.dot(way.perp()) * lit_side;
            if !(0.0..=1.08).contains(&along) {
                continue;
            }
            let part = along.min(1.0);
            let half = size.y / 2.0 * 2.1 * part.powf(0.55) * (1.0 - part).powf(0.7);
            let out = across.abs() - half;
            if out > 0.8 {
                continue;
            }
            let step = if out > -0.25 {
                // Край у освещённых листьев не такой чёрный.
                (light - 2.8).clamp(0.0, 1.0)
            } else if across.abs() < 0.55 && along > 0.12 && along < 0.8 {
                light - 1.1
            } else if across > 0.0 {
                light + if along > 0.45 { 1.0 } else { 0.5 }
            } else {
                light - 0.35
            };
            self.put(x, y, tone(ramp, step));
        }
    }

    /// Контур снаружи фигуры: сверху слева, где свет, он светлее.
    pub fn outlined(mut self, dark: Rgb, lit: Rgb) -> Self {
        let old = self.clone();
        let filled = |x, y| old.get(x, y).is_some();
        for y in 0..self.size.y {
            for x in 0..self.size.x {
                if filled(x, y) {
                    continue;
                }
                let below = filled(x, y + 1) || filled(x + 1, y);
                let above = filled(x, y - 1) || filled(x - 1, y);
                if above {
                    self.put(x, y, dark);
                } else if below {
                    self.put(x, y, lit);
                }
            }
        }
        self
    }

    pub fn into_sheet(self) -> PixelSheet {
        let rgba = self
            .dots
            .iter()
            .flat_map(|dot| dot.map_or([0; 4], rgba))
            .collect();
        PixelSheet {
            width: self.size.x as usize,
            height: self.size.y as usize,
            rgba,
        }
    }
}

/// Кадры одного размера в ряд.
pub(super) fn in_a_row(frames: &[Paint]) -> PixelSheet {
    let size = frames[0].size;
    let mut row = Paint::new(IVec2::new(size.x * frames.len() as i32, size.y));
    for (index, frame) in frames.iter().enumerate() {
        assert_eq!(frame.size, size, "кадр {index}");
        for y in 0..size.y {
            for x in 0..size.x {
                if let Some(color) = frame.get(x, y) {
                    row.put(index as i32 * size.x + x, y, color);
                }
            }
        }
    }
    row.into_sheet()
}

/// Увеличивает картинку вдвое и сглаживает лесенки на косых краях, новых цветов не появляется.
pub fn enlarge(small: &PixelSheet) -> PixelSheet {
    let mut large = PixelSheet {
        width: small.width * 2,
        height: small.height * 2,
        rgba: vec![0; small.rgba.len() * 4],
    };
    enlarge_rows(&small.rgba, small.width, 0, &mut large.rgba);
    large
}

/// То же в готовую картинку вчетверо большей площади или в её полосу, которая начинается
/// со строки `first` маленькой картинки.
pub fn enlarge_rows(small: &[u8], width: usize, first: usize, large: &mut [u8]) {
    let dots = small.as_chunks::<4>().0;
    let (large, _) = large.as_chunks_mut::<4>();
    let height = dots.len() / width;
    for (index, pair) in large.chunks_exact_mut(width * 4).enumerate() {
        let y = first + index;
        let row = &dots[y * width..][..width];
        let above = &dots[y.saturating_sub(1) * width..][..width];
        let below = &dots[(y + 1).min(height - 1) * width..][..width];
        for (x, dot) in row.iter().enumerate() {
            let (up, down) = (above[x], below[x]);
            let (left, right) = (row[x.saturating_sub(1)], row[(x + 1).min(width - 1)]);
            let mut corners = [*dot; 4];
            if up != down && left != right {
                let sides = [(up, left), (up, right), (down, left), (down, right)];
                for (corner, (a, b)) in corners.iter_mut().zip(sides) {
                    if a == b {
                        *corner = a;
                    }
                }
            }
            let start = x * 2;
            pair[start..start + 2].copy_from_slice(&corners[..2]);
            pair[start + width * 2..start + width * 2 + 2].copy_from_slice(&corners[2..]);
        }
    }
}

/// Лист из варианта 1: увеличен, цвета гуще, вокруг фигур тонкий тёмный край.
pub fn sharpened(small: &PixelSheet) -> PixelSheet {
    let mut large = enlarge(small);
    recolor(&mut large.rgba);
    let old = large.clone();
    let filled = |x: i32, y: i32| {
        let inside = (0..old.width as i32).contains(&x) && (0..old.height as i32).contains(&y);
        inside && old.rgba[(y as usize * old.width + x as usize) * 4 + 3] > 0
    };
    for (index, dot) in large.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((index % old.width) as i32, (index / old.width) as i32);
        if !filled(x, y) || dot[3] < 255 {
            continue;
        }
        // Нижний и правый край в тени, верхний ловит свет.
        let part = if !filled(x, y + 1) || !filled(x + 1, y) {
            0.55
        } else if !filled(x, y - 1) || !filled(x - 1, y) {
            1.12
        } else {
            continue;
        };
        for channel in &mut dot[..3] {
            *channel = (f32::from(*channel) * part).min(255.0) as u8;
        }
    }
    large
}

/// Цвета земли и воды варианта 1 и чем они заменяются: слои природы рисуются общим кодом.
const SWAPS: [(char, Rgb); 24] = [
    ('J', ground::WATER[1]),
    ('L', ground::WATER[3]),
    ('M', ground::WATER[4]),
    ('N', ground::WATER[6]),
    ('O', ground::FOAM),
    ('A', ground::SAND[1]),
    ('D', ground::SAND[2]),
    ('E', ground::SAND[3]),
    ('F', ground::SAND[4]),
    ('I', ground::SAND[6]),
    ('5', ground::PATH[1]),
    ('6', ground::PATH[2]),
    ('7', ground::PATH[3]),
    ('8', ground::PATH[4]),
    ('9', ground::PATH[6]),
    ('1', ground::GRASS[1]),
    ('2', ground::GRASS[3]),
    ('3', ground::GRASS[4]),
    ('4', ground::GRASS[5]),
    ('T', LEAVES[1]),
    ('V', LEAVES[3]),
    ('W', LEAVES[4]),
    ('X', LEAVES[5]),
    ('z', 0x15182c),
];

/// Меняет приглушённые цвета варианта 1 на цвета варианта 2. Прозрачность остаётся.
pub fn recolor(rgba: &mut [u8]) {
    use std::sync::LazyLock;
    static TABLE: LazyLock<Vec<([u8; 3], [u8; 3])>> = LazyLock::new(|| {
        let first = |[red, green, blue, _]: [u8; 4]| [red, green, blue];
        let old = |symbol| first(palette::rgba(symbol).expect("цвет есть в палитре"));
        SWAPS
            .iter()
            .map(|(symbol, new)| (old(*symbol), first(self::rgba(*new))))
            .collect()
    });
    for dot in rgba.as_chunks_mut::<4>().0 {
        if dot[3] == 0 {
            continue;
        }
        if let Some((_, new)) = TABLE.iter().find(|(old, _)| *old == dot[..3]) {
            dot[..3].copy_from_slice(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(rows: &[&[u8]]) -> PixelSheet {
        PixelSheet {
            width: rows[0].len(),
            height: rows.len(),
            rgba: rows
                .iter()
                .flat_map(|row| row.iter().flat_map(|dot| [*dot, 0, 0, 255]))
                .collect(),
        }
    }

    #[test]
    fn enlarging_keeps_the_colors_and_rounds_the_corners() {
        let large = enlarge(&sheet(&[&[1, 1, 1], &[1, 2, 2], &[1, 2, 2]]));
        assert_eq!((large.width, large.height), (6, 6));
        let at = |x: usize, y: usize| large.rgba[(y * 6 + x) * 4];
        assert_eq!(at(2, 2), 1, "выступ угла срезан");
        assert_eq!([at(3, 2), at(2, 3), at(3, 3), at(5, 5)], [2; 4]);
        assert!(large.rgba.iter().all(|part| [0, 1, 2, 255].contains(part)));
    }

    #[test]
    fn recolor_changes_the_water_and_keeps_the_alpha() {
        let [red, green, blue, _] = palette::rgba('N').unwrap();
        let mut dots = vec![red, green, blue, 90, 1, 2, 3, 255];
        recolor(&mut dots);
        let [new_red, new_green, new_blue, _] = rgba(ground::WATER[6]);
        assert_eq!(dots, [new_red, new_green, new_blue, 90, 1, 2, 3, 255]);
    }
}
