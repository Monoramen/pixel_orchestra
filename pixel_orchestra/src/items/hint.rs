//! Подсказка над ближайшим спящим источником: чем его разбудить и сколько ещё осталось.

use bevy::{math::IRect, prelude::*};

use super::{
    Item, Wakes, hint_height,
    wake::{LIGHTS, Task, Wake},
};
use crate::{
    art::{
        hints::{self, HINT_SIZE, Hint},
        palette::TRANSPARENT,
        pixels::Symbols,
    },
    light::LIGHT_Z,
    player::Player,
    state::GameState,
    ui::{Canvas, rect},
};

/// Подсказка выше вечерней темноты, но ниже интерфейса.
const HINT_Z: f32 = LIGHT_Z + 1.0;
/// Дальше этого подсказки нет. Последний огонёк источника ещё ближе.
const HINT_DISTANCE: f32 = 104.0;
/// Мир на экране мелкий, и подсказка вдвое крупнее его точек: иначе её не разглядеть.
const HINT_SCALE: f32 = 2.0;
/// Стороны чётные: тогда точки картинки попадают в точки мира.
const AREA: IRect = rect(0, 0, 14, 18);
/// Точки «сколько осталось» под рисунком.
const DOTS_Y: i32 = 14;
const DOT_GAP: i32 = 3;
const SPARK_AREA: IRect = rect(0, 0, 12, 12);
/// Огоньки тех же цветов, что и на подсказке «собрать».
const SPARK_COLORS: [char; LIGHTS] = ['y', 'c', 'p'];

#[derive(Component)]
pub(super) struct HintPicture;

/// Картинки огоньков.
#[derive(Resource)]
pub(super) struct SparkArt([Handle<Image>; LIGHTS]);

impl SparkArt {
    pub fn sprite(&self, light: usize) -> Sprite {
        Sprite::from_image(self.0[light].clone())
    }
}

pub(super) fn spawn_hint(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = images.add(Canvas::new(AREA).into_sheet().into_image());
    commands.spawn((
        HintPicture,
        Sprite::from_image(image),
        Transform::from_scale(Vec2::splat(HINT_SCALE).extend(1.0)),
        Visibility::Hidden,
    ));
    let sparks = std::array::from_fn(|light| images.add(spark(light).into_sheet().into_image()));
    commands.insert_resource(SparkArt(sparks));
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
pub(super) fn show_hint(
    time: Res<Time>,
    state: Res<State<GameState>>,
    player: Single<&Player>,
    wakes: Res<Wakes>,
    items: Query<&Item>,
    hint: Single<(&Sprite, &mut Transform, &mut Visibility), With<HintPicture>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<(Task, u8)>>,
) {
    let (sprite, mut transform, mut visibility) = hint.into_inner();
    let hero = player.pixel_position();
    let nearest = items
        .iter()
        .filter_map(|item| Some((item, wakes.0.get(&item.spot.tile)?)))
        .filter(|(_, wake)| !wake.is_awake())
        .map(|(item, wake)| (hero.distance(item.place()), item, wake))
        .filter(|(distance, ..)| *distance < HINT_DISTANCE)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, item, wake)) = nearest.filter(|_| *state.get() == GameState::Explore) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let bob = (time.elapsed_secs() * 6.0).sin().round();
    // Нижний край там же, где был бы у мелкой картинки.
    let taller = AREA.height() as f32 * (HINT_SCALE - 1.0) / 2.0;
    let place = item.place() + Vec2::Y * (hint_height(item.spot.source) + taller + bob);
    transform.translation = place.round().extend(HINT_Z);

    // Кольцо закрашивается по точкам, чаще перерисовывать незачем.
    let task = match wake.task() {
        Task::Hold(_) => Task::Hold(0.0),
        other => other,
    };
    let look = (task, (wake.ring() * 64.0).ceil() as u8);
    if *drawn != Some(look)
        && let Some(mut image) = images.get_mut(&sprite.image)
    {
        image.data = Some(draw(wake).rgba);
        *drawn = Some(look);
    }
}

fn draw(wake: &Wake) -> Canvas {
    let mut canvas = Canvas::new(AREA);
    let picture = match wake.task() {
        Task::Knock(_) => outlined(&hints::KNOCK),
        Task::Chase(_) => outlined(&hints::CHASE),
        Task::Rustle => outlined(&hints::RUSTLE),
        Task::Hold(_) if wake.ring() > 0.0 => ring(&hints::HOLD_RING, wake.ring()),
        Task::Hold(_) => outlined(&hints::HOLD),
        Task::Gather(_) => outlined(&hints::GATHER),
        Task::Light => outlined(&hints::LIGHT),
    };
    canvas.symbols(IVec2::ZERO, &picture);
    let left = match wake.task() {
        Task::Knock(left) => usize::from(left),
        Task::Gather(lit) => lit.iter().filter(|lit| !**lit).count(),
        _ => 0,
    } as i32;
    let start = (HINT_SIZE as i32 + 2 - (left * DOT_GAP - 1)) / 2;
    for dot in 0..left {
        let area = rect(start + dot * DOT_GAP, DOTS_Y, 2, 2);
        canvas.fill(area.inflate(1), 'z');
    }
    for dot in 0..left {
        canvas.fill(rect(start + dot * DOT_GAP, DOTS_Y, 2, 2), 'y');
    }
    canvas
}

