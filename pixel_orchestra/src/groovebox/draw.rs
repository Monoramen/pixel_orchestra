//! Внешний вид прибора: ночное стекло в бронзовой рамке, тёмные панели и один яркий цвет на вкладку.
//! Только читает состояние и рисует его в картинку.

use std::f32::consts::PI;

use bevy::math::{IRect, IVec2};
use synth_engine::ParamId;

use super::{
    Groovebox,
    guitar::{self, FRETS, ROOTS, STRINGS},
    help,
    input::Focus,
    layout::{
        Button, DEVICE, Family, HELP, NECK, PADS, PANELS, PIANO_KEYS, Panel, SCREEN, SLIDER, TEMPO,
        Target, is_black,
    },
    machine,
    sounds::{self, SOUNDS},
};
use crate::{
    art::pixels::PixelSheet,
    items::Backpack,
    phrases::keys_of,
    sequencer::{LOOP_STEPS, STEPS_PER_BEAT},
    song::{GUEST, Song},
    synth::{SCOPE_POINTS, bank::Track, track_icon},
    ui::{Canvas, draw_icon, font, ramp, rect, slab},
};

/// Ручка поворачивается на три четверти круга, начиная слева снизу.
const TURN: f32 = 1.5 * PI;
/// Столько точек слева в окошке занимает рисунок инструмента, волна начинается за ним.
const PORTRAIT: i32 = 21;
/// Точек в дуге вокруг ручки: столько, чтобы она была сплошной.
const ARC: usize = 57;

const UNDO_PICTURE: [&str; 9] = [
    "...#.......",
    "..##.......",
    ".########..",
    "..##.....#.",
    "...#......#",
    "..........#",
    "..........#",
    ".........#.",
    "...######..",
];

/// Всё, что меняется не в самом приборе.
pub struct Scene<'a> {
    pub backpack: &'a Backpack,
    pub song: &'a Song,
    pub wave: [f32; SCOPE_POINTS],
    pub playing: bool,
    /// Ударов в минуту.
    pub bpm: u32,
    /// Шаг, который слышен сейчас.
    pub step: Option<usize>,
    /// Прошло совсем мало времени с начала шага: звуки вспыхивают.
    pub flash: bool,
    pub focus: &'a Focus,
    /// Лист значков.
    pub icons: &'a PixelSheet,
}

/// Основа, свет и тень: цвет выбранного на этой вкладке.
#[derive(Clone, Copy)]
struct Accent {
    main: char,
    light: char,
    dark: char,
}

fn accent(family: Family) -> Accent {
    let [main, light, dark] = match family {
        Family::Drums => ['Y', 's', 'b'],
        Family::Synths => ['e', 'C', 'n'],
        Family::Guitar => ['p', 'ё', 'P'],
    };
    Accent { main, light, dark }
}

/// Кисть с тем, что нужно каждой части прибора.
struct Painter<'a> {
    canvas: Canvas,
    groovebox: &'a Groovebox,
    scene: &'a Scene<'a>,
    song: &'a Song,
    pad: usize,
    panel: Panel,
    accent: Accent,
    /// Дорожка найдена.
    open: bool,
}

pub fn draw(groovebox: &Groovebox, scene: &Scene) -> Canvas {
    let song = scene.song;
    let panel = groovebox.panel(song);
    let mut painter = Painter {
        canvas: Canvas::new(DEVICE),
        groovebox,
        scene,
        song,
        pad: groovebox.pad,
        panel,
        accent: accent(panel.family),
        open: song.is_open(groovebox.pad),
    };
    painter.body();
    painter.screen();
    if panel.family == Family::Guitar {
        painter.neck();
    }
    // Белые клавиши рисуются раньше чёрных, поэтому порядок обратный.
    let targets: Vec<_> = Target::all(panel).collect();
    for target in targets.into_iter().rev() {
        painter.target(target);
    }
    painter.tails();
    painter.footer();
    if scene.focus.visible {
        draw_focus(&mut painter.canvas, scene.focus, painter.accent.main);
    }
    painter.canvas
}

