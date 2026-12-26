//! Внешний вид прибора: тёмное стекло в бронзовой рамке, как у сетки, и один яркий цвет — янтарный.
//! Только читает состояние и рисует его в картинку.

use std::f32::consts::PI;

use bevy::math::{IRect, IVec2};
use synth_engine::ParamId;

use super::{
    Groovebox,
    input::Focus,
    layout::{BANK_WINDOW, Button, DEVICE, Page, SCREEN, Target, is_black, tempo_mark},
    machine,
    sounds::{self, SOUNDS},
};
use crate::{
    items::Backpack,
    phrases::keys_of,
    sequencer::{LOOP_STEPS, TEMPOS},
    song::{GUEST, Song, TRACKS},
    synth::SCOPE_POINTS,
    ui::{Canvas, CellLook, cell, font, rect, slab, step_notes},
};

/// Ручка поворачивается на три четверти круга, начиная слева снизу.
const TURN: f32 = 1.5 * PI;
/// Точек в дуге вокруг ручки: столько, чтобы она была сплошной.
const ARC: usize = 65;
/// Выбранное, включённое и положение ручек.
const ACCENT: char = 'y';
/// Линии между частями прибора: под экраном и над шагами.
const DIVIDERS: [i32; 2] = [86, 138];

/// Значок кнопки, которая открывает пианино.
const PIANO_PICTURE: [&str; 9] = [
    "#############",
    "#..##..##...#",
    "#..##..##...#",
    "#..##..##...#",
    "#..##..##...#",
    "#...#...#...#",
    "#...#...#...#",
    "#...#...#...#",
    "#############",
];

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

const CLEAR_PICTURE: [&str; 11] = [
    "...###...",
    "#########",
    ".........",
    ".#######.",
    ".#.#.#.#.",
    ".#.#.#.#.",
    ".#.#.#.#.",
    ".#.#.#.#.",
    ".#.#.#.#.",
    ".#.#.#.#.",
    ".#######.",
];

/// Всё, что меняется не в самом приборе.
pub struct Scene<'a> {
    pub backpack: &'a Backpack,
    pub song: &'a Song,
    pub wave: [f32; SCOPE_POINTS],
    pub playing: bool,
    /// Номер скорости в `TEMPOS` и сколько это ударов в минуту.
    pub tempo: usize,
    pub bpm: u32,
    /// Шаг, который слышен сейчас.
    pub step: Option<usize>,
    /// Прошло совсем мало времени с начала шага: звуки вспыхивают.
    pub flash: bool,
    pub focus: &'a Focus,
}

pub fn draw(groovebox: &Groovebox, scene: &Scene) -> Canvas {
    let mut canvas = Canvas::new(DEVICE);
    draw_body(&mut canvas);
    draw_screen(&mut canvas, groovebox, scene);
    draw_bank(&mut canvas, groovebox, scene);
    // Белые клавиши рисуются раньше чёрных, поэтому порядок обратный.
    let targets: Vec<_> = Target::all(groovebox.panel(scene.song)).collect();
    for target in targets.into_iter().rev() {
        match target {
            Target::Knob(slot) => {
                draw_knob(&mut canvas, groovebox, scene.song, slot, target.rect())
            }
            Target::Tab(page) => draw_tab(&mut canvas, groovebox, page, target.rect()),
            // Стрелки нарисованы вместе с экраном и окошком.
            Target::Machine(_) | Target::Sound(_) => {}
            Target::Key(key) => draw_piano_key(&mut canvas, groovebox, scene, key, target.rect()),
            Target::Octave(up) => draw_octave(&mut canvas, up, target.rect()),
            Target::Volume => draw_volume(&mut canvas, groovebox, scene.song, target.rect()),
            Target::Pad(GUEST) => draw_guest(&mut canvas, groovebox, target.rect()),
            Target::Pad(pad) => draw_pad(&mut canvas, groovebox, scene, pad, target.rect()),
            Target::Button(button) => {
                draw_button(&mut canvas, groovebox, scene, button, target.rect());
            }
            Target::Step(step) => {
                let look = if groovebox.has_steps(scene.song) {
                    CellLook::open(step, scene.step)
                } else {
                    CellLook::Closed
                };
                cell(&mut canvas, target.rect(), look);
            }
        }
    }
    if !groovebox.piano {
        draw_notes(&mut canvas, groovebox, scene);
    }
    draw_tempo(&mut canvas, scene);
    if scene.focus.visible {
        draw_focus(&mut canvas, scene.focus);
    }
    canvas
}

