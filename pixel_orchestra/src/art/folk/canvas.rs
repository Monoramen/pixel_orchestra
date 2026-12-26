//! Холст музыканта: в каждой точке не цвет, а краска, то есть материал и ступень света.
//! Цвета подставляются в самом конце, поэтому свет и палитру можно менять, не рисуя заново.

use bevy::math::{IVec2, Vec2};

/// Размер кадра. Земля под подошвами — ряд [`FLOOR`].
pub const WIDTH: i32 = 32;
pub const HEIGHT: i32 = 48;
pub const FLOOR: i32 = 40;

/// Из чего сделано то, что видно в точке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Cloth {
    Hair,
    Skin,
    Cloak,
    Scarf,
    Shirt,
    Pants,
    Leather,
    Wood,
    /// Глаза и контур: одна ступень, свет на них не действует.
    Ink,
}

impl Cloth {
    pub const COUNT: usize = 9;
}

/// Ступень: 0 — глубокая тень, 1 — тень, 2 — основной цвет, 3 — свет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dye {
    pub cloth: Cloth,
    pub tone: u8,
}

pub const LIGHTEST: u8 = 3;
pub const OUTLINE: Dye = Dye::new(Cloth::Ink, 0);

impl Dye {
    pub const fn new(cloth: Cloth, tone: u8) -> Self {
        Self { cloth, tone }
    }

    /// Краска символа из масок.
    pub fn of(symbol: u8) -> Option<Self> {
        const SYMBOLS: [(&[u8], Cloth); Cloth::COUNT] = [
            (b"1234", Cloth::Hair),
            (b"abcd", Cloth::Skin),
            (b"efgh", Cloth::Cloak),
            (b"qrst", Cloth::Scarf),
            (b"uvwx", Cloth::Shirt),
            (b"ijlm", Cloth::Pants),
            (b"ABCD", Cloth::Leather),
            (b"EFGH", Cloth::Wood),
            (b"ko", Cloth::Ink),
        ];
        SYMBOLS.iter().find_map(|(tones, cloth)| {
            let tone = tones.iter().position(|tone| *tone == symbol)?;
            Some(Self::new(*cloth, tone as u8))
        })
    }

    /// Та же краска светлее или темнее. Глубокая тень остаётся только там, где её нарисовали:
    /// рядом с контуром она удваивала бы линию.
    pub fn lit(self, steps: i32) -> Self {
        if self.cloth == Cloth::Ink {
            return self;
        }
        let darkest = i32::from(self.tone.min(1));
        let tone = (i32::from(self.tone) + steps).clamp(darkest, i32::from(LIGHTEST));
        Self::new(self.cloth, tone as u8)
    }
}

/// Рисунок из символов, строки сверху вниз, все одной длины.
pub type Mask = &'static [&'static str];

/// Один слой. Рисовать можно и за краями: лишнее обрезается.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    dots: Vec<Option<Dye>>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            dots: vec![None; (WIDTH * HEIGHT) as usize],
        }
    }
}

impl Layer {
    fn index(at: IVec2) -> Option<usize> {
        let inside = (0..WIDTH).contains(&at.x) && (0..HEIGHT).contains(&at.y);
        inside.then_some((at.y * WIDTH + at.x) as usize)
    }

    pub fn get(&self, at: IVec2) -> Option<Dye> {
        self.dots[Self::index(at)?]
    }

    pub fn put(&mut self, at: IVec2, dye: Dye) {
        if let Some(index) = Self::index(at) {
            self.dots[index] = Some(dye);
        }
    }

    pub fn places() -> impl Iterator<Item = IVec2> {
        (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| IVec2::new(x, y)))
    }

    /// Маска целиком.
    pub fn stamp(&mut self, corner: IVec2, mask: Mask) {
        self.stamp_bent(corner, mask, |_| IVec2::ZERO);
    }

    /// Маска, у которой каждый ряд сдвинут: так гнутся ткань и наклонённое тело.
    /// Пятна света и тени при этом остаются целыми.
    pub fn stamp_bent(&mut self, corner: IVec2, mask: Mask, shift: impl Fn(usize) -> IVec2) {
        for (y, row) in mask.iter().enumerate() {
            let start = corner + IVec2::new(0, y as i32) + shift(y);
            for (x, symbol) in row.bytes().enumerate() {
                if let Some(dye) = Dye::of(symbol) {
                    self.put(start + IVec2::X * x as i32, dye);
                }
            }
        }
    }

    /// Полоса ткани вдоль ломаной. `width` — толщина в точках у начала и у конца.
    /// Освещён край, который смотрит вверх или влево.
    pub fn ribbon(&mut self, line: &[Vec2], width: (f32, f32), cloth: Cloth) {
        let total: f32 = line.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        for at in Self::places() {
            let point = at.as_vec2() + 0.5;
            let mut passed = 0.0;
            let mut best: Option<(f32, Vec2, f32)> = None;
            for pair in line.windows(2) {
                let way = pair[1] - pair[0];
                let long = way.length().max(1e-4);
                let along = ((point - pair[0]).dot(way) / (long * long)).clamp(0.0, 1.0);
                let out = point - pair[0] - way * along;
                let far = out.length();
                if best.is_none_or(|(near, ..)| far < near) {
                    best = Some((far, out, (passed + along * long) / total.max(1e-4)));
                }
                passed += long;
            }
            let Some((far, out, part)) = best else {
                continue;
            };
            let half = (width.0 + (width.1 - width.0) * part) / 2.0;
            if far > half {
                continue;
            }
            let light = out.dot(Vec2::new(-0.5, -0.86)) / half;
            let tone = match light {
                light if light > 0.38 => 3,
                light if light < -0.42 => 1,
                _ => 2,
            };
            self.put(at, Dye::new(cloth, tone));
        }
    }

    /// Кладёт слой сверху. Под его нижним и правым краем на прежнем рисунке появляется тень.
    pub fn cover(&mut self, over: &Self) {
        for at in Self::places().filter(|at| over.get(*at).is_none()) {
            let Some(dye) = self.get(at) else {
                continue;
            };
            // На лице тень только от чёлки: от прядей сбоку оно стало бы грязным.
            let is_beside = dye.cloth != Cloth::Skin && over.get(at + IVec2::NEG_X).is_some();
            if is_beside || over.get(at + IVec2::NEG_Y).is_some() {
                self.put(at, dye.lit(-1));
            }
        }
        for at in Self::places() {
            if let Some(dye) = over.get(at) {
                self.put(at, dye);
            }
        }
    }

    pub fn mirrored(&self) -> Self {
        let mut other = Self::default();
        for at in Self::places() {
            if let Some(dye) = self.get(at) {
                other.put(IVec2::new(WIDTH - 1 - at.x, at.y), dye);
            }
        }
        other
    }
}
