//! Проба: водонапорная башня в настоящем 3D с пиксельным видом. Игру не трогает.
//!
//!     cargo run --example tower3d --features tower3d
//!
//! Колесо мыши — поворот на 15°, зажатое колесо — плавный поворот, `R` — крутится сама.
//! Со словом `shot` снимает башню с восьми сторон в `target/tower3d/` и закрывается.
//!
//! Размеры взяты из `assets/buildings/water_tower.ron`, перенесены сюда руками.

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, ScalingMode},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{
        render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::WindowResolution,
};
use pixel_orchestra::art::palette;

/// Холст, на котором считается 3D: одна точка башни — один пиксель.
const CANVAS: UVec2 = UVec2::new(640, 420);
/// Во сколько раз холст растянут в окне.
const SCALE: u32 = 2;
/// Высота взгляда над землёй: та же, что даёт изометрия 2:1.
const ELEVATION: f32 = std::f32::consts::FRAC_PI_6;
/// В игре высота не сжимается, а камера под 30° сжала бы её в `cos 30°`.
const STRETCH: f32 = 1.1547;
/// Середина башни на её основании 120×120.
const CENTER: f32 = 60.0;
/// Толщина контура.
const LINE: f32 = 1.1;

#[derive(Resource)]
struct Orbit {
    now: f32,
    goal: f32,
    spins: bool,
}

#[derive(Resource)]
struct Canvas(Handle<Image>);

/// Съёмка со всех сторон: сколько кадров прошло.
#[derive(Resource)]
struct Shots(u32);

fn main() {
    let shot = std::env::args().any(|arg| arg == "shot");
    let size = CANVAS * SCALE;
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Проба: башня в 3D".into(),
                    resolution: WindowResolution::new(size.x, size.y)
                        .with_scale_factor_override(1.0),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(color('<')))
    // Смотрим с юго-востока, как в игре.
    .insert_resource(Orbit {
        now: FRAC_PI_4,
        goal: FRAC_PI_4,
        spins: false,
    })
    .add_systems(Startup, (setup_view, build))
    .add_systems(Update, (turn, aim).chain());
    if shot {
        app.insert_resource(Shots(0)).add_systems(Update, shoot);
    }
    app.run();
}

fn color(symbol: char) -> Color {
    let [r, g, b, a] = palette::rgba(symbol).unwrap_or([255, 0, 255, 255]);
    Color::srgba_u8(r, g, b, a)
}

fn setup_view(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let canvas = images.add(Image::new_target_texture(
        CANVAS.x,
        CANVAS.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: -1,
            ..default()
        },
        RenderTarget::Image(canvas.clone().into()),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: CANVAS.x as f32,
                height: CANVAS.y as f32,
            },
            ..OrthographicProjection::default_3d()
        }),
        Tonemapping::None,
        Msaa::Off,
        Transform::default(),
    ));
    commands.spawn((Camera2d, Msaa::Off));
    commands.spawn((
        Sprite::from_image(canvas.clone()),
        Transform::from_scale(Vec3::splat(SCALE as f32)),
    ));
    commands.insert_resource(Canvas(canvas));
}

fn turn(
    mut orbit: ResMut<Orbit>,
    scroll: Res<AccumulatedMouseScroll>,
    motion: Res<AccumulatedMouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    if scroll.delta.y != 0.0 {
        orbit.goal += scroll.delta.y.signum() * TAU / 24.0;
    }
    if mouse.pressed(MouseButton::Middle) {
        orbit.goal -= motion.delta.x * 0.008;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        orbit.spins = !orbit.spins;
    }
    if orbit.spins {
        orbit.goal += time.delta_secs() * 0.5;
    }
    let step = 1.0 - (-12.0 * time.delta_secs()).exp();
    orbit.now += (orbit.goal - orbit.now) * step;
}

fn aim(orbit: Res<Orbit>, mut camera: Single<&mut Transform, With<Camera3d>>) {
    let target = Vec3::new(0.0, 132.0 * STRETCH, 0.0);
    let flat = Vec3::new(orbit.now.sin(), 0.0, orbit.now.cos());
    let from = flat * ELEVATION.cos() + Vec3::Y * ELEVATION.sin();
    **camera = Transform::from_translation(target + from * 900.0).looking_at(target, Vec3::Y);
}

