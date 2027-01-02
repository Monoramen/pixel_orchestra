//! Где на холсте 320×180 лежат клетки и кнопки. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use super::transport::{LOOP_STEPS, STEPS_PER_BEAT};
use crate::{
    phrases::{PHRASES_PER_TRACK, RUNGS},
    song::TRACKS,
    ui::{CARD_SIZE, contains, nearest, rect},
};

pub const PANEL: IRect = rect(2, 2, 288, 176);
pub const CELL_SIZE: IVec2 = IVec2::new(13, 16);
const CELL_PITCH: IVec2 = IVec2::new(14, 17);
/// Дополнительный промежуток между долями.
const BEAT_GAP: i32 = 2;
/// Высота клетки и шаг строк, когда видны восемь высот.
const NOTE_HEIGHT: i32 = 12;
const NOTE_PITCH: i32 = 13;
const LABELS_X: i32 = 9;
const GRID_X: i32 = 52;
const GRID_Y: i32 = 28;
const BUTTONS_Y: i32 = 7;
const BUTTON_HEIGHT: i32 = 12;
const POCKET_Y: i32 = 142;
/// Инструмент, чьи карточки видны в кармане.
pub const POCKET_SOURCE: IRect = rect(20, POCKET_Y, 18, 22);
/// Темп между «медленнее» и «быстрее».
pub const TEMPO: IRect = rect(40, BUTTONS_Y, 36, BUTTON_HEIGHT);
/// Название открытой дорожки, пока видны восемь высот.
pub const TITLE: IVec2 = IVec2::new(LABELS_X + 1, 21);
/// Строка подсказки.
pub const HELP: IVec2 = IVec2::new(LABELS_X, 168);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    PlayStop,
    Slower,
    Faster,
    /// От восьми высот обратно к шести дорожкам.
    Done,
    /// Открыть звук выбранной дорожки в приборе.
    Edit,
    /// Отменить, а пока спрашиваем об очистке — «да».
    UndoOrYes,
    /// Очистить, а пока спрашиваем об очистке — «нет». Поэтому двойное
    /// нажатие по метле ничего не сотрёт.
    ClearOrNo,
    /// Обратно в мир.
    Close,
}

impl Button {
    const ALL: [Self; 8] = [
        Self::PlayStop,
        Self::Slower,
        Self::Faster,
        Self::Done,
        Self::Edit,
        Self::UndoOrYes,
        Self::ClearOrNo,
        Self::Close,
    ];

    pub fn all(view: View) -> impl Iterator<Item = Self> {
        let shown = move |button: &Self| view == View::Notes || *button != Self::Done;
        Self::ALL.into_iter().filter(shown)
    }
}

/// Что показывает сетка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// Шесть дорожек.
    #[default]
    Tracks,
    /// Восемь высот одной дорожки.
    Notes,
}

/// Всё, на что можно нажать.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Button(Button),
    /// Название дорожки: послушать звук.
    Track(usize),
    /// Включить или выключить на дорожке партию усадьбы.
    Estate(usize),
    Cell {
        track: usize,
        step: usize,
    },
    /// Имя ноты: послушать её. Высоты считаются снизу вверх.
    Rung(usize),
    Note {
        rung: usize,
        step: usize,
    },
    /// Инструмент в кармане: поставить его на дорожку или сменить.
    Instrument,
    /// Место карточки в кармане.
    Card(usize),
    /// Стрелка кармана: следующий источник или прошлый.
    Page {
        forward: bool,
    },
}

/// Кнопка в углу экрана, которая открывает и закрывает сетку.
pub const TOGGLE: IRect = rect(292, 4, 24, 24);

