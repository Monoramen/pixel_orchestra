//! Показ меню сочинителя: одна картинка у левого края, рисуется заново, только когда что-то сменилось.

use bevy::prelude::*;

use super::{
    Studio,
    layout::{
        CIRCLE, DIVIDER, FORM, HUB, PANEL, RIM, SECTION, SIDE, STYLES, TITLE, Target, on_circle,
        style_name,
    },
};
use crate::{
    camera::{Corner, Screen, UiCamera},
    sequencer::Sequencer,
    song::ramon::{
        Arrangement, Tune,
        composer::{Key, Kind, NowPlaying, Scale, Wishes},
    },
    state::GameState,
    ui::{
        Canvas, Look, Print, Sign, Tone, UI_Z, arrow, board, button, draw_sign, font, label_color,
        picture, place, rect, repaint,
    },
};

/// Выше полки находок: в маленьком окне меню стоит поверх неё.
const STUDIO_Z: f32 = UI_Z + 0.6;

#[derive(Component)]
struct StudioPicture;

/// Из чего нарисована картинка.
#[derive(PartialEq, Clone)]
struct Scene {
    unit: i32,
    wishes: Wishes,
    /// `None`, пока играет не сочинитель.
    now: Option<NowPlaying>,
    bpm: u32,
    hover: Option<Target>,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let empty = picture(&mut images, Canvas::new(PANEL), STUDIO_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::TopLeft)
            .with_child((StudioPicture, empty, Visibility::Hidden));
    });
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
    studio: Res<Studio>,
    wishes: Res<Wishes>,
    score: Option<Res<Arrangement>>,
    sequencer: Res<Sequencer>,
    shown: Option<Single<(&Sprite, &mut Transform, &mut Visibility), With<StudioPicture>>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<Scene>>,
) {
    let Some(shown) = shown else {
        return;
    };
    let (sprite, mut transform, mut visibility) = shown.into_inner();
    let is_walking = *state.get() == GameState::Explore;
    let Some(score) = score.filter(|score| is_walking && !score.is_silent()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let slide = IVec2::X * studio.slide();
    let area = IRect::from_corners(PANEL.min - slide, PANEL.max - slide);
    transform.set_if_neq(place(area, STUDIO_Z));
    let is_chosen = score.choice() == Some(Tune::Composer);
    let scene = Scene {
        unit: screen.density(),
        wishes: *wishes,
        now: score.now_playing().filter(|_| is_chosen),
        bpm: sequencer.chosen_bpm(),
        hover: studio.hover,
    };
    if drawn.as_ref() != Some(&scene)
        && let Some(mut image) = images.get_mut(&sprite.image)
    {
        repaint(&mut image, draw(&scene).into_sheet());
        *drawn = Some(scene);
    }
}

fn draw(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(PANEL, scene.unit);
    board(&mut canvas, PANEL);
    Print::Title.write_shaded(&mut canvas, TITLE, "Сочинитель", 'λ');
    let is_lit = scene.hover == Some(Target::Close);
    let cross = Target::Close.rect().center();
    let color = if is_lit { 'λ' } else { 'Ψ' };
    draw_sign(&mut canvas, cross, Sign::Cross, color);
    let track = format!("Трек {}", scene.wishes.track);
    draw_pair(&mut canvas, scene, Target::Track, &track);
    draw_form(&mut canvas, scene);
    draw_circle(&mut canvas, scene);
    draw_side(&mut canvas, scene);
    for genre in STYLES {
        let is_chosen = scene.wishes.genre == genre;
        draw_button(
            &mut canvas,
            scene,
            Target::Genre(genre),
            style_name(genre),
            is_chosen,
        );
    }
    canvas
}

/// Значение между двумя стрелками.
fn draw_pair(canvas: &mut Canvas, scene: &Scene, target: fn(bool) -> Target, text: &str) {
    let (left, right) = (target(false).rect(), target(true).rect());
    let middle = IVec2::new(right.min.x, left.center().y);
    for (forward, x) in [(false, left.min.x + 5), (true, right.max.x - 6)] {
        let is_lit = scene.hover == Some(target(forward));
        let color = if is_lit { 'λ' } else { 'Ψ' };
        arrow(canvas, IVec2::new(x, middle.y), forward, color);
    }
    canvas.text_centered(middle.x, middle.y - font::HEIGHT / 2, text, '▇');
}

fn draw_button(canvas: &mut Canvas, scene: &Scene, target: Target, text: &str, is_chosen: bool) {
    let look = if scene.hover == Some(target) {
        Look::Selected
    } else {
        Look::Rest
    };
    let tone = if is_chosen { Tone::Open } else { Tone::Usual };
    let place = button(canvas, target.rect(), look, tone);
    let y = place.center().y - font::HEIGHT / 2;
    canvas.text_centered(place.center().x, y, text, label_color(look, tone));
}

fn section_color(kind: Kind) -> char {
    match kind {
        Kind::Intro | Kind::Outro => '▆',
        Kind::Verse => 'c',
        Kind::Build => 'Λ',
        Kind::Chorus => 'λ',
        Kind::Bridge => 'Ψ',
        Kind::Break => 'Δ',
    }
}

/// Части трека полосой: длина по тактам, цвет по смыслу, белая черта — где мы сейчас.
fn draw_form(canvas: &mut Canvas, scene: &Scene) {
    let Some(now) = &scene.now else {
        canvas.text_centered(PANEL.center().x, FORM.min.y + 4, "Нажми, и заиграет", 'Ψ');
        return;
    };
    let bars = now.plan.bars() as i32;
    let x = |bar: i32| FORM.min.x + bar * FORM.width() / bars;
    let mut start = 0;
    for (index, section) in now.plan.form.iter().enumerate() {
        let end = start + section.bars as i32;
        let is_now = index == now.section;
        let top = if is_now { FORM.min.y } else { FORM.min.y + 2 };
        let area = IRect::new(x(start), top, x(end) - 1, FORM.max.y);
        canvas.fill(area, section_color(section.kind));
        if is_now {
            canvas.fill(rect(x(start + now.bar as i32), FORM.min.y - 1, 1, 9), 'w');
        }
        start = end;
    }
    let genre = now.plan.genre;
    let name = now.plan.form[now.section].kind.name(genre);
    let text = format!("{}: {name}", genre.name());
    canvas.text_centered(PANEL.center().x, SECTION, &text, '▇');
}

/// Тональность, которая звучит или прозвучит.
fn key_of(scene: &Scene) -> Option<Key> {
    scene.wishes.key.or(scene.now.map(|now| now.key))
}

fn draw_circle(canvas: &mut Canvas, scene: &Scene) {
    let key = key_of(scene);
    let colors = |at: u8, minor: bool| {
        let selected = key.is_some_and(|key| {
            key.fifths == at
                && match key.scale {
                    Scale::Major => !minor,
                    Scale::Minor => minor,
                    Scale::Dorian | Scale::Mixolydian => true,
                }
        });
        match (selected, scene.hover == Some(Target::Key(at, minor)), minor) {
            (true, _, _) => ('μ', 'ξ'),
            (_, true, _) => ('▇', 'ξ'),
            (_, _, true) => (['▄', '▃'][at as usize % 2], '▇'),
            _ => (['Ξ', 'Σ'][at as usize % 2], 'ξ'),
        }
    };
    // Два кольца на одном диске. Для ладов выделяется вся пара с теми же знаками.
    canvas.disc(CIRCLE, RIM, 'k');
    // По одному цвету на клавишу, чтобы не спрашивать его для каждого пикселя.
    let faces: [[char; 2]; 12] =
        std::array::from_fn(|at| [false, true].map(|minor| colors(at as u8, minor).0));
    canvas.paint(
        IRect::from_center_half_size(CIRCLE, IVec2::splat(RIM + 1)),
        |point| {
            let delta = point - CIRCLE.as_vec2() - 0.5;
            match Target::key_along(delta)? {
                Target::Key(at, minor) => Some(faces[at as usize][usize::from(minor)]),
                _ => None,
            }
        },
    );
    // Деления лежат между центрами соседних клавиш.
    for at in 0..12 {
        let angle = (at as f32 + 0.5) * std::f32::consts::TAU / 12.0;
        let dir = Vec2::new(angle.sin(), -angle.cos());
        let at_radius = |r: i32| CIRCLE + (dir * r as f32).round().as_ivec2();
        canvas.line(at_radius(HUB), at_radius(RIM), 'k');
    }
    for radius in [DIVIDER, RIM] {
        canvas.ring(CIRCLE, radius, 'σ');
    }
    for at in 0..12 {
        for minor in [false, true] {
            let center = on_circle(at, minor);
            let scale = if minor { Scale::Minor } else { Scale::Major };
            let note = Key { fifths: at, scale };
            let ink = colors(at, minor).1;
            canvas.text_centered(center.x, center.y - 2, note.letter(), ink);
        }
    }
    canvas.disc(CIRCLE, HUB - 1, 'σ');
    canvas.disc(CIRCLE, HUB - 2, '△');
    let looked = match scene.hover {
        Some(Target::Key(fifths, minor)) => {
            let scale = if minor { Scale::Minor } else { Scale::Major };
            Some(Key { fifths, scale })
        }
        _ => key,
    };
    if let Some(note) = looked {
        let mode = match note.scale {
            Scale::Major => "Маж",
            Scale::Minor => "Мин",
            Scale::Dorian => "Дор",
            Scale::Mixolydian => "Микс",
        };
        canvas.text_centered(CIRCLE.x, CIRCLE.y - 6, note.letter(), 'λ');
        canvas.text_centered(CIRCLE.x, CIRCLE.y + 2, mode, 'Ψ');
    } else {
        canvas.text_centered(CIRCLE.x, CIRCLE.y - 2, "Авто", 'Ψ');
    }
}

fn draw_side(canvas: &mut Canvas, scene: &Scene) {
    let middle = SIDE.center().x;
    if let Some(key) = key_of(scene) {
        canvas.text_centered(middle, SIDE.min.y, key.letter(), 'λ');
        canvas.text_centered(middle, SIDE.min.y + 8, key.scale.name(), '▇');
    }
    draw_button(
        canvas,
        scene,
        Target::AnyKey,
        "Сама",
        scene.wishes.key.is_none(),
    );
    canvas.text_centered(middle, SIDE.min.y + 32, "Темп", 'Ψ');
    let bpm = if scene.now.is_some() {
        scene.bpm.to_string()
    } else {
        scene.wishes.bpm.map_or("-".into(), |bpm| bpm.to_string())
    };
    draw_pair(canvas, scene, Target::Tempo, &bpm);
    draw_button(
        canvas,
        scene,
        Target::AnyTempo,
        "Сам",
        scene.wishes.bpm.is_none(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::ramon::composer::{Genre, Plan};
    use crate::ui::snapshot;

    fn scene(genre: Genre, key: Option<Key>, section: usize) -> Scene {
        let wishes = Wishes {
            track: 17,
            genre: Some(genre),
            key,
            bpm: None,
        };
        let plan = Plan::new(&wishes);
        let dorian = Key {
            fifths: 1,
            scale: Scale::Dorian,
        };
        Scene {
            unit: snapshot::UNIT,
            wishes,
            now: Some(NowPlaying {
                plan,
                key: key.unwrap_or(dorian),
                section,
                bar: 2,
            }),
            bpm: plan.bpm,
            hover: Some(Target::Tempo(true)),
        }
    }

    #[test]
    fn every_word_fits_and_has_letters() {
        for scale in [Scale::Major, Scale::Minor, Scale::Dorian, Scale::Mixolydian] {
            assert!(font::width(scale.name()) <= SIDE.width(), "{scale:?}");
            assert!(scale.name().chars().all(font::is_known));
        }
        for genre in Genre::ALL {
            for section in Plan::new(&scene(genre, None, 0).wishes).form.iter() {
                let text = format!("{}: {}", genre.name(), section.kind.name(genre));
                assert!(font::width(&text) <= FORM.width(), "{text}");
                assert!(text.chars().all(font::is_known), "{text}");
            }
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_studio_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_studio_pictures() {
        let minor = Key {
            fifths: 9,
            scale: Scale::Minor,
        };
        let silent = Scene {
            now: None,
            ..scene(Genre::Song, None, 0)
        };
        for (name, scene) in [
            ("idm", scene(Genre::Idm, Some(minor), 2)),
            ("ambient", scene(Genre::Ambient, None, 1)),
            ("club", scene(Genre::Club, None, 3)),
            ("silent", silent),
        ] {
            let path = format!("studio/{name}");
            snapshot::save(&path, PANEL.inflate(4), 'T', &[draw(&scene)]);
        }
    }
}