fn draw_body(canvas: &mut Canvas) {
    slab(canvas, DEVICE);
    canvas.text(IVec2::new(SCREEN.min.x, 8), sounds::TITLE, 'l');
    for y in DIVIDERS {
        canvas.fill(rect(SCREEN.min.x, y, 268, 1), 'K');
    }
}

/// Темп числом, под ним деления: какая это скорость из пяти.
fn draw_tempo(canvas: &mut Canvas, scene: &Scene) {
    let center = (tempo_mark(0).min.x + tempo_mark(TEMPOS.len() - 1).max.x) / 2;
    canvas.text_centered(center, 91, sounds::TEMPO, 'l');
    canvas.text_centered(center, 100, &scene.bpm.to_string(), 'w');
    for index in 0..TEMPOS.len() {
        let color = if index <= scene.tempo { ACCENT } else { 'K' };
        canvas.fill(tempo_mark(index), color);
    }
}

/// Чей звук на дорожке и который он из найденных.
fn draw_bank(canvas: &mut Canvas, groovebox: &Groovebox, scene: &Scene) {
    let pad = groovebox.pad;
    let source = scene.song.source(pad);
    let center = BANK_WINDOW.center().x;
    canvas.plate(BANK_WINDOW, 'k');
    canvas.fill(BANK_WINDOW.inflate(-1), 'Q');

    let sounds = if pad == GUEST {
        Vec::new()
    } else {
        scene.song.found_sounds(scene.backpack, pad)
    };
    let name = source.map_or("-", sounds::sound_name);
    canvas.text_centered(center, BANK_WINDOW.min.y + 16, name, 'w');
    if let Some(place) = sounds.iter().position(|sound| source == Some(*sound)) {
        let count = format!("{}/{}", place + 1, sounds.len());
        canvas.text_centered(center, BANK_WINDOW.min.y + 25, &count, 'l');
    }
    // Листать нечего — стрелки гаснут.
    let color = if sounds.len() > 1 { ACCENT } else { 'K' };
    let (top, bottom) = (BANK_WINDOW.min.y + 6, BANK_WINDOW.max.y - 6);
    draw_arrow(canvas, IVec2::new(center, top), IVec2::NEG_Y, color);
    draw_arrow(canvas, IVec2::new(center, bottom), IVec2::Y, color);
}

/// Ноты выбранного звука, такие же, как в сетке.
fn draw_notes(canvas: &mut Canvas, groovebox: &Groovebox, scene: &Scene) {
    let pad = groovebox.pad;
    if !groovebox.has_steps(scene.song) {
        return;
    }
    for step in 0..LOOP_STEPS {
        let ringing = scene.flash && scene.step == Some(step);
        step_notes(canvas, scene.song, pad, step, ringing, Target::note_cell);
    }
}

