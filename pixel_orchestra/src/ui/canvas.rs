//! Картинка, на которой интерфейс рисуется точками. Без ECS, координаты — холст игры.

use bevy::math::{IRect, IVec2, UVec2, Vec2};

use super::{
    font,
    mono::{Face, Mono},
};
use crate::art::{
    palette,
    pixels::{PixelSheet, Symbols, dither},
};

/// Плотнее рисовать незачем: дальше картинку растягивает видеокарта, целое число раз.
pub const DENSEST: i32 = 5;

/// Холст бывает плотнее сетки: тогда в точке интерфейса `unit`×`unit` пикселей экрана. Координаты
/// от этого не меняются, зато буквы, круги, скругления и переходы цвета рисуются пикселями экрана.
#[derive(Clone)]
pub struct Canvas {
    area: IRect,
    unit: i32,
    /// Сколько точек холста в точке интерфейса: у прибора своя сетка, мельче обычной.
    grain: i32,
    pub rgba: Vec<u8>,
}

impl Canvas {
    /// Прозрачная картинка, которая закрывает `area`. Точка на ней — один пиксель: так рисуется мир.
    pub fn new(area: IRect) -> Self {
        Self::dense(area, 1)
    }

    /// То же для интерфейса. `unit` даёт [`crate::camera::Screen::density`].
    pub fn dense(area: IRect, unit: i32) -> Self {
        let size = area.size() * unit;
        Self {
            area,
            unit,
            grain: 1,
            rgba: vec![0; (size.x * size.y * 4) as usize],
        }
    }

    /// Точка холста — один пиксель, но в точке интерфейса их `grain`: края всё равно гладкие.
    pub fn fine(area: IRect, grain: i32) -> Self {
        Self {
            grain,
            ..Self::new(area)
        }
    }

    /// Рисует гладкий интерфейс, а не картинку мира.
    fn is_smooth(&self) -> bool {
        self.unit * self.grain > 1
    }

    pub fn unit(&self) -> i32 {
        self.unit
    }

    pub fn dot(&mut self, at: IVec2, symbol: char) {
        self.fill(IRect::from_corners(at, at + 1), symbol);
    }

    /// Закрашивает прямоугольник. Всё, что не помещается, обрезается.
    pub fn fill(&mut self, rect: IRect, symbol: char) {
        let pixels = IRect::from_corners(rect.min * self.unit, rect.max * self.unit);
        self.fill_pixels(pixels, symbol);
    }

    /// То же в пикселях плотного холста.
    fn fill_pixels(&mut self, pixels: IRect, symbol: char) {
        if let Some(color) = palette::rgba(symbol) {
            self.fill_color(pixels, color);
        }
    }

    fn fill_color(&mut self, pixels: IRect, color: [u8; 4]) {
        let pixels = pixels.intersect(self.pixels());
        if pixels.is_empty() {
            return;
        }
        for y in pixels.min.y..pixels.max.y {
            let start = self.index(IVec2::new(pixels.min.x, y));
            let row = &mut self.rgba[start..start + pixels.width() as usize * 4];
            for dot in row.chunks_exact_mut(4) {
                dot.copy_from_slice(&color);
            }
        }
    }

    /// Вся картинка в пикселях плотного холста.
    fn pixels(&self) -> IRect {
        IRect::from_corners(self.area.min * self.unit, self.area.max * self.unit)
    }

    fn index(&self, pixel: IVec2) -> usize {
        let local = pixel - self.area.min * self.unit;
        ((local.y * self.area.width() * self.unit + local.x) * 4) as usize
    }

    /// Полупрозрачная точка поверх того, что уже нарисовано.
    pub fn blend(&mut self, at: IVec2, symbol: char, alpha: f32) {
        if let Some([red, green, blue, _]) = palette::rgba(symbol) {
            self.mix(at, [red, green, blue], alpha);
        }
    }

