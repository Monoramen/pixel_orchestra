//! Где на холсте 320×180 лежат ручки, звуки, кнопки, шаги и клавиши пианино.

use bevy::math::{IRect, IVec2};
use synth_engine::ParamId;

use super::sounds::KNOBS;
use crate::{
    sequencer::{LOOP_STEPS, STEPS_PER_BEAT},
    song::{GUEST, TRACKS},
    ui::{contains, nearest, rect},
};

pub const DEVICE: IRect = rect(4, 2, 284, 176);
/// Кнопка в углу экрана, которая открывает и закрывает прибор. Стоит под кнопкой сетки.
pub const TOGGLE: IRect = rect(292, 32, 24, 24);
pub const SCREEN: IRect = rect(14, 18, 104, 66);
/// Окошко банка: чей звук стоит на дорожке.
pub const BANK_WINDOW: IRect = rect(119, 90, 36, 45);

/// Клавиш пианино: две октавы.
pub const PIANO_KEYS: usize = 24;
/// Клавиши одной октавы, перед которыми стоят белые. У чёрной — номер белой слева от неё.
const WHITES: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];

pub const fn is_black(key: usize) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}

/// Страница с восемью ручками.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Sound,
    Filter,
    Amp,
    Lfo1,
    Lfo2,
}

impl Page {
    pub const ALL: [Self; 5] = [Self::Sound, Self::Filter, Self::Amp, Self::Lfo1, Self::Lfo2];

    /// Буква «О» здесь русская: другой в шрифте нет.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sound => "ЗВУК",
            Self::Filter => "СРЕЗ",
            Self::Amp => "УСИЛ",
            Self::Lfo1 => "LFО1",
            Self::Lfo2 => "LFО2",
        }
    }

    pub fn params(self) -> [ParamId; KNOBS] {
        use ParamId::*;
        match self {
            Self::Sound => [Knob1, Knob2, Knob3, Knob4, Knob5, Knob6, Knob7, Knob8],
            Self::Filter => [
                FilterType,
                Cutoff,
                Resonance,
                FilterDepth,
                FilterAttack,
                FilterDecay,
                FilterSustain,
                FilterRelease,
            ],
            Self::Amp => [
                AmpAttack, AmpHold, AmpDecay, AmpSustain, AmpRelease, Drive, Pan, Drift,
            ],
            Self::Lfo1 => [
                Lfo1Speed, Lfo1Mult, Lfo1Fade, Lfo1Dest, Lfo1Wave, Lfo1Phase, Lfo1Mode, Lfo1Depth,
            ],
            Self::Lfo2 => [
                Lfo2Speed, Lfo2Mult, Lfo2Fade, Lfo2Dest, Lfo2Wave, Lfo2Phase, Lfo2Mode, Lfo2Depth,
            ],
        }
    }
}

/// Место ручки вместе с подписью.
const KNOB_CELL: IVec2 = IVec2::new(36, 34);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    PlayStop,
    Slower,
    Faster,
    Undo,
    /// Убрать все шаги выбранного звука.
    Clear,
    /// Пианино вместо шагов.
    Keys,
    /// Записывать сыгранные ноты в шаги.
    Record,
}

impl Button {
    pub const ALL: [Self; 7] = [
        Self::PlayStop,
        Self::Slower,
        Self::Faster,
        Self::Undo,
        Self::Clear,
        Self::Keys,
        Self::Record,
    ];
}

/// От чего зависит, какие кнопки есть на приборе.
#[derive(Debug, Clone, Copy, Default)]
pub struct Panel {
    /// Вместо шагов открыто пианино.
    pub piano: bool,
    /// Есть кнопка гостя.
    pub guest: bool,
}

/// Всё, на что можно нажать.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    /// Ручка на открытой странице, по порядку.
    Knob(usize),
    Tab(Page),
    /// Следующая (`true`) или прошлая модель звука.
    Machine(bool),
    /// Следующий (`true`) или прошлый найденный звук дорожки.
    Sound(bool),
    /// Ползунок громкости выбранного звука.
    Volume,
    Pad(usize),
    Button(Button),
    Step(usize),
    /// Клавиша пианино, от нуля.
    Key(usize),
    /// Сдвинуть пианино на октаву вверх (`true`) или вниз.
    Octave(bool),
}

