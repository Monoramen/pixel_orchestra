//! Показ прибора поверх мира: картинка, которая перерисовывается, пока прибор открыт.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_seedling::prelude::{Audio, AudioTime};

use super::{
    Groovebox,
    draw::{Scene, draw},
    input::Focus,
    layout::{DEVICE, TOGGLE},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet},
    camera::{Corner, UiCamera},
    items::Backpack,
    sequencer::Sequencer,
    song::Song,
    state::GameState,
    synth::Scope,
    ui::{Look, UI_Z, icon, icon_sheet, place, round_button},
};

/// Сколько секунд светится сработавший звук.
const FLASH_SECONDS: f64 = 0.09;

#[derive(Component)]
struct Device;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Groovebox), show)
            .add_systems(OnExit(GameState::Groovebox), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Groovebox)));
    }
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let size = DEVICE.size().as_uvec2();
    let image = images.add(Image::new_fill(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands.entity(*camera).with_children(|screen| {
        screen.spawn(Corner::TopRight).with_children(|corner| {
            corner.spawn(round_button(&mut images, TOGGLE, 'n', Look::Rest, UI_Z));
            corner.spawn((icon(&art, Icon::Knob), place(TOGGLE, UI_Z + 0.2)));
        });
        screen.spawn(Corner::Panel).with_child((
            Device,
            Sprite::from_image(image),
            place(DEVICE, UI_Z),
            Visibility::Hidden,
        ));
    });
}

fn show(mut device: Single<&mut Visibility, With<Device>>) {
    **device = Visibility::Inherited;
}

fn hide(mut device: Single<&mut Visibility, With<Device>>) {
    **device = Visibility::Hidden;
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    groovebox: Res<Groovebox>,
    backpack: Res<Backpack>,
    song: Res<Song>,
    sequencer: Res<Sequencer>,
    focus: Res<Focus>,
    scope: Res<Scope>,
    clock: Res<Time<Audio>>,
    device: Single<&Sprite, With<Device>>,
    art: Res<GameArt>,
    mut icons: Local<Option<PixelSheet>>,
    mut images: ResMut<Assets<Image>>,
) {
    let icons = icons.get_or_insert_with(|| icon_sheet(&art, &images));
    let current = sequencer.current();
    let scene = Scene {
        backpack: &backpack,
        song: &song,
        wave: scope.read(),
        playing: sequencer.is_playing(),
        bpm: sequencer.chosen_bpm(),
        step: current.map(|step| step.step),
        flash: current.is_some_and(|step| clock.now().0 - step.seconds < FLASH_SECONDS),
        focus: &focus,
        icons,
    };
    if let Some(mut image) = images.get_mut(&device.image) {
        image.data = Some(draw(&groovebox, &scene).rgba);
    }
}
