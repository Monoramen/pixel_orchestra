//! Клетка, нота и карточка. Они одинаковы в сетке, кармане, мире и приборе.
//! Цвет — это нота, форма — это дорожка. Тихая нота ниже ростом, звучащая белеет и приподнята.

use bevy::math::{IRect, IVec2};

use super::{Canvas, font, rect};
use crate::{
    phrases::{PHRASE_STEPS, Phrase, RUNGS, keys_of, rung},
    sequencer::STEPS_PER_BEAT,
    song::Song,
    synth::bank::Track,
};

/// Тень, основа, свет и блик каждой ноты от «до» до «си».
const NOTES: [[char; 4]; 7] = [
    ['R', 'r', 'o', 'p'],
    ['r', 'o', 'Y', 's'],
    ['Y', 'y', 's', 'w'],
    ['G', 'g', 'j', 's'],
    ['u', 'c', 'C', 'w'],
    ['U', 'u', 'c', 'C'],
    ['v', 'P', 'p', 's'],
];

pub const CARD_SIZE: IVec2 = IVec2::new(35, 22);

/// На сколько точек приподнята звучащая нота.
const LIFT: i32 = 2;
/// Тень, основа, свет и блик ноты, которой нет среди восьми высот.
const FOREIGN: [char; 4] = ['d', 'm', 'l', 'w'];
const NAMES: [&str; 7] = ["ДО", "РЕ", "МИ", "ФА", "СОЛЬ", "ЛЯ", "СИ"];
/// Соседние доли на карточке.
const CARD_BEATS: [char; 2] = ['K', 'z'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLook {
    /// Доли чередуются: первая и третья темнее, вторая и четвёртая светлее.
    Gray,
    Blue,
    /// Колонка, которая звучит сейчас.
    Current,
    /// Дорожку ещё не открыли.
    Closed,
}

impl CellLook {
    /// Клетка открытой дорожки. `current` — шаг, который слышен сейчас.
    pub fn open(step: usize, current: Option<usize>) -> Self {
        if current == Some(step) {
            Self::Current
        } else if (step / STEPS_PER_BEAT).is_multiple_of(2) {
            Self::Gray
        } else {
            Self::Blue
        }
    }
}

pub fn cell(canvas: &mut Canvas, area: IRect, look: CellLook) {
    let color = match look {
        CellLook::Gray => '△',
        CellLook::Blue => '▄',
        CellLook::Current => '▅',
        CellLook::Closed => '▁',
    };
    canvas.fill(area, color);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteLook {
    pub loud: bool,
    pub ringing: bool,
}

#[derive(Clone, Copy)]
struct Colors {
    top: char,
    body: char,
    bottom: char,
}

const GOLD: Colors = Colors {
    top: 's',
    body: 'Y',
    bottom: 'b',
};
const GOLD_RAMP: [char; 4] = ['b', 'Y', 's', 'w'];
const RINGING: Colors = Colors {
    top: 'w',
    body: 'w',
    bottom: 'Y',
};

fn draw_body(canvas: &mut Canvas, area: IRect, colors: Colors) {
    canvas.fill(area, colors.body);
    if area.height() > 1 {
        canvas.fill(rect(area.min.x, area.min.y, area.width(), 1), colors.top);
        let bottom = area.max.y - 1;
        canvas.fill(rect(area.min.x, bottom, area.width(), 1), colors.bottom);
    }
}

/// Нота ударных в клетке. Бочка — большой квадрат, малый — две полоски, хэт — маленький квадрат.
fn hit(canvas: &mut Canvas, cell: IRect, drum: Track, look: NoteLook) {
    let parts: &[IRect] = match (drum, look.loud) {
        (Track::Snare, true) => &[rect(3, 4, 8, 3), rect(3, 9, 8, 3)],
        (Track::Snare, false) => &[rect(3, 9, 8, 3)],
        (Track::Hat, true) => &[rect(5, 6, 4, 4)],
        (Track::Hat, false) => &[rect(5, 8, 4, 2)],
        (_, true) => &[rect(3, 4, 8, 8)],
        (_, false) => &[rect(3, 8, 8, 4)],
    };
    let corner = cell.min - IVec2::Y * if look.ringing { LIFT } else { 0 };
    let colors = if look.ringing { RINGING } else { GOLD };
    for part in parts {
        let part = IRect::from_corners(part.min + corner, part.max + corner);
        canvas.plate(part.inflate(1), 'k');
        draw_body(canvas, part, colors);
    }
}

/// Нота баса или синта.
#[derive(Debug, Clone, Copy)]
struct Tone {
    /// Одна из восьми высот, снизу вверх.
    pub rung: usize,
    /// Правый край последней клетки, до которой тянется нота.
    pub right: i32,
    /// Тень, основа, свет и блик.
    pub ramp: [char; 4],
}

/// Ступени цвета клавиши. `pitch` — она же со сдвигами звука и местности: цвет показывает то, что слышно.
/// Нота мимо восьми высот серая.
pub fn ramp(track: Track, key: u8, pitch: u8) -> [char; 4] {
    if rung(track, key).1 {
        pitch_ramp(pitch)
    } else {
        FOREIGN
    }
}

/// Ступени цвета там, где нота стоит на своей настоящей высоте. Серые только чёрные клавиши.
pub fn pitch_ramp(pitch: u8) -> [char; 4] {
    note_of(pitch).map_or(FOREIGN, |note| NOTES[note])
}

/// Место ноты в `NOTES`. У чёрных клавиш его нет.
fn note_of(pitch: u8) -> Option<usize> {
    [0, 2, 4, 5, 7, 9, 11]
        .iter()
        .position(|note| pitch % 12 == *note)
}

fn tone_colors(ramp: [char; 4], ringing: bool) -> Colors {
    let [bottom, body, top, _] = ramp;
    if ringing {
        RINGING
    } else {
        Colors { top, body, bottom }
    }
}

/// Аккорд, который начинается в клетке. Ноты идут снизу вверх.
fn tones(canvas: &mut Canvas, cell: IRect, tones: &[Tone], look: NoteLook) {
    let mut above = cell.max.y;
    let bars: Vec<_> = tones
        .iter()
        .map(|tone| {
            // Восемь высот на двенадцать точек: соседние ноты аккорда раздвигаем, чтобы не слиплись.
            let height = (tone.rung as i32 * 11 + 3) / 7;
            let top = (cell.min.y + 13 - height).min(above - 2);
            above = top;
            let lift = if look.ringing { LIFT } else { 0 };
            let left = cell.min.x + 2;
            // Тихая нота короче снизу вверх: её низ на месте.
            let (top, height) = if look.loud { (top, 2) } else { (top + 1, 1) };
            let area = rect(left, top - lift, tone.right - 2 - left, height);
            (area, tone_colors(tone.ramp, look.ringing))
        })
        .collect();
    // Сначала все контуры, иначе верхняя нота закрасит край нижней.
    for (area, _) in &bars {
        canvas.plate(area.inflate(1), 'k');
    }
    for (area, colors) in bars {
        draw_body(canvas, area, colors);
    }
}

/// Всё, что звучит в одном шаге дорожки. `area` — клетка шага, 13×16: длинные ноты тянутся в соседние.
pub fn step_notes(
    canvas: &mut Canvas,
    song: &Song,
    track: usize,
    step: usize,
    ringing: bool,
    area: impl Fn(usize) -> IRect,
) {
    if !song.has(track, step) {
        return;
    }
    let note = song.step(track, step);
    let look = NoteLook {
        loud: note.loud,
        ringing,
    };
    let kind = Track::ALL[track];
    if kind.is_drum() {
        hit(canvas, area(step), kind, look);
        return;
    }
    let mut chord: Vec<Tone> = Vec::new();
    for key in keys_of(note.keys) {
        let last = (step + song.held_steps(track, step, key).max(1) - 1).min(PHRASE_STEPS - 1);
        let (rung, exact) = rung(kind, key);
        let tone = Tone {
            rung,
            right: area(last).max.x,
            ramp: ramp(kind, key, song.pitch(track, key)),
        };
        // На одной высоте видна одна нота, и своя важнее чужой.
        match chord.last_mut().filter(|below| below.rung == rung) {
            Some(below) if exact => *below = tone,
            Some(_) => {}
            None => chord.push(tone),
        }
    }
    tones(canvas, area(step), &chord, look);
}

/// Нота на своей высоте: занимает клетки целиком, до правого края последней.
pub fn bar(canvas: &mut Canvas, area: IRect, ramp: [char; 4], look: NoteLook) {
    let mut area = area.inflate(-1);
    if !look.loud {
        area.min.y = area.center().y;
    }
    if look.ringing {
        area = IRect::from_corners(area.min - IVec2::Y * LIFT, area.max - IVec2::Y * LIFT);
    }
    canvas.plate(area.inflate(1), 'k');
    draw_body(canvas, area, tone_colors(ramp, look.ringing));
}

/// Имя ноты, которую на самом деле слышно, на плитке её цвета.
pub fn note_name(canvas: &mut Canvas, area: IRect, pitch: u8) {
    let note = note_of(pitch);
    let ramp = note.map_or(FOREIGN, |note| NOTES[note]);
    canvas.plate(area, 'k');
    draw_body(canvas, area.inflate(-1), tone_colors(ramp, false));
    if let Some(note) = note {
        let middle = area.min.y + (area.height() - font::HEIGHT) / 2;
        canvas.text_centered(area.center().x, middle, NAMES[note], 'k');
    }
}

/// Карточка, которую ещё можно найти.
pub fn empty_card(canvas: &mut Canvas, area: IRect) {
    canvas.plate(area, 'k');
    canvas.fill(area.inflate(-1), 'z');
}

/// Карточка: точная копия такта, 16 колонок и 8 высот по 2 точки. `pitch` — клавиша со сдвигами звука.
pub fn card(
    canvas: &mut Canvas,
    corner: IVec2,
    track: Track,
    phrase: &Phrase,
    pitch: impl Fn(u8) -> u8,
    chosen: bool,
) {
    let area = IRect::from_corners(corner, corner + CARD_SIZE);
    if chosen {
        canvas.plate(area.inflate(1), 'y');
    }
    canvas.plate(area, 'k');
    let inside = area.inflate(-1);
    for x in 0..inside.width() {
        let beat = CARD_BEATS[(x / 8 % 2) as usize];
        canvas.fill(
            rect(inside.min.x + x, inside.min.y, 1, inside.height()),
            beat,
        );
    }
    for CardNote { area, ramp, .. } in card_notes(track, phrase, pitch) {
        let area = IRect::from_corners(corner + area.min, corner + area.max);
        canvas.fill(area, ramp[1]);
    }
}

/// Нота на карточке.
pub struct CardNote {
    pub step: usize,
    /// Место относительно угла карточки.
    pub area: IRect,
    /// Тень, основа, свет и блик.
    pub ramp: [char; 4],
}

/// Все ноты карточки по порядку шагов.
pub fn card_notes(track: Track, phrase: &Phrase, pitch: impl Fn(u8) -> u8) -> Vec<CardNote> {
    let mut notes = Vec::new();
    for (index, step) in phrase.steps.iter().enumerate() {
        let x = step_x(index);
        if track.is_drum() {
            if step.keys != 0 {
                let height = if step.loud { 10 } else { 5 };
                // Удары подряд тоньше, иначе они сливаются в одно пятно.
                let next = phrase.steps.get(index + 1);
                let width = if next.is_some_and(|next| next.keys != 0) {
                    1
                } else {
                    2
                };
                notes.push(CardNote {
                    step: index,
                    area: rect(x, 16 - height, width, height),
                    ramp: GOLD_RAMP,
                });
            }
            continue;
        }
        let length = usize::from(step.length).min(PHRASE_STEPS - index) as i32;
        for key in keys_of(step.keys) {
            let (rung, _) = rung(track, key);
            let y = 4 + 2 * (RUNGS.len() - 1 - rung) as i32;
            notes.push(CardNote {
                step: index,
                // Между длинными нотами остаётся точка, чтобы было видно начало каждой.
                area: rect(x, y, (2 * length - 1).max(2), 2),
                ramp: ramp(track, key, pitch(key)),
            });
        }
    }
    notes
}

/// Колонка шага относительно угла карточки.
fn step_x(step: usize) -> i32 {
    2 + 2 * step as i32
}

/// Шаг, который сейчас бежит по карточке: светлая колонка.
pub fn card_step(canvas: &mut Canvas, corner: IVec2, step: usize) {
    for x in 0..2 {
        for y in 1..CARD_SIZE.y - 1 {
            canvas.blend(corner + IVec2::new(step_x(step) + x, y), 'w', 0.5);
        }
    }
}

/// Нота, которая летит сама по себе.
pub fn flying_note(canvas: &mut Canvas, center: IVec2, ramp: [char; 4]) {
    let body = rect(center.x - 2, center.y - 1, 4, 3);
    canvas.plate(body.inflate(1), 'k');
    draw_body(canvas, body, tone_colors(ramp, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrases::Phrases;

    const CELL: IRect = rect(0, 4, 14, 16);

    /// Какие точки пустой клетки закрывает нота. Цвет не важен.
    fn shape(track: Track, loud: bool, ringing: bool) -> Vec<bool> {
        let look = NoteLook { loud, ringing };
        // Клетка залита цветом, которого нет ни у одной ноты.
        let mut canvas = Canvas::new(rect(0, 0, 14, 20));
        canvas.fill(canvas.area(), 'e');
        let empty = canvas.rgba.clone();
        if track.is_drum() {
            hit(&mut canvas, CELL, track, look);
        } else {
            let tone = Tone {
                rung: 3,
                right: CELL.max.x,
                ramp: NOTES[4],
            };
            tones(&mut canvas, CELL, &[tone], look);
        }
        let dots = canvas.rgba.chunks(4).zip(empty.chunks(4));
        dots.map(|(now, before)| now != before).collect()
    }

    #[test]
    fn loud_quiet_and_ringing_differ_without_color() {
        for track in Track::ALL {
            let looks = [(true, false), (false, false), (true, true), (false, true)];
            let shapes = looks.map(|(loud, ringing)| shape(track, loud, ringing));
            for (index, one) in shapes.iter().enumerate() {
                assert!(one.contains(&true));
                assert!(!shapes[index + 1..].contains(one), "{track:?}");
            }
            let dots = |shape: &[bool]| shape.iter().filter(|dot| **dot).count();
            assert!(dots(&shapes[0]) > dots(&shapes[1]), "тихая ниже: {track:?}");
        }
    }

    #[test]
    fn bars_differ_without_color_too() {
        let shape = |loud, ringing| {
            let mut canvas = Canvas::new(rect(0, 0, 14, 20));
            bar(&mut canvas, CELL, NOTES[4], NoteLook { loud, ringing });
            let dots = canvas.rgba.chunks(4).map(|dot| dot[3] > 0);
            dots.collect::<Vec<_>>()
        };
        let looks = [(true, false), (false, false), (true, true), (false, true)];
        let shapes = looks.map(|(loud, ringing)| shape(loud, ringing));
        for (index, one) in shapes.iter().enumerate() {
            assert!(!shapes[index + 1..].contains(one));
        }
    }

    #[test]
    fn every_note_name_fits_its_tile() {
        for name in NAMES {
            assert!(font::width(name) <= 21 - 4, "{name}");
        }
    }

    #[test]
    fn drums_differ_in_shape() {
        let [kick, snare, hat] =
            [Track::Kick, Track::Snare, Track::Hat].map(|track| shape(track, true, false));
        assert!(kick != snare && snare != hat && kick != hat);
    }

    #[test]
    fn every_note_of_a_chord_is_visible_inside_the_cell() {
        let chords: [&[usize]; 5] = [
            &[0, 2, 3],
            &[1, 3, 4],
            &[3, 5, 7],
            &[5, 6, 7],
            &[0, 1, 2, 3, 4, 5, 6],
        ];
        for chord in chords {
            let mut canvas = Canvas::new(CELL);
            let notes: Vec<_> = chord
                .iter()
                .enumerate()
                .map(|(index, rung)| Tone {
                    rung: *rung,
                    right: CELL.max.x,
                    ramp: NOTES[index],
                })
                .collect();
            let look = NoteLook {
                loud: true,
                ringing: false,
            };
            tones(&mut canvas, CELL, &notes, look);
            // У каждой ноты видны обе строки: ни соседняя нота, ни край клетки их не закрыли.
            let column = 7;
            let filled = (0..16)
                .map(|y| &canvas.rgba[(y * 14 + column) * 4..][..4])
                .filter(|dot| dot[3] > 0 && **dot != crate::art::palette::rgba('k').unwrap())
                .count();
            assert_eq!(filled, chord.len() * 2, "{chord:?}");
        }
    }

    #[test]
    fn color_follows_the_sound_and_foreign_notes_are_gray() {
        // «До» фразы на пляже звучит как «соль».
        assert_eq!(ramp(Track::Lead, 60, 60), NOTES[0]);
        assert_eq!(ramp(Track::Lead, 60, 55), NOTES[4]);
        // Чёрная клавиша, «фа» и слишком высокое «до».
        for key in [61, 65, 84] {
            assert_eq!(ramp(Track::Lead, key, key), FOREIGN);
        }
    }

    #[test]
    fn cards_of_one_track_look_different() {
        let phrases = Phrases::built_in();
        for track in Track::ALL {
            let cards: Vec<_> = phrases
                .of(track)
                .iter()
                .map(|phrase| {
                    let mut canvas = Canvas::new(IRect::from_corners(IVec2::ZERO, CARD_SIZE));
                    card(&mut canvas, IVec2::ZERO, track, phrase, |key| key, false);
                    canvas.rgba
                })
                .collect();
            for (index, one) in cards.iter().enumerate() {
                assert!(!cards[index + 1..].contains(one), "{track:?} {index}");
            }
        }
    }
}
