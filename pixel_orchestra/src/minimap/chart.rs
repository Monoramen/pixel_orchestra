//! Большая карта: что видно в окне, как её двигают и приближают, значки и подписи. Без ECS.

use bevy::math::{IVec2, Rect, UVec2, Vec2};

use super::{
    land::{Land, Scale},
    marks::{FLAG_FOOT, Marks},
};
use crate::{
    camera::{Corner, Screen, UI_SIZE},
    items::Pin,
    ui::{Canvas, font, ribbon},
    world::survey::{landmarks, streets},
};

/// Подпись стоит под постройкой: на столько точек рисунка ниже её середины.
const NAME_BELOW: f32 = 44.0;
/// Полоска с подсказкой внизу.
const HINT_HEIGHT: i32 = 11;

/// Какая часть карты видна.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Место карты в середине окна.
    middle: Vec2,
    /// Номер масштаба: ноль — карта целиком.
    step: usize,
    scales: [Scale; 3],
    /// Где на карте есть что показать.
    whole: Rect,
    /// Окно в пикселях экрана.
    window: Vec2,
}

impl View {
    /// Открывает карту целиком и как можно крупнее. Если она не помещается, в середине герой.
    pub fn new(scales: [Scale; 3], whole: Rect, window: UVec2, hero: Vec2) -> Self {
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
    pub fn fit(&mut self, scales: [Scale; 3], window: UVec2) {
        (self.scales, self.window) = (scales, window.as_vec2());
        self.keep_inside();
    }

    pub fn window(&self) -> UVec2 {
        self.window.as_uvec2()
    }

    pub fn scale(&self) -> Scale {
        self.scales[self.step]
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
        let place = self.middle + point / self.scale().zoom();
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

    /// Где место карты в окне: целые пиксели экрана от середины, ось Y вниз.
    pub fn on_screen(&self, place: Vec2) -> Vec2 {
        ((place - self.middle) * self.scale().zoom()).round()
    }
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
}

impl Scene<'_> {
    fn point(&self, place: Vec2) -> IVec2 {
        let point = self.view.on_screen(place) / self.screen.ui() as f32;
        (UI_SIZE / 2).as_ivec2() + point.floor().as_ivec2()
    }

    pub fn draw(&self, pins: impl Iterator<Item = Pin>) -> Canvas {
        let area = self.screen.area();
        let mut canvas = Canvas::new(area);
        let is_estate = matches!(self.land, Land::Estate(..));
        if is_estate {
            // Улицы под приметами: где они сойдутся, читаться должна примета.
            for (place, name) in streets() {
                if self.land.is_open(place) {
                    let at = self.point(place);
                    let left = at.x - font::width(name) / 2;
                    label(&mut canvas, IVec2::new(left, at.y), name, 's');
                }
            }
            for (place, name) in landmarks() {
                // Имя появляется, когда место нашли.
                if self.land.is_open(place) {
                    let at = self.point(place + Vec2::Y * NAME_BELOW);
                    let left = at.x - font::width(name) / 2;
                    label(&mut canvas, IVec2::new(left, at.y), name, 'w');
                }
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
            "УСАДЬБА РАМОНЬ"
        } else {
            "КАРТА"
        };
        let middle = UI_SIZE.x as i32 / 2;
        let top = self.screen.shift(Corner::TopLeft).y + 4;
        let half = font::width(title) / 2 + 14;
        ribbon(&mut canvas, IVec2::new(middle, top), half, title);
        self.draw_hint(&mut canvas);
        canvas
    }

    fn draw_hint(&self, canvas: &mut Canvas) {
        let bottom = self.screen.shift(Corner::Bottom).y + UI_SIZE.y as i32 - 4;
        let width = font::width(self.hint) + 10;
        let left = (UI_SIZE.x as i32 - width) / 2;
        for y in bottom - HINT_HEIGHT..bottom {
            for x in left..left + width {
                canvas.blend(IVec2::new(x, y), 'k', 0.72);
            }
        }
        let at = IVec2::new(left + 5, bottom - HINT_HEIGHT + 3);
        canvas.text(at, self.hint, 's');
    }
}

/// Надпись с тёмным краем: читается и на крыше, и на траве.
fn label(canvas: &mut Canvas, at: IVec2, text: &str, color: char) {
    for y in -1..=1 {
        for x in -1..=1 {
            canvas.text(at + IVec2::new(x, y), text, 'k');
        }
    }
    canvas.text(at, text, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALES: [Scale; 3] = [Scale::new(1, 1), Scale::new(0, 1), Scale::new(0, 2)];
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
        let point = Vec2::new(120.0, 80.0);
        let place = near.middle + point / near.scale().zoom();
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

    /// Карта целиком и вблизи, как в окне: `cargo test save_chart -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_chart() {
        use crate::{minimap::land::Fog, state::GameState, world::survey::Survey};
        let survey = Survey::new();
        let mut fog = Fog::default();
        let places = landmarks().map(|(place, _)| place);
        for index in 0..=60 {
            let part = index as f32 / 60.0;
            fog.look_around(places[1].lerp(places[2], part));
            fog.look_around(places[1].lerp(places[5], part));
        }
        for (place, _) in streets() {
            fog.look_around(place);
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
            let whole = Rect::new(0.0, 0.0, 1840.0, 1840.0);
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
                hint: "M - ЗАКРЫТЬ   КОЛЕСО - БЛИЖЕ И ДАЛЬШЕ",
            };
            let marks = scene.draw(std::iter::empty());
            let mut file = format!("P6 {width} {height} 255\n").into_bytes();
            for index in 0..width * height {
                let pixel = UVec2::new(index % width, index / width).as_vec2() + 0.5;
                let from = pixel - window.as_vec2() / 2.0;
                let point = (from / screen.ui() as f32).floor().as_ivec2();
                let point = point + (UI_SIZE / 2).as_ivec2() - marks.area().min;
                let start = ((point.y * marks.area().width() + point.x) * 4) as usize;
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
