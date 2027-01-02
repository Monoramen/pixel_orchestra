//! Маленькие кнопки со знаками: в углах экрана и на панелях. Сливовые, с медной кромкой.

use bevy::math::{IRect, IVec2, Vec2};

use super::{Canvas, plank::ROUND};

/// Знак на кнопке: тонкие линии в поле 9×9 точек.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Сочинитель.
    Note,
    /// Грувбокс: ползунки.
    Sliders,
    Grid,
    /// Дорожки: звуковая волна.
    Wave,
    Gear,
    Sound,
    Muted,
    Pause,
    Cross,
    Minus,
    Plus,
    /// Ромбик «вы здесь».
    Here,
}

impl Sign {
    #[cfg(test)]
    const ALL: [Self; 12] = [
        Self::Note,
        Self::Sliders,
        Self::Grid,
        Self::Wave,
        Self::Gear,
        Self::Sound,
        Self::Muted,
        Self::Pause,
        Self::Cross,
        Self::Minus,
        Self::Plus,
        Self::Here,
    ];

    /// Ломаные и кольца знака. Места — от середины поля, в точках интерфейса.
    fn shapes(self) -> &'static [Shape] {
        use Shape::{Line, Ring};
        const SPEAKER: Shape = Line(&[
            (-4.0, -1.5),
            (-2.0, -1.5),
            (0.5, -3.5),
            (0.5, 3.5),
            (-2.0, 1.5),
            (-4.0, 1.5),
            (-4.0, -1.5),
        ]);
        match self {
            Self::Note => &[
                Line(&[(-1.0, 2.5), (-1.0, -3.5), (3.5, -3.5), (3.5, 1.5)]),
                Ring((-2.4, 2.5), 1.4),
                Ring((2.1, 1.5), 1.4),
            ],
            Self::Sliders => &[
                Line(&[(-4.0, -2.0), (-3.3, -2.0)]),
                Ring((-2.0, -2.0), 1.3),
                Line(&[(-0.7, -2.0), (4.0, -2.0)]),
                Line(&[(-4.0, 2.0), (0.7, 2.0)]),
                Ring((2.0, 2.0), 1.3),
                Line(&[(3.3, 2.0), (4.0, 2.0)]),
            ],
            Self::Grid => &[
                Line(&[
                    (-3.5, -3.5),
                    (-1.0, -3.5),
                    (-1.0, -1.0),
                    (-3.5, -1.0),
                    (-3.5, -3.5),
                ]),
                Line(&[
                    (1.0, -3.5),
                    (3.5, -3.5),
                    (3.5, -1.0),
                    (1.0, -1.0),
                    (1.0, -3.5),
                ]),
                Line(&[
                    (-3.5, 1.0),
                    (-1.0, 1.0),
                    (-1.0, 3.5),
                    (-3.5, 3.5),
                    (-3.5, 1.0),
                ]),
                Line(&[(1.0, 1.0), (3.5, 1.0), (3.5, 3.5), (1.0, 3.5), (1.0, 1.0)]),
            ],
            Self::Wave => &[
                Line(&[(-4.0, -0.5), (-4.0, 0.5)]),
                Line(&[(-2.0, -2.0), (-2.0, 2.0)]),
                Line(&[(0.0, -3.5), (0.0, 3.5)]),
                Line(&[(2.0, -2.0), (2.0, 2.0)]),
                Line(&[(4.0, -0.5), (4.0, 0.5)]),
            ],
            Self::Gear => &[
                Ring((0.0, 0.0), 2.6),
                Ring((0.0, 0.0), 0.8),
                Line(&[(0.0, -2.8), (0.0, -4.0)]),
                Line(&[(0.0, 2.8), (0.0, 4.0)]),
                Line(&[(-2.8, 0.0), (-4.0, 0.0)]),
                Line(&[(2.8, 0.0), (4.0, 0.0)]),
                Line(&[(-2.0, -2.0), (-2.9, -2.9)]),
                Line(&[(2.0, -2.0), (2.9, -2.9)]),
                Line(&[(-2.0, 2.0), (-2.9, 2.9)]),
                Line(&[(2.0, 2.0), (2.9, 2.9)]),
            ],
            Self::Sound => &[
                SPEAKER,
                Line(&[(2.0, -1.5), (2.6, 0.0), (2.0, 1.5)]),
                Line(&[(3.4, -3.0), (4.4, 0.0), (3.4, 3.0)]),
            ],
            Self::Muted => &[
                SPEAKER,
                Line(&[(2.0, -1.5), (4.5, 1.5)]),
                Line(&[(4.5, -1.5), (2.0, 1.5)]),
            ],
            Self::Pause => &[
                Line(&[(-1.8, -3.0), (-1.8, 3.0)]),
                Line(&[(1.8, -3.0), (1.8, 3.0)]),
            ],
            Self::Cross => &[
                Line(&[(-3.0, -3.0), (3.0, 3.0)]),
                Line(&[(3.0, -3.0), (-3.0, 3.0)]),
            ],
            Self::Minus => &[Line(&[(-3.0, 0.0), (3.0, 0.0)])],
            Self::Plus => &[
                Line(&[(-3.0, 0.0), (3.0, 0.0)]),
                Line(&[(0.0, -3.0), (0.0, 3.0)]),
            ],
            Self::Here => &[Line(&[
                (0.0, -3.5),
                (3.5, 0.0),
                (0.0, 3.5),
                (-3.5, 0.0),
                (0.0, -3.5),
            ])],
        }
    }
}

