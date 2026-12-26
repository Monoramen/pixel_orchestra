//! Плоские рисунки стен: их накладывают на грани объёмных зданий.
//! Высота отсчитывается от цоколя вверх, рост героя — 32 точки.
use crate::art::palette::TRANSPARENT;

pub(super) struct Facade {
    width: i32,
    dots: Vec<char>,
}

/// Кирпичная кладка: кирпич 7×3 и шов в одну точку. Тона близкие, иначе стена рябит.
pub(super) fn brick(x: i32, y: i32) -> char {
    let row = y.div_euclid(4);
    let along = x + row.rem_euclid(2) * 4;
    if y.rem_euclid(4) == 0 || along.rem_euclid(8) == 0 {
        return 'Б';
    }
    let brick = along.div_euclid(8);
    match (brick * 17 + row * 13 + brick * row).rem_euclid(23) {
        0..=2 => 'Г',
        3..=8 => 'Ж',
        _ => 'Д',
    }
}

impl Facade {
    pub fn new(width: i32, height: i32) -> Self {
        let mut facade = Self {
            width,
            dots: (0..width * height)
                .map(|place| brick(place % width, place / width))
                .collect(),
        };
        facade.plinth(9);
        // Освещённое ребро угла.
        for y in 10..height {
            facade.dot(width - 1, y, 'Г');
        }
        facade
    }

    /// Каменный цоколь рядами вразбежку.
    pub fn plinth(&mut self, h: i32) {
        self.rect(0, 0, self.width, h, '(');
        for y in (0..h - 2).step_by(7) {
            self.rect(0, y, self.width, 1, ')');
            for x in ((y / 7 % 2) * 9..self.width).step_by(18) {
                self.rect(x, y, 1, 7.min(h - y), ')');
            }
        }
        self.rect(0, h - 2, self.width, 2, 'ё');
        self.rect(0, h, self.width, 1, 'И');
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
        self.rect(0, y - 1, self.width, 1, 'И');
        self.rect(0, y, self.width, 2, 'Ы');
        self.rect(0, y + 2, self.width, 1, 'ё');
    }

    /// Белый пояс с зубчиками под самым карнизом. `y` — низ зубчиков.
    pub fn dentils(&mut self, y: i32) {
        self.rect(0, y + 5, self.width, 4, 'Ы');
        for x in (1..self.width).step_by(6) {
            self.rect(x, y, 4, 5, 'Ы');
            self.rect(x, y - 1, 4, 1, 'И');
            self.rect(x + 4, y, 2, 5, 'И');
        }
    }

    /// Стекло с бликом наискосок и переплётом цвета `bar`.
    fn pane(&mut self, x: i32, y: i32, w: i32, h: i32, bar: char) {
        for j in 0..h {
            for i in 0..w {
                let color = match (i + h - j).rem_euclid(22) {
                    _ if j >= h - 2 => 'z',
                    6..=9 => 'U',
                    _ => 'J',
                };
                self.dot(x + i, y + j, color);
            }
        }
        if w > 5 {
            self.rect(x + w / 2, y, 1, h, bar);
        }
        for j in (9..h - 3).step_by(10) {
            self.rect(x, y + j, w, 1, bar);
        }
    }

    /// Окно с белым наличником, подоконником и переплётом цвета `bar`. `y`, `w` и `h` вместе с наличником.
    pub fn window(&mut self, center: i32, y: i32, w: i32, h: i32, bar: char) {
        let x = center - w / 2;
        self.rect(x, y, w, h, 'Ы');
        self.rect(x, y, 1, h, 'ё');
        self.rect(x + w, y, 1, h, 'И');
        self.pane(x + 2, y + 2, w - 4, h - 4, bar);
        self.rect(x - 2, y - 1, w + 4, 2, 'ё');
        self.rect(x - 1, y - 2, w + 3, 1, 'И');
        self.rect(x, y + h - 2, w, 2, 'ё');
    }