impl Painter<'_> {
    fn body(&mut self) {
        slab(&mut self.canvas, DEVICE);
        for panel in PANELS {
            self.canvas.plate(panel, 'Q');
        }
        self.canvas.text(IVec2::new(11, 10), sounds::TITLE, 'w');
        let bpm = format!("{} BPM", self.scene.bpm);
        self.canvas
            .text_centered(TEMPO.center().x, TEMPO.min.y + 4, &bpm, 'w');
    }

    fn target(&mut self, target: Target) {
        let area = target.rect();
        match target {
            Target::Family(family) => {
                let chosen = self.panel.family == family;
                let face = if chosen { lit(accent(family)) } else { DARK };
                let center = self.key(area, face, false);
                self.label(center, family.name(), if chosen { 'k' } else { 'l' });
            }
            Target::Tab(page) => {
                let chosen = self.groovebox.page == page;
                self.word(area, page.name(), chosen);
            }
            Target::Machine(next) | Target::Sound(next) => {
                let live = match target {
                    Target::Machine(_) => self.groovebox.has_steps(self.song),
                    _ => self.sounds().len() > 1,
                };
                let color = if live { self.accent.main } else { 'K' };
                let way = if next { IVec2::X } else { IVec2::NEG_X };
                draw_arrow(&mut self.canvas, area.center(), way, color);
            }
            Target::Pad(pad) => self.track(pad, area),
            Target::Model(index) => self.model(index, area),
            Target::Key(key) => self.piano_key(key, area),
            Target::Octave(up) => self.word(area, if up { "+ ОКТ" } else { "- ОКТ" }, false),
            // Гриф нарисован целиком.
            Target::Fret(..) => {}
            Target::Chord(root) => {
                self.word(area, ROOTS[root], self.groovebox.root == Some(root));
            }
            Target::Quality => self.word(area, self.groovebox.quality.name(), false),
            Target::Strum(up) => {
                let center = self.key(area, REST, false);
                self.label(
                    center + IVec2::X * 3,
                    if up { "ВВЕРХ" } else { "ВНИЗ" },
                    'l',
                );
                let way = if up { IVec2::NEG_Y } else { IVec2::Y };
                let place = IVec2::new(area.min.x + 5, center.y);
                draw_arrow(&mut self.canvas, place, way, self.accent.main);
            }
            Target::PutGuitar => self.word(area, "ВЗЯТЬ ГИТАРУ", true),
            Target::Button(button) => self.button(button, area),
            Target::Knob(slot) => self.knob(slot, area),
            Target::Volume => self.volume(),
            Target::Step(step) => self.step(step, area),
        }
    }

    /// Найденные звуки дорожки.
    fn sounds(&self) -> Vec<usize> {
        if self.pad == GUEST {
            Vec::new()
        } else {
            self.song.found_sounds(self.scene.backpack, self.pad)
        }
    }

    /// Чей звук на дорожке, как он устроен, рисунок инструмента и волна.
    fn screen(&mut self) {
        self.canvas.plate(SCREEN, 'k');
        self.canvas.fill(SCREEN.inflate(-1), 'z');
        let y = SCREEN.min.y + 4;
        let between = |left: Target, right: Target| (left.rect().max.x + right.rect().min.x) / 2;
        let name = match self.song.source(self.pad) {
            Some(source) => sounds::sound_name(source),
            None if self.open => SOUNDS[self.pad].name,
            None => "-",
        };
        let x = between(Target::Sound(false), Target::Sound(true));
        self.canvas.text_centered(x, y, name, 'w');
        let model = if self.open {
            sounds::machine_name(machine(self.song, self.pad))
        } else {
            "-"
        };
        let x = between(Target::Machine(false), Target::Machine(true));
        self.canvas.text_centered(x, y, model, 'l');

        let middle = SCREEN.min.y + 22;
        let reach = 9.0;
        // У гостя своего рисунка нет, его волна во всё окошко.
        let mut left = SCREEN.min.x + (SCREEN.width() - SCOPE_POINTS as i32) / 2;
        let mut wave = &self.scene.wave[..];
        if let Some(track) = Track::ALL.get(self.pad) {
            let icon = track_icon(*track, self.song.source(self.pad));
            let corner = IVec2::new(left, middle - 8);
            draw_icon(
                &mut self.canvas,
                self.scene.icons,
                icon,
                self.open,
                corner,
                1.0,
            );
            left += PORTRAIT;
            wave = &wave[PORTRAIT as usize..];
        }
        if !self.open {
            self.canvas
                .text_centered(SCREEN.center().x, middle - 2, sounds::NOT_FOUND, 'm');
            return;
        }
        self.canvas
            .fill(rect(left, middle, wave.len() as i32, 1), 'K');
        let height = |value: f32| middle - (value * 2.0 * reach).clamp(-reach, reach) as i32;
        for (x, pair) in wave.windows(2).enumerate() {
            let x = left + x as i32;
            let (from, to) = (height(pair[0]), height(pair[1]));
            if from != middle || to != middle {
                let (from, to) = (IVec2::new(x, from), IVec2::new(x, to));
                self.canvas.line(from, to, self.accent.main);
            }
        }
    }

    /// Дорожка: цифра — клавиша на клавиатуре, справа лампа, которая вспыхивает на нотах.
    fn track(&mut self, pad: usize, area: IRect) {
        let open = self.song.is_open(pad);
        let chosen = pad == self.pad;
        let family = match Track::ALL.get(pad) {
            Some(track) if track.is_drum() => Family::Drums,
            _ if chosen => self.panel.family,
            _ if self.song.is_guitar(pad) => Family::Guitar,
            _ => Family::Synths,
        };
        let (face, text, number) = match (open, chosen) {
            (true, true) => (lit(accent(family)), 'k', 'k'),
            (true, false) => (REST, 'w', 'm'),
            // Ненайденный звук: тёмная кнопка.
            (false, true) => (('q', 'd', 'k'), 'l', 'm'),
            (false, false) => (DARK, 'd', 'd'),
        };
        let center = self.key(area, face, false);
        let y = center.y - 2;
        let corner = IVec2::new(area.min.x + 3, y);
        self.canvas.text(corner, &(pad + 1).to_string(), number);
        self.canvas
            .text(IVec2::new(area.min.x + 9, y), SOUNDS[pad].name, text);
        let sounds_now = self.scene.step.filter(|_| self.scene.flash && pad != GUEST);
        if open && sounds_now.is_some_and(|step| self.song.has(pad, step)) {
            self.canvas.fill(rect(area.max.x - 4, y + 1, 2, 3), 'w');
        } else if open && !chosen {
            let color = SOUNDS[pad].color;
            self.canvas.fill(rect(area.max.x - 4, y + 1, 2, 3), color);
        }
    }

    fn model(&mut self, index: usize, area: IRect) {
        let chosen = self.open && machine(self.song, self.pad) == PADS[index];
        let ringing = chosen
            && self.scene.flash
            && self
                .scene
                .step
                .is_some_and(|step| self.song.has(self.pad, step));
        let (face, text) = match (self.open, chosen) {
            (false, _) => (DARK, 'd'),
            (_, true) if ringing => (('w', 'w', 'l'), 'k'),
            (_, true) => (lit(self.accent), 'k'),
            _ => (REST, 'l'),
        };
        let center = self.key(area, face, ringing);
        self.label(center, sounds::machine_name(PADS[index]), text);
    }

    /// Клавиши, которые звучат в этом шаге.
    fn heard(&self) -> u128 {
        match self.scene.step {
            Some(step) if self.groovebox.has_steps(self.song) => {
                self.song.step(self.pad, step).keys
            }
            _ => 0,
        }
    }

    fn piano_key(&mut self, key: usize, area: IRect) {
        let note = self.groovebox.piano_start + key as u8;
        let held = &self.groovebox.held;
        let under_finger = held.iter().any(|h| h.pad == self.pad && h.key == note);
        let chosen = self.open && self.groovebox.chords[self.pad] >> note & 1 == 1;
        let heard = self.heard() >> note & 1 == 1;
        let face = match (under_finger || heard || chosen, is_black(key)) {
            _ if !self.open => ('d', 'd', 'K'),
            (true, _) => lit(self.accent),
            (false, true) => ('K', 'd', 'k'),
            (false, false) => ('a', 'w', 'i'),
        };
        // У белой клавиши контур только справа, иначе в семи точках ничего не останется.
        if is_black(key) {
            self.key(area, face, under_finger);
        } else {
            let (main, light, dark) = face;
            self.canvas.fill(area, 'k');
            let inside = rect(area.min.x, area.min.y, area.width() - 1, area.height());
            self.canvas.fill(inside, main);
            self.canvas
                .fill(rect(inside.min.x, inside.min.y, 1, inside.height()), light);
            let edge = if under_finger { 1 } else { 3 };
            let bottom = rect(inside.min.x, inside.max.y - edge, inside.width(), edge);
            self.canvas.fill(bottom, dark);
        }
        // Точка на каждом «до», чтобы не потеряться в октавах.
        if note.is_multiple_of(12) {
            self.canvas
                .fill(rect(area.min.x + 2, area.max.y - 9, 2, 2), 'k');
        }
        if key == 0 {
            let [first, last] = [note, note + PIANO_KEYS as u8 - 1].map(sounds::note_text);
            let range = format!("{first}-{last}").replace(' ', "");
            self.canvas.text_centered(104, 113, &range, 'l');
        }
    }

    /// Гриф: лады, точки, струны разной толщины и прижатые ноты.
    fn neck(&mut self) {
        let live = !self.panel.no_guitar;
        self.canvas.fill(NECK, if live { '5' } else { 'z' });
        let fret = |fret| Target::Fret(0, fret).rect();
        // Открытые струны звучат за порожком.
        self.canvas
            .fill(rect(NECK.min.x, NECK.min.y, 6, NECK.height()), 'z');
        for number in 0..FRETS {
            let x = fret(number).max.x - 1;
            let color = match (live, number) {
                (false, _) => 'K',
                (true, 0) => 'I',
                (true, _) => 'D',
            };
            self.canvas
                .fill(rect(x, NECK.min.y, 1, NECK.height()), color);
        }
        for number in [3, 5, 7, 9, 12] {
            let x = fret(number).center().x - 1;
            let rows: &[i32] = if number == 12 { &[11, 23] } else { &[17] };
            for y in rows {
                self.canvas
                    .fill(rect(x, NECK.min.y + y, 2, 2), if live { 'E' } else { 'K' });
            }
        }

        let heard = guitar::fingering(self.heard());
        let shown = if heard.iter().any(Option::is_some) {
            heard
        } else {
            self.groovebox.shape
        };
        for string in 0..STRINGS {
            let row = Target::Fret(string, 0).rect();
            let y = row.center().y;
            // Три толстые струны в оплётке.
            let wound = string < 3;
            let color = match (live, wound) {
                (false, _) => 'K',
                (true, true) => 'E',
                (true, false) => 'l',
            };
            self.canvas
                .fill(rect(NECK.min.x, y, NECK.width(), 1), color);
            if live && wound {
                self.canvas
                    .fill(rect(NECK.min.x, y + 1, NECK.width(), 1), 'A');
            }
            if !live {
                continue;
            }
            match shown[string] {
                Some(number) => {
                    let place = Target::Fret(string, usize::from(number)).rect();
                    let dot = rect(place.center().x - 2, place.min.y + 1, 4, 5);
                    self.canvas.plate(dot.inflate(1), 'k');
                    let color = if heard[string].is_some() && self.scene.flash {
                        'w'
                    } else {
                        self.accent.main
                    };
                    self.canvas.plate(dot, color);
                }
                // Молчащая струна зачёркнута.
                None => {
                    let x = row.min.x + 1;
                    self.canvas.fill(rect(x, y - 1, 4, 3), 'z');
                    self.canvas.fill(rect(x + 1, y, 2, 1), 'd');
                }
            }
        }
        if !live {
            let center = NECK.center();
            self.canvas
                .fill(rect(NECK.min.x + 9, center.y - 7, 85, 11), 'z');
            self.canvas
                .text_centered(center.x, center.y - 4, "ЗДЕСЬ ДРУГОЙ ЗВУК", 'l');
        }
    }

    fn knob(&mut self, slot: usize, cell: IRect) {
        let param = self.groovebox.page.params()[slot];
        let machine = machine(self.song, self.pad);
        let center = IVec2::new(cell.center().x, cell.min.y + 11);
        let position = self.groovebox.position(self.song, param);
        // У ручки «в обе стороны» дуга растёт от середины.
        let info = param.info(machine);
        let start = if info.min < 0.0 && info.max == -info.min {
            0.5
        } else {
            0.0
        };
        let (from, to) = (position.min(start) - 0.001, position.max(start) + 0.001);
        for index in 0..ARC {
            let at = index as f32 / (ARC - 1) as f32;
            let lit = self.open && (from..=to).contains(&at);
            let color = if lit { self.accent.main } else { 'K' };
            self.canvas.dot(around(center, 10.0, at), color);
        }
        self.canvas.disc(center, 8, 'k');
        self.canvas.disc(center, 7, 'd');
        self.canvas.disc(center, 6, 'q');
        let (from, tip) = (around(center, 3.0, position), around(center, 6.0, position));
        self.canvas
            .line(from, tip, if self.open { 'w' } else { 'd' });

        let shown = self.groovebox.shown == param && self.open;
        let name = sounds::label(machine, param);
        let color = match (self.open, shown) {
            (false, _) => 'd',
            (true, true) => 'w',
            (true, false) => 'l',
        };
        self.canvas
            .text_centered(center.x, cell.max.y - 13, name, color);
        if self.open {
            let value = sounds::value_text(machine, param, position);
            self.canvas
                .text_centered(center.x, cell.max.y - 6, &value, self.accent.main);
        }
    }

    fn volume(&mut self) {
        let position = self.groovebox.position(self.song, ParamId::Level);
        let machine = machine(self.song, self.pad);
        let y = SLIDER.min.y;
        let name = sounds::label(machine, ParamId::Level);
        self.canvas.text(IVec2::new(160, y), name, 'l');
        self.canvas.plate(SLIDER, 'k');
        self.canvas
            .fill(rect(SLIDER.min.x, y + 1, SLIDER.width(), 3), 'K');
        let x = SLIDER.min.x + (position * (SLIDER.width() - 1) as f32).round() as i32;
        if self.open {
            let filled = rect(SLIDER.min.x, y + 1, x - SLIDER.min.x, 3);
            self.canvas.fill(filled, self.accent.main);
            let value = sounds::value_text(machine, ParamId::Level, position);
            let left = 283 - font::width(&value);
            self.canvas
                .text(IVec2::new(left, y), &value, self.accent.main);
        }
        self.canvas.fill(rect(x - 2, y - 1, 5, 7), 'k');
        self.canvas.fill(rect(x - 1, y, 3, 5), 'l');
    }

    fn button(&mut self, button: Button, area: IRect) {
        let on = match button {
            Button::PlayStop => self.scene.playing,
            Button::Record => self.groovebox.recording,
            _ => false,
        };
        if button == Button::Clear {
            // Стирать нечего — слово гаснет, как стрелка отмены.
            let empty = !self.groovebox.has_steps(self.song) || self.song.is_track_empty(self.pad);
            let center = self.key(area, REST, false);
            self.label(center, "ОЧИСТИТЬ", if empty { 'd' } else { 'l' });
            return;
        }
        let face = match button {
            Button::PlayStop if on => ('j', 'I', 'G'),
            Button::Record if on => ('r', 'p', 'R'),
            _ => REST,
        };
        let center = self.key(area, face, on);
        let canvas = &mut self.canvas;
        match button {
            Button::PlayStop if on => {
                canvas.fill(rect(center.x - 2, center.y - 2, 5, 5), 'k');
            }
            Button::PlayStop => {
                for x in 0..4 {
                    let half = 3 - x;
                    let column = rect(center.x - 1 + x, center.y - half, 1, half * 2 + 1);
                    canvas.fill(column, 'j');
                }
            }
            Button::Record => canvas.disc(center, 2, if on { 'w' } else { 'r' }),
            Button::Slower | Button::Faster => {
                canvas.fill(rect(center.x - 2, center.y, 5, 1), 'l');
                if button == Button::Faster {
                    canvas.fill(rect(center.x, center.y - 2, 1, 5), 'l');
                }
            }
            Button::Undo => {
                // Отменять нечего — стрелка гаснет.
                let color = if self.song.can_undo() { 'l' } else { 'd' };
                canvas.stencil(center - IVec2::new(5, 4), &UNDO_PICTURE, color);
            }
            Button::Clear => {}
        }
    }

    /// Шаг: номер, под ним ноты своего цвета. Над тем, что звучит, горит лампа.
    fn step(&mut self, step: usize, area: IRect) {
        let has_steps = self.groovebox.has_steps(self.song);
        let note = has_steps.then(|| self.song.step(self.pad, step));
        let note = note.filter(|note| note.keys != 0);
        let current = self.scene.step == Some(step);
        let first = step.is_multiple_of(STEPS_PER_BEAT);
        let (face, text) = match note {
            _ if !has_steps => (DARK, 'd'),
            Some(note) if note.loud => (lit(self.accent), 'k'),
            // Тихая нота темнее.
            Some(_) => ((self.accent.dark, self.accent.main, 'k'), 'w'),
            None if first => (('d', 'm', 'K'), 'w'),
            None => (REST, 'l'),
        };
        let center = self.key(area, face, current && self.scene.flash && note.is_some());
        let number = (step + 1).to_string();
        self.canvas
            .text_centered(center.x, area.min.y + 5, &number, text);
        if current {
            self.canvas.fill(
                rect(area.min.x + 2, area.min.y - 3, area.width() - 4, 2),
                'w',
            );
        }
        let Some(note) = note else { return };
        let track = Track::ALL[self.pad];
        if track.is_drum() {
            return;
        }
        // До шести нот столбиками: цвет ноты тот же, что в сетке и в мире.
        let keys: Vec<u8> = keys_of(note.keys).take(6).collect();
        let left = center.x - keys.len() as i32;
        let place = rect(left - 1, area.max.y - 11, keys.len() as i32 * 2 + 1, 7);
        self.canvas.fill(place, 'k');
        for (index, key) in keys.into_iter().enumerate() {
            let color = ramp(track, key, self.song.pitch(self.pad, key))[2];
            let x = left + index as i32 * 2;
            self.canvas.fill(rect(x, area.max.y - 10, 1, 5), color);
        }
    }

    /// Длинная нота тянется полоской под следующими шагами.
    fn tails(&mut self) {
        if !self.groovebox.has_steps(self.song) || self.panel.family == Family::Drums {
            return;
        }
        for step in 0..LOOP_STEPS {
            let keys = self.song.step(self.pad, step).keys;
            let held = |key| self.song.held_steps(self.pad, step, key);
            let length = keys_of(keys).map(held).max().unwrap_or(0);
            if length > 1 {
                let last = (step + length - 1).min(LOOP_STEPS - 1);
                let from = Target::Step(step).rect();
                let to = Target::Step(last).rect().max.x - 2;
                let x = from.min.x + 2;
                self.canvas
                    .fill(rect(x, from.max.y, to - x, 1), self.accent.main);
            }
        }
    }

    /// Над шагами — что на них встанет, под ними — подсказка.
    fn footer(&mut self) {
        let y = 128;
        self.canvas.text(IVec2::new(11, y), "ШАГИ", 'w');
        if self.groovebox.has_steps(self.song) {
            self.canvas.text(IVec2::new(38, y), "НА ШАГ:", 'm');
            let next = help::next_note(self.groovebox, self.song);
            self.canvas.text(IVec2::new(68, y), &next, self.accent.main);
            if self.groovebox.recording {
                self.canvas.disc(IVec2::new(172, y + 2), 2, 'r');
                self.canvas.text(IVec2::new(178, y), "ИДЁТ ЗАПИСЬ", 'l');
            }
        }
        let focus = self.scene.focus;
        let target = if focus.visible {
            Some(focus.target)
        } else {
            focus.hover
        };
        let help = help::text(self.groovebox, self.song, target);
        self.canvas.text(HELP, &help, 'l');
    }

    /// Кнопка со словом.
    fn word(&mut self, area: IRect, text: &str, chosen: bool) {
        let face = if chosen { lit(self.accent) } else { REST };
        let center = self.key(area, face, false);
        self.label(center, text, if chosen { 'k' } else { 'l' });
    }

    fn label(&mut self, center: IVec2, text: &str, color: char) {
        self.canvas
            .text_centered(center.x, center.y - 2, text, color);
    }

    /// Выпуклая клавиша. У нажатой света нет, а рисунок опускается на точку.
    fn key(&mut self, key: IRect, (main, light, dark): Face, pressed: bool) -> IVec2 {
        let inside = key.inflate(-1);
        self.canvas.plate(key, 'k');
        self.canvas.fill(inside, main);
        let line = |y| rect(inside.min.x, y, inside.width(), 1);
        self.canvas.fill(line(inside.max.y - 1), dark);
        if !pressed {
            self.canvas.fill(line(inside.min.y), light);
        }
        inside.center() + IVec2::Y * i32::from(pressed)
    }
}

