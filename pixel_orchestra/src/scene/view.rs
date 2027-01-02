//! Панель задания внизу окна, а без неё — короткая подсказка.

use bevy::{math::IRect, prelude::*};

use super::{
    panel::{self, HINT, MISSED, PANEL, STRINGS, TITLE, Target},
    story::{BARS, Place, Variant, Walk, has_beak},
};
use crate::{
    camera::{Corner, Screen, UiCamera},
    groovebox::{Deck, SOUNDS},
    song::{Song, rung_key},
    state::GameState,
    synth::bank::Track,
    ui::{
        Canvas, CellLook, NoteLook, UI_Z, bar, cell, font, picture, pitch_ramp, rect, repaint,
        slab, text_button,
    },
};

/// Выше дорожек и кнопок.
const PANEL_Z: f32 = UI_Z + 0.8;
/// Плашка с подсказкой, пока панели нет.
/// Она стоит над полкой находок.
const CAPTION: IVec2 = IVec2::new(160, 105);

#[derive(Component)]
struct ScenePicture;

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
    let empty = picture(&mut images, Canvas::new(PANEL), PANEL_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::Bottom)
            .with_child((ScenePicture, empty, Visibility::Hidden));
    });
}

fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
    walk: Res<Walk>,
    song: Res<Song>,
    deck: Option<Res<Deck>>,
    shown: Option<Single<(&Sprite, &mut Visibility), With<ScenePicture>>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some((sprite, mut visibility)) = shown.map(Single::into_inner) else {
        return;
    };
    let has_deck = deck.is_some_and(|deck| deck.is_open());
    if !walk.is_on || has_deck || *state.get() != GameState::Explore {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        repaint(
            &mut image,
            draw(&walk, &song, screen.density()).into_sheet(),
        );
    }
}

pub(super) fn draw(walk: &Walk, song: &Song, unit: i32) -> Canvas {
    let mut canvas = Canvas::dense(PANEL, unit);
    if let Some(concert) = &walk.concert {
        let bar = concert.bar.map_or(1, |bar| bar.min(BARS - 1) + 1);
        caption(&mut canvas, &format!("Такт {bar}/{BARS}"));
    } else if let Some(place) = walk.panel {
        draw_panel(&mut canvas, place, walk, song);
    } else if let Some(text) = world_words(walk) {
        caption(&mut canvas, text);
    }
    canvas
}

/// Что сказать на ходу.
fn world_words(walk: &Walk) -> Option<&'static str> {
    if walk.is_unsaved {
        return Some(UNSAVED);
    }
    if let Some((place, _)) = walk.praise {
        return Some(place.words()[3]);
    }
    let place = walk.near?.place();
    let words = place.words();
    Some(words[if walk.is_done(place) { 3 } else { walk.hint() }])
}

const UNSAVED: &str = "Прогулка не сохранилась, но играть можно";

fn caption(canvas: &mut Canvas, text: &str) {
    let width = font::width(text) + 12;
    slab(
        canvas,
        rect(CAPTION.x - width / 2, CAPTION.y - 6, width, 13),
    );
    canvas.text_centered(CAPTION.x, CAPTION.y - 2, text, 'w');
}

fn draw_panel(canvas: &mut Canvas, place: Place, walk: &Walk, song: &Song) {
    slab(canvas, PANEL);
    canvas.text(TITLE, place.name(), '|');
    for target in panel::targets(place, walk, song) {
        draw_target(canvas, target, place, walk, song);
    }
    match place {
        Place::Alley => {
            for (clamp, name) in ["1 доля", "3 доля"].into_iter().enumerate() {
                let row = Target::String(clamp, None).rect(place, walk);
                canvas.text(IVec2::new(17, row.center().y - 2), name, 'l');
            }
        }
        Place::Garden => {
            canvas.text(IVec2::new(152, 112), "Послушать", 'l');
            canvas.text(IVec2::new(236, 112), "Яркость", 'l');
        }
        Place::Palace => {
            canvas.text(IVec2::new(146, 104), "Удары малого", 'l');
        }
        _ => {}
    }
    if walk.missed(place).next().is_some() {
        canvas.text(MISSED, "Можно попробовать", 'l');
    }
    let focus = walk.focus.rect(place, walk);
    canvas.frame(focus.inflate(1), 'y');
    if walk.hint() == 2
        && !walk.is_done(place)
        && let Some(target) = panel::example(place)
    {
        canvas.frame(target.rect(place, walk).inflate(-1), 'j');
    }
    let words = place.words();
    let text = if walk.is_done(place) {
        words[3]
    } else {
        words[walk.hint()]
    };
    canvas.text_centered(HINT.x, HINT.y, text, 'w');
}