impl Target {
    pub fn all(view: View) -> impl Iterator<Item = Self> {
        let (tracks, rungs) = match view {
            View::Tracks => (TRACKS, 0),
            View::Notes => (0, RUNGS.len()),
        };
        let cells = (0..tracks)
            .flat_map(|track| (0..LOOP_STEPS).map(move |step| Self::Cell { track, step }));
        let notes =
            (0..rungs).flat_map(|rung| (0..LOOP_STEPS).map(move |step| Self::Note { rung, step }));
        Button::all(view)
            .map(Self::Button)
            .chain((0..tracks).map(Self::Track))
            .chain((0..tracks).map(Self::Estate))
            .chain(cells)
            .chain((0..rungs).map(Self::Rung))
            .chain(notes)
            .chain([Self::Instrument])
            .chain((0..PHRASES_PER_TRACK).map(Self::Card))
            .chain([false, true].map(|forward| Self::Page { forward }))
    }

    pub fn rect(self) -> IRect {
        match self {
            Self::Button(button) => {
                let (x, width) = match button {
                    Button::PlayStop => (10, 16),
                    Button::Slower => (28, 12),
                    Button::Faster => (76, 12),
                    Button::Done => (91, 58),
                    Button::Edit => (152, 38),
                    Button::UndoOrYes => (192, 36),
                    Button::ClearOrNo => (230, 38),
                    Button::Close => (270, 12),
                };
                rect(x, BUTTONS_Y, width, BUTTON_HEIGHT)
            }
            Self::Track(track) => rect(LABELS_X, row_y(track), 29, CELL_SIZE.y),
            Self::Estate(track) => rect(LABELS_X + 29, row_y(track), 13, CELL_SIZE.y),
            Self::Cell { track, step } => {
                rect(step_x(step), row_y(track), CELL_SIZE.x, CELL_SIZE.y)
            }
            Self::Rung(rung) => rect(LABELS_X, rung_y(rung), 40, NOTE_HEIGHT),
            Self::Note { rung, step } => rect(step_x(step), rung_y(rung), CELL_SIZE.x, NOTE_HEIGHT),
            Self::Instrument => POCKET_SOURCE,
            Self::Card(index) => {
                let x = 48 + index as i32 * (CARD_SIZE.x + 2);
                rect(x, POCKET_Y, CARD_SIZE.x, CARD_SIZE.y)
            }
            Self::Page { forward } => {
                let x = if forward { 270 } else { 39 };
                rect(x, POCKET_Y, 8, CARD_SIZE.y)
            }
        }
    }

    pub fn at(point: IVec2, view: View) -> Option<Self> {
        Self::all(view).find(|target| contains(target.rect(), point))
    }

    /// Ближайший сосед для стрелок и геймпада. `direction` — вправо и вниз со знаком плюс.
    pub fn neighbor(self, direction: IVec2, view: View) -> Self {
        let targets = Self::all(view).map(|target| (target, target.rect()));
        nearest(self.rect(), direction, targets).unwrap_or(self)
    }
}

fn row_y(track: usize) -> i32 {
    GRID_Y + track as i32 * CELL_PITCH.y
}

fn rung_y(rung: usize) -> i32 {
    GRID_Y + (RUNGS.len() - 1 - rung) as i32 * NOTE_PITCH
}

/// Шаг, над которым точка: за краями сетки — крайний, в промежутке — тот, что левее.
pub fn step_at(x: i32) -> usize {
    (0..LOOP_STEPS)
        .rev()
        .find(|step| step_x(*step) <= x)
        .unwrap_or(0)
}

fn step_x(step: usize) -> i32 {
    GRID_X + step as i32 * CELL_PITCH.x + (step / STEPS_PER_BEAT) as i32 * BEAT_GAP
}

/// Номер шага над его колонкой.
pub fn number(step: usize) -> IRect {
    rect(step_x(step), 20, CELL_SIZE.x, 7)
}

