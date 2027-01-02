//! Большая карта: что видно в окне, как её двигают и приближают, значки и подписи. Без ECS.

use bevy::math::{IRect, IVec2, Rect, UVec2, Vec2};

use super::{
    land::{Land, Scale},
    marks::{FLAG_FOOT, Marks},
    signs,
};
use crate::{
    camera::{Screen, UI_SIZE},
    items::Pin,
    ui::{Canvas, Print, Sign, contains, draw_sign, fade, font, rect, stud},
    world::survey::{landmarks, streets},
};

/// Подпись стоит под постройкой: на столько точек рисунка ниже её середины.
const NAME_BELOW: f32 = 44.0;
/// Полосы рамки над картой и под ней, в точках интерфейса.
pub const BAR: i32 = 21;

/// Кнопки на рамке карты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Close,
    Farther,
    Closer,
}

impl Tool {
    const ALL: [Self; 3] = [Self::Close, Self::Farther, Self::Closer];

    /// Место кнопки. `area` — всё, что видно в окне.
    pub fn rect(self, area: IRect) -> IRect {
        let (right, bottom) = (area.max.x - 6, area.max.y - BAR + 3);
        match self {
            Self::Close => rect(right - 15, area.min.y + 3, 15, 15),
            Self::Closer => rect(right - 15, bottom, 15, 15),
            Self::Farther => rect(right - 61, bottom, 15, 15),
        }
    }

    pub fn at(point: IVec2, area: IRect) -> Option<Self> {
        let mut tools = Self::ALL.into_iter();
        tools.find(|tool| contains(tool.rect(area), point))
    }
}

/// Какая часть карты видна.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Место карты в середине окна.
    middle: Vec2,
    /// Номер масштаба: ноль — карта целиком.
    step: usize,
    scales: [Scale; 4],
    /// Где на карте есть что показать.
    whole: Rect,
    /// Окно в пикселях экрана.
    window: Vec2,
}

impl View {
    /// Открывает карту целиком и как можно крупнее. Если она не помещается, в середине герой.
    pub fn new(scales: [Scale; 4], whole: Rect, window: UVec2, hero: Vec2) -> Self {
        let mut view = Self {
            middle: hero,
            step: 0,
            scales,
            whole,
            window: window.as_vec2(),
        };
        view.step = (0..scales.len())
            .rev()
            .find(|step| view.is_whole(*step))
            .unwrap_or(0);
        view.keep_inside();
        view
    }

    /// Размер окна сменился: масштабы могли стать другими.
    pub fn fit(&mut self, scales: [Scale; 4], window: UVec2) {
        (self.scales, self.window) = (scales, window.as_vec2());
        self.keep_inside();
    }

    pub fn window(&self) -> UVec2 {
        self.window.as_uvec2()
    }

    pub fn scale(&self) -> Scale {
        self.scales[self.step]
    }

    /// Во сколько раз карта ближе, чем самая мелкая, в процентах.
    pub fn percent(&self) -> u32 {
        (100.0 * self.scale().zoom() / self.scales[0].zoom()).round() as u32
    }

    /// Сдвиг в пикселях экрана, ось Y вниз.
    pub fn pan(&mut self, pixels: Vec2) {
        self.middle += pixels / self.scale().zoom();
        self.keep_inside();
    }

    /// Ближе или дальше на ступень. Место в `point` пикселях от середины окна остаётся на месте.
    pub fn zoom(&mut self, closer: bool, point: Vec2) {
        let step = match closer {
            true => (self.step + 1).min(self.scales.len() - 1),
            false => self.step.saturating_sub(1),
        };
        let place = self.under(point);
        self.step = step;
        self.middle = place - point / self.scale().zoom();
        self.keep_inside();
    }

    /// Ближе к герою: так приближают без мыши.
    pub fn zoom_to(&mut self, closer: bool, hero: Vec2) {
        if closer && self.is_whole(self.step) {
            self.middle = hero;
        }
        self.zoom(closer, Vec2::ZERO);
    }

    /// Помещается ли в окно вся карта.
    fn is_whole(&self, step: usize) -> bool {
        let size = self.whole.size() * self.scales[step].zoom();
        size.cmple(self.window).all()
    }

    /// Карта не уезжает из окна, а если помещается целиком, стоит посередине.
    fn keep_inside(&mut self) {
        let half = self.window / 2.0 / self.scale().zoom();
        let (low, high) = (self.whole.min + half, self.whole.max - half);
        let middle = self.whole.center();
        let along = |place: f32, low: f32, high: f32, middle: f32| match low < high {
            true => place.clamp(low, high),
            false => middle,
        };
        self.middle = Vec2::new(
            along(self.middle.x, low.x, high.x, middle.x),
            along(self.middle.y, low.y, high.y, middle.y),
        );
    }

