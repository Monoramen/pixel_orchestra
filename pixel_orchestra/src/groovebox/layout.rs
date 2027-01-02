//! Где на холсте 320×180 лежат вкладки, дорожки, пэды, клавиши, гриф, ручки и шаги.
//!
//! Сверху вниз: шапка, рабочий ряд (дорожки, игра, настройки звука), шаги и строка подсказки.

use bevy::math::{IRect, IVec2};
use synth_engine::{MachineKind, ParamId};

use super::{
    guitar::{FRETS, ROOTS, STRINGS},
    sounds::KNOBS,
};
use crate::{
    sequencer::{LOOP_STEPS, STEPS_PER_BEAT},
    song::{GUEST, TRACKS},
    ui::{contains, nearest, rect},
};

pub const DEVICE: IRect = rect(1, 2, 290, 176);
/// Кнопка в углу экрана, которая открывает и закрывает прибор. Стоит под кнопкой сетки.
pub const TOGGLE: IRect = rect(292, 32, 24, 24);
/// Экран: чей звук, какая модель и волна.
pub const SCREEN: IRect = rect(53, 21, 103, 34);
/// Тёмные панели корпуса: дорожки, игра, настройки, шаги.
pub const PANELS: [IRect; 4] = [
    rect(7, 20, 44, 103),
    rect(52, 20, 105, 103),
    rect(158, 20, 127, 103),
    rect(7, 124, 278, 51),
];
/// Число ударов в минуту между «−» и «+».
pub const TEMPO: IRect = rect(244, 6, 26, 12);
/// Дорожка ползунка громкости.
pub const SLIDER: IRect = rect(191, 114, 60, 5);
/// Гриф целиком.
pub const NECK: IRect = rect(53, 58, 103, 36);
/// Где начинается строка подсказки.
pub const HELP: IVec2 = IVec2::new(11, 167);

/// Клавиш пианино: две октавы.
pub const PIANO_KEYS: usize = 24;
/// Клавиши одной октавы, перед которыми стоят белые. У чёрной — номер белой слева от неё.
const WHITES: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];

/// Модели звука на пэдах ударных.
pub const PADS: [MachineKind; 12] = [
    MachineKind::KickDeep,
    MachineKind::KickHard,
    MachineKind::Tom,
    MachineKind::Snare,
    MachineKind::Clap,
    MachineKind::Rim,
    MachineKind::Hat,
    MachineKind::Cymbal,
    MachineKind::Cowbell,
    MachineKind::Modal,
    MachineKind::Chip,
    MachineKind::Air,
];

/// Вкладка прибора: на чём играют.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Family {
    #[default]
    Drums,
    Synths,
    Guitar,
}

impl Family {
    pub const ALL: [Self; 3] = [Self::Drums, Self::Synths, Self::Guitar];

    pub fn name(self) -> &'static str {
        match self {
            Self::Drums => "БАРАБАНЫ",
            Self::Synths => "СИНТЫ",
            Self::Guitar => "ГИТАРА",
        }
    }
}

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
    Lfo3,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Sound,
        Self::Filter,
        Self::Amp,
        Self::Lfo1,
        Self::Lfo2,
        Self::Lfo3,
    ];

    /// Буква «О» здесь русская: другой в шрифте нет.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sound => "ЗВУК",
            Self::Filter => "СРЕЗ",
            Self::Amp => "УСИЛ",
            Self::Lfo1 => "LFО1",
            Self::Lfo2 => "LFО2",
            Self::Lfo3 => "LFО3",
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
            Self::Lfo3 => [
                Lfo3Speed, Lfo3Mult, Lfo3Fade, Lfo3Dest, Lfo3Wave, Lfo3Phase, Lfo3Mode, Lfo3Depth,
            ],
        }
    }
}

/// Место ручки вместе с названием и значением.
const KNOB_CELL: IVec2 = IVec2::new(31, 36);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// Записывать сыгранное в шаги.
    Record,
    PlayStop,
    Undo,
    Slower,
    Faster,
    /// Убрать все шаги выбранной дорожки.
    Clear,
}

