use crate::ui::snapshot;
use std::path::Path;

use super::{
    panel::*,
    story::{Extra, Verdict, judge},
    view::{draw, fits},
    *,
};
use crate::{
    phrases::PHRASE_STEPS,
    sequencer::StepAt,
    song::TRACKS,
    ui::{Canvas, font, rect},
};

const STEP: f64 = 1.0 / 6.0;

/// Прогулка без окна и звука: такты идут подряд, и каждый шаг сразу слышен.
struct Game {
    walk: Walk,
    song: Song,
    seconds: f64,
    events: Vec<Event>,
    extras: Vec<Extra>,
}

impl Game {
    fn new() -> Self {
        Self {
            walk: open_walk(None, &mut Song::default()),
            song: Song::default(),
            seconds: 0.0,
            events: Vec::new(),
            extras: Vec::new(),
        }
    }

    fn open(&mut self, place: Place) {
        panel::open(place, &mut self.walk, &mut self.song);
    }

    fn press(&mut self, target: Target) -> Reply {
        panel::press(target, &mut self.walk, &mut self.song)
    }

    fn step(&mut self, step: usize) {
        if step == 0 {
            self.song.start_bar();
        }
        let at = StepAt {
            step,
            seconds: self.seconds,
            bpm: BPM,
            shift: 0,
        };
        self.extras.push(self.walk.send(at, &self.song));
        self.events.extend(self.walk.hear(self.seconds));
        let gains = self.walk.gains();
        self.song.set_gains(gains);
        self.seconds += STEP;
    }

    fn bars(&mut self, count: usize) {
        for _ in 0..count {
            (0..PHRASE_STEPS).for_each(|step| self.step(step));
        }
    }
}

#[test]
fn gate_opens_when_the_same_beat_comes_back() {
    let mut game = Game::new();
    toggle_hit(Place::Gate, 0, &mut game.song);
    game.bars(1);
    assert!(!game.walk.is_done(Place::Gate));
    game.step(0);
    assert!(game.walk.is_done(Place::Gate));
}

#[test]
fn only_answers_in_the_pauses_are_counted() {
    for answer in 0..16 {
        let mut game = Game::new();
        game.open(Place::Arch);
        for lamp in (0..4).filter(|lamp| answer >> lamp & 1 == 1) {
            game.press(Target::Step(lamp * 4));
        }
        // Ответ проверяется, когда такт прозвучал целиком.
        game.bars(1);
        assert!(game.events.is_empty());
        game.step(0);
        let is_right = [0b0010, 0b1000, 0b1010].contains(&answer);
        assert_eq!(judge(answer) == Verdict::Answer, is_right);
        assert_eq!(game.events == [Event::Answered], is_right, "{answer:04b}");
        assert_eq!(game.walk.is_done(Place::Arch), is_right);
    }
}

#[test]
fn answer_changed_in_the_middle_waits_for_a_whole_bar() {
    let mut game = Game::new();
    game.open(Place::Arch);
    (0..5).for_each(|step| game.step(step));
    game.press(Target::Step(4));
    (5..PHRASE_STEPS).for_each(|step| game.step(step));
    game.step(0);
    assert!(game.events.is_empty());
    (1..PHRASE_STEPS).for_each(|step| game.step(step));
    game.step(0);
    assert_eq!(game.events, [Event::Answered]);
    let pecks = game.extras.iter().filter(|extra| extra.peck).count();
    assert_eq!(pecks, 5);
}

#[test]
fn answer_fills_only_empty_steps_of_the_melody() {
    let mut song = Song::default();
    song.open(Place::Arch.sound());
    let own = note(&[67], 2, true);
    song.set_step(4, 4, own);
    story::move_answer(0b1010, &mut song);
    assert_eq!(*song.step(4, 4), own);
    assert_eq!(*song.step(4, 12), note(&[60], 1, true));
    song.undo();
    assert!(!song.has(4, 12) && song.has(4, 4));
}