    fn mix(&mut self, at: IVec2, color: [u8; 3], alpha: f32) {
        if alpha >= 1.0 {
            let [red, green, blue] = color;
            let corner = at * self.unit;
            let pixels = IRect::from_corners(corner, corner + self.unit);
            self.fill_color(pixels, [red, green, blue, 255]);
            return;
        }
        for y in 0..self.unit {
            for x in 0..self.unit {
                self.mix_pixel(at * self.unit + IVec2::new(x, y), color, alpha);
            }
        }
    }

    fn mix_pixel(&mut self, pixel: IVec2, color: [u8; 3], alpha: f32) {
        let local = pixel - self.area.min * self.unit;
        if local.min_element() < 0 || local.cmpge(self.area.size() * self.unit).any() {
            return;
        }
        let index = self.index(pixel);
        let dot = &mut self.rgba[index..index + 4];
        if alpha >= 1.0 {
            dot.copy_from_slice(&[color[0], color[1], color[2], 255]);
            return;
        }
        let under = f32::from(dot[3]) / 255.0 * (1.0 - alpha);
        let total = alpha + under;
        if total <= 0.0 {
            return;
        }
        for (old, new) in dot.iter_mut().zip(color) {
            let mixed = (f32::from(new) * alpha + f32::from(*old) * under) / total;
            *old = mixed.round() as u8;
        }
        dot[3] = (total * 255.0).round() as u8;
    }

    /// Закрашивает в `area` каждый пиксель. `cover` получает его середину в точках интерфейса
    /// и отвечает, насколько он закрыт.
    fn cover(&mut self, area: IRect, symbol: char, cover: impl Fn(Vec2) -> f32) {
        if let Some([red, green, blue, _]) = palette::rgba(symbol) {
            self.cover_with(area, [red, green, blue], cover);
        }
    }

    fn cover_with(&mut self, area: IRect, color: [u8; 3], cover: impl Fn(Vec2) -> f32) {
        let area = area.intersect(self.area);
        let unit = self.unit;
        for y in area.min.y * unit..area.max.y * unit {
            for x in area.min.x * unit..area.max.x * unit {
                let pixel = IVec2::new(x, y);
                let alpha = cover((pixel.as_vec2() + 0.5) / unit as f32).min(1.0);
                if alpha > 0.0 {
                    self.mix_pixel(pixel, color, alpha);
                }
            }
        }
    }

    /// Цвет каждого пикселя области. `color` получает его середину в точках интерфейса.
    pub fn paint(&mut self, area: IRect, color: impl Fn(Vec2) -> Option<char>) {
        let area = area.intersect(self.area);
        let unit = self.unit;
        for y in area.min.y * unit..area.max.y * unit {
            for x in area.min.x * unit..area.max.x * unit {
                let pixel = IVec2::new(x, y);
                let symbol = color((pixel.as_vec2() + 0.5) / unit as f32);
                if let Some([red, green, blue, _]) = symbol.and_then(palette::rgba) {
                    self.mix_pixel(pixel, [red, green, blue], 1.0);
                }
            }
        }
    }

    /// Сверху один цвет, книзу другой, переход ровный.
    pub fn fade(&mut self, area: IRect, top: char, bottom: char) {
        let (Some(top), Some(bottom)) = (palette::rgba(top), palette::rgba(bottom)) else {
            return;
        };
        let whole = IRect::from_corners(area.min * self.unit, area.max * self.unit);
        let height = whole.height();
        let seen = whole.intersect(self.pixels());
        for y in seen.min.y..seen.max.y {
            let color = between(top, bottom, y - whole.min.y, height);
            let row = IRect::new(seen.min.x, y, seen.max.x, y + 1);
            self.fill_color(row, color);
        }
    }

    /// Толщина тонкой линии в точках интерфейса.
    pub fn hair_width(&self) -> f32 {
        self.hair() as f32 / self.unit as f32
    }

    /// Толщина тонкой линии интерфейса в пикселях: как точка мира.
    fn hair(&self) -> i32 {
        (self.unit * self.grain + 1) / 2
    }

