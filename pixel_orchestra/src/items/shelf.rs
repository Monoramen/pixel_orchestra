//! Полка находок. У гитары своё место, хотя дорожку она делит с синтезатором.
//! Здесь же рисуются карточка над источником и полёт её нот на полку.

use bevy::{math::IRect, prelude::*};

use super::{
    Backpack,
    flight::{Flight, on_the_way},
    motion::{SHELF_LIFT, note_lift},
    progress::{GOAL, Goal, draw_goal},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet},
    camera::{CameraFollow, Corner, Screen, UI_SIZE, UiCamera, WorldCamera},
    scene::Walk,
    sequencer::Sequencer,
    song::{Beats, Song, TRACKS},
    state::GameState,
    synth::{SOURCES, bank::Track, track_icon},
    ui::{
        CARD_SIZE, Canvas, UI_Z, card, card_notes, card_step, draw_icon, flying_note, icon_sheet,
        panel, picture, rect, repaint,
    },
};

/// Пояс внизу экрана, над рядом кнопок.
const PANEL: IRect = rect(83, 133, 154, 27);
const GUITAR: usize = TRACKS;

/// Карточки, которые висят над источниками или летят на полку.
#[derive(Resource, Default)]
pub struct Flights(pub Vec<Flight>);

#[derive(Component)]
struct Hud;

#[derive(Component)]
struct ShelfPicture;

/// Плашка цели в левом верхнем углу.
#[derive(Component)]
struct GoalPicture;

/// Прозрачная картинка во всё окно для карточек и нот. Без них скрыта.
#[derive(Component)]
struct AirPicture;

/// То, из чего рисуется каждый кадр и что не меняется.
#[derive(Resource)]
struct Stage {
    /// Пустая полка.
    glass: Canvas,
    icons: PixelSheet,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        Self {
            glass: empty_shelf(1),
            icons,
        }
    }

    /// Пустая полка меняется только вместе с размером окна.
    fn fit(&mut self, unit: i32) {
        if self.glass.unit() != unit {
            self.glass = empty_shelf(unit);
        }
    }
}

fn empty_shelf(unit: i32) -> Canvas {
    let mut glass = Canvas::dense(PANEL, unit);
    panel(&mut glass, PANEL);
    glass
}

pub struct ShelfPlugin;

impl Plugin for ShelfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flights>()
            .init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_hud)
            .add_systems(OnEnter(GameState::Explore), show_hud)
            .add_systems(OnExit(GameState::Explore), hide_hud)
            // Пока открыта сетка или прибор, карточка ждёт: иначе полёта никто не увидит.
            .add_systems(
                PostUpdate,
                (move_flights, redraw_shelf, redraw_goal, redraw_air)
                    .chain()
                    .run_if(in_state(GameState::Explore))
                    .after(CameraFollow),
            );
    }
}

fn slot(index: usize) -> IRect {
    rect(87 + 21 * index as i32, 137, 20, 19)
}

fn destination(flight: &Flight) -> usize {
    if SOURCES[flight.source].icon == Icon::Guitar {
        GUITAR
    } else {
        flight.track().index()
    }
}

fn spawn_hud(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let stage = Stage::new(icon_sheet(&art, &images));
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn((Hud, Transform::from_xyz(0.0, 0.0, UI_Z), Visibility::Hidden))
            .with_children(|hud| {
                let shelf = picture(&mut images, stage.glass.clone(), 0.0);
                hud.spawn(Corner::Bottom).with_child((ShelfPicture, shelf));
                let goal = picture(&mut images, Canvas::new(GOAL), 0.0);
                hud.spawn(Corner::TopLeft).with_child((GoalPicture, goal));
                let air = picture(&mut images, Canvas::new(Screen::default().area()), 0.3);
                hud.spawn((AirPicture, air, Visibility::Hidden));
            });
    });
    commands.insert_resource(stage);
}

fn show_hud(mut hud: Single<&mut Visibility, With<Hud>>) {
    **hud = Visibility::Inherited;
}

fn hide_hud(mut hud: Single<&mut Visibility, With<Hud>>) {
    **hud = Visibility::Hidden;
}

fn move_flights(time: Res<Time>, mut flights: ResMut<Flights>) {
    if flights.0.is_empty() {
        return;
    }
    for flight in &mut flights.0 {
        flight.age += time.delta_secs();
    }
    flights.0.retain(|flight| !flight.is_over());
}

#[derive(Default)]
struct Milestone {
    last: Option<Goal>,
    seconds: f32,
}