impl Button {
    pub const ALL: [Self; 6] = [
        Self::Record,
        Self::PlayStop,
        Self::Undo,
        Self::Slower,
        Self::Faster,
        Self::Clear,
    ];
}

/// От чего зависит, какие кнопки есть на приборе.
#[derive(Debug, Clone, Copy, Default)]
pub struct Panel {
    pub family: Family,
    /// Вкладка гитары открыта, а гитары на дорожке ещё нет: вместо аккордов одна кнопка.
    pub no_guitar: bool,
    /// Есть кнопка гостя.
    pub guest: bool,
}

/// Всё, на что можно нажать.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Family(Family),
    /// Ручка на открытой странице, по порядку.
    Knob(usize),
    Tab(Page),
    /// Следующая (`true`) или прошлая модель звука.
    Machine(bool),
    /// Следующий (`true`) или прошлый найденный звук дорожки.
    Sound(bool),
    /// Ползунок громкости выбранного звука.
    Volume,
    /// Дорожка.
    Pad(usize),
    /// Пэд ударных, место в `PADS`.
    Model(usize),
    Button(Button),
    Step(usize),
    /// Клавиша пианино, от нуля.
    Key(usize),
    /// Сдвинуть пианино на октаву вверх (`true`) или вниз.
    Octave(bool),
    /// Струна от толстой к тонкой и лад.
    Fret(usize, usize),
    /// Аккорд от этого тона, место в `ROOTS`.
    Chord(usize),
    /// Мажор, минор, септаккорд или квинта.
    Quality,
    /// Ударить по струнам вверх (`true`) или вниз.
    Strum(bool),
    PutGuitar,
}

impl Target {
    /// Чёрные клавиши идут раньше белых: они сверху.
    pub fn all(panel: Panel) -> impl Iterator<Item = Self> {
        let play: Vec<Self> = match panel.family {
            Family::Drums => (0..PADS.len()).map(Self::Model).collect(),
            Family::Synths => {
                let black = (0..PIANO_KEYS).filter(|key| is_black(*key));
                let white = (0..PIANO_KEYS).filter(|key| !is_black(*key));
                black
                    .chain(white)
                    .map(Self::Key)
                    .chain([false, true].map(Self::Octave))
                    .collect()
            }
            Family::Guitar if panel.no_guitar => vec![Self::PutGuitar],
            Family::Guitar => (0..STRINGS)
                .flat_map(|string| (0..FRETS).map(move |fret| Self::Fret(string, fret)))
                .chain((0..ROOTS.len()).map(Self::Chord))
                .chain([Self::Quality])
                .chain([false, true].map(Self::Strum))
                .collect(),
        };
        Family::ALL
            .map(Self::Family)
            .into_iter()
            .chain(Button::ALL.map(Self::Button))
            .chain((0..TRACKS).map(Self::Pad))
            .chain(panel.guest.then_some(Self::Pad(GUEST)))
            .chain([false, true].map(Self::Sound))
            .chain([false, true].map(Self::Machine))
            .chain(play)
            .chain(Page::ALL.map(Self::Tab))
            .chain((0..KNOBS).map(Self::Knob))
            .chain([Self::Volume])
            .chain((0..LOOP_STEPS).map(Self::Step))
    }

    /// Нота, которую держат: по таким местам мышь скользит, не отпуская кнопку.
    pub fn is_note(self) -> bool {
        matches!(self, Self::Key(_) | Self::Fret(..))
    }