fn shoot(
    mut commands: Commands,
    mut shots: ResMut<Shots>,
    mut orbit: ResMut<Orbit>,
    canvas: Res<Canvas>,
    mut exit: MessageWriter<AppExit>,
) {
    const EVERY: u32 = 20;
    const FIRST: u32 = 90;
    shots.0 += 1;
    let Some(passed) = shots.0.checked_sub(FIRST) else {
        return;
    };
    let side = passed / EVERY;
    if side >= 8 {
        // Даём последнему снимку записаться.
        if passed > 8 * EVERY + 60 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let angle = side as f32 * FRAC_PI_4 + FRAC_PI_4;
    (orbit.now, orbit.goal) = (angle, angle);
    if passed % EVERY == EVERY - 5 {
        std::fs::create_dir_all("target/tower3d").ok();
        commands
            .spawn(Screenshot::image(canvas.0.clone()))
            .observe(save_to_disk(format!("target/tower3d/side_{side}.png")));
    }
}

// --- Сборка башни ---

/// Всё, что нужно, чтобы класть в мир грани.
struct Builder<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    images: &'a mut Assets<Image>,
    materials: &'a mut Assets<StandardMaterial>,
}

/// Место плана (X на восток, Y на север, Z вверх) в мире Bevy.
fn world(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x - CENTER, z * STRETCH, -(y - CENTER))
}

/// Углы восьмигранника против часовой стрелки, с южной грани. Грань 1 — юго-восточная.
fn octagon(lo: Vec2, size: Vec2, cut: f32) -> [Vec2; 8] {
    let hi = lo + size;
    [
        Vec2::new(lo.x + cut, lo.y),
        Vec2::new(hi.x - cut, lo.y),
        Vec2::new(hi.x, lo.y + cut),
        Vec2::new(hi.x, hi.y - cut),
        Vec2::new(hi.x - cut, hi.y),
        Vec2::new(lo.x + cut, hi.y),
        Vec2::new(lo.x, hi.y - cut),
        Vec2::new(lo.x, lo.y + cut),
    ]
}

/// Ступень света грани. Солнце на юге и чуть западнее, поэтому восточные стены темнее.
fn shade(normal: Vec3) -> Color {
    let sun = Vec3::new(-0.25, 0.65, 0.7).normalize();
    let lit = normal.dot(sun).max(0.0);
    let step = [0.56, 0.68, 0.8, 0.9, 1.0][((lit * 6.0) as usize).min(4)];
    // В тени чуть синее.
    Color::srgb(step, step, (step * 1.08).min(1.0))
}

fn mesh(corners: &[Vec3], uvs: &[Vec2]) -> Mesh {
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize();
    let indices = (1..corners.len() as u32 - 1)
        .flat_map(|next| [0, next, next + 1])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.to_vec())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![normal; corners.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs.to_vec())
    .with_inserted_indices(Indices::U32(indices))
}