    /// Поле со скруглёнными углами: ровный переход сверху вниз и кромка в одну тонкую линию.
    /// `radius` — в точках интерфейса.
    pub fn surface(
        &mut self,
        area: IRect,
        radius: f32,
        edge: Option<char>,
        (top, bottom): (char, char),
    ) {
        let (Some(top), Some(bottom)) = (palette::rgba(top), palette::rgba(bottom)) else {
            return;
        };
        let edge = edge.and_then(palette::rgba);
        let whole = IRect::from_corners(area.min * self.unit, area.max * self.unit);
        let half = whole.size().as_vec2() / 2.0;
        let middle = whole.min.as_vec2() + half;
        let radius = (radius * (self.unit * self.grain) as f32).min(half.min_element());
        let line = if edge.is_some() { self.hair() } else { 0 };
        // Дальше этого от края пиксель закрыт целиком одним полем.
        let corner = radius.ceil() as i32 + 1;
        let seen = whole.intersect(self.pixels());
        for y in seen.min.y..seen.max.y {
            let field = between(top, bottom, y - whole.min.y, whole.height());
            let is_inner_row = y >= whole.min.y + line && y < whole.max.y - line;
            let (from, to) = (whole.min.x + corner, whole.max.x - corner);
            if is_inner_row && from < to {
                self.fill_color(IRect::new(from, y, to, y + 1), field);
            }
            for x in seen.min.x..seen.max.x {
                if is_inner_row && x >= from && x < to {
                    continue;
                }
                let point = Vec2::new(x as f32, y as f32) + 0.5;
                let off = (point - middle).abs() - (half - radius);
                let far = off.max(Vec2::ZERO).length() + off.max_element().min(0.0) - radius;
                let alpha = (0.5 - far).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let inside = (0.5 - far - line as f32).clamp(0.0, 1.0);
                let rim = edge.unwrap_or(field);
                let color = std::array::from_fn(|index| {
                    let (rim, field) = (f32::from(rim[index]), f32::from(field[index]));
                    (rim + (field - rim) * inside).round() as u8
                });
                self.mix_pixel(IVec2::new(x, y), color, alpha);
            }
        }
    }

    /// Волосяная черта по верху или низу поля, внутри кромки: так видна глубина.
    pub fn hairline(&mut self, area: IRect, radius: i32, at_top: bool, symbol: char) {
        let (unit, hair) = (self.unit, self.hair());
        let y = if at_top {
            area.min.y * unit + hair
        } else {
            area.max.y * unit - 2 * hair
        };
        let (left, right) = (
            (area.min.x + radius * self.grain) * unit,
            (area.max.x - radius * self.grain) * unit,
        );
        if left < right {
            self.fill_pixels(IRect::new(left, y, right, y + hair), symbol);
        }
    }

    /// Мягкая тень под полем: гаснет вниз на пару точек.
    pub fn drop_shadow(&mut self, area: IRect, radius: f32) {
        let Some([red, green, blue, _]) = palette::rgba('k') else {
            return;
        };
        // Под краем картинки тень всё равно обрезалась бы.
        if area.max.y >= self.area.max.y {
            return;
        }
        let radius = radius * self.grain as f32;
        for (down, alpha) in [(self.grain, 0.35), (2 * self.grain, 0.15)] {
            let below = IRect::from_corners(area.min + IVec2::Y * down, area.max + IVec2::Y * down);
            let half = below.size().as_vec2() / 2.0;
            let middle = below.min.as_vec2() + half;
            let unit = self.unit as f32;
            let strip = IRect::new(
                below.min.x,
                area.max.y - radius as i32,
                below.max.x,
                below.max.y,
            );
            self.cover_with(strip, [red, green, blue], |point| {
                let off = (point - middle).abs() - (half - radius);
                let far = off.max(Vec2::ZERO).length() + off.max_element().min(0.0) - radius;
                alpha * (0.5 - far * unit).clamp(0.0, 1.0)
            });
        }
    }