fn draw_screen(canvas: &mut Canvas, groovebox: &Groovebox, scene: &Scene) {
    canvas.plate(SCREEN, 'k');
    let glass = SCREEN.inflate(-2);
    canvas.fill(glass, 'Q');

    let left = glass.min.x + 2;
    let right = glass.max.x - 2;
    canvas.text(
        IVec2::new(left, glass.min.y + 3),
        SOUNDS[groovebox.pad].name,
        'l',
    );
    // Точки-счётчик: какой звук из шести выбран.
    for pad in 0..TRACKS {
        let x = right - (TRACKS - pad) as i32 * 4;
        let symbol = if pad == groovebox.pad { ACCENT } else { 'K' };
        canvas.fill(rect(x, glass.min.y + 4, 3, 3), symbol);
    }

    let machine = machine(scene.song, groovebox.pad);
    let name = if scene.song.is_open(groovebox.pad) {
        sounds::machine_name(machine)
    } else {
        sounds::NOT_FOUND
    };
    canvas.text_centered(SCREEN.center().x, glass.min.y + 11, name, 'w');
    for forward in [false, true] {
        let center = Target::Machine(forward).rect().center();
        draw_arrow(
            canvas,
            center,
            if forward { IVec2::X } else { IVec2::NEG_X },
            // Модель гостя не меняется.
            if groovebox.pad == GUEST { 'K' } else { ACCENT },
        );
    }

    let middle = glass.min.y + 33;
    let reach = 12.0;
    canvas.fill(rect(left, middle, SCOPE_POINTS as i32, 1), 'K');
    let height = |value: f32| middle - (value * 2.0 * reach).clamp(-reach, reach) as i32;
    for (x, pair) in scene.wave.windows(2).enumerate() {
        let x = left + x as i32;
        let (from, to) = (height(pair[0]), height(pair[1]));
        if from != middle || to != middle {
            canvas.line(IVec2::new(x, from), IVec2::new(x, to), ACCENT);
        }
    }

    let param = groovebox.shown;
    let position = groovebox.position(scene.song, param);
    let y = glass.max.y - 13;
    let (label, value) = match groovebox.shown_note {
        Some(key) => ("НОТА", sounds::note_text(key)),
        None => (
            sounds::label(machine, param),
            sounds::value_text(machine, param, position),
        ),
    };
    canvas.text(IVec2::new(left, y), label, 'l');
    let start = right - font::width(&value);
    canvas.text(IVec2::new(start, y), &value, 'w');

    let bar = rect(left, glass.max.y - 6, right - left, 4);
    canvas.fill(bar, 'K');
    let filled = (bar.width() as f32 * position).round() as i32;
    canvas.fill(rect(bar.min.x, bar.min.y, filled, 4), ACCENT);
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

fn draw_tab(canvas: &mut Canvas, groovebox: &Groovebox, page: Page, tab: IRect) {
    let open = groovebox.page == page;
    canvas.plate(tab, 'k');
    let inside = tab.inflate(-1);
    canvas.fill(inside, if open { 'd' } else { 'z' });
    let color = if open { 'w' } else { 'l' };
    canvas.text_centered(tab.center().x, tab.min.y + 2, page.name(), color);
    if open {
        let line = rect(inside.min.x, inside.max.y - 1, inside.width(), 1);
        canvas.fill(line, ACCENT);
    }
}

fn draw_octave(canvas: &mut Canvas, up: bool, key: IRect) {
    let center = draw_key(canvas, key, REST, false);
    let direction = if up { IVec2::X } else { IVec2::NEG_X };
    draw_arrow(canvas, center, direction, 'l');
}

fn draw_piano_key(
    canvas: &mut Canvas,
    groovebox: &Groovebox,
    scene: &Scene,
    key: usize,
    place: IRect,
) {
    let note = groovebox.piano_start + key as u8;
    let pad = groovebox.pad;
    let under_finger = groovebox.held.iter().any(|h| h.pad == pad && h.key == note);
    let in_step = match scene.step {
        Some(step) if pad != GUEST => scene.song.step(pad, step).keys,
        _ => 0,
    };
    let lit = under_finger || keys_of(in_step).any(|key| key == note);
    let face = match (lit, is_black(key)) {
        (true, _) => (ACCENT, 's'),
        (false, true) => REST,
        (false, false) => ('l', 'w'),
    };
    draw_key(canvas, place, face, under_finger);
    // «До» подписано, чтобы не потеряться в октавах.
    if key.is_multiple_of(12) {
        canvas.text_centered(place.center().x, place.max.y - 10, "ДО", 'k');
    }
}

fn draw_knob(canvas: &mut Canvas, groovebox: &Groovebox, song: &Song, slot: usize, cell: IRect) {
    let param = groovebox.page.params()[slot];
    let center = IVec2::new(cell.center().x, cell.min.y + 14);
    let position = groovebox.position(song, param);
    let open = song.is_open(groovebox.pad);
    for index in 0..ARC {
        let at = index as f32 / (ARC - 1) as f32;
        let lit = open && at <= position + 0.001;
        canvas.dot(around(center, 12.0, at), if lit { ACCENT } else { 'd' });
    }
    canvas.disc(center, 9, 'k');
    canvas.disc(center, 8, 'd');
    canvas.disc(center, 7, 'K');
    let (from, tip) = (around(center, 3.0, position), around(center, 7.0, position));
    canvas.line(from, tip, if open { 'w' } else { 'd' });

    let machine = machine(song, groovebox.pad);
    let color = if groovebox.shown == param {
        ACCENT
    } else {
        'l'
    };
    let label = sounds::label(machine, param);
    canvas.text_centered(center.x, cell.max.y - 6, label, color);
}

fn draw_volume(canvas: &mut Canvas, groovebox: &Groovebox, song: &Song, slot: IRect) {
    canvas.plate(slot, 'k');
    let inside = slot.inflate(-2);
    let position = groovebox.position(song, ParamId::Level);
    let handle = 5;
    let travel = inside.height() - handle;
    let top = inside.max.y - handle - (travel as f32 * position).round() as i32;
    canvas.fill(
        rect(slot.center().x - 1, inside.min.y, 3, inside.height()),
        'K',
    );
    canvas.fill(
        rect(slot.center().x - 1, top, 3, inside.max.y - top),
        ACCENT,
    );
    canvas.fill(rect(inside.min.x, top, inside.width(), handle), 'l');
    canvas.fill(rect(inside.min.x, top + 2, inside.width(), 1), 'k');
}

/// Цвет клавиши и её верхней кромки.
type Face = (char, char);
const REST: Face = ('K', 'd');
/// Включённая или выбранная клавиша.
const ON: Face = ('d', 'm');

/// Плоская клавиша со светлой верхней кромкой. У нажатой кромка гаснет, а рисунок опускается на точку.
fn draw_key(canvas: &mut Canvas, key: IRect, (color, light): Face, pressed: bool) -> IVec2 {
    let inside = key.inflate(-1);
    canvas.plate(key, 'k');
    canvas.fill(inside, color);
    if !pressed {
        canvas.fill(rect(inside.min.x, inside.min.y, inside.width(), 1), light);
    }
    inside.center() + IVec2::Y * i32::from(pressed)
}

/// Кнопка дорожки: название и полоска её цвета, которая вспыхивает на каждой ноте.
fn draw_pad(canvas: &mut Canvas, groovebox: &Groovebox, scene: &Scene, pad: usize, key: IRect) {
    let sound = &SOUNDS[pad];
    let open = scene.song.is_open(pad);
    let chosen = pad == groovebox.pad;
    let ringing = scene.flash && scene.step.is_some_and(|step| scene.song.has(pad, step));
    if chosen {
        canvas.plate(key.inflate(1), ACCENT);
    }
    let (face, text, strip) = match (open, chosen) {
        // Ненайденный звук: тёмная кнопка без цвета.
        (false, _) => (('z', 'K'), 'm', 'K'),
        (true, true) => (ON, 'w', sound.color),
        (true, false) => (REST, 'l', sound.color),
    };
    let center = draw_key(canvas, key, face, false);
    canvas.text_centered(center.x, key.min.y + 7, sound.name, text);
    let strip = if open && ringing { 'w' } else { strip };
    canvas.fill(
        rect(key.min.x + 3, key.max.y - 5, key.width() - 6, 2),
        strip,
    );
}

/// Кнопка гостя: ниже остальных, поэтому без цветной полоски.
fn draw_guest(canvas: &mut Canvas, groovebox: &Groovebox, key: IRect) {
    let chosen = groovebox.pad == GUEST;
    if chosen {
        canvas.plate(key.inflate(1), ACCENT);
    }
    let (face, text) = if chosen { (ON, 'w') } else { (REST, 'l') };
    let center = draw_key(canvas, key, face, false);
    canvas.text_centered(center.x, key.min.y + 3, SOUNDS[GUEST].name, text);
}

fn draw_button(
    canvas: &mut Canvas,
    groovebox: &Groovebox,
    scene: &Scene,
    button: Button,
    key: IRect,
) {
    let on = match button {
        Button::PlayStop => scene.playing,
        Button::Keys => groovebox.piano,
        Button::Record => groovebox.recording,
        _ => false,
    };
    let center = draw_key(canvas, key, if on { ON } else { REST }, on);
    let color = if on { ACCENT } else { 'l' };
    match button {
        Button::PlayStop if scene.playing => {
            canvas.fill(rect(center.x - 5, center.y - 5, 11, 11), color);
        }
        Button::PlayStop => {
            for x in 0..8 {
                let half = 7 - x;
                canvas.fill(
                    rect(center.x - 3 + x, center.y - half, 1, half * 2 + 1),
                    color,
                );
            }
        }
        Button::Slower | Button::Faster => {
            canvas.fill(rect(center.x - 4, center.y, 9, 1), color);
            if button == Button::Faster {
                canvas.fill(rect(center.x, center.y - 4, 1, 9), color);
            }
        }
        Button::Undo => {
            // Отменять нечего — стрелка гаснет.
            let color = if scene.song.can_undo() { color } else { 'd' };
            canvas.stencil(center - IVec2::new(5, 4), &UNDO_PICTURE, color);
        }
        Button::Clear => canvas.stencil(center - IVec2::new(4, 5), &CLEAR_PICTURE, color),
        Button::Keys => canvas.stencil(center - IVec2::new(6, 4), &PIANO_PICTURE, color),
        // Кружок записи красный на любом приборе. Идёт запись — он залит, иначе только обод.
        Button::Record => {
            canvas.disc(center, 4, 'r');
            if !on {
                canvas.disc(center, 2, REST.0);
            }
        }
    }
}

fn draw_focus(canvas: &mut Canvas, focus: &Focus) {
    let color = if focus.holding { ACCENT } else { 'w' };
    let frame = focus.target.rect().inflate(1);
    let (min, max) = (frame.min, frame.max - 1);
    let corners = [min, IVec2::new(max.x, min.y), max, IVec2::new(min.x, max.y)];
    for index in 0..4 {
        canvas.line(corners[index], corners[(index + 1) % 4], color);
    }
}