fn draw_target(canvas: &mut Canvas, target: Target, place: Place, walk: &Walk, song: &Song) {
    let area = target.rect(place, walk);
    let is_lit = walk.focus == target;
    let middle = area.center();
    let mut button = |text: &str, is_chosen: bool| {
        text_button(
            canvas,
            area,
            text,
            if is_chosen { 'y' } else { 'w' },
            is_lit,
        );
    };
    match target {
        Target::Close => button("X", false),
        Target::Solo => button(
            if walk.solo {
                "Вместе"
            } else {
                "Только эта"
            },
            walk.solo,
        ),
        Target::Tools if place == Place::Garden => button("Грувбокс", false),
        Target::Tools => button("Сетка", false),
        Target::Compare(together) => button(
            if together {
                "Вместе"
            } else {
                "По одному"
            },
            false,
        ),
        Target::Timbre(is_wood) => {
            let is_now = song.source(Track::Lead.index()) == Some(super::story::wood());
            button(
                if is_wood {
                    "Дерево"
                } else {
                    "Стекло"
                },
                is_now == is_wood,
            );
        }
        Target::Concert => button("Сыграть", true),
        Target::Replay => button("Послушать", false),
        Target::Try(missed) => button(missed.name(), false),
        Target::Mute(track) => {
            let is_on = !walk.muted[track];
            canvas.plate(area, 'k');
            let color = if is_on { SOUNDS[track].color } else { 'K' };
            canvas.plate(area.inflate(-2), color);
            if walk.shine(track) > 0.5 {
                canvas.fill(area.inflate(-4), 'w');
            }
        }
        Target::Bright(level) => {
            let is_now = panel::brightness(song) == level;
            canvas.plate(area, 'k');
            canvas.plate(area.inflate(-1), if is_now { 'v' } else { 'K' });
            canvas.disc(middle, 1 + level as i32 * 2, ['Y', 'y', 'w'][level]);
        }
        Target::Step(step) => draw_step(canvas, area, step, place, walk, song),
        Target::String(clamp, string) => {
            let now = panel::string_of(song, clamp);
            let is_now = now == Ok(string);
            canvas.plate(area, 'k');
            canvas.plate(area.inflate(-1), if is_now { 'n' } else { 'K' });
            let Some((key, length)) = string.map(|string| STRINGS[string]) else {
                canvas.text_centered(middle.x, middle.y - 2, "Пусто", 'l');
                return;
            };
            let thick = if key == STRINGS[0].0 { 4 } else { 2 };
            let line = rect(
                area.min.x + 5,
                middle.y - thick / 2,
                i32::from(length) * 9,
                thick,
            );
            canvas.fill(line, if is_now { 'y' } else { 't' });
            canvas.fill(rect(area.min.x + 3, middle.y - 5, 2, 10), 'w');
        }
        Target::Note { rung, step } => draw_note(canvas, area, rung, step, walk, song),
        Target::Flower(flower) => {
            let is_open = panel::has_flower(song, flower);
            canvas.plate(area, 'k');
            canvas.plate(area.inflate(-1), 'K');
            draw_flower(
                canvas,
                IVec2::new(middle.x, area.max.y - 11),
                flower,
                is_open,
            );
            let name = ["До", "Ми", "Соль"][flower];
            canvas.text_centered(middle.x, area.max.y - 8, name, 'w');
        }
        Target::Variant(variant) => {
            let is_now = walk.variant == variant;
            canvas.plate(area, 'k');
            canvas.plate(area.inflate(-1), if is_now { 'v' } else { 'K' });
            let name = if variant == Variant::A {
                "Без малого"
            } else {
                "С малым"
            };
            canvas.text_centered(
                middle.x,
                area.min.y + 8,
                name,
                if is_now { 'y' } else { 'w' },
            );
            for index in 0..4 {
                let dot = IVec2::new(area.min.x + 12 + index * 12, area.min.y + 27);
                canvas.disc(dot, 4, 'k');
                let has = song.has(Track::Snare.index(), 12 + index as usize);
                if variant == Variant::B && has {
                    canvas.disc(dot, 3, 'r');
                }
            }
        }
    }
}