    /// Черта любой толщины с круглыми концами. Места и толщина — в точках интерфейса.
    pub fn stroke(&mut self, from: Vec2, to: Vec2, width: f32, symbol: char) {
        let along = to - from;
        let length = along.length_squared().max(0.0001);
        let unit = self.unit as f32;
        let reach = width / 2.0 + 1.0;
        let area = IRect::from_corners(
            (from.min(to) - reach).floor().as_ivec2(),
            (from.max(to) + reach).ceil().as_ivec2(),
        );
        self.cover(area, symbol, |point| {
            let part = ((point - from).dot(along) / length).clamp(0.0, 1.0);
            let far = point.distance(from + along * part);
            (width / 2.0 - far) * unit + 0.5
        });
    }

    /// Мягкое пятно света или тени: на плотном холсте гаснет ровно, на картинках мира —
    /// четырьмя ступенями с узором.
    pub fn halo(&mut self, center: Vec2, size: Vec2, symbol: char, alpha: f32) {
        let (from, to) = ((center - size).as_ivec2(), (center + size).as_ivec2());
        let (unit, is_smooth) = (self.unit as f32, self.is_smooth());
        self.cover(IRect::from_corners(from, to + 1), symbol, |point| {
            let far = ((point - center) / size).length();
            let pixel = (point * unit).floor().as_ivec2();
            if is_smooth {
                return alpha * (1.0 - far).clamp(0.0, 1.0);
            }
            let level = ((1.0 - far) * 4.0 + dither(pixel)).floor().min(4.0);
            alpha * level / 4.0
        });
    }

    /// Кладёт готовую картинку, прозрачное пропускает.
    pub fn paste(&mut self, corner: IVec2, sheet: &PixelSheet) {
        for (index, dot) in sheet.rgba.chunks_exact(4).enumerate() {
            if dot[3] > 0 {
                let place = IVec2::new((index % sheet.width) as i32, (index / sheet.width) as i32);
                let color = [dot[0], dot[1], dot[2]];
                self.mix(corner + place, color, f32::from(dot[3]) / 255.0);
            }
        }
    }

    /// Кладёт один кадр листа со стороной `side`. `frame` — его колонка и ряд, `alpha` — непрозрачность.
    pub fn paste_part(
        &mut self,
        corner: IVec2,
        sheet: &PixelSheet,
        side: usize,
        frame: UVec2,
        alpha: f32,
    ) {
        let start = frame.as_usizevec2() * side;
        for y in 0..side {
            for x in 0..side {
                let index = ((start.y + y) * sheet.width + start.x + x) * 4;
                let dot = &sheet.rgba[index..index + 4];
                if dot[3] > 0 {
                    let color = [dot[0], dot[1], dot[2]];
                    let at = corner + IVec2::new(x as i32, y as i32);
                    self.mix(at, color, f32::from(dot[3]) / 255.0 * alpha);
                }
            }
        }
    }

    pub fn symbols(&mut self, corner: IVec2, rows: &Symbols) {
        for (y, row) in rows.iter().enumerate() {
            for (x, symbol) in row.iter().enumerate() {
                if *symbol != palette::TRANSPARENT {
                    self.dot(corner + IVec2::new(x as i32, y as i32), *symbol);
                }
            }
        }
    }

    pub fn area(&self) -> IRect {
        self.area
    }

    /// Та же картинка в другом месте холста.
    pub fn moved(mut self, by: IVec2) -> Self {
        self.area = IRect::from_corners(self.area.min + by, self.area.max + by);
        self
    }

    pub fn into_sheet(self) -> PixelSheet {
        PixelSheet {
            width: (self.area.width() * self.unit) as usize,
            height: (self.area.height() * self.unit) as usize,
            rgba: self.rgba,
        }
    }

    /// Прямоугольник со скруглёнными уголками. Без плотности у него просто нет угловых точек.
    pub fn plate(&mut self, rect: IRect, symbol: char) {
        if !self.is_smooth() {
            self.fill(rect.inset_x(), symbol);
            self.fill(rect.inset_y(), symbol);
            return;
        }
        // Мелким вещам дуга поменьше, иначе они становятся кружками.
        let side = rect.size().min_element() as f32 / self.grain as f32;
        let radius = (side / 3.0).min(2.0);
        self.surface(rect, radius, None, (symbol, symbol));
    }