impl Builder<'_, '_, '_> {
    /// Плоский многоугольник с картинкой. Углы против часовой стрелки, если смотреть снаружи.
    fn face(&mut self, corners: &[Vec3], uvs: &[Vec2], texture: Handle<Image>) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize();
        let material = self.materials.add(StandardMaterial {
            base_color: shade(normal),
            base_color_texture: Some(texture),
            unlit: true,
            ..default()
        });
        let mesh = self.meshes.add(mesh(corners, uvs));
        self.commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(material)));
    }

    /// Контур: то же тело чуть больше, у которого видны только дальние стенки.
    fn outline(&mut self, faces: &[Vec<Vec3>]) {
        let material = self.materials.add(StandardMaterial {
            base_color: color('<'),
            unlit: true,
            cull_mode: Some(Face::Front),
            ..default()
        });
        for corners in faces {
            let uvs = vec![Vec2::ZERO; corners.len()];
            let mesh = self.meshes.add(mesh(corners, &uvs));
            self.commands
                .spawn((Mesh3d(mesh), MeshMaterial3d(material.clone())));
        }
    }

    fn texture(&mut self, painting: Painting) -> Handle<Image> {
        let size = Extent3d {
            width: painting.width as u32,
            height: painting.height as u32,
            depth_or_array_layers: 1,
        };
        let data = painting
            .dots
            .iter()
            .flat_map(|&symbol| palette::rgba(symbol).unwrap_or([255, 0, 255, 255]))
            .collect();
        self.images.add(Image::new(
            size,
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ))
    }

    /// Восьмигранный столб. `paint` рисует стену грани по её номеру, шириной и высотой.
    fn prism(
        &mut self,
        at: Vec3,
        size: Vec3,
        cut: f32,
        top: char,
        paint: impl Fn(usize, i32, i32) -> Painting,
    ) {
        let ring = octagon(at.truncate(), size.truncate(), cut);
        let (low, high) = (at.z, at.z + size.z);
        for side in 0..8 {
            let (a, b) = (ring[side], ring[(side + 1) % 8]);
            let corners = [
                world(a.x, a.y, low),
                world(b.x, b.y, low),
                world(b.x, b.y, high),
                world(a.x, a.y, high),
            ];
            let uvs = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::X, Vec2::ZERO];
            // Ширина картинки — столько, сколько грань занимает на экране игры.
            let width = if side % 2 == 1 {
                cut * 2.0
            } else if side % 4 == 0 {
                size.x - cut * 2.0
            } else {
                size.y - cut * 2.0
            };
            let painting = paint(side, width.round().max(1.0) as i32, size.z as i32);
            let texture = self.texture(painting);
            self.face(&corners, &uvs, texture);
        }
        let lid: Vec<Vec3> = ring.iter().map(|p| world(p.x, p.y, high)).collect();
        let uvs = vec![Vec2::ZERO; lid.len()];
        let texture = self.texture(Painting::new(1, 1, top));
        self.face(&lid, &uvs, texture);

        let grow = Vec3::new(LINE, LINE, 0.0);
        let ring = octagon(
            (at - grow).truncate(),
            (size + grow * 2.0).truncate(),
            cut + LINE * 0.6,
        );
        let (low, high) = (low - LINE, high + LINE);
        let mut hull: Vec<Vec<Vec3>> = (0..8)
            .map(|side| {
                let (a, b) = (ring[side], ring[(side + 1) % 8]);
                vec![
                    world(a.x, a.y, low),
                    world(b.x, b.y, low),
                    world(b.x, b.y, high),
                    world(a.x, a.y, high),
                ]
            })
            .collect();
        hull.push(ring.iter().map(|p| world(p.x, p.y, high)).collect());
        self.outline(&hull);
    }

    fn brick(&mut self, at: Vec3, size: Vec3, cut: f32) {
        self.prism(at, size, cut, 'Г', |_, w, h| Painting::brick(w, h));
    }

    fn stone(&mut self, at: Vec3, size: Vec3, cut: f32) {
        self.prism(at, size, cut, 'ё', |_, w, h| Painting::stone(w, h));
    }

    /// Гладкий пояс: светлый верх и один тон по бокам.
    fn band(&mut self, at: Vec3, size: Vec3, cut: f32, top: char, side: char) {
        self.prism(at, size, cut, top, |_, w, h| Painting::new(w, h, side));
    }

    /// Восьмискатный шатёр.
    fn tent(&mut self, at: Vec3, side: f32, cut: f32, height: f32) {
        let ring = octagon(at.truncate(), Vec2::splat(side), cut);
        let middle = at.truncate() + Vec2::splat(side / 2.0);
        let apex = world(middle.x, middle.y, at.z + height);
        let mut hull = Vec::new();
        for way in 0..8 {
            let (a, b) = (ring[way], ring[(way + 1) % 8]);
            let corners = [world(a.x, a.y, at.z), world(b.x, b.y, at.z), apex];
            let mut sheets = Painting::new(48, 48, '~');
            for x in (0..48).step_by(8) {
                sheets.rect(x, 0, 1, 48, '!');
                sheets.rect(x + 1, 0, 1, 48, '^');
            }
            let texture = self.texture(sheets);
            let uvs = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(0.5, 0.0)];
            self.face(&corners, &uvs, texture);
            let out = |p: Vec2| middle + (p - middle) * (1.0 + LINE * 2.0 / side);
            let (a, b) = (out(a), out(b));
            hull.push(vec![
                world(a.x, a.y, at.z - LINE),
                world(b.x, b.y, at.z - LINE),
                apex + Vec3::Y * LINE * 2.0,
            ]);
        }
        self.outline(&hull);
    }

    /// Земля и тень на ней: видно, что башня стоит, а не висит.
    fn ground(&mut self) {
        let mut grass = Painting::new(128, 128, 'g');
        for y in 0..128 {
            for x in 0..128 {
                // Редкие травинки в повторяемом беспорядке.
                let mix = (x * 73 + y * 151 + x * y * 7) % 41;
                if mix < 3 {
                    grass.rect(x, y, 1, 2, ['G', 'G', 'f'][mix as usize]);
                }
            }
        }
        let texture = self.texture(grass);
        let half = 190.0;
        let corners = [
            world(CENTER - half, CENTER - half, -1.0),
            world(CENTER + half, CENTER - half, -1.0),
            world(CENTER + half, CENTER + half, -1.0),
            world(CENTER - half, CENTER + half, -1.0),
        ];
        let tiles = half * 2.0 / 128.0;
        let uvs = [
            Vec2::new(0.0, tiles),
            Vec2::new(tiles, tiles),
            Vec2::new(tiles, 0.0),
            Vec2::ZERO,
        ];
        // Картинка повторяется по земле.
        if let Some(mut image) = self.images.get_mut(&texture) {
            image.sampler =
                bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
                    address_mode_u: bevy::image::ImageAddressMode::Repeat,
                    address_mode_v: bevy::image::ImageAddressMode::Repeat,
                    ..bevy::image::ImageSamplerDescriptor::nearest()
                });
        }
        self.face(&corners, &uvs, texture);

        // Тень уходит от солнца, на север и чуть восточнее.
        let base = octagon(Vec2::splat(3.0), Vec2::splat(114.0), 33.0);
        let slide = Vec2::new(28.0, 66.0);
        let cast: Vec<Vec2> = [0, 1, 2]
            .map(|i| base[i])
            .into_iter()
            .chain([2, 3, 4, 5, 6].map(|i| base[i] + slide))
            .chain([base[6], base[7]])
            .collect();
        let corners: Vec<Vec3> = cast.iter().map(|p| world(p.x, p.y, 0.0)).collect();
        let material = self.materials.add(StandardMaterial {
            base_color: Color::srgba(0.05, 0.08, 0.2, 0.55),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        let uvs = vec![Vec2::ZERO; corners.len()];
        let mesh = self.meshes.add(mesh(&corners, &uvs));
        self.commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(material)));
    }
}

