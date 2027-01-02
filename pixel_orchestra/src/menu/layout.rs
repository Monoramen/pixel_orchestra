//! Где на главном экране лежат кнопки, буквы и картинка за ними. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2, UVec2, Vec2};

use crate::{
    camera::{Screen, UI_SIZE},
    ui::{contains, nearest, rect},
};

/// Место первой кнопки, размер и шаг вниз. Столбик стоит посередине окна.
const LIST: IVec2 = IVec2::new(110, 60);
const PLANK: IVec2 = IVec2::new(100, 18);
const PLANK_PITCH: i32 = 22;
/// Строка, которая меняет картинку за кнопками.
const VIEW: IRect = rect(110, 152, 100, 13);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Play,
    /// Выбор героя.
    Heroes,
    Settings,
    Exit,
    /// Другая картинка за кнопками.
    View,
}

impl Button {
    /// В браузере выходить некуда, поэтому двери там нет.
    pub const ALL: &[Self] = if cfg!(target_arch = "wasm32") {
        &[Self::Play, Self::Heroes, Self::Settings, Self::View]
    } else {
        &[
            Self::Play,
            Self::Heroes,
            Self::Settings,
            Self::Exit,
            Self::View,
        ]
    };

    /// `scene` — что сейчас за кнопками: строка внизу называет другую картинку.
    pub fn name(self, scene: Scene) -> &'static str {
        match self {
            Self::Play => "Играть",
            Self::Heroes => "Персонажи",
            Self::Settings => "Настройки",
            Self::Exit => "Выход",
            Self::View => scene.other().name(),
        }
    }

    pub fn rect(self) -> IRect {
        if self == Self::View {
            return VIEW;
        }
        let top = LIST.y + PLANK_PITCH * self as i32;
        rect(LIST.x, top, PLANK.x, PLANK.y)
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2) -> Self {
        let buttons = Self::ALL.iter().map(|button| (*button, button.rect()));
        nearest(self.rect(), direction, buttons).unwrap_or(self)
    }
}

/// Картинка за кнопками.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scene {
    /// Крыши дворца под луной.
    #[default]
    Roofs,
    /// Вечер у ворот.
    Gates,
}

impl Scene {
    pub const ALL: [Self; 2] = [Self::Roofs, Self::Gates];
    /// Размер обеих картинок.
    pub const SIZE: UVec2 = UVec2::new(640, 360);

    pub fn other(self) -> Self {
        match self {
            Self::Roofs => Self::Gates,
            Self::Gates => Self::Roofs,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Roofs => "Крыши дворца",
            Self::Gates => "Вечер у ворот",
        }
    }

    /// Где на картинке стоит герой: точка под ступнями.
    pub fn feet(self) -> IVec2 {
        match self {
            Self::Roofs => IVec2::new(548, 281),
            Self::Gates => IVec2::new(436, 240),
        }
    }
}

/// Как картинка лежит в окне: она закрывает его целиком, лишнее обрезано.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// Пикселей экрана в точке картинки.
    pub dot: u32,
    /// Точка картинки посередине окна. Герой виден и в узком окне.
    pub middle: IVec2,
}

/// Столько точек картинки вокруг ступней героя должно остаться в окне.
const AROUND_HERO: IRect = IRect {
    min: IVec2::new(-34, -56),
    max: IVec2::new(34, 14),
};

impl Cover {
    pub fn new(window: UVec2, scene: Scene) -> Self {
        let whole = window.as_vec2() / Scene::SIZE.as_vec2();
        let dot = whole.max_element().ceil().max(1.0) as u32;
        let half = window.as_vec2() / (2 * dot) as f32;
        let size = Scene::SIZE.as_vec2();
        let hero = scene.feet().as_vec2();
        let from = hero + AROUND_HERO.max.as_vec2() - half;
        let to = hero + AROUND_HERO.min.as_vec2() + half;
        // В очень узком окне герой важнее середины.
        let middle = (size / 2.0).max(from).min(to.max(from));
        let middle = middle.max(half).min(size - half);
        Self {
            dot,
            middle: middle.round().as_ivec2(),
        }
    }
}

/// Всё, на что можно нажать мышью.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Button(Button),
    /// Буква слова ОРКЕСТР: от «до» до «си».
    Letter(usize),
}

pub const LETTERS: usize = 7;
/// Слово на своей картинке и колонки его букв.
pub const WORD_SIZE: IVec2 = IVec2::new(325, 53);
pub const COLUMNS: [(i32, i32); LETTERS] = [
    (0, 50),
    (50, 93),
    (93, 146),
    (146, 188),
    (188, 233),
    (233, 283),
    (283, 325),
];
/// Середина слова в точках интерфейса.
const WORD_MIDDLE: IVec2 = IVec2::new(160, 36);

/// Слово ОРКЕСТР: точки у него крупнее или мельче точек интерфейса.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    /// Пикселей экрана в точке слова.
    dot: u32,
    /// Пикселей экрана в точке интерфейса.
    ui: u32,
}