    pub fn line(&mut self, from: IVec2, to: IVec2, symbol: char) {
        if !self.is_smooth() {
            let steps = (to - from).abs().max_element().max(1);
            for index in 0..=steps {
                let part = index as f32 / steps as f32;
                let point = from.as_vec2().lerp(to.as_vec2(), part);
                self.dot(point.round().as_ivec2(), symbol);
            }
            return;
        }
        let (start, along) = (from.as_vec2() + 0.5, (to - from).as_vec2());
        let length = along.length_squared().max(1.0);
        let unit = self.unit as f32;
        let area = IRect::from_corners(from.min(to) - 1, from.max(to) + 2);
        self.cover(area, symbol, |point| {
            let part = ((point - start).dot(along) / length).clamp(0.0, 1.0);
            let far = point.distance(start + along * part);
            (0.5 - far) * unit + 0.5
        });
    }

    /// Треугольник с гладкими краями, остриём в сторону `way`. `size` — от середины до острия.
    pub fn wedge(&mut self, center: Vec2, way: IVec2, size: f32, symbol: char) {
        let (way, unit) = (way.as_vec2(), self.unit as f32);
        let reach = Vec2::splat(size + 1.0);
        let area = IRect::from_corners(
            (center - reach).floor().as_ivec2(),
            (center + reach).ceil().as_ivec2(),
        );
        // Наклонная сторона опускается на `size` за 1,4 длины.
        let slope = Vec2::new(1.0, 1.4).normalize();
        self.cover(area, symbol, |point| {
            let off = point - center;
            let (along, across) = (off.dot(way), off.dot(way.perp()).abs());
            let back = along + size * 0.7;
            let side = (size * 0.7 - along) * slope.x + (0.0 - across) * slope.y;
            back.min(side) * unit + 0.5
        });
    }

    pub fn disc(&mut self, center: IVec2, radius: i32, symbol: char) {
        if self.is_smooth() {
            let middle = center.as_vec2() + 0.5;
            let (reach, unit) = (radius as f32 + 0.5, self.unit as f32);
            let area = IRect::from_center_half_size(center, IVec2::splat(radius + 2));
            self.cover(area, symbol, |point| {
                (reach - point.distance(middle)) * unit + 0.5
            });
            return;
        }
        for y in -radius..=radius {
            // Половинка сглаживает торчащие по сторонам точки.
            let reach = ((radius as f32 + 0.5).powi(2) - (y * y) as f32).sqrt() as i32;
            let row = IVec2::new(center.x - reach, center.y + y);
            let end = IVec2::new(center.x + reach + 1, center.y + y + 1);
            self.fill(IRect::from_corners(row, end), symbol);
        }
    }

    /// Кольцо толщиной в точку.
    pub fn ring(&mut self, center: IVec2, radius: i32, symbol: char) {
        let middle = center.as_vec2() + 0.5;
        let unit = self.unit as f32;
        let area = IRect::from_center_half_size(center, IVec2::splat(radius + 2));
        self.cover(area, symbol, |point| {
            let off = (point.distance(middle) - radius as f32).abs();
            (0.5 - off) * unit + 0.5
        });
    }

    /// Рамка в одну точку со срезанными уголками.
    pub fn frame(&mut self, area: IRect, symbol: char) {
        let (size, last) = (area.size() - 2, area.max - 1);
        for y in [area.min.y, last.y] {
            let corner = IVec2::new(area.min.x + 1, y);
            self.fill(
                IRect::from_corners(corner, corner + IVec2::new(size.x, 1)),
                symbol,
            );
        }
        for x in [area.min.x, last.x] {
            let corner = IVec2::new(x, area.min.y + 1);
            self.fill(
                IRect::from_corners(corner, corner + IVec2::new(1, size.y)),
                symbol,
            );
        }
    }

