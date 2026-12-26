//! Показ паузы: одна картинка поверх замершего мира, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Pause,
    layout::{Button, PANEL, RIBBON, RIBBON_HALF, SPEAKER, STYLE_NAME, bar},
};
use crate::{
    art::{
        GameArt, icons::Icon, palette::TRANSPARENT, pixels::PixelSheet, skin::Skin, style::Style,
    },
    camera::UiCamera,
    sequencer::Sequencer,
    state::GameState,
    synth::Loudness,
    ui::{
        Canvas, Medallion, UI_Z, draw_icon, font, icon_sheet, panel, picture, play_sign, rect,
        ribbon, shade, wand,
    },
};

/// Выше кнопок в углу, ниже поляны.
const PAUSE_Z: f32 = UI_Z + 10.0;

const WIZARD_FACE: [&str; 14] = [
    "........oo......",
    ".......orrr.....",
    "......orrrr.....",
    "......rrrrR.....",
    ".....orrrrR.....",
    ".....yyyyyY.....",
    "..oorrrrrrrrRR..",
    ".oorrrrrrrrrrRR.",
    "...RRRRRRRRRR...",
    "....zzCzzCzz....",
    "....zzczzczz....",
    ".....zzzzzz.....",
    "....RrrrrrrR....",
    "...RrrryyrrrR...",
];
const MINSTREL_FACE: [&str; 14] = [
    ".....b...bb.....",
    "..b.bbtbbtb.b...",
    "..bbttbttbbbb...",
    ".bbtttbttbtbbB..",
    ".bttbbttbbbbbB..",
    "bbtbbbbbbbbbbbB.",
    "BbbbBbbbbBbbbBB.",
    "BbBhhBhhBhhBbBB.",
    ".BBhkkhhkkhBBB..",
    ".BhhwkhhwkhhBB..",
    "..HhhhhhhhhHB...",
    "..ooohhHhhooo...",
    ".rooorrrrroorR..",
    "enrrrrrrrrrrRne.",
];
const CAT_FACE: [&str; 14] = [
    ".yy..........yy.",
    ".ypy........ypy.",
    ".yppyyYyyYyyppy.",
    ".yyyyyYyyYyyyyy.",
    "yyyyyyyyyyyyyyyy",
    "yykkkkyyyykkkkyy",
    "ykwwwwkyykwwwwky",
    "kkwkkwkkkkwkkwkk",
    "ykwkkwkyykwkkwky",
    "yykkkkyyyykkkkyy",
    "yyyyyyykkyyyyyyy",
    ".YYyykykkykyyYY.",
    "..yyyykyykyyyy..",
    "....YYYYYYYY....",
];

#[derive(Component)]
struct PauseScreen;

#[derive(Component)]
struct PausePicture;

/// То, из чего рисуется каждый кадр и что не меняется.
#[derive(Resource)]
struct Stage {
    /// Пустая панель с лентой.
    glass: Canvas,
    icons: PixelSheet,
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut glass = Canvas::new(PANEL.union_point(RIBBON));
        panel(&mut glass, PANEL);
        ribbon(&mut glass, RIBBON, RIBBON_HALF, "ПАУЗА");
        Self { glass, icons }
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Paused), show)
            .add_systems(OnExit(GameState::Paused), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Paused)));
    }
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let stage = Stage::new(icon_sheet(&art, &images));
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                PauseScreen,
                Transform::from_xyz(0.0, 0.0, PAUSE_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                screen.spawn((PausePicture, picture(&mut images, stage.glass.clone(), 0.0)));
            });
    });
    commands.insert_resource(stage);
}

fn show(mut screen: Single<&mut Visibility, With<PauseScreen>>) {
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<PauseScreen>>) {
    **screen = Visibility::Hidden;
}

/// Время игры стоит, поэтому кольцо и палочка движутся по настоящему.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    loudness: Res<Loudness>,
    style: Res<Style>,
    skin: Res<Skin>,
    sequencer: Res<Sequencer>,
    mut pause: ResMut<Pause>,
    shown: Single<&Sprite, With<PausePicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    pause.clock += time.delta_secs();
    let beat = pause.clock * sequencer.bpm() as f32 / 60.0;
    if let Some(mut image) = images.get_mut(&shown.image) {
        image.data = Some(draw(&stage, &pause, (*skin, *style), loudness.level(), beat).rgba);
    }
}

fn draw(
    stage: &Stage,
    pause: &Pause,
    (skin, style): (Skin, Style),
    level: usize,
    beat: f32,
) -> Canvas {
    let mut canvas = stage.glass.clone();
    for button in Button::ALL {
        let look = pause.choice.look(button, pause.clock);
        let is_focused = pause.choice.focus() == button;
        let medallion = match button {
            Button::Home => Medallion::small(button.center(), 'b'),
            Button::Resume => Medallion::main(button.center()),
            Button::Style | Button::Skin | Button::Settings => {
                Medallion::small(button.center(), 'U')
            }
            Button::Volume => {
                draw_volume(&mut canvas, stage, level, is_focused.then_some(beat));
                continue;
            }
        };
        let place = medallion.draw(&mut canvas, look);
        match button {
            Button::Home => {
                draw_icon(&mut canvas, &stage.icons, Icon::Home, true, place - 8, 1.0);
            }
            Button::Style => draw_style(&mut canvas, style, place),
            Button::Skin => draw_skin(&mut canvas, skin, place),
            Button::Settings => {
                draw_icon(&mut canvas, &stage.icons, Icon::Gear, true, place - 8, 1.0);
            }
            _ => play_sign(&mut canvas, place),
        }
        if is_focused {
            medallion.point_at(&mut canvas, beat);
        }
    }
    canvas
}

