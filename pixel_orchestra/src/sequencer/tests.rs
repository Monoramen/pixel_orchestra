use super::*;
use crate::synth::Source;

const CELL: Target = Target::Cell { track: 1, step: 2 };
const BROOM: Target = Target::Button(Button::ClearOrNo);
const UNDO: Target = Target::Button(Button::UndoOrYes);
const LEAD: usize = Track::Lead as usize;

/// Сетка вместе со всем, что ей нужно, без окна и звука.
struct Desk {
    sequencer: Sequencer,
    song: Song,
    backpack: Backpack,
    phrases: Phrases,
}

impl Desk {
    fn new(song: Song) -> Self {
        Self {
            sequencer: Sequencer::default(),
            song,
            backpack: Backpack::default(),
            phrases: Phrases::built_in(),
        }
    }

    /// Открыты восемь высот первого синта.
    fn with_notes() -> Self {
        let mut desk = Self::new(Song::all_open());
        desk.click(Target::Track(LEAD));
        desk
    }

    fn press(&mut self, target: Target) -> Option<Heard> {
        let finds = Finds {
            backpack: &self.backpack,
            phrases: &self.phrases,
        };
        self.sequencer.press(target, &mut self.song, finds, 0.0)
    }

    fn click(&mut self, target: Target) -> Option<Heard> {
        let heard = self.press(target);
        self.sequencer.release(&mut self.song);
        heard
    }

    /// Нажать в одной клетке, провести через остальные и отпустить.
    fn pull(&mut self, rung: usize, steps: &[usize]) {
        self.press(note(rung, steps[0]));
        for step in steps {
            self.sequencer.pull(*step, &mut self.song);
        }
        self.sequencer.release(&mut self.song);
    }

    fn paint(&mut self, track: usize, step: usize) -> Option<Heard> {
        self.sequencer.paint(track, step, &mut self.song)
    }

    fn count(&self, track: usize) -> usize {
        (0..LOOP_STEPS)
            .filter(|step| self.song.has(track, *step))
            .count()
    }

    /// Длина ноты, которая начинается в этой клетке.
    fn length(&self, rung: usize, step: usize) -> Option<usize> {
        let note = self.song.visible_note(LEAD, rung, step);
        note.map(|(_, length)| length)
    }
}

fn note(rung: usize, step: usize) -> Target {
    Target::Note { rung, step }
}

#[test]
fn only_open_tracks_can_be_changed() {
    let mut desk = Desk::new(Song::default());
    desk.song.open(Track::Kick.first_sound_index());
    assert_eq!(desk.click(CELL), None);
    assert_eq!(desk.click(Target::Track(1)), None);
    assert_eq!(desk.click(Target::Track(LEAD)), None);
    assert_eq!(desk.sequencer.view, View::Tracks);
    assert!(desk.song.is_empty() && !desk.song.can_undo());

    // Движение с зажатой кнопкой тоже не заходит на закрытую дорожку.
    let first = Target::Cell { track: 0, step: 2 };
    assert_eq!(desk.press(first), Some(Heard::track(0)));
    assert_eq!(desk.paint(1, 2), None);
    assert!(!desk.song.has(1, 2));

    desk.song.open(Track::Snare.first_sound_index());
    assert_eq!(desk.click(CELL), Some(Heard::track(1)));
}

#[test]
fn melody_row_opens_its_notes_and_changes_nothing() {
    let mut desk = Desk::new(Song::all_open());
    for target in [
        Target::Track(LEAD),
        Target::Cell {
            track: LEAD,
            step: 3,
        },
    ] {
        desk.click(target);
        assert_eq!(desk.sequencer.view, View::Notes);
        assert_eq!(desk.sequencer.track, LEAD);
        desk.click(Target::Button(Button::Done));
        assert_eq!(desk.sequencer.view, View::Tracks);
    }
    assert!(desk.song.is_empty() && !desk.song.can_undo());
}

#[test]
fn click_places_and_plays_second_click_removes_silently() {
    let mut desk = Desk::new(Song::all_open());
    assert_eq!(desk.click(CELL), Some(Heard::track(1)));
    assert!(desk.song.has(1, 2));
    assert_eq!(desk.click(CELL), None);
    assert!(desk.song.is_empty());
}