    /// Мелкая подпись. `at` — левый край и верх заглавных. На картинках мира, где точка — один
    /// пиксель, пишется шрифтом в пять точек.
    pub fn text(&mut self, at: IVec2, text: &str, symbol: char) {
        if self.unit == 1 {
            for (x, y) in font::dots(text) {
                self.dot(at + IVec2::new(x, y), symbol);
            }
        } else {
            self.write(Face::Small, at * self.unit, font::HEIGHT, text, symbol);
        }
    }

    pub fn text_centered(&mut self, x: i32, y: i32, text: &str, symbol: char) {
        if self.unit == 1 {
            let left = x - font::pixel_width(text) / 2;
            self.text(IVec2::new(left, y), text, symbol);
        } else {
            let left = x * self.unit - Mono::new(Face::Small, self.unit, text).width(text) / 2;
            let at = IVec2::new(left, y * self.unit);
            self.write(Face::Small, at, font::HEIGHT, text, symbol);
        }
    }

    /// Мелкая подпись с тёмным краем: читается на любом фоне.
    pub fn text_outlined(&mut self, x: i32, y: i32, text: &str, symbol: char) {
        if self.unit == 1 {
            for (right, down) in (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))) {
                self.text_centered(x + right, y + down, text, 'k');
            }
            self.text_centered(x, y, text, symbol);
            return;
        }
        let left = x * self.unit - Mono::new(Face::Small, self.unit, text).width(text) / 2;
        let at = IVec2::new(left, y * self.unit);
        let edge = (self.unit + 1) / 2;
        for down in -edge..=edge {
            for right in -edge..=edge {
                let at = at + IVec2::new(right, down);
                self.write(Face::Small, at, font::HEIGHT, text, 'k');
            }
        }
        self.write(Face::Small, at, font::HEIGHT, text, symbol);
    }

    /// Пишет сглаженными буквами. `at` — левый верхний угол в пикселях плотного холста,
    /// `line` — высота строки в точках: заглавные встают посередине неё.
    pub(super) fn write(&mut self, face: Face, at: IVec2, line: i32, text: &str, symbol: char) {
        let mono = Mono::new(face, self.unit, text);
        self.letters(mono, at, line * self.unit, text, symbol);
    }

    /// То же готовым шрифтом, `line` — в пикселях.
    pub fn letters(&mut self, mono: &Mono, at: IVec2, line: i32, text: &str, symbol: char) {
        let Some([red, green, blue, _]) = palette::rgba(symbol) else {
            return;
        };
        let top = at.y + (line + mono.cap) / 2 - mono.baseline;
        let mut left = at.x;
        for letter in text.chars() {
            for (y, row) in (top..).zip(mono.rows(letter)) {
                for (x, alpha) in (left..).zip(row) {
                    if *alpha > 0 {
                        let alpha = f32::from(*alpha) / 255.0;
                        self.mix_pixel(IVec2::new(x, y), [red, green, blue], alpha);
                    }
                }
            }
            left += mono.advance(letter);
        }
    }

    /// Рисунок из `#` одним цветом. На плотном холсте его ступеньки сглажены.
    pub fn stencil(&mut self, at: IVec2, rows: &[&str], symbol: char) {
        if self.unit > 1 {
            let size = IVec2::new(rows[0].len() as i32, rows.len() as i32);
            let filled = |x: i32, y: i32| {
                let is_inside = x >= 0 && y >= 0 && x < size.x && y < size.y;
                let is_filled = is_inside && rows[y as usize].as_bytes()[x as usize] == b'#';
                f32::from(u8::from(is_filled))
            };
            let unit = self.unit as f32;
            self.cover(IRect::from_corners(at, at + size), symbol, |point| {
                // Насколько закрашено вокруг: край проходит чуть дальше
                // половины, чтобы точки, которые касаются углами, не распались.
                let place = point - at.as_vec2() - 0.5;
                let (corner, part) = (place.floor().as_ivec2(), place - place.floor());
                let row = |y| {
                    let (left, right) = (filled(corner.x, y), filled(corner.x + 1, y));
                    left + (right - left) * part.x
                };
                let (top, bottom) = (row(corner.y), row(corner.y + 1));
                (top + (bottom - top) * part.y - 0.42) * unit + 0.5
            });
            return;
        }
        for (y, row) in rows.iter().enumerate() {
            for (x, mark) in row.chars().enumerate() {
                if mark == '#' {
                    self.dot(at + IVec2::new(x as i32, y as i32), symbol);
                }
            }
        }
    }

    /// Цветной рисунок из символов палитры.
    pub fn sprite(&mut self, at: IVec2, rows: &[&str]) {
        for (y, row) in rows.iter().enumerate() {
            for (x, symbol) in row.chars().enumerate() {
                if symbol != palette::TRANSPARENT {
                    self.dot(at + IVec2::new(x as i32, y as i32), symbol);
                }
            }
        }
    }

    /// Кладёт поверх другой холст той же плотности.
    #[cfg(test)]
    pub fn overlay(&mut self, other: &Self) {
        assert_eq!(self.unit, other.unit);
        let whole = other.pixels();
        for (index, dot) in (0..).zip(other.rgba.chunks_exact(4)) {
            let place = IVec2::new(index % whole.width(), index / whole.width());
            let alpha = f32::from(dot[3]) / 255.0;
            self.mix_pixel(whole.min + place, [dot[0], dot[1], dot[2]], alpha);
        }
    }
}