#[test]
fn string_is_heard_to_its_end() {
    let mut game = Game::new();
    game.open(Place::Alley);
    game.press(Target::String(0, Some(1)));
    assert_eq!(string_of(&game.song, 0), Ok(Some(1)));
    (0..4).for_each(|step| game.step(step));
    assert!(!game.walk.is_done(Place::Alley));
    game.step(4);
    assert!(game.walk.is_done(Place::Alley));
    // Нота из сетки, которой нет среди струн, остаётся целой.
    game.song.set_step(3, 0, note(&[40], 6, true));
    let reply = game.press(Target::String(0, None));
    assert_eq!(reply.go, Some(GameState::Sequencer));
    assert!(game.song.has(3, 0));
}

#[test]
fn two_flowers_together_make_a_chord() {
    let mut game = Game::new();
    game.open(Place::Garden);
    game.press(Target::Flower(0));
    game.bars(1);
    assert!(!game.walk.is_done(Place::Garden));
    game.press(Target::Flower(2));
    game.bars(1);
    assert!(game.walk.is_done(Place::Garden));
    for level in 0..3 {
        game.press(Target::Bright(level));
        assert_eq!(brightness(&game.song), level);
    }
}

#[test]
fn listening_alone_silences_the_rest_from_the_next_bar() {
    let mut game = Game::new();
    toggle_hit(Place::Gate, 0, &mut game.song);
    game.open(Place::Alley);
    game.press(Target::Solo);
    game.bars(2);
    assert!(!game.song.is_heard(0) && game.song.is_heard(3));
    close(&mut game.walk);
    game.bars(2);
    assert!(game.song.is_heard(0) && game.song.has(0, 0));
}

fn full() -> Game {
    let mut game = Game::new();
    for place in Place::ALL {
        game.song.open(place.sound());
        let keys = place.track().home_keys();
        game.song
            .set_step(place.track().index(), 0, note(keys, 1, true));
    }
    game
}

#[test]
fn concert_gathers_the_parts_and_ends_after_eight_bars() {
    let mut game = full();
    game.open(Place::Palace);
    game.walk.concert = Concert::new(&game.song, false);
    let gains = game.walk.gains();
    game.song.set_gains(gains);
    let mut heard = Vec::new();
    for _ in 0..story::BARS {
        assert!(game.events.is_empty());
        game.step(0);
        let tracks = (0..TRACKS).filter(|track| game.song.is_heard(*track));
        heard.push(tracks.collect::<Vec<_>>());
        (1..PHRASE_STEPS).for_each(|step| game.step(step));
    }
    let with_snare = vec![0, 1, 2, 3, 4, 5];
    let without = vec![0, 2, 3, 4, 5];
    assert_eq!(heard[0], [0]);
    assert_eq!(heard[1], [0, 2]);
    assert_eq!(heard[2], [0, 2, 3]);
    assert_eq!(heard[3], [0, 2, 3, 4]);
    assert_eq!(
        heard[4..],
        [without.clone(), with_snare.clone(), without, with_snare]
    );
    assert_eq!(game.events, [Event::Finished]);
    assert!(game.extras.last().unwrap().stop);
    assert_eq!(game.extras.iter().filter(|extra| extra.stop).count(), 1);
}

#[test]
fn concert_plays_what_there_is_and_asks_for_a_beat_when_there_is_nothing() {
    let mut game = Game::new();
    game.open(Place::Palace);
    let reply = game.press(Target::Concert);
    assert!(!reply.concert && game.walk.panel == Some(Place::Gate));
    toggle_hit(Place::Palace, 12, &mut game.song);
    game.open(Place::Palace);
    assert!(game.press(Target::Concert).concert);
}

#[test]
fn variant_changes_only_what_is_heard() {
    let mut game = full();
    game.open(Place::Palace);
    let snare = Track::Snare.index();
    game.bars(2);
    assert!(!game.song.is_heard(snare) && game.song.has(snare, 0));
    game.press(Target::Step(13));
    game.bars(2);
    assert!(game.song.is_heard(snare) && game.walk.variant == story::Variant::B);
}