impl Target {
    /// Чёрные клавиши идут раньше белых: они сверху.
    pub fn all(Panel { piano, guest }: Panel) -> impl Iterator<Item = Self> {
        let black = (0..PIANO_KEYS).filter(|key| is_black(*key));
        let white = (0..PIANO_KEYS).filter(|key| !is_black(*key));
        let keys = black
            .chain(white)
            .map(Self::Key)
            .chain([false, true].map(Self::Octave))
            .filter(move |_| piano);
        let steps = (0..LOOP_STEPS).map(Self::Step).filter(move |_| !piano);
        (0..KNOBS)
            .map(Self::Knob)
            .chain(Page::ALL.map(Self::Tab))
            .chain([false, true].map(Self::Machine))
            .chain([false, true].map(Self::Sound))
            .chain([Self::Volume])
            .chain((0..TRACKS).map(Self::Pad))
            .chain(guest.then_some(Self::Pad(GUEST)))
            .chain(Button::ALL.map(Self::Button))
            .chain(keys)
            .chain(steps)
    }

    pub fn rect(self) -> IRect {
        match self {
            Self::Knob(slot) => {
                let index = slot as i32;
                let corner = IVec2::new(138, 16) + IVec2::new(index % 4, index / 4) * KNOB_CELL;
                IRect::from_corners(corner, corner + KNOB_CELL)
            }
            Self::Tab(page) => rect(138 + page as i32 * 29, 6, 27, 10),
            Self::Machine(false) => rect(16, 28, 13, 11),
            Self::Machine(true) => rect(103, 28, 13, 11),
            Self::Sound(false) => rect(119, 90, 36, 12),
            // Щелчок по самому инструменту тоже ставит следующий.
            Self::Sound(true) => rect(119, 102, 36, 33),
            Self::Volume => rect(123, 18, 11, 66),
            // Гость стоит над экраном, рядом с названием прибора.
            Self::Pad(GUEST) => rect(84, 5, 34, 11),
            Self::Pad(index) => {
                let index = index as i32;
                rect(14 + index % 3 * 35, 90 + index / 3 * 24, 32, 21)
            }
            Self::Button(button) => match button {
                Button::PlayStop => rect(160, 90, 30, 45),
                Button::Slower => rect(196, 90, 24, 21),
                Button::Faster => rect(257, 90, 24, 21),
                Button::Undo => rect(196, 114, 19, 21),
                Button::Clear => rect(218, 114, 19, 21),
                Button::Keys => rect(240, 114, 19, 21),
                Button::Record => rect(262, 114, 19, 21),
            },
            Self::Step(step) => {
                let step = step as i32;
                let gap = step / STEPS_PER_BEAT as i32 * 4;
                rect(14 + step * 16 + gap, 141, 14, 30)
            }
            Self::Key(key) => {
                let white = key as i32 / 12 * 7 + WHITES[key % 12];
                if is_black(key) {
                    rect(36 + white * 16 + 11, 141, 10, 18)
                } else {
                    rect(36 + white * 16, 141, 16, 30)
                }
            }
            Self::Octave(false) => rect(14, 141, 20, 30),
            Self::Octave(true) => rect(262, 141, 20, 30),
        }
    }

    /// Клетка с нотами посередине шага, того же размера, что в сетке.
    pub fn note_cell(step: usize) -> IRect {
        let key = Self::Step(step).rect();
        rect(key.min.x, key.min.y + 7, key.width(), 16)
    }

    /// Параметр, которым управляет ручка или ползунок.
    pub fn param(self, page: Page) -> Option<ParamId> {
        match self {
            Self::Knob(slot) => Some(page.params()[slot]),
            Self::Volume => Some(ParamId::Level),
            _ => None,
        }
    }