/// Цвет в строке `row` из `height`: от верхнего к нижнему.
fn between(top: [u8; 4], bottom: [u8; 4], row: i32, height: i32) -> [u8; 4] {
    let part = row as f32 / (height - 1).max(1) as f32;
    std::array::from_fn(|index| {
        let (top, bottom) = (f32::from(top[index]), f32::from(bottom[index]));
        (top + (bottom - top) * part).round() as u8
    })
}

trait Inset {
    fn inset_x(self) -> Self;
    fn inset_y(self) -> Self;
}

impl Inset for IRect {
    fn inset_x(self) -> Self {
        Self::from_corners(self.min + IVec2::X, self.max - IVec2::X)
    }

    fn inset_y(self) -> Self {
        Self::from_corners(self.min + IVec2::Y, self.max - IVec2::Y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::rect;

    #[test]
    fn drawing_outside_is_cut_off() {
        let mut canvas = Canvas::new(rect(10, 10, 4, 4));
        canvas.fill(rect(0, 0, 12, 12), 'w');
        canvas.disc(IVec2::new(100, 100), 5, 'w');
        let painted = canvas.rgba.chunks(4).filter(|dot| dot[3] > 0).count();
        assert_eq!(painted, 4);
        assert_eq!(canvas.rgba[3], 255);
    }

    #[test]
    fn half_transparent_dots_mix_with_what_is_below() {
        let mut canvas = Canvas::new(rect(0, 0, 2, 1));
        canvas.dot(IVec2::ZERO, 'k');
        for x in -1..3 {
            canvas.blend(IVec2::new(x, 0), 'w', 0.5);
        }
        // Над чёрным серое и плотное, над пустотой белое и полупрозрачное.
        let (over, empty) = canvas.rgba.split_at(4);
        assert!(over[0] > 0x1b && over[0] < 0xf5 && over[3] == 255);
        assert_eq!(empty, [0xf5, 0xec, 0xd6, 128]);
    }

    #[test]
    fn dense_canvas_keeps_places_and_writes_smooth_letters() {
        for unit in 1..=DENSEST {
            let mut canvas = Canvas::dense(rect(10, 10, 20, 9), unit);
            canvas.fill(rect(11, 11, 1, 1), 'w');
            let sheet = canvas.clone().into_sheet();
            assert_eq!(sheet.width as i32, 20 * unit);
            let painted = canvas.rgba.chunks(4).filter(|dot| dot[3] > 0).count() as i32;
            assert_eq!(painted, unit * unit);
            canvas.text(IVec2::new(13, 12), "ЮГ", 'w');
            let is_smooth = canvas.rgba.chunks(4).any(|dot| (1..255).contains(&dot[3]));
            assert_eq!(is_smooth, unit > 1);
        }
    }
}