fn build(
    commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut tower = Builder {
        commands,
        meshes: &mut meshes,
        images: &mut images,
        materials: &mut materials,
    };
    tower.ground();
    let v = Vec3::new;

    // Основание, ствол, пояса.
    tower.stone(v(3.0, 3.0, 0.0), v(114.0, 114.0, 8.0), 33.0);
    tower.prism(
        v(6.0, 6.0, 0.0),
        v(108.0, 108.0, 220.0),
        32.0,
        'Д',
        |side, w, h| match side {
            1 => Painting::door_wall(w, h),
            side => Painting::wall(w, h, side % 2 == 1),
        },
    );
    for z in [61.0, 110.0, 150.0] {
        tower.band(v(4.0, 4.0, z), v(112.0, 112.0, 3.0), 33.0, 'Г', '&');
    }

    // Контрфорсы на всех восьми углах: кверху тоньше, на уступах светлый камень.
    for corner in octagon(Vec2::splat(6.0), Vec2::splat(108.0), 32.0) {
        let at = |dx: f32, z: f32| v(corner.x + dx, corner.y + dx, z);
        let size = |w: f32, h: f32| v(w, w, h);
        tower.stone(at(-8.0, 0.0), size(16.0, 12.0), 5.0);
        tower.band(at(-7.0, 12.0), size(14.0, 3.0), 4.0, 'ё', 'Ь');
        tower.brick(at(-6.0, 14.0), size(12.0, 46.0), 4.0);
        for (low, high) in [(59.0, 109.0), (108.0, 149.0), (148.0, 180.0)] {
            tower.band(at(-8.0, low), size(16.0, 5.0), 5.0, 'ё', 'Ь');
            tower.brick(at(-6.0, low + 5.0), size(12.0, high - low - 5.0), 4.0);
        }
        tower.brick(at(-5.0, 180.0), size(10.0, 40.0), 3.0);
        tower.band(at(-7.0, 180.0), size(14.0, 5.0), 4.0, 'ё', 'Ь');
    }

    // Ступени к двери, перпендикулярно юго-восточной грани.
    for (out, width, height) in [(9.0, 24.0, 4.0), (5.0, 20.0, 8.0)] {
        for piece in 0..5 {
            let along = (piece as f32 - 2.0) * width / 5.0;
            let middle = Vec2::new(98.0, 22.0)
                + Vec2::new(1.0, -1.0).normalize() * (out - 5.0)
                + Vec2::new(1.0, 1.0).normalize() * along;
            tower.band(
                v(middle.x - 3.0, middle.y - 3.0, 0.0),
                v(6.0, 6.0, height),
                1.8,
                'ё',
                'Ь',
            );
        }
    }

    // Карниз и шатёр.
    tower.band(v(-1.0, -1.0, 219.0), v(122.0, 122.0, 4.0), 36.0, '@', '~');
    tower.tent(v(-2.0, -2.0, 223.0), 124.0, 36.0, 34.0);

    // Три трубы и мачта.
    for (x, y, z) in [
        (57.0, 34.0, 238.0),
        (76.0, 78.0, 241.0),
        (96.0, 82.0, 233.0),
    ] {
        tower.brick(v(x - 5.0, y - 5.0, z), v(10.0, 10.0, 32.0), 3.0);
        tower.band(v(x - 6.0, y - 6.0, z), v(12.0, 12.0, 9.0), 4.0, 'ё', 'Ь');
        tower.band(
            v(x - 6.0, y - 6.0, z + 27.0),
            v(12.0, 12.0, 3.0),
            4.0,
            'ё',
            'Ь',
        );
        tower.band(
            v(x - 6.0, y - 6.0, z + 32.0),
            v(12.0, 12.0, 2.0),
            4.0,
            'B',
            'Ь',
        );
    }
    tower.band(v(87.0, 83.0, 230.0), v(2.0, 2.0, 62.0), 0.5, '^', '~');
}