impl Word {
    /// Слово занимает половину ширины окна и не больше седьмой части высоты.
    pub fn new(screen: &Screen) -> Self {
        let room = screen.window().as_vec2() * Vec2::new(0.52, 0.15);
        let dot = (room / WORD_SIZE.as_vec2()).min_element().floor().max(1.0);
        Self {
            dot: dot as u32,
            ui: screen.ui(),
        }
    }

    /// Точек интерфейса в точке слова.
    pub fn scale(self) -> f32 {
        self.dot as f32 / self.ui as f32
    }

    /// Углы буквы в точках интерфейса.
    pub fn letter(self, note: usize) -> [Vec2; 2] {
        let (left, right) = COLUMNS[note];
        // Середина нечётного слова — на краю точки, иначе она попала бы между пикселями.
        let corner = -(WORD_SIZE + 1) / 2;
        [
            IVec2::new(left, 0) + corner,
            IVec2::new(right, WORD_SIZE.y) + corner,
        ]
        .map(|point| WORD_MIDDLE.as_vec2() + point.as_vec2() * self.scale())
    }

    /// Верх слова в точках интерфейса.
    pub fn top(self) -> i32 {
        self.letter(0)[0].y.floor() as i32
    }
}

impl Spot {
    pub fn at(point: IVec2, word: Word) -> Option<Self> {
        let button = Button::ALL
            .iter()
            .find(|button| contains(button.rect(), point));
        if let Some(button) = button {
            return Some(Self::Button(*button));
        }
        let middle = point.as_vec2() + 0.5;
        let is_hit = |note: &usize| {
            let [from, to] = word.letter(*note);
            middle.cmpge(from).all() && middle.cmplt(to).all()
        };
        (0..LETTERS).find(is_hit).map(Self::Letter)
    }
}

/// Середина холста интерфейса.
pub fn middle() -> Vec2 {
    UI_SIZE.as_vec2() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        state::GameState,
        ui::{Print, big_width},
    };

    const WINDOWS: [UVec2; 7] = [
        UVec2::new(640, 360),
        UVec2::new(1280, 720),
        UVec2::new(1366, 768),
        UVec2::new(1920, 1080),
        UVec2::new(2560, 1440),
        UVec2::new(3440, 1440),
        UVec2::new(901, 1333),
    ];

    #[test]
    fn title_and_buttons_fit_every_window_and_do_not_overlap() {
        for window in WINDOWS {
            let screen = Screen::new(window, GameState::Menu);
            let word = Word::new(&screen);
            let [_, bottom] = word.letter(0);
            assert!(
                bottom.y <= Button::Play.rect().min.y as f32 - 1.0,
                "{window}"
            );
            // Над словом ещё строка «Пиксельный».
            assert!(
                word.top() - 15 >= screen.area().min.y,
                "{window}: {}",
                word.top()
            );
            for note in 0..LETTERS {
                let [from, to] = word.letter(note);
                let middle = ((from + to) / 2.0).as_ivec2();
                assert_eq!(Spot::at(middle, word), Some(Spot::Letter(note)));
                assert!(from.x >= screen.area().min.x as f32);
            }
        }
        for (index, button) in Button::ALL.iter().enumerate() {
            let place = button.rect();
            let screen = rect(0, 0, 320, 180);
            assert!(contains(screen, place.min) && contains(screen, place.max - 1));
            for other in &Button::ALL[index + 1..] {
                assert!(place.intersect(other.rect()).is_empty());
            }
        }
    }

    #[test]
    fn picture_covers_the_window_and_the_hero_is_seen() {
        for (window, scene) in WINDOWS.into_iter().flat_map(|w| Scene::ALL.map(|s| (w, s))) {
            let cover = Cover::new(window, scene);
            let half = window.as_vec2() / (2 * cover.dot) as f32;
            let middle = cover.middle.as_vec2();
            let (from, to) = (middle - half, middle + half);
            let size = Scene::SIZE.as_vec2();
            assert!(from.cmpge(Vec2::splat(-0.5)).all(), "{window} {scene:?}");
            assert!(to.cmple(size + 0.5).all(), "{window} {scene:?}");
            let hero = scene.feet().as_vec2();
            assert!(hero.cmpgt(from + 20.0).all() && hero.cmplt(to - 5.0).all());
        }
    }

    #[test]
    fn arrows_go_between_buttons_and_stop_at_the_edge() {
        for pair in Button::ALL.windows(2) {
            assert_eq!(pair[0].neighbor(IVec2::Y), pair[1]);
            assert_eq!(pair[1].neighbor(IVec2::NEG_Y), pair[0]);
        }
        assert_eq!(Button::View.neighbor(IVec2::Y), Button::View);
        assert_eq!(Button::Play.neighbor(IVec2::X), Button::Play);
    }

    #[test]
    fn names_fit_their_buttons() {
        for (button, scene) in Button::ALL.iter().flat_map(|b| Scene::ALL.map(|s| (*b, s))) {
            let name = button.name(scene);
            let width = match button {
                Button::View => Print::Text.width(name) + 16,
                _ => big_width(name) + 8,
            };
            assert!(width <= button.rect().width(), "{name}");
        }
    }
}