enum Shape {
    Line(&'static [(f32, f32)]),
    /// Середина и радиус.
    Ring((f32, f32), f32),
}

/// Знак без кнопки. `center` — его средняя точка.
pub fn draw_sign(canvas: &mut Canvas, center: IVec2, sign: Sign, color: char) {
    let width = canvas.hair_width();
    // Сначала тень, потом сам знак.
    for (shift, color) in [(width, 'k'), (0.0, color)] {
        let middle = center.as_vec2() + 0.5 + shift;
        for shape in sign.shapes() {
            match *shape {
                Shape::Line(points) => {
                    for pair in points.windows(2) {
                        let from = middle + Vec2::from(pair[0]);
                        canvas.stroke(from, middle + Vec2::from(pair[1]), width, color);
                    }
                }
                Shape::Ring(at, radius) => {
                    let at = middle + Vec2::from(at);
                    let point = |step: i32| {
                        at + Vec2::from_angle(step as f32 * std::f32::consts::TAU / 12.0) * radius
                    };
                    for step in 0..12 {
                        canvas.stroke(point(step), point(step + 1), width, color);
                    }
                }
            }
        }
    }
}

/// Поле кнопки. `is_lit` — под курсором, `is_on` — то, что она открывает, уже открыто.
pub fn stud_plate(canvas: &mut Canvas, area: IRect, is_lit: bool, is_on: bool) {
    let edge = if is_lit || is_on { 'μ' } else { 'ε' };
    let field = if is_on { ('ζ', 'ε') } else { ('ζ', 'η') };
    canvas.drop_shadow(area, ROUND);
    canvas.surface(area, ROUND, Some(edge), field);
    canvas.hairline(area, ROUND as i32, true, '▆');
}

/// Кнопка со знаком посередине.
pub fn stud(canvas: &mut Canvas, area: IRect, sign: Sign, is_lit: bool, is_on: bool) {
    stud_plate(canvas, area, is_lit, is_on);
    let color = if is_lit || is_on { 'λ' } else { '▇' };
    draw_sign(canvas, area.center(), sign, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::rect;

    #[test]
    fn signs_stay_in_their_field_and_differ() {
        let mut seen = Vec::new();
        for sign in Sign::ALL {
            let mut canvas = Canvas::dense(rect(0, 0, 13, 13), 4);
            draw_sign(&mut canvas, IVec2::splat(6), sign, 'w');
            let edge = canvas.rgba.chunks(4).take(13 * 4).any(|dot| dot[3] > 0);
            assert!(!edge, "{sign:?}");
            assert!(!seen.contains(&canvas.rgba), "{sign:?}");
            seen.push(canvas.rgba);
        }
    }
}