/// Все виды панели.
fn panels() -> Vec<(String, Game)> {
    let mut all = Vec::new();
    for place in Place::ALL {
        for is_full in [false, true] {
            let mut game = if is_full { full() } else { Game::new() };
            if is_full {
                game.walk.done = [true; 6];
                game.walk.has_card = true;
            }
            game.open(place);
            game.walk.step = Some(4);
            game.walk.idle = 20.0;
            all.push((format!("{place:?}-{is_full}"), game));
        }
    }
    all
}

#[test]
fn everything_on_the_panel_fits_does_not_overlap_and_is_reached_by_arrows() {
    for (name, game) in panels() {
        let place = game.walk.panel.unwrap();
        let all = targets(place, &game.walk, &game.song);
        for (index, target) in all.iter().enumerate() {
            let area = target.rect(place, &game.walk);
            assert!(fits(*target, place, &game.walk), "{name} {target:?}");
            for other in &all[index + 1..] {
                let common = area.intersect(other.rect(place, &game.walk));
                assert!(common.is_empty(), "{name} {target:?} {other:?}");
            }
        }
        let mut seen = vec![game.walk.focus];
        let mut index = 0;
        while index < seen.len() {
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let next = neighbor(seen[index], way, place, &game.walk, &game.song);
                if !seen.contains(&next) {
                    seen.push(next);
                }
            }
            index += 1;
        }
        assert_eq!(seen.len(), all.len(), "{name}");
    }
}

#[test]
fn words_are_in_the_font_and_fit_the_panel() {
    for place in Place::ALL {
        for text in place.words().into_iter().chain([place.name()]) {
            assert!(text.chars().all(font::is_known), "{text}");
            assert!(font::width(text) <= PANEL.width() - 16, "{text}");
        }
    }
}

#[test]
fn unfinished_walk_continues_where_it_was_left() {
    let mut game = full();
    game.walk.finish(Place::Gate);
    game.walk.finish(Place::Alley);
    game.walk.answer = 0b0100;
    let progress = Progress::new(&game.walk, &game.song, 3);
    let mut song = Song::default();
    let walk = open_walk(Some(&progress), &mut song);
    assert_eq!(walk.next(), Some(Place::Ring));
    assert_eq!(walk.answer, 0b0100);
    assert_eq!(story::resume_at(&walk.done), Place::Alley.stand());
    assert_eq!(song.sheet(), game.song.sheet());
}

/// `cargo test save_scene_pictures -- --ignored`: панели и предметы в `target/scene/`.
#[test]
#[ignore = "пишет файлы"]
fn save_scene_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/scene");
    std::fs::create_dir_all(&folder).unwrap();
    let pictures: Vec<_> = (0..)
        .zip(panels())
        .map(|(index, (_, game))| {
            let picture = draw(&game.walk, &game.song, 3);
            let corner = IVec2::new(10 + index % 2 * 315, 4 + index / 2 * 92);
            let from = picture.area().min;
            picture.moved(corner - from)
        })
        .collect();
    snapshot::save("scene/panels", rect(0, 0, 640, 6 * 92), '2', &pictures);
    let mut sheet = Canvas::new(rect(0, 0, 9 * 36, 3 * 36));
    sheet.fill(sheet.area(), '2');
    for (index, picture) in things::all_pictures().into_iter().enumerate() {
        let index = index as i32;
        let corner = IVec2::new(index % 9, index / 9) * 36 + 2;
        sheet.paste(corner, &picture.into_sheet());
    }
    save(&folder.join("things.ppm"), sheet);
}

fn save(path: &Path, canvas: Canvas) {
    let size = canvas.area().size();
    let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
    let sheet = canvas.into_sheet();
    file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
    std::fs::write(path, file).unwrap();
}
