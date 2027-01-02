//! Надписи меню и окон со строчными буквами: заголовки, крупные для кнопок, мелкие для пояснений.
//! Буквы те же, что на панелях и у грувбокса, см. [`super::mono`].

use bevy::math::IVec2;

use super::{
    Canvas,
    mono::{self, Face, Mono},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Print {
    /// Заголовки окон и имена.
    Title,
    Big,
    Text,
}

impl Print {
    fn face(self) -> Face {
        match self {
            Self::Title => Face::Title,
            Self::Big => Face::Big,
            Self::Text => Face::Text,
        }
    }

    /// Высота строки: заглавные стоят посередине неё.
    pub const fn height(self) -> i32 {
        match self {
            Self::Title | Self::Big => 10,
            Self::Text => 7,
        }
    }

    /// Места под надпись хватит на любом экране.
    pub fn width(self, text: &str) -> i32 {
        mono::width(self.face(), text)
    }

    /// Есть ли в шрифте все буквы надписи.
    #[cfg(test)]
    pub fn knows(self, text: &str) -> bool {
        text.chars().all(mono::is_known)
    }

    /// `at` — левый край надписи и верх строки.
    pub fn write(self, canvas: &mut Canvas, at: IVec2, text: &str, symbol: char) {
        canvas.write(self.face(), at * canvas.unit(), self.height(), text, symbol);
    }

    /// То же с тенью вправо вниз.
    pub fn write_shaded(self, canvas: &mut Canvas, at: IVec2, text: &str, symbol: char) {
        self.shaded(canvas, at * canvas.unit(), text, symbol);
    }

    fn shaded(self, canvas: &mut Canvas, pixel: IVec2, text: &str, symbol: char) {
        // Тень тоньше точки, иначе буквы выглядят двойными.
        let shade = pixel + (canvas.unit() / 2).max(1);
        canvas.write(self.face(), shade, self.height(), text, 'k');
        canvas.write(self.face(), pixel, self.height(), text, symbol);
    }

    /// `x` — середина надписи, `y` — верх строки.
    pub fn write_centered(self, canvas: &mut Canvas, x: i32, y: i32, text: &str, symbol: char) {
        let at = self.centered(canvas, x, y, text);
        canvas.write(self.face(), at, self.height(), text, symbol);
    }

    pub fn write_centered_shaded(
        self,
        canvas: &mut Canvas,
        x: i32,
        y: i32,
        text: &str,
        symbol: char,
    ) {
        let at = self.centered(canvas, x, y, text);
        self.shaded(canvas, at, text, symbol);
    }

    fn centered(self, canvas: &Canvas, x: i32, y: i32, text: &str) -> IVec2 {
        let unit = canvas.unit();
        let width = Mono::new(self.face(), unit, text).width(text);
        IVec2::new(x * unit - width / 2, y * unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{canvas::DENSEST, rect};

    #[test]
    fn letters_stay_inside_their_line_and_width() {
        for print in [Print::Title, Print::Big, Print::Text] {
            assert_eq!(print.width(""), 0);
            for (unit, text) in (2..=DENSEST).flat_map(|unit| [(unit, "Щит"), (unit, "ШУМ")])
            {
                let area = rect(0, 0, print.width(text), print.height());
                let drawn = |area| {
                    let mut canvas = Canvas::dense(area, unit);
                    print.write(&mut canvas, IVec2::ZERO, text, 'w');
                    canvas.rgba.chunks(4).filter(|dot| dot[3] > 0).count()
                };
                // Вокруг строки ничего нет, кроме хвостиков снизу.
                let around = rect(-5, -3, area.width() + 10, area.height() + 8);
                let below = rect(0, 0, area.width(), area.height() + 5);
                assert_eq!(drawn(around), drawn(below), "{text} {unit}");
            }
        }
    }
}