#[test]
fn dragging_only_adds_and_is_undone_at_once() {
    let mut desk = Desk::new(Song::all_open());
    desk.song.set_step(0, 1, hit());
    desk.press(Target::Cell { track: 0, step: 0 });
    assert_eq!(desk.paint(0, 1), None);
    assert_eq!(desk.paint(0, 2), Some(Heard::track(0)));
    desk.sequencer.release(&mut desk.song);
    assert_eq!(desk.paint(0, 3), None);
    assert_eq!(desk.count(0), 3);

    desk.click(UNDO);
    assert_eq!(desk.count(0), 1);
}

#[test]
fn clearing_needs_an_answer_and_can_be_undone() {
    let mut desk = Desk::new(Song::all_open());
    desk.click(CELL);

    // Двойное нажатие по метле — это «нет».
    desk.click(BROOM);
    desk.click(BROOM);
    assert!(desk.song.has(1, 2));

    desk.click(BROOM);
    desk.click(UNDO);
    assert!(desk.song.is_empty());
    desk.click(UNDO);
    assert!(desk.song.has(1, 2));
}

#[test]
fn empty_grid_is_cleared_without_questions() {
    let mut desk = Desk::new(Song::default());
    desk.click(BROOM);
    assert!(!desk.sequencer.confirming_clear);
}

#[test]
fn note_is_placed_heard_and_removed_by_any_of_its_cells() {
    let mut desk = Desk::with_notes();
    let heard = desk.click(note(3, 4)).unwrap();
    assert_eq!((heard.track, heard.keys), (LEAD, chord(&[67])));
    desk.pull(3, &[4, 5, 6, 7]);
    assert_eq!(desk.length(3, 4), Some(4));
    assert_eq!(desk.click(note(3, 6)), None);
    assert_eq!(desk.count(LEAD), 0);
    desk.click(UNDO);
    assert_eq!(desk.length(3, 4), Some(4));
}

#[test]
fn new_note_and_its_length_are_undone_together() {
    let mut desk = Desk::with_notes();
    desk.pull(2, &[13, 14, 15]);
    assert_eq!(desk.length(2, 13), Some(3));
    desk.click(UNDO);
    assert!(desk.song.is_empty() && !desk.song.can_undo());
}

#[test]
fn pulling_back_shortens_and_never_removes() {
    let mut desk = Desk::with_notes();
    desk.pull(2, &[4, 9]);
    // Взяли за хвост и вернули ближе к началу, а потом и левее него.
    desk.pull(2, &[9, 6]);
    assert_eq!(desk.length(2, 4), Some(3));
    desk.pull(2, &[6, 0]);
    assert_eq!(desk.length(2, 4), Some(1));
    desk.click(UNDO);
    assert_eq!(desk.length(2, 4), Some(3));
    // Увели и вернули на то же место: это не щелчок, нота остаётся.
    desk.pull(2, &[4, 8, 4]);
    assert_eq!(desk.length(2, 4), Some(1));
}

#[test]
fn keys_stretch_the_note_until_the_next_one() {
    let mut desk = Desk::with_notes();
    desk.click(note(1, 0));
    desk.click(note(1, 3));
    let stretch = |desk: &mut Desk, longer| {
        let Desk {
            sequencer, song, ..
        } = desk;
        sequencer.stretch(note(1, 0), longer, song);
    };
    for expected in [2, 3, 3] {
        stretch(&mut desk, true);
        assert_eq!(desk.length(1, 0), Some(expected));
    }
    // Упёршаяся нота лишней отмены не оставляет.
    desk.click(UNDO);
    assert_eq!(desk.length(1, 0), Some(2));
    for expected in [1, 1] {
        stretch(&mut desk, false);
        assert_eq!(desk.length(1, 0), Some(expected));
    }
}

