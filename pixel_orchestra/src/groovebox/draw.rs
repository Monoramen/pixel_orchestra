//! Сливовая панель между деревянными боковинами, дисплей и подсветка выбранного инструмента.
//! Только читает состояние и рисует его в картинку.

use std::f32::consts::PI;

use bevy::math::{IRect, IVec2, Vec2};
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
    art::{icons::Icon, pixels::PixelSheet},
    items::Backpack,
    phrases::{Chord, keys_of},
    sequencer::{LOOP_STEPS, STEPS_PER_BEAT},
    song::{GUEST, Song, ramon::Arrangement},
    synth::{SCOPE_POINTS, bank::Track, track_icon},
    ui::{Canvas, SIDE, WINDOW_ROUND, ramp, rect},
};

mod mono;
mod surface;
use surface::Surface;

/// Ручка поворачивается на три четверти круга, начиная слева снизу.
const TURN: f32 = 1.5 * PI;
/// Столько точек слева в окошке занимает рисунок инструмента, волна начинается за ним.
const PORTRAIT: i32 = 21;
/// Отрезков в полной дуге вокруг ручки.
const ARC: usize = 36;

/// Всё, что меняется не в самом приборе.
pub struct Scene<'a> {
    pub backpack: &'a Backpack,
    pub song: &'a Song,
    /// Партия усадьбы: её ноты видны под своими.
    pub score: Option<&'a Arrangement>,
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

/// Основа, свет и тень: цвет выбранной дорожки.
#[derive(Clone, Copy)]
struct Accent {
    main: char,
    light: char,
    dark: char,
}

fn accent(pad: usize) -> Accent {
    let main = SOUNDS[pad].color;
    let (light, dark) = match main {
        'o' => ('Λ', 'δ'),
        'r' => ('p', 'R'),
        'y' => ('λ', 'Y'),
        'e' => ('C', 'n'),
        'u' => ('c', 'U'),
        'p' => ('ё', 'P'),
        _ => ('S', 'b'),
    };
    Accent { main, light, dark }
}

/// Кисть с тем, что нужно каждой части прибора.
struct Painter<'a> {
    canvas: Surface,
    groovebox: &'a Groovebox,
    scene: &'a Scene<'a>,
    song: &'a Song,
    pad: usize,
    panel: Panel,
    accent: Accent,
    /// Дорожка найдена.
    open: bool,
    /// Клавиши партии усадьбы на этой дорожке, по шагам.
    estate: [Chord; LOOP_STEPS],
}