/// Удар в клетке, а у дятла — огонь: он горит, когда на него ответят.
fn draw_step(
    canvas: &mut Canvas,
    area: IRect,
    step: usize,
    place: Place,
    walk: &Walk,
    song: &Song,
) {
    let is_arch = place == Place::Arch;
    // На крупных клетках текущий шаг виден всю долю.
    let wide = panel::steps(place)
        .get(1)
        .map_or(1, |next| next - panel::steps(place)[0]);
    let is_now = walk.step.is_some_and(|now| now / wide == step / wide);
    canvas.plate(area, 'k');
    canvas.plate(area.inflate(-1), if is_now { 'd' } else { 'K' });
    let track = place.track().index();
    let has = if is_arch {
        walk.answer >> (step / 4) & 1 == 1
    } else {
        song.has(track, step)
    };
    let middle = area.center();
    let radius = if area.height() > 30 { 8 } else { 5 };
    let center = if is_arch {
        middle + IVec2::Y * 6
    } else {
        middle
    };
    canvas.disc(center, radius, 'k');
    let color = if is_arch { 'Y' } else { SOUNDS[track].color };
    canvas.disc(center, radius - 1, if has { color } else { 'z' });
    if has && is_now {
        canvas.disc(center, radius - 3, 'w');
    }
    if is_arch && has_beak(step / 4) {
        // Клюв: здесь стучит дятел.
        let at = IVec2::new(middle.x - 4, area.min.y + 4);
        canvas.sprite(at, &["rrr......", "krrrmm...", "wwwmmmmmm", "kkkkm...."]);
    }
    if place == Place::Ring && song.has(Track::Kick.index(), step) {
        // Большой удар калитки: шорох живёт между такими.
        canvas.fill(rect(middle.x - 4, area.min.y - 5, 8, 3), SOUNDS[0].color);
    }
}

fn draw_note(canvas: &mut Canvas, area: IRect, rung: usize, step: usize, walk: &Walk, song: &Song) {
    let lead = Track::Lead.index();
    cell(canvas, area, CellLook::open(step, walk.step));
    if song.visible_note(lead, rung, step).is_some() {
        let key = rung_key(lead, rung);
        let look = NoteLook {
            loud: song.step(lead, step).loud,
            ringing: false,
        };
        bar(canvas, area, pitch_ramp(song.pitch(lead, key)), look);
    }
}

/// Цветок с ногами в точке `root`: закрытый бутон или раскрытый.
pub(super) fn draw_flower(canvas: &mut Canvas, root: IVec2, flower: usize, is_open: bool) {
    let color = ['p', 'P', 'y'][flower];
    let top = root - IVec2::Y * (13 + flower as i32 * 2);
    canvas.line(root, top, 'G');
    canvas.line(root - IVec2::Y * 4, root + IVec2::new(4, -7), 'g');
    if is_open {
        for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            canvas.disc(top + way * 4, 2, color);
        }
        canvas.disc(top, 2, 'w');
    } else {
        canvas.disc(top, 2, color);
        canvas.line(top + IVec2::Y * 2, top - IVec2::Y * 3, color);
    }
}

/// Помещается ли всё, что можно нажать, в панель.
#[cfg(test)]
pub(super) fn fits(target: Target, place: Place, walk: &Walk) -> bool {
    use crate::ui::contains;
    let area = target.rect(place, walk);
    contains(PANEL, area.min) && contains(PANEL, area.max - 1)
}