/// Номер варианта крупно в медальоне и подпись под ним.
fn draw_style(canvas: &mut Canvas, style: Style, place: IVec2) {
    let (number, name) = match style {
        Style::Classic => ("1", "ВАРИАНТ 1"),
        Style::Painted => ("2", "ВАРИАНТ 2"),
    };
    let corner = place - IVec2::new(3, 5);
    for (shift, symbol) in [(1, 'k'), (0, 's')] {
        for (x, y) in font::dots(number) {
            let at = corner + IVec2::new(x, y) * 2 + shift;
            canvas.fill(rect(at.x, at.y, 2, 2), symbol);
        }
    }
    canvas.text_centered(STYLE_NAME.x, STYLE_NAME.y, name, 'l');
}

/// Лицо того, кем сейчас играют.
fn draw_skin(canvas: &mut Canvas, skin: Skin, place: IVec2) {
    let face = match skin {
        Skin::Wizard => &WIZARD_FACE,
        Skin::Cat => &CAT_FACE,
        Skin::Minstrel => &MINSTREL_FACE,
    };
    let corner = place - IVec2::new(8, 7);
    for (y, row) in face.iter().enumerate() {
        for (x, symbol) in row.chars().enumerate() {
            if symbol != TRANSPARENT {
                canvas.dot(corner + IVec2::new(x as i32, y as i32), symbol);
            }
        }
    }
}

/// Горят все ступени до нынешней. `beat` есть, если громкость выбрана.
fn draw_volume(canvas: &mut Canvas, stage: &Stage, level: usize, beat: Option<f32>) {
    draw_icon(canvas, &stage.icons, Icon::Speaker, true, SPEAKER, 1.0);
    for index in 0..Loudness::COUNT {
        let area = bar(index);
        if beat.is_some() && index == level {
            canvas.frame(area.inflate(1), 's');
        }
        canvas.fill(area, 'k');
        let inside = area.inflate(-1);
        let (corner, size) = (inside.min, inside.size());
        let mut part = |x, y, width, height, symbol| {
            canvas.fill(rect(corner.x + x, corner.y + y, width, height), symbol);
        };
        if index <= level {
            let light = (size.y - 2) / 2;
            part(0, 0, size.x, size.y, 'Y');
            part(0, 0, size.x, 1 + light, 'y');
            part(0, 0, 1, size.y, 'y');
            part(size.x - 1, 1, 1, size.y - 1, 'b');
            part(1, size.y - 1, size.x - 1, 1, 'b');
            part(0, 0, size.x, 1, 's');
        } else {
            part(0, 0, size.x, size.y, 'K');
            part(0, 0, size.x, 1, 'q');
        }
    }
    if let Some(beat) = beat {
        let nod = i32::from(beat.fract() < 0.3);
        wand(canvas, SPEAKER + IVec2::new(-4, 7 + nod));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{icons, palette, pixels::with_silhouettes};

    fn stage() -> Stage {
        Stage::new(with_silhouettes(icons::sheet()))
    }

    #[test]
    fn number_of_lit_bars_follows_the_loudness() {
        let stage = stage();
        for level in 0..Loudness::COUNT {
            let canvas = draw(&stage, &Pause::default(), Default::default(), level, 0.5);
            let lit = |index| {
                let local = bar(index).center() - canvas.area().min;
                let start = ((local.y * canvas.area().width() + local.x) * 4) as usize;
                canvas.rgba[start..start + 4] != palette::rgba('K').unwrap()
            };
            let count = (0..Loudness::COUNT).filter(|index| lit(*index)).count();
            assert_eq!(count, level + 1);
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_pause_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_pause_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/pause");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let stage = stage();
        let focused = |button| {
            let mut pause = Pause::default();
            pause.focus_on(button);
            pause
        };
        let mut pressed = Pause::default();
        pressed.choice.press(Button::Resume);
        let frames = [
            ("resume", Pause::default(), 2),
            ("home", focused(Button::Home), 0),
            ("volume", focused(Button::Volume), 3),
            ("pressed", pressed, 4),
            ("style", focused(Button::Style), 2),
            ("skin", focused(Button::Skin), 2),
            ("settings", focused(Button::Settings), 2),
        ];
        for (name, pause, level) in frames {
            // Фон темнее панели, как мир под ней.
            let mut canvas = Canvas::new(rect(0, 0, 320, 180));
            canvas.fill(canvas.area(), 'T');
            let style = Style::ALL[usize::from(name == "style")];
            let skin = if name == "skin" {
                Skin::Minstrel
            } else {
                Skin::Wizard
            };
            let picture = draw(&stage, &pause, (skin, style), level, 0.5);
            let corner = picture.area().min;
            canvas.paste(corner, &picture.into_sheet());
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