    /// Место карты под точкой окна: она в пикселях экрана от середины, ось Y вниз.
    pub fn under(&self, point: Vec2) -> Vec2 {
        self.middle + point / self.scale().zoom()
    }

    /// Где место карты в окне: целые пиксели экрана от середины, ось Y вниз.
    pub fn on_screen(&self, place: Vec2) -> Vec2 {
        ((place - self.middle) * self.scale().zoom()).round()
    }
}

/// Сама карта: окно без рамки.
fn frame_inside(area: IRect) -> IRect {
    let (low, high) = (area.min, area.max);
    IRect::new(low.x + 3, low.y + BAR, high.x - 3, high.y - BAR)
}

/// Всё, что лежит поверх земли.
pub struct Scene<'a> {
    pub view: &'a View,
    pub screen: &'a Screen,
    pub land: Land<'a>,
    pub hero: Vec2,
    /// Куда герой смотрит на карте, ось Y вверх.
    pub facing: Vec2,
    pub start: Vec2,
    pub guide: Option<Vec2>,
    pub hint: &'a str,
    /// Кнопка под курсором.
    pub hover: Option<Tool>,
    /// Углы дома под курсором, на карте.
    pub house: Option<[Vec2; 4]>,
}

impl Scene<'_> {
    fn point(&self, place: Vec2) -> IVec2 {
        let point = self.view.on_screen(place) / self.screen.ui() as f32;
        (UI_SIZE / 2).as_ivec2() + point.floor().as_ivec2()
    }

    /// Приметы, которые герой уже нашёл: середина верха надписи и имя.
    fn names(&self) -> impl Iterator<Item = (IVec2, &'static str)> {
        let found = landmarks().into_iter();
        found
            .filter(|(place, _)| self.land.is_open(*place))
            .map(|(place, name)| (self.point(place + Vec2::Y * NAME_BELOW), name))
    }

    /// Таблички улиц: они видны сразу, туман их не прячет.
    fn signs(&self) -> Vec<signs::Sign> {
        let middle = UI_SIZE.as_vec2() / 2.0;
        let ui = self.screen.ui() as f32;
        let streets: Vec<_> = streets()
            .map(|(name, line)| signs::Street {
                name,
                line: line
                    .into_iter()
                    .map(|place| middle + self.view.on_screen(place) / ui)
                    .collect(),
            })
            .collect();
        let mut taken: Vec<_> = self
            .names()
            .map(|(at, name)| {
                let width = font::width(name);
                rect(at.x - width / 2, at.y, width, font::HEIGHT).inflate(1)
            })
            .collect();
        taken.push(IRect::from_center_half_size(
            self.point(self.hero),
            IVec2::splat(5),
        ));
        signs::place(&streets, frame_inside(self.screen.area()), &taken)
    }

    /// Обводит дом, к которому перенесёт нажатие.
    fn draw_house(&self, canvas: &mut Canvas, corners: [Vec2; 4]) {
        let middle = UI_SIZE.as_vec2() / 2.0;
        let ui = self.screen.ui() as f32;
        let corners = corners.map(|corner| middle + self.view.on_screen(corner) / ui);
        let hair = canvas.hair_width();
        for (width, symbol) in [(hair + 1.6, 'k'), (hair * 2.0, 'λ')] {
            for (index, from) in corners.into_iter().enumerate() {
                canvas.stroke(from, corners[(index + 1) % 4], width, symbol);
            }
        }
    }

    pub fn draw(&self, pins: impl Iterator<Item = Pin>) -> Canvas {
        let area = self.screen.area();
        let mut canvas = Canvas::dense(area, self.screen.density());
        let is_estate = matches!(self.land, Land::Estate(..));
        if let Some(corners) = self.house {
            self.draw_house(&mut canvas, corners);
        }
        if is_estate {
            signs::draw(&mut canvas, &self.signs());
            for (at, name) in self.names() {
                canvas.text_outlined(at.x, at.y, name, 'w');
            }
        }
        let mut marks = Marks {
            canvas: &mut canvas,
            is_seen: |_| true,
        };
        let pins = pins.map(|pin| (self.land.place_of_tile(pin.tile), pin));
        let (awake, asleep): (Vec<_>, Vec<_>) = pins
            .filter(|(place, _)| self.land.is_open(*place))
            .partition(|(_, pin)| pin.is_awake);
        for (place, pin) in asleep.into_iter().chain(awake) {
            marks.source(self.point(place), pin);
        }
        marks.flag(self.point(self.start) + FLAG_FOOT);
        if let Some(place) = self.guide {
            marks.star(self.point(place));
        }
        marks.arrow(self.point(self.hero), self.facing);

        let title = if is_estate {
            "Усадьба Рамонь"
        } else {
            "Карта"
        };
        self.draw_frame(&mut canvas, title);
        canvas
    }

    /// Рамка во всё окно: сверху имя места и крестик, снизу подсказка и масштаб.
    fn draw_frame(&self, canvas: &mut Canvas, title: &str) {
        let area = canvas.area();
        let (low, size) = (area.min, area.size());
        let bottom = area.max.y - BAR;
        for top in [low.y, bottom] {
            fade(canvas, rect(low.x, top, size.x, BAR), 'β', 'π');
        }
        let inside = frame_inside(area);
        for x in [low.x, area.max.x - 3] {
            canvas.fill(rect(x, low.y, 3, size.y), 'π');
        }
        canvas.frame(area, 'k');
        canvas.frame(area.inflate(-1), 'θ');
        canvas.frame(inside.inflate(1), 'θ');
        canvas.frame(inside, 'k');

        let at = IVec2::new(low.x + 9, low.y + 5);
        Print::Title.write_shaded(canvas, at, title, 'λ');
        for (tool, sign) in [
            (Tool::Close, Sign::Cross),
            (Tool::Farther, Sign::Minus),
            (Tool::Closer, Sign::Plus),
        ] {
            stud(
                canvas,
                tool.rect(area),
                sign,
                self.hover == Some(tool),
                false,
            );
        }
        let middle = bottom + BAR / 2;
        let [farther, closer] = [Tool::Farther, Tool::Closer].map(|tool| tool.rect(area));
        let percent = format!("{}%", self.view.percent());
        let between = (farther.max.x + closer.min.x) / 2;
        canvas.text_centered(between, middle - 2, &percent, '▇');

        draw_sign(canvas, IVec2::new(low.x + 13, middle), Sign::Here, 'λ');
        let at = IVec2::new(low.x + 20, middle - 3);
        Print::Text.write_shaded(canvas, at, "Вы здесь", '▇');
        // Подсказка стоит между ними.
        let left = at.x + Print::Text.width("Вы здесь");
        let center = (left + farther.min.x) / 2;
        canvas.text_centered(center, middle - 2, self.hint, 'Ψ');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALES: [Scale; 4] = [
        Scale::new(1, 1),
        Scale::new(0, 1),
        Scale::new(0, 2),
        Scale::new(0, 4),
    ];
    const WHOLE: Rect = Rect {
        min: Vec2::ZERO,
        max: Vec2::splat(1840.0),
    };

    fn view() -> View {
        let hero = Vec2::new(300.0, 1200.0);
        View::new(SCALES, WHOLE, UVec2::new(1920, 1080), hero)
    }

    #[test]
    fn map_opens_whole_and_does_not_leave_the_window() {
        let mut view = view();
        // Карта помещается целиком: двигать нечего.
        assert_eq!(view.on_screen(WHOLE.center()), Vec2::ZERO);
        view.pan(Vec2::new(500.0, -300.0));
        assert_eq!(view.on_screen(WHOLE.center()), Vec2::ZERO);

        view.zoom(true, Vec2::ZERO);
        view.zoom(true, Vec2::ZERO);
        view.pan(Vec2::splat(-90000.0));
        assert_eq!(view.on_screen(Vec2::ZERO), Vec2::new(-960.0, -540.0));
        view.pan(Vec2::splat(90000.0));
        assert_eq!(view.on_screen(WHOLE.max), Vec2::new(960.0, 540.0));
    }

    #[test]
    fn tools_lie_on_the_frame_and_the_hint_fits_between() {
        let area = rect(0, 0, 320, 180);
        for tool in Tool::ALL {
            let place = tool.rect(area);
            assert_eq!(Tool::at(place.center(), area), Some(tool));
            assert!(place.max.y <= BAR || place.min.y >= area.max.y - BAR);
        }
        let left = 20 + Print::Text.width("Вы здесь");
        let room = Tool::Farther.rect(area).min.x - left - 8;
        let hint = super::super::screen::hint("M");
        assert!(
            font::width(&hint) <= room,
            "{} > {room}",
            font::width(&hint)
        );
    }

    #[test]
    fn small_map_opens_as_close_as_it_fits() {
        let step = |side: f32| {
            let whole = Rect::from_corners(Vec2::ZERO, Vec2::splat(side));
            View::new(SCALES, whole, UVec2::new(1920, 1080), Vec2::ZERO).step
        };
        assert_eq!([step(500.0), step(1000.0), step(5000.0)], [2, 1, 0]);
    }

    #[test]
    fn wheel_keeps_the_place_under_the_cursor_and_keys_go_to_the_hero() {
        let mut near = view();
        near.zoom(true, Vec2::ZERO);
        near.zoom(true, Vec2::ZERO);
        let point = Vec2::new(120.0, 80.0);
        let place = near.middle + point / near.scale().zoom();
        assert_eq!(near.under(point), place);
        near.zoom(true, point);
        assert_eq!(near.on_screen(place), point);
        // Дальше последней ступени масштаба нет.
        let last = near;
        near.zoom(true, point);
        assert_eq!(near, last);

        let mut near = view();
        let hero = Vec2::new(920.0, 1200.0);
        near.zoom_to(true, hero);
        near.zoom_to(true, hero);
        assert_eq!(near.on_screen(hero), Vec2::ZERO);
        near.zoom_to(false, hero);
        near.zoom_to(false, hero);
        assert_eq!(near.scale(), SCALES[0]);
    }

    #[test]
    fn every_street_has_a_sign_before_the_hero_walks_there() {
        use crate::{minimap::land::Fog, state::GameState, world::survey::SIZE};
        let fog = Fog::default();
        let land = Land::Estate(None, &fog);
        for window in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)].map(UVec2::from) {
            let screen = Screen::new(window, GameState::Map);
            let whole = Rect::from_corners(Vec2::ZERO, SIZE.as_vec2());
            let hero = landmarks()[1].0;
            let bars = UVec2::new(0, 2 * BAR as u32 * screen.ui());
            let view = View::new(land.scales(window - bars), whole, window - bars, hero);
            let scene = Scene {
                view: &view,
                screen: &screen,
                land,
                hero,
                facing: Vec2::ONE,
                start: hero,
                guide: None,
                hint: "",
                hover: None,
                house: None,
            };
            let signs = scene.signs();
            assert_eq!(signs.len(), streets().count(), "{window}");
            let inside = frame_inside(screen.area());
            for (index, sign) in signs.iter().enumerate() {
                assert_eq!(sign.plate.intersect(inside), sign.plate, "{}", sign.name);
                for other in &signs[index + 1..] {
                    let both = sign.plate.intersect(other.plate);
                    assert!(both.is_empty(), "{} и {}", sign.name, other.name);
                }
            }
        }
    }

    /// Карта целиком и вблизи, как в окне: `cargo test save_chart -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_chart() {
        use crate::{
            minimap::land::Fog,
            state::GameState,
            world::{House, survey::Survey},
        };
        let survey = Survey::new();
        let mut fog = Fog::default();
        let places = landmarks().map(|(place, _)| place);
        for index in 0..=60 {
            let part = index as f32 / 60.0;
            fog.look_around(places[1].lerp(places[2], part));
            fog.look_around(places[1].lerp(places[5], part));
        }
        let land = Land::Estate(Some(&survey), &fog);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/map");
        std::fs::create_dir_all(&folder).unwrap();
        let hero = places[1] + Vec2::new(0.0, 30.0);
        for (width, height, steps) in [
            (1920, 1080, 0),
            (1920, 1080, 1),
            (1920, 1080, 2),
            (1280, 720, 0),
        ] {
            let window = UVec2::new(width, height);
            let whole = Rect::from_corners(Vec2::ZERO, crate::world::survey::SIZE.as_vec2());
            let mut view = View::new(land.scales(window), whole, window, hero);
            for _ in 0..steps {
                view.zoom_to(true, hero);
            }
            let screen = Screen::new(window, GameState::Map);
            let scene = Scene {
                view: &view,
                screen: &screen,
                land,
                hero,
                facing: Vec2::ONE,
                start: places[1],
                guide: None,
                hint: &super::super::screen::hint("M"),
                hover: None,
                house: House::near(places[6], 400.0).map(House::corners),
            };
            let marks = scene.draw(std::iter::empty());
            let mut file = format!("P6 {width} {height} 255\n").into_bytes();
            for index in 0..width * height {
                let pixel = UVec2::new(index % width, index / width).as_vec2() + 0.5;
                let from = pixel - window.as_vec2() / 2.0;
                let unit = marks.unit();
                let point = (from * unit as f32 / screen.ui() as f32).floor().as_ivec2();
                let point = point + ((UI_SIZE / 2).as_ivec2() - marks.area().min) * unit;
                let start = ((point.y * marks.area().width() * unit + point.x) * 4) as usize;
                let mark = &marks.rgba[start..start + 4];
                let place = view.middle + from / view.scale().zoom();
                let night = [42.0, 32.0, 56.0];
                let color = land.color(view.scale().level, view.scale().dot(place));
                let color = color.map_or(night, |color| {
                    let dusk = if fog.is_open(place) { 0.0 } else { 0.62 };
                    std::array::from_fn(|i| f32::from(color[i]) * (1.0 - dusk) + night[i] * dusk)
                });
                let over = f32::from(mark[3]) / 255.0;
                file.extend(
                    (0..3).map(|i| (color[i] * (1.0 - over) + f32::from(mark[i]) * over) as u8),
                );
            }
            std::fs::write(folder.join(format!("map-{height}-{steps}.ppm")), file).unwrap();
        }
    }
}
