//! Плоские рисунки стен: их накладывают на грани объёмных зданий.
//! Высота отсчитывается от цоколя вверх, рост героя — 32 точки.
use crate::art::palette::TRANSPARENT;

pub(super) struct Facade {
    width: i32,
    dots: Vec<char>,
}

/// Из чего сложена стена.
#[derive(Clone, Copy)]
pub(super) enum Wall {
    Brick,
    /// Штукатурка между тёмными балками.
    Timber,
}

/// Кирпичная кладка: кирпич 7×3 и шов в одну точку.
pub(super) fn brick(x: i32, y: i32) -> char {
    let row = y.div_euclid(4);
    let along = x + row.rem_euclid(2) * 4;
    if y.rem_euclid(4) == 0 || along.rem_euclid(8) == 0 {
        return 'Z';
    }
    let brick = along.div_euclid(8);
    match (brick * 17 + row * 13 + brick * row).rem_euclid(23) {
        0 => '&',
        1..=2 => 'b',
        3..=4 => 'H',
        _ => '%',
    }
}

impl Facade {
    pub fn new(width: i32, height: i32, wall: Wall) -> Self {
        let color = |x, y| match wall {
            Wall::Brick => brick(x, y),
            Wall::Timber if x % 28 < 3 || x > width - 4 || y > height - 4 || y / 3 == 8 => 'b',
            Wall::Timber => 's',
        };
        let mut facade = Self {
            width,
            dots: (0..width * height)
                .map(|place| color(place % width, place / width))
                .collect(),
        };
        // Каменный цоколь в два ряда вразбежку.
        facade.rect(0, 0, width, 9, 'm');
        for (y, shift) in [(1, 0), (5, 8)] {
            for x in (shift..width).step_by(16) {
                facade.rect(x, y, 1, 3, 'd');
            }
        }
        facade.rect(0, 4, width, 1, 'd');
        facade.rect(0, 8, width, 1, 'l');
        facade.rect(0, 9, width, 1, 'B');
        // Освещённое ребро угла.
        if !matches!(wall, Wall::Timber) {
            for y in 10..height {
                let edge = match facade.at(width - 1, y) {
                    'Z' => '%',
                    _ => '&',
                };
                facade.dot(width - 1, y, edge);
            }
        }
        facade
    }

    /// Точка рисунка, а за его краем — ближайшая к ней.
    pub fn at(&self, x: i32, y: i32) -> char {
        let height = self.dots.len() as i32 / self.width;
        let (x, y) = (x.clamp(0, self.width - 1), y.clamp(0, height - 1));
        self.dots[(y * self.width + x) as usize]
    }