// --- Рисунки стен ---

/// Картинка из символов палитры. `y` считается снизу, как в файле постройки.
struct Painting {
    width: i32,
    height: i32,
    dots: Vec<char>,
}

impl Painting {
    fn new(width: i32, height: i32, fill: char) -> Self {
        Self {
            width,
            height,
            dots: vec![fill; (width * height) as usize],
        }
    }

    fn set(&mut self, x: i32, y: i32, symbol: char) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.dots[((self.height - 1 - y) * self.width + x) as usize] = symbol;
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, symbol: char) {
        for y in y..y + height {
            for x in x..x + width {
                self.set(x, y, symbol);
            }
        }
    }

    fn brick(width: i32, height: i32) -> Self {
        let mut wall = Self::new(width, height, 'Д');
        for y in 0..height {
            let row = y / 4;
            for x in 0..width {
                let shifted = x + (row % 2) * 4;
                let kind = (shifted / 8 * 31 + row * 17) % 11;
                let symbol = if y % 4 == 0 || shifted % 8 == 0 {
                    'И'
                } else if kind < 2 {
                    'Г'
                } else if kind == 2 {
                    'Ж'
                } else {
                    'Д'
                };
                wall.set(x, y, symbol);
            }
        }
        wall
    }

    fn stone(width: i32, height: i32) -> Self {
        let mut wall = Self::new(width, height, 'Ь');
        for y in 0..height {
            let row = y / 5;
            for x in 0..width {
                let shifted = x + (row % 2) * 6;
                if y % 5 == 0 || shifted % 12 == 0 {
                    wall.set(x, y, 'Ъ');
                } else if y % 5 == 4 {
                    wall.set(x, y, 'Ы');
                }
            }
        }
        wall
    }

    /// Окно: тёмный проём с круглым или острым верхом и кирпичная дуга с замковым камнем.
    fn opening(
        &mut self,
        middle: i32,
        y: i32,
        width: i32,
        height: i32,
        fill: char,
        is_pointed: bool,
    ) {
        let radius = width as f32 / 2.0;
        let spring = height as f32 - radius;
        let left = middle - width / 2;
        let inside = |dx: f32, dy: f32, grow: f32| {
            let radius = radius + grow;
            if dy < 0.0 || dx.abs() > radius {
                false
            } else if dy <= spring {
                true
            } else if is_pointed {
                dy - spring <= radius - dx.abs() + 1.0
            } else {
                Vec2::new(dx, dy - spring).length() <= radius
            }
        };
        for x in left - 3..left + width + 3 {
            for dy in 0..height + 3 {
                let dx = x as f32 + 0.5 - (left as f32 + radius);
                let level = dy as f32 + 0.5;
                if inside(dx, level, 0.0) {
                    self.set(x, y + dy, fill);
                } else if level > spring && inside(dx, level, 2.5) {
                    self.set(x, y + dy, if dx.abs() < 1.5 { 'ё' } else { 'И' });
                }
            }
        }
        // Подоконник.
        self.rect(left - 1, y - 1, width + 2, 1, 'ё');
    }

    fn oculus(&mut self, middle: i32, y: i32, radius: i32) {
        for dy in -radius - 2..=radius + 2 {
            for dx in -radius - 2..=radius + 2 {
                let out = Vec2::new(dx as f32, dy as f32).length();
                if out <= radius as f32 + 0.3 {
                    self.set(middle + dx, y + dy, 'J');
                } else if out <= radius as f32 + 2.0 {
                    self.set(middle + dx, y + dy, 'ё');
                }
            }
        }
    }

    /// Пояса и кирпичный поясок под карнизом.
    fn trim(&mut self) {
        for y in [60, 109, 149] {
            self.rect(0, y, self.width, 1, 'И');
        }
        for x in (1..self.width).step_by(6) {
            self.rect(x, 207, 3, 9, 'Г');
            self.rect(x, 206, 3, 1, 'И');
        }
        self.rect(0, 216, self.width, 3, 'Г');
        self.rect(0, 0, self.width, 9, 'Ъ');
        self.rect(0, 8, self.width, 1, 'Ы');
    }

    /// Стена с окнами. Косые грани шире прямых, и окна на них раздвинуты так же, как в файле.
    fn wall(width: i32, height: i32, is_slanted: bool) -> Self {
        let mut wall = Self::brick(width, height);
        wall.trim();
        let m = width / 2;
        wall.opening(m, 14, 13, 34, 'J', false);
        wall.opening(m, 70, 13, 30, 'J', false);
        wall.oculus(m, 133, 4);
        let apart = if is_slanted { 8 } else { 5 };
        wall.opening(m - apart, 155, 7, 16, 'J', false);
        wall.opening(m + apart, 155, 7, 16, 'J', false);
        for x in [-11, -4, 4, 11] {
            wall.opening(m + x, 188, 3, 15, 'J', true);
        }
        wall
    }

    /// Грань с дверью.
    fn door_wall(width: i32, height: i32) -> Self {
        let mut wall = Self::brick(width, height);
        wall.trim();
        let m = width / 2;
        wall.opening(m, 8, 17, 38, 'b', false);
        for x in (m - 7..=m + 7).step_by(4) {
            wall.rect(x, 8, 1, 29, 'B');
        }
        wall.rect(m + 4, 24, 1, 4, 'y');
        wall.rect(m - 12, 8, 4, 28, 'Ы');
        wall.rect(m + 9, 8, 4, 28, 'Ы');
        wall.opening(m, 70, 17, 31, 'J', false);
        wall.oculus(m, 133, 5);
        wall.opening(m - 8, 155, 9, 17, 'J', false);
        wall.opening(m + 8, 155, 9, 17, 'J', false);
        for x in [-15, -5, 5, 15] {
            wall.opening(m + x, 188, 5, 16, 'J', true);
        }
        wall
    }
}