/// Кольцо, закрашенное по часовой стрелке сверху на долю `part`.
fn ring(rows: &Hint, part: f32) -> Symbols {
    let middle = Vec2::splat((HINT_SIZE as f32 + 1.0) / 2.0);
    let mut picture = outlined(rows);
    for (y, row) in picture.iter_mut().enumerate() {
        for (x, symbol) in row.iter_mut().enumerate() {
            let from = Vec2::new(x as f32, y as f32) - middle;
            let turn = from.x.atan2(-from.y).rem_euclid(std::f32::consts::TAU);
            if *symbol == 'y' && turn > part * std::f32::consts::TAU {
                *symbol = 'd';
            }
        }
    }
    picture
}

fn spark(light: usize) -> Canvas {
    let mut picture = outlined(&hints::SPARK);
    for symbol in picture.iter_mut().flatten() {
        if *symbol == 'y' {
            *symbol = SPARK_COLORS[light];
        }
    }
    let mut canvas = Canvas::new(SPARK_AREA);
    canvas.symbols(IVec2::ZERO, &picture);
    canvas
}

/// Рисунок с тёмной каймой в одну точку: его видно и на траве, и на песке.
pub(crate) fn outlined(rows: &[&str]) -> Symbols {
    let at = |x: i32, y: i32| {
        let row = usize::try_from(y).ok().and_then(|y| rows.get(y))?;
        let symbol = row.chars().nth(usize::try_from(x).ok()?)?;
        (symbol != TRANSPARENT).then_some(symbol)
    };
    let (width, height) = (rows[0].len() as i32, rows.len() as i32);
    let dot = |x: i32, y: i32| {
        let near = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        let has_near = near.iter().any(|(dx, dy)| at(x + dx, y + dy).is_some());
        at(x, y).unwrap_or(if has_near { 'z' } else { TRANSPARENT })
    };
    (-1..=height)
        .map(|y| (-1..=width).map(|x| dot(x, y)).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{items::wake::Input, synth::bank::Track};

    fn asleep(track: Track) -> Wake {
        Wake::new(track, IVec2::ZERO, false)
    }

    fn count(canvas: &Canvas, symbol: char) -> usize {
        let color = crate::art::palette::rgba(symbol).unwrap();
        let dots = canvas.rgba.chunks(4);
        dots.filter(|dot| **dot == color).count()
    }

    fn holding(seconds: f32) -> Wake {
        let mut wake = asleep(Track::Bass);
        let input = Input {
            touched: true,
            held: true,
            ..default()
        };
        wake.advance(&input, seconds);
        wake
    }

    #[test]
    fn hints_have_known_colors_and_differ() {
        let pictures = Track::ALL.map(|track| draw(&asleep(track)).rgba);
        for (index, picture) in pictures.iter().enumerate() {
            assert!(!pictures[..index].contains(picture));
        }
        let rows = [
            hints::KNOCK,
            hints::CHASE,
            hints::RUSTLE,
            hints::HOLD,
            hints::HOLD_RING,
            hints::GATHER,
            hints::LIGHT,
        ];
        for row in rows.iter().flatten().chain(&hints::SPARK) {
            let known = |symbol| crate::art::palette::rgba(symbol).is_some();
            assert!(row.chars().all(known), "{row}");
        }
        assert!(rows.iter().flatten().all(|row| row.len() == HINT_SIZE));
    }

    #[test]
    fn dots_show_how_much_is_left() {
        let mut wake = asleep(Track::Lead);
        let before = count(&draw(&wake), 'y');
        wake.gather(1);
        assert_eq!(count(&draw(&wake), 'y'), before - 4);
    }

    #[test]
    fn ring_fills_while_the_button_is_held() {
        let filled = [0.2, 0.7, 1.4].map(|seconds| count(&draw(&holding(seconds)), 'y'));
        assert!(filled.is_sorted() && filled[0] < filled[2], "{filled:?}");
    }

    /// Подсказки и огоньки крупно: `cargo test save_hint_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_hint_pictures() {
        const SCALE: i32 = 8;
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/hints");
        std::fs::create_dir_all(&folder).unwrap();
        let hints = Track::ALL.map(|track| draw(&asleep(track)));
        let rings = [0.4, 1.0].map(|seconds| draw(&holding(seconds)));
        let sparks = [0, 1, 2].map(spark);
        let pictures: Vec<_> = hints.into_iter().chain(rings).chain(sparks).collect();
        let whole = rect(0, 0, pictures.len() as i32 * 18, 22);
        let mut canvas = Canvas::new(whole);
        canvas.fill(whole, '2');
        for (index, picture) in pictures.into_iter().enumerate() {
            canvas.paste(IVec2::new(index as i32 * 18 + 2, 2), &picture.into_sheet());
        }
        let size = whole.size() * SCALE;
        let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
        for y in 0..size.y {
            for x in 0..size.x {
                let index = ((y / SCALE * whole.width() + x / SCALE) * 4) as usize;
                file.extend(&canvas.rgba[index..index + 3]);
            }
        }
        std::fs::write(folder.join("hints.ppm"), file).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
    }
}