#[test]
fn loudness_changes_from_any_cell_of_the_note() {
    let mut desk = Desk::with_notes();
    desk.pull(5, &[8, 10]);
    let Desk {
        sequencer, song, ..
    } = &mut desk;
    let heard = sequencer.toggle_loud(note(5, 10), song).unwrap();
    assert!(!heard.loud && !song.step(LEAD, 8).loud);
    assert_eq!(sequencer.toggle_loud(note(4, 10), song), None);
    song.undo();
    assert!(song.step(LEAD, 8).loud);

    // У ударных так же, прямо на дорожке.
    desk.click(Target::Button(Button::Done));
    desk.click(CELL);
    let Desk {
        sequencer, song, ..
    } = &mut desk;
    assert!(!sequencer.toggle_loud(CELL, song).unwrap().loud);
}

#[test]
fn pocket_puts_only_found_cards_and_turns_pages() {
    let [synth, guitar] = ["synth", "electric_guitar"].map(|id| Source::find(id).unwrap());
    let mut desk = Desk::with_notes();
    desk.backpack.add(synth, 0);
    desk.backpack.add(guitar, 2);
    let page = |forward| Target::Page { forward };
    assert_eq!(desk.sequencer.pocket(&desk.song), synth);

    assert_eq!(desk.click(Target::Card(2)), None);
    assert!(desk.song.is_empty() && !desk.song.can_undo());
    desk.click(Target::Card(0));
    let before = desk.count(LEAD);
    assert!(before > 0);

    desk.click(page(false));
    assert_eq!(desk.sequencer.pocket(&desk.song), synth, "левее никого");
    desk.click(page(true));
    desk.click(page(true));
    assert_eq!(desk.sequencer.pocket(&desk.song), guitar);
    assert_eq!(desk.click(Target::Card(2)), Some(Heard::track(LEAD)));
    assert_eq!(desk.song.source(LEAD), Some(SOURCES[guitar].sound()));

    desk.click(UNDO);
    assert_eq!(desk.song.source(LEAD), Some(SOURCES[synth].sound()));
    assert_eq!(desk.count(LEAD), before);

    // Поверх играющей музыки звук карточки не повторяется.
    desk.sequencer.play(0.0);
    assert_eq!(desk.click(Target::Card(2)), None);
    assert_eq!(desk.song.source(LEAD), Some(SOURCES[guitar].sound()));

    // У другой дорожки карман начинается с её источника.
    desk.click(Target::Button(Button::Done));
    desk.click(Target::Track(0));
    assert_eq!(desk.sequencer.pocket(&desk.song), 0);
}

#[test]
fn opened_grid_shows_a_found_track() {
    let mut desk = Desk::new(Song::default());
    desk.song.open(Track::Bass.first_sound_index());
    desk.sequencer.open(&desk.song);
    assert_eq!(desk.sequencer.track, Track::Bass.index());
    assert_eq!(desk.sequencer.view, View::Tracks);
    desk.click(Target::Track(Track::Bass.index()));
    desk.sequencer.close();
    assert_eq!(desk.sequencer.view, View::Tracks);
}

#[test]
fn instrument_in_the_pocket_changes_the_sound_but_not_the_notes() {
    let mut desk = Desk::with_notes();
    desk.click(note(3, 4));
    let [synth, guitar] = ["synth", "electric_guitar"].map(|id| Source::find(id).unwrap());
    let source = |desk: &Desk| desk.song.source(LEAD).unwrap();
    let start = source(&desk);
    // Второй ещё не найден: ни щелчок, ни его страница ничего не меняют.
    assert_eq!(desk.click(Target::Instrument), None);
    desk.click(Target::Page { forward: true });
    assert_eq!(desk.click(Target::Instrument), None);
    assert_eq!(source(&desk), start);

    // Найденный ставится со своей страницы, а дальше они сменяют друг друга.
    desk.backpack.add(guitar, 0);
    desk.backpack.add(synth, 0);
    assert_eq!(desk.click(Target::Instrument), Some(Heard::track(LEAD)));
    assert_eq!(source(&desk), SOURCES[guitar].sound());
    assert_eq!(desk.count(LEAD), 1);
    desk.click(Target::Instrument);
    assert_eq!(source(&desk), start);
    desk.click(UNDO);
    assert_eq!(source(&desk), SOURCES[guitar].sound());
}