    /// Белая бровка над окном: полка и два опущенных конца. `y` — её верх.
    pub fn hood(&mut self, center: i32, y: i32, w: i32) {
        let x = center - w / 2;
        self.rect(x, y - 4, w, 1, 'И');
        self.rect(x, y - 3, w, 3, 'Ы');
        self.rect(x, y - 1, w, 1, 'ё');
        for i in [x, x + w - 3] {
            self.rect(i, y - 10, 3, 9, 'Ы');
            self.rect(i, y - 11, 3, 1, 'И');
        }
    }

    /// Высокое окно под бровкой.
    pub fn hooded(&mut self, center: i32, y: i32, w: i32, h: i32) {
        self.window(center, y, w, h, '@');
        self.hood(center, y + h + 5, w + 10);
    }

    /// Окно в деревянной раме без наличника, с железным отливом.
    pub fn sash(&mut self, center: i32, y: i32, w: i32, h: i32) {
        let x = center - w / 2;
        self.rect(x, y, w, h, 'b');
        self.rect(x, y, 1, h, 'B');
        self.pane(x + 2, y + 2, w - 4, h - 4, 'b');
        self.rect(x - 1, y - 2, w + 2, 2, '^');
        self.rect(x - 1, y - 3, w + 2, 1, '!');
    }

    /// Закрашивает проём с полукруглым верхом.
    fn round_top(&mut self, center: i32, y: i32, w: i32, h: i32, color: impl Fn(i32, i32) -> char) {
        let half = w / 2;
        for j in 0..h {
            let up = (j - (h - half - 1)).max(0);
            for i in -half..=half {
                if i * i + up * up <= half * half + half {
                    self.dot(center + i, y + j, color(i, j));
                }
            }
        }
    }

    /// Окно с полукруглым верхом. `frame` — наличник, а `bar` — переплёт. Ширина нечётная.
    pub fn arched(&mut self, center: i32, y: i32, w: i32, h: i32, frame: char, bar: char) {
        self.round_top(center, y - 2, w + 4, h + 4, |i, _| {
            if i > w / 2 { 'Ь' } else { frame }
        });
        self.round_top(center, y, w, h, |i, j| match (i + h - j).rem_euclid(22) {
            _ if i == 0 || j % 10 == 9 => bar,
            6..=9 => 'U',
            _ => 'J',
        });
        self.rect(center - w / 2 - 3, y - 3, w + 6, 2, 'ё');
        self.rect(center - w / 2 - 2, y - 4, w + 5, 1, 'И');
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

    /// Белый наличник с острым щипцом и плечами, внутри него стрельчатый проём.
    fn gabled_frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let half = w / 2 + 3;
        for i in -half - 2..=half + 2 {
            let shoulder = h - w * 7 / 8 + 1;
            let peak = h + 6 - i.abs();
            if i.abs() <= half {
                let side = if i > w / 2 { 'Ь' } else { 'Ы' };
                self.rect(x + i, y, 1, peak, side);
            }
            // Скаты щипца толще стоек и нависают над ними.
            let from = (peak - 4).max(shoulder - 2);
            let thick = (peak - from).max(3);
            self.rect(x + i, y + from - 1, 1, 1, 'И');
            self.rect(x + i, y + from, 1, thick, 'Ы');
            self.rect(x + i, y + from + thick - 1, 1, 1, 'ё');
        }
    }

    /// Стрельчатое окно под щипцом. Ширина нечётная.
    pub fn lancet(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.gabled_frame(x, y, w, h);
        self.arch(x, y, w, h, |i, j| match (i, (i + h - j).rem_euclid(22)) {
            (0, _) => '@',
            _ if j % 9 == 8 => '@',
            (_, 6..=9) => 'U',
            _ => 'J',
        });
        self.rect(x - w / 2 - 4, y - 2, w + 8, 3, 'ё');
        self.rect(x - w / 2 - 3, y - 3, w + 7, 1, 'И');
    }

    /// Узкая бойница.
    pub fn slit(&mut self, x: i32, y: i32, h: i32) {
        self.rect(x - 3, y - 1, 7, h + 3, 'Ы');
        self.rect(x - 3, y + h + 1, 7, 1, 'ё');
        self.rect(x - 1, y, 3, h, 'J');
        self.rect(x - 1, y + h - 2, 3, 2, 'z');
    }