    /// Всё, что не поместилось на рисунок, обрезается.
    pub fn dot(&mut self, x: i32, y: i32, color: char) {
        if (0..self.width).contains(&x)
            && let Ok(place) = usize::try_from(y * self.width + x)
            && let Some(dot) = self.dots.get_mut(place)
        {
            *dot = color;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: char) {
        for j in y..y + h {
            for i in x..x + w {
                self.dot(i, j, color);
            }
        }
    }

    /// Каменный поясок во всю ширину.
    pub fn band(&mut self, y: i32) {
        self.rect(0, y - 1, self.width, 1, 'Z');
        self.rect(0, y, self.width, 2, 'I');
        self.rect(0, y + 2, self.width, 1, 'w');
    }

    /// Зубчики под карнизом.
    pub fn dentils(&mut self, y: i32) {
        for x in (3..self.width - 2).step_by(6) {
            self.rect(x, y, 3, 5, 'I');
            self.rect(x, y - 1, 3, 1, 'B');
        }
    }

    /// Стекло с бликом наискосок.
    pub fn glass(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for j in 0..h {
            for i in 0..w {
                let color = match (i + h - j).rem_euclid(16) {
                    5..=8 => 'M',
                    9 => 'N',
                    _ if j > h - 3 => 'z',
                    _ => 'J',
                };
                self.dot(x + i, y + j, color);
            }
        }
    }

    /// Окно с белым наличником, бровкой и подоконником.
    pub fn window(&mut self, center: i32, y: i32, w: i32, h: i32) {
        let x = center - w / 2;
        self.rect(x, y, w, h, 'I');
        self.rect(x + w - 1, y, 1, h, 'm');
        self.glass(x + 2, y + 2, w - 4, h - 4);
        self.rect(center, y + 2, 1, h - 4, 'l');
        self.rect(x + 2, y + h * 3 / 5, w - 4, 1, 'l');
        self.rect(x - 2, y - 1, w + 4, 2, 'w');
        self.rect(x - 1, y - 2, w + 2, 1, 'B');
        self.rect(x - 3, y + h + 1, w + 6, 2, 'w');
        self.rect(x - 3, y + h, w + 6, 1, 'm');
        for i in [x - 3, x + w + 1] {
            self.rect(i, y + h - 4, 2, 5, 'I');
        }
    }

    /// Окно жилого дома, в котором горит свет.
    pub fn lit_window(&mut self, center: i32, y: i32, w: i32, h: i32) {
        let x = center - w / 2;
        self.rect(x - 1, y - 1, w + 2, h + 2, 'B');
        self.rect(x, y, w, h, 'y');
        self.rect(x, y + h - 3, w, 3, 'Y');
        self.rect(center, y, 1, h, 'b');
        self.rect(x, y + h / 2, w, 1, 'b');
        self.rect(x - 2, y - 3, w + 4, 2, 'w');
    }

    /// Проём со стрельчатым верхом: сколько точек до края от середины на высоте `y`.
    fn arch_half(y: i32, w: i32, h: i32) -> i32 {
        let half = w / 2;
        // Каждая дуга проведена от противоположного края проёма, и вверху они сходятся в острие.
        let up = (y - (h - w * 7 / 8)).max(0);
        (0..=half)
            .rev()
            .find(|i| (i + half).pow(2) + up * up <= w * w)
            .unwrap_or(0)
    }

    pub fn arch(&mut self, center: i32, y: i32, w: i32, h: i32, color: impl Fn(i32, i32) -> char) {
        for j in 0..h {
            let half = Self::arch_half(j, w, h);
            for i in -half..=half {
                self.dot(center + i, y + j, color(i, j));
            }
        }
    }

    /// Стрельчатое окно.
    pub fn lancet(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.arch(x, y, w + 4, h + 3, |i, _| if i > w / 2 { 'm' } else { 'I' });
        self.arch(x, y, w, h, |i, j| match (i, (i + h - j).rem_euclid(18)) {
            (0, _) => 'l',
            _ if j == h / 3 || j == h * 2 / 3 => 'l',
            (_, 6..=9) => 'M',
            (_, 10) => 'N',
            _ => 'J',
        });
        self.rect(x - w / 2 - 4, y - 2, w + 9, 2, 'w');
        self.rect(x - w / 2 - 3, y - 3, w + 7, 1, 'B');
    }

    /// Дощатая дверь со стрельчатым верхом, выше героя.
    pub fn door(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.arch(x, y, w + 6, h + 4, |i, _| if i > w / 2 { 'm' } else { 'I' });
        self.arch(x, y, w, h, |i, j| match i {
            0 => 'k',
            _ if i % 4 == 0 => 'B',
            _ if j == 8 || j == 26 => 'K',
            _ if i % 4 == -3 || i % 4 == 1 => 't',
            _ => 'b',
        });
        self.rect(x + 2, y + 16, 2, 3, 'y');
    }

    /// Высота пологой арки шириной `half * 2` на расстоянии `i` от оси.
    pub fn vault(i: i32, half: i32, h: i32) -> i32 {
        let part = i as f32 / (half + 1) as f32;
        let round = (1.0 - part * part).max(0.0).sqrt();
        h - 16 + (round * 16.0) as i32
    }

    /// Пологая арка с белым наличником. Внутри `color`, а при `TRANSPARENT` — проём.
    pub fn portal(&mut self, axis: i32, half: i32, h: i32, color: impl Fn(i32, i32) -> char) {
        for i in -half - 5..=half + 5 {
            let top = Self::vault(i, half + 5, h + 5);
            self.rect(axis + i, 0, 1, top, 'I');
            self.rect(axis + i, top - 1, 1, 1, 'w');
        }
        self.rect(axis + half + 5, 0, 1, h - 11, 'm');
        for i in -half..=half {
            for j in 0..Self::vault(i, half, h) {
                self.dot(axis + i, j, color(i, j));
            }
        }
        // Замковый камень.
        self.rect(axis - 3, h, 7, 7, 'w');
        self.rect(axis + 3, h, 1, 7, 'm');
    }

    /// Красная двустворчатая дверь под веером стёкол.
    pub fn great_door(&mut self, axis: i32, half: i32, h: i32) {
        self.portal(axis, half, h, |i, j| match (i, j) {
            (0, 0..36) => 'k',
            (_, 36..=38) => 'I',
            (_, 39..) if i % 9 == 0 => 'I',
            (_, 39..) => 'Y',
            _ if i.abs() >= half - 1 => 'B',
            (-4 | 4, 16..=20) => 'y',
            _ => match (i.abs() % 13, j) {
                (3..=10, 5..=14 | 20..=32) => 'r',
                (2, 5..=14 | 20..=32) | (3..=10, 15 | 33) => 'R',
                _ => 'Z',
            },
        });
    }

    pub fn clock(&mut self, x: i32, y: i32) {
        for j in -15i32..=15 {
            for i in -15i32..=15 {
                let color = match i * i + j * j {
                    0..=132 => 'w',
                    133..=160 => 'l',
                    161..=200 => 'K',
                    201..=236 => 'I',
                    _ => continue,
                };
                self.dot(x + i, y + j, color);
            }
        }
        for (i, j) in [(0, 10), (10, 0), (0, -10), (-10, 0)] {
            let (left, low) = (x + i - i32::from(i > 0), y + j - i32::from(j > 0));
            self.rect(left, low, 2, 2, 'd');
        }
        self.rect(x, y, 1, 9, 'k');
        for i in 0..6 {
            self.rect(x + i, y - i / 2 - 1, 1, 2, 'k');
        }
        self.rect(x - 1, y - 1, 3, 3, 'r');
    }

    /// Сквозной проём с арочным верхом.
    pub fn opening(&mut self, axis: i32, half: i32, h: i32) {
        self.portal(axis, half, h, |_, _| TRANSPARENT);
    }
}