/// Цвет клавиши, её верхней и нижней кромки.
type Face = (char, char, char);
const REST: Face = ('K', 'd', 'z');
/// Не выбрана или ещё не найдена.
const DARK: Face = ('z', 'K', 'k');

/// Включённая или выбранная клавиша.
fn lit(accent: Accent) -> Face {
    (accent.main, accent.light, accent.dark)
}

/// Точка на круге. `position` — положение ручки от 0 до 1.
fn around(center: IVec2, radius: f32, position: f32) -> IVec2 {
    let angle = (position - 0.5) * TURN;
    let offset = bevy::math::Vec2::new(angle.sin(), -angle.cos()) * radius;
    center + offset.round().as_ivec2()
}

/// Маленький треугольник, который смотрит в сторону `direction`.
fn draw_arrow(canvas: &mut Canvas, center: IVec2, direction: IVec2, color: char) {
    for index in 0..3 {
        let middle = center + direction * (1 - index);
        let side = direction.perp() * index;
        canvas.line(middle - side, middle + side, color);
    }
}

fn draw_focus(canvas: &mut Canvas, focus: &Focus, accent: char) {
    let color = if focus.holding { accent } else { 'w' };
    let frame = focus.target.rect().inflate(1);
    let (min, max) = (frame.min, frame.max - 1);
    let corners = [min, IVec2::new(max.x, min.y), max, IVec2::new(min.x, max.y)];
    for index in 0..4 {
        canvas.line(corners[index], corners[(index + 1) % 4], color);
    }
}