    /// Подвальное окошко в цоколе.
    pub fn cellar(&mut self, x: i32) {
        self.rect(x - 6, 5, 12, 9, 'Ъ');
        self.rect(x - 5, 6, 10, 7, 'J');
        self.rect(x - 5, 11, 10, 2, 'z');
        self.rect(x, 6, 1, 7, '@');
    }

    /// Дощатая дверь со стрельчатым верхом, выше героя.
    pub fn door(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.gabled_frame(x, y, w, h);
        self.arch(x, y, w, h, |i, j| match i {
            0 => 'B',
            _ if i % 4 == 0 => 'B',
            _ if j == 8 || j == 26 => 'K',
            _ if i % 4 == -3 || i % 4 == 1 => 't',
            _ => 'b',
        });
        self.rect(x + 2, y + 16, 2, 3, 'y');
    }

    /// Филёнчатая дверь под белой перемычкой: внизу доски, выше стекло. Широкая — из двух створок.
    pub fn panel_door(&mut self, center: i32, y: i32, w: i32, h: i32) {
        const PANEL: i32 = 18;
        let x = center - w / 2;
        self.rect(x - 2, y, w + 4, h + 4, 'Ы');
        self.rect(x + w + 1, y, 1, h, 'Ь');
        self.rect(x - 3, y + h + 1, w + 6, 4, 'ё');
        self.rect(x - 3, y + h, w + 6, 1, 'И');
        self.rect(x, y, w, h, 'B');
        let leaves = if w > 20 { 2 } else { 1 };
        let leaf = (w - 1) / leaves;
        for index in 0..leaves {
            let x = x + 1 + index * leaf;
            let w = leaf - 1;
            self.rect(x, y, w, h - 1, 'b');
            self.rect(x + 2, y + 3, w - 4, PANEL - 6, 't');
            self.rect(x + 3, y + 3, w - 5, PANEL - 7, 'b');
            self.pane(x + 2, y + PANEL, w - 4, h - PANEL - 3, 'b');
        }
        // Ручка у стыка створок или у правого края.
        let knob = if leaves == 2 { center + 2 } else { x + w - 3 };
        self.rect(knob, y + PANEL - 2, 1, 3, 'y');
    }

    /// Дощатые ворота в две створки на железных петлях, над ними пологая белая перемычка.
    pub fn gates(&mut self, center: i32, y: i32, w: i32, h: i32) {
        let half = w / 2;
        // Перемычка чуть выгнута вверх.
        let top = |i: i32| h - 4 * i * i / (half * half).max(1);
        for i in -half - 4..=half + 4 {
            let side = if i > half { 'Ь' } else { 'Ы' };
            let up = top(i.clamp(-half, half));
            self.rect(center + i, y, 1, up, side);
            self.rect(center + i, y + up - 1, 1, 1, 'И');
            self.rect(center + i, y + up, 1, 6, 'Ы');
            self.rect(center + i, y + up + 5, 1, 1, 'ё');
        }
        for i in -half..=half {
            for j in 0..top(i) - 1 {
                let from_hinge = half - i.abs();
                let is_hinge = (3..5).contains(&(j % (h * 3 / 5))) || j == h * 3 / 5 + 5;
                let color = match i.abs() % 5 {
                    _ if i == 0 || from_hinge == 0 => 'B',
                    _ if is_hinge && j > 2 && from_hinge < half * 3 / 5 => 'K',
                    4 => 'B',
                    1 => 't',
                    _ => 'b',
                };
                self.dot(center + i, y + j, color);
            }
        }
    }

    /// Белые камни вперевязку по краям стены, от цоколя доверху.
    pub fn quoins(&mut self, is_west: bool, is_east: bool) {
        const STONE: i32 = 7;
        let height = self.dots.len() as i32 / self.width;
        for (index, y) in (13..height).step_by(STONE as usize).enumerate() {
            let w = if index % 2 == 0 { 9 } else { 6 };
            let edges = [(is_west, 0), (is_east, self.width - w)];
            for (_, x) in edges.into_iter().filter(|(is_here, _)| *is_here) {
                self.rect(x, y, w, STONE - 1, 'Ы');
                self.rect(x, y + STONE - 2, w, 1, 'ё');
                self.rect(x, y + STONE - 1, w, 1, 'Ь');
            }
        }
    }