/// Клетка голосов усадьбы, которых в песне нет: узкая строка под дорожками.
pub fn estate_cell(step: usize) -> IRect {
    rect(step_x(step), row_y(TRACKS), CELL_SIZE.x, 9)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::{Corner, Screen, UI_SIZE},
        state::GameState,
    };
    use bevy::math::UVec2;

    const VIEWS: [View; 2] = [View::Tracks, View::Notes];

    #[test]
    fn targets_fit_the_panel_and_do_not_overlap() {
        for view in VIEWS {
            let targets: Vec<_> = Target::all(view).collect();
            for (index, target) in targets.iter().enumerate() {
                let rect = target.rect();
                assert!(contains(PANEL, rect.min) && contains(PANEL, rect.max - 1));
                for other in &targets[index + 1..] {
                    assert!(
                        rect.intersect(other.rect()).is_empty(),
                        "{target:?} и {other:?}"
                    );
                }
                assert!(rect.intersect(TOGGLE).is_empty(), "{target:?}");
                assert!(rect.intersect(TEMPO).is_empty(), "{target:?}");
                assert!(rect.max.y < HELP.y, "{target:?}");
            }
        }
        assert!(contains(rect(0, 0, 320, 180), PANEL.max - 1));
        assert_eq!(UI_SIZE.as_ivec2(), IVec2::new(320, 180));
    }

    #[test]
    fn every_target_is_found_by_its_center() {
        for view in VIEWS {
            for target in Target::all(view) {
                assert_eq!(Target::at(target.rect().center(), view), Some(target));
            }
            assert_eq!(Target::at(IVec2::new(1, 1), view), None);
        }
    }

    #[test]
    fn numbers_and_the_estate_stay_between_the_targets() {
        for (step, view) in (0..LOOP_STEPS).flat_map(|step| VIEWS.map(|view| (step, view))) {
            let mut areas = vec![number(step)];
            if view == View::Tracks {
                areas.push(estate_cell(step));
            }
            for area in areas {
                assert!(contains(PANEL, area.min) && contains(PANEL, area.max - 1));
                for target in Target::all(view) {
                    assert!(area.intersect(target.rect()).is_empty(), "{target:?}");
                }
            }
        }
    }

    #[test]
    fn every_column_belongs_to_a_step() {
        for step in 0..LOOP_STEPS {
            let cell = Target::Note { rung: 0, step }.rect();
            assert_eq!([cell.min.x, cell.max.x].map(step_at), [step; 2]);
        }
        assert_eq!([0, 319].map(step_at), [0, LOOP_STEPS - 1]);
    }

    #[test]
    fn arrows_move_through_the_grid() {
        let cell = |track, step| Target::Cell { track, step };
        let go = |from: Target, direction| from.neighbor(direction, View::Tracks);
        assert_eq!(go(cell(1, 3), IVec2::X), cell(1, 4));
        assert_eq!(go(cell(1, 3), IVec2::Y), cell(2, 3));
        assert_eq!(go(cell(1, 0), IVec2::NEG_X), Target::Estate(1));
        assert_eq!(go(Target::Estate(1), IVec2::NEG_X), Target::Track(1));
        let last = cell(1, LOOP_STEPS - 1);
        assert_eq!(go(last, IVec2::X), last);
        let play = Target::Button(Button::PlayStop);
        assert_eq!(go(Target::Track(0), IVec2::NEG_Y), play);
        assert_eq!(go(cell(5, 1), IVec2::Y), Target::Card(0));
    }

    #[test]
    fn arrows_reach_every_target() {
        for view in VIEWS {
            let mut reached = vec![Target::Card(0)];
            let mut next = 0;
            while next < reached.len() {
                for direction in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                    let target = reached[next].neighbor(direction, view);
                    if !reached.contains(&target) {
                        reached.push(target);
                    }
                }
                next += 1;
            }
            assert_eq!(reached.len(), Target::all(view).count());
        }
    }

    #[test]
    fn panel_stands_in_the_middle_of_a_usual_window() {
        let screen = Screen::new(UVec2::new(1920, 1080), GameState::Sequencer);
        let middle = PANEL.center().x + screen.shift(Corner::Panel).x;
        assert_eq!(middle, UI_SIZE.x as i32 / 2);
    }
}