fn redraw_shelf(
    bag: Res<Backpack>,
    (screen, mut stage): (Res<Screen>, ResMut<Stage>),
    song: Res<Song>,
    beats: Res<Beats>,
    flights: Res<Flights>,
    shelf: Single<&Sprite, With<ShelfPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let lifts = std::array::from_fn(|track| {
        let pulse = beats.heard(track);
        pulse.map_or(0, |pulse| note_lift(pulse, SHELF_LIFT) as i32)
    });
    if let Some(mut image) = images.get_mut(&shelf.image) {
        stage.fit(screen.density());
        let mut canvas = stage.glass.clone();
        draw_shelf(&mut canvas, &stage.icons, &song, &bag, &flights.0, lifts);
        repaint(&mut image, canvas.into_sheet());
    }
}

fn redraw_goal(
    bag: Res<Backpack>,
    time: Res<Time>,
    scene: Option<Res<Walk>>,
    screen: Res<Screen>,
    goal: Single<&Sprite, With<GoalPicture>>,
    mut milestone: Local<Milestone>,
    mut images: ResMut<Assets<Image>>,
) {
    let progress = bag.progress();
    let last = milestone.last.replace(progress.goal);
    if last.is_some_and(|last| last != progress.goal) {
        milestone.seconds = 3.0;
    }
    milestone.seconds = (milestone.seconds - time.delta_secs()).max(0.0);
    let Some(mut image) = images.get_mut(&goal.image) else {
        return;
    };
    let mut canvas = Canvas::dense(GOAL, screen.density());
    // У прогулки-сценария своя цель.
    match scene.filter(|scene| scene.is_on()) {
        Some(scene) => {
            let (label, count, total) = scene.progress();
            // Имена мест написаны заглавными: так их знает шрифт панели.
            let mut letters = label.chars();
            let first = letters.next().into_iter();
            let label: String = first.chain(letters.flat_map(char::to_lowercase)).collect();
            draw_goal(&mut canvas, &label, '▇', count, total);
        }
        None => progress.draw(&mut canvas, milestone.seconds > 0.0),
    }
    repaint(&mut image, canvas.into_sheet());
}

fn redraw_air(
    song: Res<Song>,
    sequencer: Res<Sequencer>,
    flights: Res<Flights>,
    screen: Res<Screen>,
    camera: Single<&Transform, With<WorldCamera>>,
    air: Single<(&mut Sprite, &mut Visibility), With<AirPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (mut sprite, mut visibility) = air.into_inner();
    if flights.0.is_empty() {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        sprite.custom_size = Some(screen.area().size().as_vec2());
        let mut canvas = Canvas::new(screen.area());
        let step = sequencer.current().map(|step| step.step);
        let shelf = screen.shift(Corner::Bottom);
        for flight in &flights.0 {
            let away = flight.from - camera.translation.truncate();
            let center = on_screen(screen.from_world(away));
            draw_flight(&mut canvas, &song, flight, center, shelf, step);
        }
        repaint(&mut image, canvas.into_sheet());
    }
}

/// Точка холста, которая стоит в `away` от середины экрана. У `away` ось Y вверх.
fn on_screen(away: Vec2) -> IVec2 {
    let away = away.round().as_ivec2();
    (UI_SIZE / 2).as_ivec2() + IVec2::new(away.x, -away.y)
}

fn draw_shelf(
    canvas: &mut Canvas,
    icons: &PixelSheet,
    song: &Song,
    bag: &Backpack,
    flights: &[Flight],
    lifts: [i32; TRACKS],
) {
    for (place, track) in Track::ALL.into_iter().chain([Track::Lead]).enumerate() {
        let index = track.index();
        let area = slot(place);
        let of_track = || flights.iter().filter(|flight| flight.track() == track);
        // Новый источник появляется вместе с первой нотой.
        let awaited = of_track().find(|flight| flight.laid && !flight.has_landed());
        let sound = awaited.map_or(song.source(index), |flight| flight.before);
        let blink = of_track().find(|f| destination(f) == place && f.is_blinking());
        let playing = if track == Track::Lead && awaited.is_none() {
            if song.is_guitar(index) {
                Icon::Guitar
            } else {
                Icon::Synth
            }
        } else {
            track_icon(track, sound)
        };
        let icon = match track {
            Track::Lead if place == GUITAR => Icon::Guitar,
            Track::Lead => Icon::Synth,
            _ => blink.map_or(playing, |flight| SOURCES[flight.source].icon),
        };
        // Второй тембр остаётся на полке после смены звука. Прыгает только текущий.
        let active = sound.is_some() && playing == icon;
        let collected = track == Track::Lead
            && SOURCES.iter().enumerate().any(|(id, source)| {
                source.icon == icon
                    && bag.has_any(id)
                    && !flights.iter().any(|f| f.source == id && !f.has_landed())
            });
        let open = active || collected || blink.is_some();
        canvas.plate(area, if active { 'σ' } else { '▃' });
        canvas.plate(area.inflate(-1), if active { '▄' } else { '△' });
        if blink.is_some() {
            canvas.plate(area, 'λ');
            canvas.plate(area.inflate(-1), 'τ');
        } else if active {
            canvas.fill(rect(area.min.x + 7, area.max.y - 2, 6, 1), 'λ');
        }
        let lift = if active && awaited.is_none() && blink.is_none() {
            lifts[index]
        } else {
            0
        };
        let corner = area.center() - IVec2::new(8, 8 + lift);
        draw_icon(canvas, icons, icon, open, corner, 1.0);
    }
}