    /// Высота пологой арки шириной `half * 2` на расстоянии `i` от оси, с остриём посередине.
    pub fn vault(i: i32, half: i32, h: i32) -> i32 {
        let part = i as f32 / (half + 1) as f32;
        let round = (1.0 - part * part).max(0.0).sqrt();
        let point = (4 - i.abs() / 2).max(0);
        h - 22 + (round * 18.0) as i32 + point
    }

    /// Белая кайма арки. Внутри `color`, а при `TRANSPARENT` — проём.
    pub fn portal(&mut self, axis: i32, half: i32, h: i32, color: impl Fn(i32, i32) -> char) {
        for i in -half - 5..=half + 5 {
            let top = Self::vault(i, half + 5, h + 5);
            self.rect(axis + i, 0, 1, top, 'Ы');
            self.rect(axis + i, top - 1, 1, 1, 'ё');
            self.rect(axis + i, top, 1, 1, 'И');
        }
        self.rect(axis + half + 4, 0, 2, h - 20, 'Ь');
        for i in -half..=half {
            for j in 0..Self::vault(i, half, h) {
                self.dot(axis + i, j, color(i, j));
            }
        }
        // Полочки, на которые опирается арка.
        for side in [axis - half - 8, axis + half] {
            self.rect(side, h - 26, 9, 5, 'Ы');
            self.rect(side, h - 22, 9, 1, 'ё');
            self.rect(side, h - 27, 9, 1, 'И');
        }
    }

    /// Парадный вход: синие створки, стеклянные боковины и веер стёкол в деревянной раме.
    pub fn great_door(&mut self, axis: i32, half: i32, h: i32) {
        const LEAF: i32 = 44;
        self.portal(axis, half, h, |i, j| {
            let away = i.abs();
            match j {
                _ if away >= half - 1 => 'B',
                LEAF..=48 => ['B', 'b', 'b', 't', 'B'][(j - LEAF) as usize],
                49.. if matches!(away, 11 | 12) => 'b',
                49.. if away % 6 == 0 || j % 7 == 0 => 'B',
                49.. => 'U',
                _ if away == 0 => 'z',
                _ if matches!(away, 14..=16) => 'b',
                3..=15 if away > 16 => 'b',
                _ if away > 16 => match (away, j % 10) {
                    (22, _) | (_, 0) => 'b',
                    _ => 'J',
                },
                18..=23 if away == 2 => 'y',
                4..=15 if (4..=11).contains(&away) => '<',
                19..=39 if (4..=11).contains(&away) && away != 7 && j != 29 => 'J',
                _ => '@',
            }
        });
        self.rect(axis - 2, h + 1, 5, 8, 'ё');
        self.rect(axis + 2, h + 1, 1, 8, 'Ь');
    }

    /// Часы радиусом `r` в белом ободе.
    pub fn clock(&mut self, x: i32, y: i32, r: i32) {
        for j in -r..=r {
            for i in -r..=r {
                let far = i * i + j * j;
                let color = match far {
                    _ if far <= (r - 3).pow(2) => 'ё',
                    _ if far <= (r - 2).pow(2) => 'Ъ',
                    _ if far <= r * r + r / 2 => 'Ы',
                    _ => continue,
                };
                self.dot(x + i, y + j, color);
            }
        }
        for (i, j) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
            let far = r - 5;
            self.rect(x + i * far, y + j * far, 1, 1, '<');
        }
        // Без десяти два.
        for i in 0..r - 5 {
            self.dot(x + i, y + i / 2, '<');
        }
        for i in 0..r - 6 {
            self.dot(x - i, y + i, '<');
        }
    }

    /// Рисунок, сквозь который видно: ниже свода ничего нет.
    pub fn opening(&mut self, axis: i32, half: i32, h: i32) {
        self.portal(axis, half, h, |_, _| TRANSPARENT);
    }
}
