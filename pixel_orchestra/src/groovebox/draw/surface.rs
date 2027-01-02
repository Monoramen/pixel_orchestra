//! Геометрия кнопок остаётся в точках игры. Печать, кромки и шкалы — на более мелкой сетке.

use bevy::math::{IRect, IVec2};

use super::{Canvas, DEVICE, Face, mono::letters, rect};
use crate::{
    art::{icons::Icon, pixels::PixelSheet},
    ui::draw_icon,
};

/// Скругление клавиши в точках интерфейса.
const KEY_ROUND: f32 = 1.5;

pub(super) struct Surface {
    pub pixels: Canvas,
    pub unit: i32,
}

impl Surface {
    pub fn new(scale: u32) -> Self {
        // До 4× выводим текст в физических пикселях, выше ограничиваем размер текстуры.
        let unit = scale.clamp(1, 4) as i32;
        let area = IRect::from_corners(DEVICE.min * unit, DEVICE.max * unit);
        Self {
            pixels: Canvas::fine(area, unit),
            unit,
        }
    }

    pub fn area(&self, area: IRect) -> IRect {
        IRect::from_corners(area.min * self.unit, area.max * self.unit)
    }

    pub fn fill(&mut self, area: IRect, color: char) {
        self.pixels.fill(self.area(area), color);
    }

    pub fn plate(&mut self, area: IRect, color: char) {
        self.pixels.plate(self.area(area), color);
    }

    pub fn line(&mut self, start: IVec2, end: IVec2, color: char) {
        let (start, end) = ((start * self.unit).as_vec2(), (end * self.unit).as_vec2());
        let width = self.pixels.hair_width();
        self.pixels.stroke(start + 0.5, end + 0.5, width, color);
    }

    pub fn disc(&mut self, at: IVec2, radius: i32, color: char) {
        self.pixels.disc(at * self.unit, radius * self.unit, color);
    }

    /// В окне 3× значок занимает 32 точки из 54 по высоте. Соседние цвета не смешиваем.
    pub fn instrument(&mut self, center: IVec2, sheet: &PixelSheet, icon: Icon, open: bool) {
        let at = center * self.unit;
        if self.unit < 3 {
            draw_icon(&mut self.pixels, sheet, icon, open, at - 8, 1.0);
            return;
        }
        let mut tile = Canvas::new(rect(0, 0, 16, 16));
        draw_icon(&mut tile, sheet, icon, open, IVec2::ZERO, 1.0);
        let large = crate::art::painted::enlarge(&tile.into_sheet());
        self.pixels.paste(at - 16, &large);
    }

    pub fn width(&self, title: &str) -> i32 {
        letters(self.unit, title).width(title)
    }

    pub fn text(&mut self, at: IVec2, title: &str, ink: char) {
        self.write(at * self.unit, title, ink);
    }

    pub fn text_centered(&mut self, x: i32, y: i32, title: &str, ink: char) {
        let at = IVec2::new(x * self.unit - self.width(title) / 2, y * self.unit);
        self.write(at, title, ink);
    }

    /// Числа пишутся тем же шрифтом, что и подписи.
    pub fn value(&mut self, at: IVec2, value: &str, ink: char) {
        self.text(at, value, ink);
    }

    pub fn value_centered(&mut self, x: i32, y: i32, value: &str, ink: char) {
        self.text_centered(x, y, value, ink);
    }

    /// Число, которое кончается в точке `x`.
    pub fn value_right(&mut self, x: i32, y: i32, value: &str, ink: char) {
        let at = IVec2::new(x * self.unit - self.width(value), y * self.unit);
        self.write(at, value, ink);
    }

    pub fn write(&mut self, at: IVec2, title: &str, ink: char) {
        let font = letters(self.unit, title);
        self.pixels.letters(font, at, 5 * self.unit, title, ink);
    }

    /// Резиновая клавиша. При нажатии пропадает тень под нижней кромкой.
    pub fn key(&mut self, area: IRect, (face, edge, base): Face, pressed: bool) -> IVec2 {
        let frame = self.area(area);
        let mut cap = frame;
        if pressed {
            cap.min.y += self.unit;
        } else {
            cap.max.y -= self.unit;
            self.pixels.drop_shadow(cap, KEY_ROUND);
        }
        self.pixels
            .surface(cap, KEY_ROUND, Some(base), (face, face));
        self.pixels.hairline(cap, 2, true, edge);
        area.center() + IVec2::Y * i32::from(pressed)
    }
}
