//! Картинка, на которой интерфейс рисуется точками. Без ECS, координаты — холст игры.

use bevy::math::{IRect, IVec2, UVec2, Vec2};

use super::font;
use crate::art::{
    palette,
    pixels::{PixelSheet, Symbols, dither},
};

#[derive(Clone)]
pub struct Canvas {
    area: IRect,
    pub rgba: Vec<u8>,
}

impl Canvas {
    /// Прозрачная картинка, которая закрывает `area`.
    pub fn new(area: IRect) -> Self {
        let size = area.size();
        Self {
            area,
            rgba: vec![0; (size.x * size.y * 4) as usize],
        }
    }

    pub fn dot(&mut self, at: IVec2, symbol: char) {
        self.fill(IRect::from_corners(at, at + 1), symbol);
    }

    /// Закрашивает прямоугольник. Всё, что не помещается, обрезается.
    pub fn fill(&mut self, rect: IRect, symbol: char) {
        let Some(color) = palette::rgba(symbol) else {
            return;
        };
        let rect = rect.intersect(self.area);
        let width = self.area.width();
        for y in rect.min.y..rect.max.y {
            for x in rect.min.x..rect.max.x {
                let local = IVec2::new(x, y) - self.area.min;
                let index = ((local.y * width + local.x) * 4) as usize;
                self.rgba[index..index + 4].copy_from_slice(&color);
            }
        }
    }

    /// Полупрозрачная точка поверх того, что уже нарисовано.
    pub fn blend(&mut self, at: IVec2, symbol: char, alpha: f32) {
        if let Some([red, green, blue, _]) = palette::rgba(symbol) {
            self.mix(at, [red, green, blue], alpha);
        }
    }

    fn mix(&mut self, at: IVec2, color: [u8; 3], alpha: f32) {
        let local = at - self.area.min;
        if local.min_element() < 0 || local.cmpge(self.area.size()).any() {
            return;
        }
        let index = ((local.y * self.area.width() + local.x) * 4) as usize;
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

    /// Мягкое пятно света или тени: к краю гаснет четырьмя ступенями с узором.
    pub fn halo(&mut self, center: Vec2, size: Vec2, symbol: char, alpha: f32) {
        let (from, to) = ((center - size).as_ivec2(), (center + size).as_ivec2());
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                let at = IVec2::new(x, y);
                let far = ((at.as_vec2() + 0.5 - center) / size).length();
                let level = ((1.0 - far) * 4.0 + dither(at)).floor().min(4.0);
                if level > 0.0 {
                    self.blend(at, symbol, alpha * level / 4.0);
                }
            }
        }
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
            width: self.area.width() as usize,
            height: self.area.height() as usize,
            rgba: self.rgba,
        }
    }

    /// Прямоугольник со срезанными уголками.
    pub fn plate(&mut self, rect: IRect, symbol: char) {
        self.fill(rect.inset_x(), symbol);
        self.fill(rect.inset_y(), symbol);
    }

    pub fn line(&mut self, from: IVec2, to: IVec2, symbol: char) {
        let steps = (to - from).abs().max_element().max(1);
        for index in 0..=steps {
            let part = index as f32 / steps as f32;
            let point = from.as_vec2().lerp(to.as_vec2(), part);
            self.dot(point.round().as_ivec2(), symbol);
        }
    }

    pub fn disc(&mut self, center: IVec2, radius: i32, symbol: char) {
        for y in -radius..=radius {
            // Половинка сглаживает торчащие по сторонам точки.
            let reach = ((radius as f32 + 0.5).powi(2) - (y * y) as f32).sqrt() as i32;
            let row = IVec2::new(center.x - reach, center.y + y);
            let end = IVec2::new(center.x + reach + 1, center.y + y + 1);
            self.fill(IRect::from_corners(row, end), symbol);
        }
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

    pub fn text(&mut self, at: IVec2, text: &str, symbol: char) {
        for (x, y) in font::dots(text) {
            self.dot(at + IVec2::new(x, y), symbol);
        }
    }

    pub fn text_centered(&mut self, x: i32, y: i32, text: &str, symbol: char) {
        self.text(IVec2::new(x - font::width(text) / 2, y), text, symbol);
    }

    /// Рисунок из `#` одним цветом.
    pub fn stencil(&mut self, at: IVec2, rows: &[&str], symbol: char) {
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
}