    pub fn rect(self) -> IRect {
        match self {
            Self::Family(family) => rect(46 + family as i32 * 41, 6, 40, 12),
            Self::Knob(slot) => {
                let index = slot as i32;
                let corner = IVec2::new(159 + index % 4 * KNOB_CELL.x, 34 + index / 4 * 37);
                IRect::from_corners(corner, corner + KNOB_CELL)
            }
            Self::Tab(page) => rect(159 + page as i32 * 21, 21, 20, 11),
            Self::Sound(next) => rect(if next { 96 } else { 54 }, 22, 8, 11),
            Self::Machine(next) => rect(if next { 147 } else { 105 }, 22, 8, 11),
            Self::Volume => rect(187, 111, 68, 11),
            Self::Pad(index) => {
                // Между ударными и мелодией просвет.
                let gap = if index >= 3 { 2 } else { 0 };
                rect(8, 21 + index as i32 * 14 + gap, 42, 13)
            }
            Self::Model(index) => {
                let index = index as i32;
                rect(53 + index % 3 * 35, 58 + index / 3 * 16, 33, 15)
            }
            Self::Button(button) => match button {
                Button::Record => rect(172, 6, 16, 12),
                Button::PlayStop => rect(189, 6, 20, 12),
                Button::Undo => rect(210, 6, 17, 12),
                Button::Slower => rect(230, 6, 13, 12),
                Button::Faster => rect(271, 6, 13, 12),
                Button::Clear => rect(238, 125, 44, 11),
            },
            Self::Step(step) => {
                let step = step as i32;
                let gap = step / STEPS_PER_BEAT as i32 * 5;
                rect(11 + step * 16 + gap, 140, 15, 24)
            }
            Self::Key(key) => {
                let white = key as i32 / 12 * 7 + WHITES[key % 12];
                if is_black(key) {
                    rect(56 + white * 7 + 4, 58, 5, 28)
                } else {
                    rect(56 + white * 7, 58, 7, 49)
                }
            }
            Self::Octave(false) => rect(53, 110, 32, 11),
            Self::Octave(true) => rect(124, 110, 32, 11),
            // Как на табулатуре: тонкая струна сверху.
            Self::Fret(string, fret) => {
                let (row, fret) = ((STRINGS - 1 - string) as i32, fret as i32);
                let x = if fret == 0 { 0 } else { 7 + (fret - 1) * 8 };
                let width = if fret == 0 { 7 } else { 8 };
                rect(NECK.min.x + x, NECK.min.y + row * 6, width, 6)
            }
            Self::Chord(root) => {
                // «Соль» длиннее остальных.
                let wide = if root > 4 { 6 } else { 0 };
                let width = if root == 4 { 19 } else { 13 };
                rect(53 + root as i32 * 14 + wide, 97, width, 11)
            }
            Self::Quality => rect(53, 110, 36, 11),
            Self::Strum(false) => rect(91, 110, 32, 11),
            Self::Strum(true) => rect(124, 110, 32, 11),
            Self::PutGuitar => rect(64, 88, 81, 15),
        }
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
        let views = [
            (Family::Drums, false),
            (Family::Synths, false),
            (Family::Guitar, false),
            (Family::Guitar, true),
        ];
        views.into_iter().flat_map(|(family, no_guitar)| {
            [false, true].map(|guest| Panel {
                family,
                no_guitar,
                guest,
            })
        })
    }

    #[test]
    fn everything_fits_the_device_and_does_not_overlap() {
        for panel in panels() {
            let targets: Vec<_> = Target::all(panel).collect();
            for (index, target) in targets.iter().enumerate() {
                let rect = target.rect();
                assert!(contains(DEVICE, rect.min) && contains(DEVICE, rect.max - 1));
                // На экране лежат только стрелки выбора звука и модели.
                let on_screen = matches!(target, Target::Machine(_) | Target::Sound(_));
                assert_eq!(!rect.intersect(SCREEN).is_empty(), on_screen, "{target:?}");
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
            assert!(missed.is_empty(), "{panel:?}: {missed:?}");
        }
    }

    #[test]
    fn every_piano_key_can_be_clicked() {
        for key in 0..PIANO_KEYS {
            // Белую клавишу нажимают снизу, где её не закрывают чёрные.
            let rect = Target::Key(key).rect();
            let point = IVec2::new(rect.center().x, rect.max.y - 2);
            let panel = Panel {
                family: Family::Synths,
                ..Panel::default()
            };
            assert_eq!(Target::at(point, panel), Some(Target::Key(key)));
        }
    }

    #[test]
    fn neck_is_covered_by_frets() {
        let area = |rect: IRect| rect.width() * rect.height();
        let frets =
            (0..STRINGS).flat_map(|string| (0..FRETS).map(move |f| Target::Fret(string, f)));
        assert_eq!(frets.map(|fret| area(fret.rect())).sum::<i32>(), area(NECK));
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
