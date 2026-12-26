//! Полка находок в углу экрана: по месту на дорожку. На открытой — источник, чей звук играет, на закрытой — силуэт.
//! Здесь же рисуются карточка над источником и полёт её нот на полку.

use bevy::{math::IRect, prelude::*};

use super::{
    Backpack,
    flight::{Flight, on_the_way},
    motion::{SHELF_LIFT, note_lift},
    progress::Goal,
};
use crate::{
    art::{GameArt, pixels::PixelSheet},
    camera::{CameraFollow, Corner, Screen, UI_SIZE, UiCamera, WorldCamera},
    sequencer::Sequencer,
    song::{Beats, Song, TRACKS},
    state::GameState,
    synth::{SOURCES, bank::Track, track_icon},
    ui::{
        CARD_SIZE, Canvas, UI_Z, card, card_notes, card_step, draw_icon, flying_note, icon_sheet,
        panel, picture, rect, repaint,
    },
};

const PANEL: IRect = rect(4, 4, 122, 26);

/// Карточки, которые висят над источниками или летят на полку.
#[derive(Resource, Default)]
pub struct Flights(pub Vec<Flight>);

#[derive(Component)]
struct Hud;

#[derive(Component)]
struct ShelfPicture;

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
        let mut glass = Canvas::new(rect(4, 4, 224, 26));
        panel(&mut glass, PANEL);
        panel(&mut glass, rect(130, 4, 98, 26));
        Self { glass, icons }
    }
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
                (move_flights, redraw_shelf, redraw_air)
                    .chain()
                    .run_if(in_state(GameState::Explore))
                    .after(CameraFollow),
            );
    }
}

fn slot(track: usize) -> IRect {
    rect(8 + 19 * track as i32, 8, 18, 18)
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
                hud.spawn(Corner::TopLeft).with_child((ShelfPicture, shelf));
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

#[expect(clippy::too_many_arguments)]
fn redraw_shelf(
    bag: Res<Backpack>,
    time: Res<Time>,
    mut milestone: Local<Milestone>,
    stage: Res<Stage>,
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
        let mut canvas = stage.glass.clone();
        draw_shelf(&mut canvas, &stage.icons, &song, &flights.0, lifts);
        let progress = bag.progress();
        if milestone
            .last
            .replace(progress.goal)
            .is_some_and(|old| old != progress.goal)
        {
            milestone.seconds = 3.0;
        }
        milestone.seconds = (milestone.seconds - time.delta_secs()).max(0.0);
        progress.draw(&mut canvas, milestone.seconds > 0.0);
        image.data = Some(canvas.rgba);
    }
}

fn redraw_air(
    song: Res<Song>,
    sequencer: Res<Sequencer>,
    flights: Res<Flights>,
    screen: Res<Screen>,
    camera: Single<&Transform, With<WorldCamera>>,
    air: Single<(&Sprite, &mut Visibility), With<AirPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (sprite, mut visibility) = air.into_inner();
    if flights.0.is_empty() {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        let mut canvas = Canvas::new(screen.area());
        let step = sequencer.current().map(|step| step.step);
        let shelf = screen.shift(Corner::TopLeft);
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
    flights: &[Flight],
    lifts: [i32; TRACKS],
) {
    for track in Track::ALL {
        let index = track.index();
        let area = slot(index);
        let of_track = || flights.iter().filter(|flight| flight.track() == track);
        // Новый источник появляется вместе с первой нотой.
        let awaited = of_track().find(|flight| flight.laid && !flight.has_landed());
        let sound = awaited.map_or(song.source(index), |flight| flight.before);
        let blink = of_track().find(|flight| flight.is_blinking());

        let (icon, open) = match blink {
            Some(flight) => (SOURCES[flight.source].icon, true),
            None => (track_icon(track, sound), sound.is_some()),
        };
        canvas.fill(area, if open { 'd' } else { 'K' });
        if blink.is_some() {
            canvas.fill(area, 'y');
            canvas.fill(area.inflate(-1), 'b');
        }
        let lift = if open && awaited.is_none() && blink.is_none() {
            lifts[index]
        } else {
            0
        };
        let corner = area.min + 1 - IVec2::Y * lift;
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
    let home = slot(track.index()).center() + shelf;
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
        draw_shelf(&mut canvas, &stage.icons, song, flights, lifts);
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
        for track in 0..TRACKS {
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
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shelf");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let stage = stage();
        // Источник, фраза, возраст карточки. Синтезатор ложится в песню, клавитара уже нет.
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
            let mut canvas = Canvas::new(SCREEN);
            canvas.fill(SCREEN, '2');
            canvas.paste(PANEL.min, &stage.glass.clone().into_sheet());
            let lifts = [3, 0, 0, 0, 0, 0];
            let center = IVec2::new(193, 77);
            let flights = [flight];
            draw_shelf(&mut canvas, &stage.icons, &song, &flights, lifts);
            let icon = SOURCES[source].icon;
            let below = center + IVec2::new(-8, 14);
            draw_icon(&mut canvas, &stage.icons, icon, true, below, 1.0);
            draw_flight(&mut canvas, &song, &flights[0], center, IVec2::ZERO, None);
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