pub fn draw(groovebox: &Groovebox, scene: &Scene, scale: u32) -> Canvas {
    let song = scene.song;
    let panel = groovebox.panel(song);
    let mut painter = Painter {
        canvas: Surface::new(scale),
        groovebox,
        scene,
        song,
        pad: groovebox.pad,
        panel,
        accent: accent(groovebox.pad),
        open: song.is_open(groovebox.pad),
        estate: std::array::from_fn(|step| estate_keys(scene, groovebox.pad, step)),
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
    painter.canvas.pixels
}

/// Что партия усадьбы играет на этой дорожке в этом шаге.
fn estate_keys(scene: &Scene, pad: usize, step: usize) -> Chord {
    let Some(score) = scene.score else {
        return 0;
    };
    let notes = score.part(step, scene.step);
    let notes = notes.filter(|note| match note.track {
        Some(track) => track == pad,
        None => pad == GUEST && note.is_melody,
    });
    notes.fold(0, |keys, note| keys | 1 << note.key)
}

impl Painter<'_> {
    fn body(&mut self) {
        let case = self.canvas.area(DEVICE);
        let pixels = &mut self.canvas.pixels;
        pixels.surface(case, WINDOW_ROUND, Some('δ'), ('β', 'π'));
        self.sides();
        for panel in PANELS {
            self.canvas.plate(panel, '▂');
        }
        self.canvas.text(IVec2::new(12, 10), sounds::TITLE, 'λ');
        let bpm = format!("{} BPM", self.scene.bpm);
        self.canvas
            .value_centered(TEMPO.center().x, TEMPO.min.y + 4, &bpm, 'w');
    }

    /// Деревянные боковины на винтах.
    fn sides(&mut self) {
        let u = self.canvas.unit;
        for left in [DEVICE.min.x, DEVICE.max.x - SIDE] {
            let side = rect(left, DEVICE.min.y, SIDE, DEVICE.height());
            let side = self.canvas.area(side);
            let pixels = &mut self.canvas.pixels;
            pixels.plate(side, '▁');
            let wood = side.inflate(-1);
            pixels.fill(wood, '■');
            let strip = |x, width| rect(wood.min.x + x, wood.min.y, width, wood.height());
            pixels.fill(strip(u, u), '□');
            pixels.fill(strip(wood.width() - u, u), '▲');
            for y in [7, 170] {
                let at = IVec2::new(side.center().x, y * u);
                pixels.disc(at, u, 'σ');
                pixels.line(at - IVec2::X, at + IVec2::X, 'ε');
            }
        }
    }

    fn target(&mut self, target: Target) {
        let area = target.rect();
        match target {
            Target::Family(family) => {
                let chosen = self.panel.family == family;
                let center = self
                    .canvas
                    .key(area, if chosen { REST } else { DARK }, false);
                self.label(center, family.name(), if chosen { '▇' } else { '#' });
                if chosen {
                    self.canvas.fill(
                        rect(area.min.x + 4, area.max.y - 3, area.width() - 8, 1),
                        '▇',
                    );
                }
            }
            Target::Tab(page) => {
                let chosen = self.groovebox.page == page;
                let face = if chosen { ('μ', 'λ', 'τ') } else { REST };
                let center = self.key(area, face, false);
                self.label(center, page.name(), if chosen { 'ξ' } else { 'l' });
            }
            Target::Machine(next) | Target::Sound(next) => {
                let live = match target {
                    Target::Machine(_) => self.groovebox.has_steps(self.song),
                    _ => self.sounds().len() > 1,
                };
                let color = if live { 'l' } else { 'K' };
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
                draw_arrow(&mut self.canvas, place, way, 'l');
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
        self.canvas.plate(SCREEN, '▁');
        self.canvas.fill(SCREEN.inflate(-1), '▃');
        self.canvas.fill(
            rect(SCREEN.min.x + 1, SCREEN.min.y + 11, SCREEN.width() - 2, 22),
            '▁',
        );
        let y = SCREEN.min.y + 4;
        let between = |left: Target, right: Target| (left.rect().max.x + right.rect().min.x) / 2;
        let name = match self.song.source(self.pad) {
            // Играет не звук банка, а тембр партии.
            _ if self.song.live_kit(self.pad).is_some() => "ТРЕК",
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
            let icon = if self.song.is_guitar(self.pad) {
                Icon::Guitar
            } else if *track == Track::Lead {
                Icon::Synth
            } else {
                track_icon(*track, self.song.source(self.pad))
            };
            self.canvas.instrument(
                IVec2::new(left + 8, middle),
                self.scene.icons,
                icon,
                self.open,
            );
            left += PORTRAIT;
            wave = &wave[PORTRAIT as usize..];
        }
        if !self.open {
            self.canvas
                .text_centered(SCREEN.center().x, middle - 2, sounds::NOT_FOUND, 'm');
            return;
        }
        let u = self.canvas.unit;
        let scope = &mut self.canvas.pixels;
        let y = middle * u;
        let x = left * u;
        let width = (wave.len() as i32 - 1) * u;
        for dx in (0..width).step_by((6 * u) as usize) {
            for dy in [-8, -4, 4, 8] {
                scope.dot(IVec2::new(x + dx, y + dy * u), '▅');
            }
        }
        scope.fill(rect(x, y, width, 1), '▄');
        let point = |i: usize| {
            let amplitude = (wave[i] * 2.0).clamp(-1.0, 1.0);
            IVec2::new(
                x + i as i32 * u,
                y - (amplitude * reach * u as f32).round() as i32,
            )
        };
        for i in 1..wave.len() {
            let (from, to) = (point(i - 1), point(i));
            if from.y != y || to.y != y {
                scope.line(from + IVec2::Y, to + IVec2::Y, self.accent.dark);
                scope.line(from, to, self.accent.light);
            }
        }
    }

    /// Номер на клавиатуре, название дорожки и отдельная лампа активности.
    fn track(&mut self, pad: usize, area: IRect) {
        let open = self.song.is_open(pad);
        let chosen = pad == self.pad;
        let text = if open { '▇' } else { '▆' };
        let color = if open { accent(pad).main } else { '▆' };
        let number = if chosen { '▇' } else { '#' };
        let row = self.canvas.area(area).inflate(-1);
        self.canvas
            .pixels
            .plate(row, if chosen { '▅' } else { '▃' });
        if chosen {
            self.canvas.fill(
                rect(area.min.x, area.min.y + 1, 2, area.height() - 2),
                color,
            );
        }
        let y = area.center().y - 2;
        let is_solo = pad == GUEST && self.song.live_kit(pad).is_some();
        let name = if is_solo {
            "СОЛО"
        } else if self.song.is_guitar(pad) {
            "ГИТАРА"
        } else {
            SOUNDS[pad].name
        };
        let corner = IVec2::new(area.min.x + 4, y);
        self.canvas.value(corner, &(pad + 1).to_string(), number);
        self.canvas.text(IVec2::new(area.min.x + 11, y), name, text);
        let sounds_now = self.scene.step.filter(|_| self.scene.flash);
        let sounds_now = sounds_now.is_some_and(|step| {
            pad != GUEST && self.song.has(pad, step) || estate_keys(self.scene, pad, step) != 0
        });
        let led = if open && sounds_now {
            'w'
        } else if open {
            SOUNDS[pad].color
        } else {
            '▁'
        };
        self.canvas.disc(IVec2::new(area.max.x - 4, y + 2), 1, led);
    }

    fn model(&mut self, index: usize, area: IRect) {
        let chosen = self.open && machine(self.song, self.pad) == PADS[index];
        let ringing = chosen
            && self.scene.flash
            && self
                .scene
                .step
                .is_some_and(|step| self.song.has(self.pad, step) || self.estate[step] != 0);
        let face = if ringing {
            lit(self.accent)
        } else if chosen {
            ('▅', self.accent.light, self.accent.dark)
        } else {
            REST
        };
        let center = self.canvas.key(area.inflate(-1), face, ringing);
        let text = if !self.open {
            '▆'
        } else if ringing {
            '▁'
        } else {
            '▇'
        };
        self.label(center, sounds::machine_name(PADS[index]), text);
        if chosen && !ringing {
            self.canvas
                .fill(rect(center.x - 5, area.max.y - 4, 10, 1), self.accent.main);
        }
    }

    /// Клавиши, которые звучат в этом шаге.
    fn heard(&self) -> u128 {
        let Some(step) = self.scene.step else {
            return 0;
        };
        let own = if self.groovebox.has_steps(self.song) {
            self.song.step(self.pad, step).keys
        } else {
            0
        };
        own | self.estate[step]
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
            if self.open && !chosen && !heard && !under_finger {
                self.canvas.fill(
                    rect(area.min.x + 1, area.min.y + 2, 1, area.height() - 6),
                    'd',
                );
                self.canvas.fill(
                    rect(area.min.x + 1, area.max.y - 4, area.width() - 2, 2),
                    'z',
                );
            }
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
            self.canvas.fill(
                rect(inside.min.x, bottom.min.y - 1, inside.width(), 1),
                light,
            );
            self.canvas
                .fill(rect(inside.min.x, inside.min.y, inside.width(), 2), dark);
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
                .text_centered(center.x, center.y - 4, "Здесь другой звук", 'l');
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
        let shown = self.groovebox.shown == param && self.open;
        let u = self.canvas.unit;
        let at = center * u;
        let pixels = &mut self.canvas.pixels;
        let radius = |r: i32| (r * u) as f32;
        let hair = pixels.hair_width();
        arc(pixels, at, radius(10), (0.0, 1.0), hair, '▅');
        if self.open {
            let range = (position.min(start), position.max(start));
            arc(pixels, at, radius(10), range, hair * 1.5, self.accent.main);
        }
        // Деления, как у настройки приёмника.
        for tick in 0..=12 {
            let (part, is_main) = (tick as f32 / 12.0, tick % 3 == 0);
            let (near, far) = (around(at, radius(11), part), around(at, radius(12), part));
            pixels.stroke(near, far, hair * 0.7, if is_main { '▆' } else { '▅' });
        }
        pixels.disc(at, 8 * u, '▁');
        pixels.disc(at, 7 * u, if shown { self.accent.main } else { 'Ω' });
        pixels.disc(at, 7 * u - 1, 'Ω');
        // Кремовая шапка, а у ненайденного звука она погашена.
        let (edge, cap, ink) = if self.open {
            ('Σ', 'Ξ', 'ξ')
        } else {
            ('▅', '▄', '▆')
        };
        pixels.disc(at, 6 * u, edge);
        pixels.disc(at - IVec2::Y, 6 * u - 1, cap);
        let from = around(at, radius(2), position);
        let tip = around(at, radius(7), position);
        pixels.stroke(from, tip, hair, ink);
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
                .value_centered(center.x, cell.max.y - 6, &value, '▇');
        }
    }

    fn volume(&mut self) {
        let position = self.groovebox.position(self.song, ParamId::Level);
        let machine = machine(self.song, self.pad);
        let y = SLIDER.min.y;
        let name = sounds::label(machine, ParamId::Level);
        self.canvas.text(IVec2::new(160, y), name, 'l');
        let u = self.canvas.unit;
        let rail = self.canvas.area(SLIDER);
        let mid = rail.center().y;
        for mark in 0..=10 {
            let x = rail.min.x + mark * (rail.width() - 1) / 10;
            self.canvas.pixels.fill(rect(x, rail.min.y, 1, u), '▆');
        }
        self.canvas
            .pixels
            .fill(rect(rail.min.x, mid, rail.width(), u), '▅');
        let x = SLIDER.min.x + (position * (SLIDER.width() - 1) as f32).round() as i32;
        if self.open {
            self.canvas.pixels.fill(
                rect(rail.min.x, mid, x * u - rail.min.x, u),
                self.accent.main,
            );
            let value = sounds::value_text(machine, ParamId::Level, position);
            self.canvas.value_right(283, y, &value, '▇');
        }
        let cap = self.canvas.area(rect(x - 2, y - 1, 5, 7));
        self.canvas.pixels.plate(cap, '▁');
        self.canvas.pixels.plate(cap.inflate(-1), '▆');
        self.canvas
            .pixels
            .fill(rect(cap.min.x + 1, mid, cap.width() - 2, u), '▇');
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
            Button::PlayStop => ('ψ', '◇', 'n'),
            Button::Record if on => ('r', 'p', 'R'),
            _ => REST,
        };
        let center = self.key(area, face, on);
        let canvas = &mut self.canvas;
        match button {
            Button::PlayStop if on => {
                canvas.fill(rect(center.x - 2, center.y - 2, 5, 5), 'ξ');
            }
            Button::PlayStop => {
                draw_arrow(canvas, center, IVec2::X, 'ξ');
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
                let start = center - IVec2::new(2, 2);
                draw_arrow(canvas, start, IVec2::NEG_X, color);
                let edge = center + IVec2::new(4, -2);
                canvas.line(start, edge, color);
                canvas.line(edge, edge + IVec2::Y * 5, color);
                canvas.line(edge + IVec2::Y * 5, center + IVec2::Y * 3, color);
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
            None if first => (('Ξ', '▇', 'Ω'), 'ξ'),
            None => (('Σ', 'Ξ', 'Ω'), 'ξ'),
        };
        let center = self.key(area, face, current && self.scene.flash && note.is_some());
        let number = (step + 1).to_string();
        self.canvas
            .value_centered(center.x, area.min.y + 5, &number, text);
        let lamp = rect(area.min.x + 2, area.min.y - 3, area.width() - 4, 2);
        self.canvas.fill(lamp, if first { '▆' } else { '▄' });
        if current {
            self.canvas.fill(lamp, 'w');
            self.canvas
                .fill(rect(center.x - 1, lamp.min.y - 1, 3, 1), self.accent.main);
        }
        let track = Track::ALL.get(self.pad).copied();
        let is_drum = track.is_some_and(Track::is_drum);
        let Some(note) = note else {
            self.estate_step(step, area, is_drum);
            return;
        };
        if is_drum {
            let size = if note.loud { 5 } else { 3 };
            self.canvas.plate(
                rect(center.x - size / 2, area.max.y - 7 - size / 2, size, size),
                text,
            );
            return;
        }
        let Some(track) = track else {
            return;
        };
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

    /// Ноты партии усадьбы: бледные столбики, чтобы не спутать со своими.
    fn estate_step(&mut self, step: usize, area: IRect, is_drum: bool) {
        let keys: Vec<u8> = keys_of(self.estate[step]).take(6).collect();
        if keys.is_empty() {
            return;
        }
        let center = area.center().x;
        if is_drum {
            let hit = rect(center - 2, area.max.y - 9, 5, 3);
            self.canvas.fill(hit, self.accent.dark);
            return;
        }
        let left = center - keys.len() as i32;
        for index in 0..keys.len() as i32 {
            let bar = rect(left + index * 2, area.max.y - 10, 1, 5);
            self.canvas.fill(bar, self.accent.dark);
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
            self.canvas.text(IVec2::new(68, y), &next, '▇');
            if self.groovebox.recording {
                self.canvas.disc(IVec2::new(172, y + 2), 2, 'r');
                self.canvas.text(IVec2::new(178, y), "Идёт запись", 'l');
            }
        }
        let focus = self.scene.focus;
        let target = if focus.visible {
            Some(focus.target)
        } else {
            focus.hover
        };
        let help = help::text(self.groovebox, self.song, target);
        self.canvas.text(HELP, &help, 'Ψ');
    }

    /// Кнопка со словом.
    fn word(&mut self, area: IRect, text: &str, chosen: bool) {
        // Янтарная на приборе одна, открытая страница ручек: остальное выбранное — кость.
        let face = if chosen { ('Ξ', '▇', 'Ω') } else { REST };
        let center = self.key(area, face, false);
        self.label(center, text, if chosen { 'ξ' } else { 'l' });
    }

    fn label(&mut self, center: IVec2, text: &str, color: char) {
        self.canvas
            .text_centered(center.x, center.y - 2, text, color);
    }

    fn key(&mut self, key: IRect, face: Face, pressed: bool) -> IVec2 {
        self.canvas.key(key, face, pressed)
    }
}

/// Цвет клавиши, её верхней и нижней кромки.
type Face = (char, char, char);
const REST: Face = ('▄', '▆', '▂');
/// Не выбрана или ещё не найдена.
const DARK: Face = ('▃', '▅', '▂');

/// Включённая или выбранная клавиша.
fn lit(accent: Accent) -> Face {
    (accent.main, accent.light, accent.dark)
}

/// Точка на круге. `position` — положение ручки от 0 до 1.
fn around(center: IVec2, radius: f32, position: f32) -> Vec2 {
    let angle = (position - 0.5) * TURN;
    center.as_vec2() + 0.5 + Vec2::new(angle.sin(), -angle.cos()) * radius
}

/// Гладкая дуга от одного положения ручки до другого.
fn arc(
    canvas: &mut Canvas,
    center: IVec2,
    radius: f32,
    (from, to): (f32, f32),
    width: f32,
    color: char,
) {
    let count = ((to - from) * ARC as f32).ceil() as usize;
    let point = |index: usize| {
        let part = from + (to - from) * index as f32 / count as f32;
        around(center, radius, part)
    };
    for index in 0..count {
        canvas.stroke(point(index), point(index + 1), width, color);
    }
}

/// Маленький треугольник, который смотрит в сторону `direction`.
fn draw_arrow(canvas: &mut Surface, center: IVec2, direction: IVec2, color: char) {
    let unit = canvas.unit as f32;
    let middle = (center.as_vec2() + 0.5) * unit;
    canvas.pixels.wedge(middle, direction, 2.6 * unit, color);
}

fn draw_focus(canvas: &mut Surface, focus: &Focus, accent: char) {
    let color = if focus.holding { accent } else { 'w' };
    let frame = focus.target.rect().inflate(1);
    let (min, max) = (frame.min, frame.max - 1);
    let corners = [min, IVec2::new(max.x, min.y), max, IVec2::new(min.x, max.y)];
    for index in 0..4 {
        canvas.line(corners[index], corners[(index + 1) % 4], color);
    }
}