    pub fn at(point: IVec2, panel: Panel) -> Option<Self> {
        Self::all(panel).find(|target| contains(target.rect(), point))
    }

    /// Ближайший сосед для стрелок и геймпада. `direction` — вправо и вниз со знаком плюс.
    pub fn neighbor(self, direction: IVec2, panel: Panel) -> Self {
        let targets = Self::all(panel).map(|target| (target, target.rect()));
        nearest(self.rect(), direction, targets).unwrap_or(self)
    }
}

/// Деление шкалы темпа, под числом между «−» и «+».
pub fn tempo_mark(index: usize) -> IRect {
    rect(224 + index as i32 * 6, 108, 5, 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::{Corner, Screen, UI_SIZE},
        sequencer,
        state::GameState,
    };
    use bevy::math::UVec2;

    fn panels() -> impl Iterator<Item = Panel> {
        [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .map(|(piano, guest)| Panel { piano, guest })
    }

    #[test]
    fn everything_fits_the_device_and_does_not_overlap() {
        for panel in panels() {
            let targets: Vec<_> = Target::all(panel).collect();
            for (index, target) in targets.iter().enumerate() {
                let rect = target.rect();
                assert!(contains(DEVICE, rect.min) && contains(DEVICE, rect.max - 1));
                // Стрелки выбора модели лежат на экране.
                let on_screen = matches!(target, Target::Machine(_));
                assert_eq!(!rect.intersect(SCREEN).is_empty(), on_screen);
                let in_window = matches!(target, Target::Sound(_));
                assert_eq!(!rect.intersect(BANK_WINDOW).is_empty(), in_window);
                for other in &targets[index + 1..] {
                    // Чёрные клавиши лежат на белых.
                    if !matches!((target, other), (Target::Key(_), Target::Key(_))) {
                        let common = rect.intersect(other.rect());
                        assert!(common.is_empty(), "{target:?} и {other:?}");
                    }
                }
            }
        }
        let screen = IRect::from_corners(IVec2::ZERO, UI_SIZE.as_ivec2());
        for outside in [TOGGLE, sequencer::TOGGLE] {
            assert!(DEVICE.intersect(outside).is_empty());
            assert_eq!(screen.intersect(outside), outside);
        }
        assert!(TOGGLE.intersect(sequencer::TOGGLE).is_empty());
    }

    #[test]
    fn arrows_reach_every_target() {
        for panel in panels() {
            let mut reached = vec![Target::Pad(0)];
            let mut next = 0;
            while next < reached.len() {
                for direction in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                    let target = reached[next].neighbor(direction, panel);
                    if !reached.contains(&target) {
                        reached.push(target);
                    }
                }
                next += 1;
            }
            let missed: Vec<_> = Target::all(panel)
                .filter(|target| !reached.contains(target))
                .collect();
            assert!(missed.is_empty(), "{missed:?}");
        }
    }

    #[test]
    fn every_piano_key_can_be_clicked() {
        for key in 0..PIANO_KEYS {
            // Белую клавишу нажимают снизу, где её не закрывают чёрные.
            let rect = Target::Key(key).rect();
            let point = IVec2::new(rect.center().x, rect.max.y - 2);
            let panel = Panel {
                piano: true,
                guest: false,
            };
            assert_eq!(Target::at(point, panel), Some(Target::Key(key)));
        }
    }

    #[test]
    fn every_common_param_is_on_exactly_one_page() {
        let on_pages = Page::ALL.into_iter().flat_map(Page::params);
        let mut all: Vec<_> = on_pages
            .chain([ParamId::Level])
            .map(ParamId::index)
            .collect();
        all.sort_unstable();
        assert_eq!(all, (0..ParamId::COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn panel_stands_in_the_middle_of_a_usual_window() {
        let screen = Screen::new(UVec2::new(1920, 1080), GameState::Groovebox);
        let middle = DEVICE.center().x + screen.shift(Corner::Panel).x;
        assert_eq!(middle, UI_SIZE.x as i32 / 2);
    }
}