/// Карточка или её ноты в воздухе. `center` — середина карточки на холсте, `shelf` — сдвиг полки к углу окна,
/// `step` — шаг, который звучит.
fn draw_flight(
    canvas: &mut Canvas,
    song: &Song,
    flight: &Flight,
    center: IVec2,
    shelf: IVec2,
    step: Option<usize>,
) {
    let track = flight.track();
    let home = slot(destination(flight)).center() + shelf;
    let sound = SOURCES[flight.source].sound();
    let pitch = |key| song.pitch_with(sound, key);

    let left = flight.left_on_card();
    let progress = if flight.laid {
        (left != default()).then_some(0.0)
    } else {
        flight.card_progress()
    };
    let corner = center - CARD_SIZE / 2;
    if let Some(progress) = progress {
        let corner = on_the_way(center, home, progress) - CARD_SIZE / 2;
        card(canvas, corner, track, &left, pitch, true);
        if flight.is_hanging() {
            card_step(canvas, corner, step.unwrap_or(flight.own_step()));
        }
    }
    let notes = card_notes(track, &flight.phrase, pitch);
    for (step, progress) in flight.flying_steps() {
        for note in notes.iter().filter(|note| note.step == step) {
            let from = corner + note.area.center();
            flying_note(canvas, on_the_way(from, home, progress), note.ramp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::snapshot::{self, UNIT};
    use crate::{
        art::{icons, pixels::with_silhouettes},
        phrases::Phrases,
        sequencer::LOOP_STEPS,
        synth::sources_of,
        ui::contains,
    };

    const SCREEN: IRect = rect(0, 0, UI_SIZE.x as i32, UI_SIZE.y as i32);
    const STEP: f32 = 0.125;
    const HANG: f32 = STEP * LOOP_STEPS as f32;

    fn flight(song: &mut Song, source: usize, phrase: usize, age: f32) -> Flight {
        let sound = SOURCES[source].sound();
        let track = SOURCES[source].track();
        let phrase = Phrases::built_in().of(track)[phrase];
        let before = song.source(track.index());
        Flight {
            source,
            phrase,
            from: Vec2::new(33.0, 13.0),
            laid: song.take_card(sound, &phrase),
            before,
            step_seconds: STEP,
            age,
        }
    }

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    fn shelf(song: &Song, flights: &[Flight], lifts: [i32; TRACKS]) -> Vec<u8> {
        let stage = stage();
        let mut canvas = stage.glass;
        draw_shelf(
            &mut canvas,
            &stage.icons,
            song,
            &Backpack::default(),
            flights,
            lifts,
        );
        canvas.rgba
    }

    /// Границы всего, что нарисовано в воздухе.
    fn air_bounds(song: &Song, flight: &Flight) -> Option<IRect> {
        let mut canvas = Canvas::new(SCREEN);
        let center = IVec2::new(200, 80);
        draw_flight(&mut canvas, song, flight, center, IVec2::ZERO, None);
        let dots = canvas.rgba.chunks(4).enumerate();
        dots.filter(|(_, dot)| dot[3] > 0)
            .map(|(index, _)| {
                let index = index as i32;
                let at = IVec2::new(index % SCREEN.width(), index / SCREEN.width());
                IRect::from_corners(at, at + 1)
            })
            .reduce(|one, other| one.union(other))
    }

    #[test]
    fn slots_fit_the_panel_and_do_not_overlap() {
        for track in 0..=GUITAR {
            let area = slot(track);
            assert_eq!(area.intersect(PANEL.inflate(-3)), area);
            assert!((0..track).all(|other| slot(other).intersect(area).is_empty()));
        }
    }

    #[test]
    fn world_point_is_found_on_the_screen() {
        assert_eq!(on_screen(Vec2::ZERO), IVec2::new(160, 90));
        assert_eq!(on_screen(Vec2::new(10.0, 20.0)), IVec2::new(170, 70));
    }

    #[test]
    fn guitar_has_a_slot_even_when_the_synth_plays() {
        let mut song = Song::all_open();
        let mut bag = Backpack::default();
        let guitar = SOURCES
            .iter()
            .position(|source| source.icon == Icon::Guitar)
            .unwrap();
        let before = shelf(&song, &[], [0; TRACKS]);
        bag.add(guitar, 0);
        let stage = stage();
        let mut canvas = stage.glass;
        draw_shelf(&mut canvas, &stage.icons, &song, &bag, &[], [0; TRACKS]);
        assert_ne!(before, canvas.rgba);
        assert!(!song.is_guitar(Track::Lead.index()));
        let card = flight(&mut song, guitar, 0, HANG);
        assert_eq!(destination(&card), GUITAR);
    }

    #[test]
    fn last_note_lands_in_the_slot_of_its_track() {
        for track in Track::ALL {
            let source = sources_of(track).next().unwrap();
            let mut song = Song::default();
            let mut flight = flight(&mut song, source, 0, HANG);
            let mut last = None;
            while !flight.is_over() {
                last = air_bounds(&song, &flight);
                flight.age += 0.005;
            }
            let area = last.unwrap();
            assert!(contains(slot(track.index()), area.center()), "{track:?}");
            assert_eq!(air_bounds(&song, &flight), None);
        }
    }

    #[test]
    fn slot_opens_with_the_first_note() {
        let mut song = Song::default();
        let closed = shelf(&song, &[], [0; TRACKS]);
        let mut flight = flight(&mut song, 0, 0, HANG);
        assert_eq!(shelf(&song, &[flight.clone()], [3; TRACKS]), closed);
        flight.age += super::super::flight::FLIGHT_SECONDS + 0.01;
        assert!(!flight.is_over());
        let open = shelf(&song, &[flight], [0; TRACKS]);
        assert_ne!(open, closed);
        assert_eq!(open, shelf(&song, &[], [0; TRACKS]));
    }

    #[test]
    fn busy_track_blinks_with_the_new_source_and_keeps_the_old_one() {
        let mut song = Song::default();
        flight(&mut song, 0, 0, 0.0);
        let before = shelf(&song, &[], [0; TRACKS]);
        let mut card = flight(&mut song, 1, 3, HANG);
        assert!(!card.laid);
        assert_eq!(shelf(&song, &[card.clone()], [0; TRACKS]), before);
        card.age += super::super::flight::FLIGHT_SECONDS + 0.01;
        assert_ne!(shelf(&song, &[card.clone()], [0; TRACKS]), before);
        card.age += 1.0;
        assert!(card.is_over());
        assert_eq!(shelf(&song, &[card], [0; TRACKS]), before);
    }

    /// Кадры для просмотра глазами: `cargo test save_shelf_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_shelf_pictures() {
        let mut stage = stage();
        stage.fit(UNIT);
        let mut full = stage.glass.clone();
        let bag = Backpack::full();
        draw_shelf(
            &mut full,
            &stage.icons,
            &Song::all_open(),
            &bag,
            &[],
            [0; TRACKS],
        );
        snapshot::save("shelf/full", PANEL, 'v', &[full]);
        for (name, bag) in [("goal", Backpack::default()), ("album", bag)] {
            let mut goal = Canvas::dense(GOAL, UNIT);
            bag.progress().draw(&mut goal, false);
            snapshot::save(&format!("shelf/{name}"), GOAL, 'v', &[goal]);
        }
        // Источник, фраза, возраст карточки. Синтезатор ложится в песню, гитара уже нет.
        let frames = [
            ("hang", 8, 0, STEP * 6.0),
            ("notes", 8, 0, HANG + 0.25),
            ("chords", 10, 1, HANG + 0.1),
            ("drums", 4, 1, HANG + 0.3),
            ("whole", 1, 1, HANG + 0.15),
            ("blink", 1, 1, HANG + 0.6),
        ];
        for (name, source, phrase, age) in frames {
            let mut song = Song::default();
            for found in [0, 2, 6] {
                flight(&mut song, found, 0, 0.0);
            }
            let flight = flight(&mut song, source, phrase, age);
            let mut canvas = Canvas::dense(SCREEN, UNIT);
            canvas.fill(SCREEN, '2');
            canvas.overlay(&stage.glass);
            let lifts = [3, 0, 0, 0, 0, 0];
            let center = IVec2::new(193, 77);
            let flights = [flight];
            draw_shelf(
                &mut canvas,
                &stage.icons,
                &song,
                &Backpack::default(),
                &flights,
                lifts,
            );
            let icon = SOURCES[source].icon;
            let below = center + IVec2::new(-8, 14);
            draw_icon(&mut canvas, &stage.icons, icon, true, below, 1.0);
            draw_flight(&mut canvas, &song, &flights[0], center, IVec2::ZERO, None);
            snapshot::save(&format!("shelf/{name}"), SCREEN, '2', &[canvas]);
        }
    }
}
