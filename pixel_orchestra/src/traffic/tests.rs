use super::*;
use crate::world::on_screen;

const FRAME: f32 = 1.0 / 30.0;

/// Улица у парка, улица Мосина, 50 лет ВЛКСМ и перекрёсток с улицей Ленина.
const PLACES: [(&str, f32, f32); 4] = [
    ("улица у парка", -640.0, -1100.0),
    ("улица Мосина", -2600.0, -2260.0),
    ("50 лет ВЛКСМ", -8000.0, -5150.0),
    ("улица Ленина", -12700.0, -5920.0),
];

/// Задевают ли машины друг друга: точки одной по краю кузова внутри другой. Сравниваем на плане:
/// на склоне машины стоят на разной высоте, и на экране они сдвинуты.
fn touches(one: &Pose, other: &Pose) -> bool {
    let half = one.make.size() / 2.0 - 1.0;
    let way = one.way();
    let inside =
        |ahead: f32, right: f32| other.covers(one.middle + way * ahead - way.perp() * right, 1.0);
    (-4..=4).any(|step| {
        let ahead = half.y * step as f32 / 4.0;
        inside(ahead, half.x) || inside(ahead, -half.x)
    })
}

#[test]
fn cars_keep_moving_and_never_touch_each_other() {
    std::thread::scope(|scope| {
        for (name, x, y) in PLACES {
            scope.spawn(move || {
                let hero = Vec2::new(x, y);
                let mut traffic = Traffic::default();
                let (mut seen, mut waiting) = (0, HashMap::<u32, f32>::new());
                let mut worst: f32 = 0.0;
                let frames = 30 * 60 * 20;
                for frame in 0..frames {
                    traffic.advance(&ROADS, FRAME, hero, false);
                    let poses: Vec<_> = traffic.cars.iter().map(|car| car.pose(&ROADS)).collect();
                    for car in &traffic.cars {
                        let seconds = waiting.entry(car.id).or_default();
                        *seconds = if car.speed < 3.0 {
                            *seconds + FRAME
                        } else {
                            0.0
                        };
                        worst = worst.max(*seconds);
                    }
                    if frame % 3 == 0 {
                        for (index, one) in poses.iter().enumerate() {
                            for other in &poses[index + 1..] {
                                let is_hit = touches(one, other) || touches(other, one);
                                if is_hit {
                                    // Оба пути целиком: видно, на каком перекрёстке задели.
                                    let ids = [one, other].map(|pose| {
                                        poses.iter().position(|other| other == pose).unwrap()
                                    });
                                    let cars = ids.map(|id| traffic.cars[id].told(&ROADS));
                                    panic!("{name}, кадр {frame}: {one:?} {other:?} {cars:#?}");
                                }
                            }
                        }
                    }
                    let view = crate::camera::VIEW_SIZE.as_vec2() / 2.0;
                    let is_seen =
                        |pose: &&Pose| to_screen(pose.middle - hero).abs().cmplt(view).all();
                    seen += poses.iter().filter(is_seen).count();
                }
                let seen = seen as f32 / frames as f32;
                println!("{name}: на экране {seen:.2}, дольше всего ждали {worst:.1} с");
                assert!(seen > 0.3, "{name}: {seen}");
                // Мимо двух стоящих подряд проезжают по одной с каждой стороны: очередь, но не затор.
                assert!(worst < 45.0, "{name}: {worst}");
            });
        }
    });
}

#[test]
fn car_stops_before_the_hero_and_goes_on_when_the_way_is_free() {
    // Герой стоит посреди полосы на улице Мосина.
    let lane = ROADS.tracks.iter().filter(|track| !track.is_turn);
    let street = Vec2::new(-3600.0, -2610.0);
    let hero = lane
        .flat_map(|lane| (0..(lane.long / 4.0) as i32).map(|step| lane.point(step as f32 * 4.0)))
        .min_by(|one, other| one.distance(street).total_cmp(&other.distance(street)))
        .unwrap();
    let mut traffic = Traffic::default();
    let mut stopped = 0.0;
    for _ in 0..30 * 120 {
        traffic.advance(&ROADS, FRAME, hero, true);
        let near = traffic.cars.iter().map(|car| (car, car.pose(&ROADS)));
        for (car, pose) in near {
            assert!(!pose.is_near(on_screen(hero), 3.0), "{pose:?}");
            if car.speed < 1.0 && pose.middle.distance(hero) < 80.0 {
                stopped += FRAME;
            }
        }
    }
    assert!(
        stopped > 5.0,
        "перед героем никто не остановился: {stopped}"
    );
    let waiting = |traffic: &Traffic| {
        let near = traffic.cars.iter();
        near.filter(|car| car.speed < 1.0 && car.pose(&ROADS).middle.distance(hero) < 80.0)
            .count()
    };
    (0..30 * 15).for_each(|_| traffic.advance(&ROADS, FRAME, hero, false));
    assert_eq!(waiting(&traffic), 0);
}

#[test]
fn hero_does_not_walk_through_a_car_but_gets_out_of_it() {
    use crate::world::drawn_map::parse;
    let mut map = parse(&["..........", "@.........", ".........."]);
    let start = map.start_position();
    let middle = crate::world::to_plan(start + Vec2::new(70.0, -6.0));
    map.cars = vec![Pose {
        make: Make::ALL[0],
        middle,
        heading: 0,
        level: 0.0,
    }];
    let is_inside = |player: &Player| map.cars[0].is_near(player.ground(), 0.0);
    // Вдоль борта герой скользит, но внутрь не попадает.
    for way in [Vec2::X, Vec2::new(0.9, 0.1), Vec2::new(0.9, -0.1)] {
        let mut player = Player::new(start);
        for _ in 0..120 {
            player.walk(&map, way, 1.0 / 60.0);
            assert!(!is_inside(&player), "{way}: {}", player.ground());
        }
    }
    let mut player = Player::new(start + Vec2::X * 70.0);
    assert!(is_inside(&player));
    (0..120).for_each(|_| player.walk(&map, Vec2::X, 1.0 / 60.0));
    assert!(!is_inside(&player), "{}", player.ground());
}

/// Настоящие системы: машина показана столбцами, у неё есть тень и дым, а на карте — преграда.
#[test]
fn cars_and_their_smoke_appear_in_the_world() {
    let mut app = App::new();
    let step = std::time::Duration::from_millis(33);
    let hero = on_screen(Vec2::new(-2600.0, -2260.0));
    app.add_plugins(MinimalPlugins)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
        .insert_resource(Assets::<Image>::default())
        .insert_resource(Assets::<TextureAtlasLayout>::default())
        .insert_resource(WorldMap::new(IVec2::ZERO))
        .insert_resource(Sky::settled(crate::weather::Weather::Sun))
        .init_resource::<Streets>()
        .init_resource::<Puffs>()
        .init_resource::<Lamps>()
        .init_resource::<Daytime>()
        .init_resource::<Pictures>()
        .add_systems(Update, (drive, show_cars, show_smoke, show_lamps).chain());
    app.world_mut().spawn(Player::new(hero));
    let (mut most_cars, mut most_smoke, mut most_beams) = (0, 0, 0);
    for _ in 0..30 * 40 {
        app.update();
        let world = app.world();
        most_cars = most_cars.max(world.resource::<WorldMap>().cars.len());
        most_smoke = most_smoke.max(world.resource::<Puffs>().smoke.puffs.len());
        most_beams = most_beams.max(world.resource::<Lamps>().beams.len());
        let pictures = world.resource::<Pictures>();
        assert_eq!(
            pictures.shown.len(),
            world.resource::<WorldMap>().cars.len()
        );
    }
    assert!(most_cars > 0 && most_smoke > 5, "{most_cars} {most_smoke}");
    let world = app.world_mut();
    let beams = world.query::<&Glow>().iter(world).count();
    assert!(most_beams >= 1 && beams == world.resource::<Lamps>().beams.len());
    let count = world.query::<&TrafficSprite>().iter(world).count();
    assert!(count < 400, "спрайты копятся: {count}");
}

/// Каждая машина под разными углами и дым: `cargo test save_traffic -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_traffic_pictures() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/traffic");
    std::fs::create_dir_all(&folder).unwrap();
    const CELL: i32 = 128;
    const COLUMNS: i32 = 12;
    let size = IVec2::new(CELL * COLUMNS, CELL * (Make::ALL.len() as i32 + 1));
    let mut rgb = vec![[0x8fu8, 0x8a, 0x84]; (size.x * size.y) as usize];
    let mut put = |sheet: &crate::art::pixels::PixelSheet, corner: IVec2, part: f32| {
        for (index, dot) in sheet.rgba.chunks_exact(4).enumerate() {
            let at =
                corner + IVec2::new((index % sheet.width) as i32, (index / sheet.width) as i32);
            let is_in = at.cmpge(IVec2::ZERO).all() && at.cmplt(size).all();
            if is_in && dot[3] > 0 {
                let old = &mut rgb[(at.y * size.x + at.x) as usize];
                for (old, new) in old.iter_mut().zip(dot) {
                    *old = (f32::from(*old) * (1.0 - part) + f32::from(*new) * part) as u8;
                }
            }
        }
    };
    // Файлы построек читаются один раз, это не в счёт.
    drop(Frame::new(Make::ALL[0], 0));
    let mut slowest = std::time::Duration::ZERO;
    for (row, make) in Make::ALL.into_iter().enumerate() {
        for column in 0..COLUMNS {
            let heading = (column * 6 + 1) as u8;
            let start = std::time::Instant::now();
            let frame = Frame::new(make, heading);
            slowest = slowest.max(start.elapsed());
            let pose = Pose {
                make,
                middle: Vec2::ZERO,
                heading,
                level: 0.0,
            };
            let cell = IVec2::new(column, row as i32) * CELL + CELL / 2 + IVec2::Y * 16;
            let corner = |rect: Rect| cell + Vec2::new(rect.min.x, -rect.max.y).as_ivec2();
            put(&frame.shadow, corner(frame.shadow_rect(&pose)), 0.42);
            put(&frame.sheet, corner(frame.rect(&pose)), 1.0);
        }
    }
    println!("рисунок машины: не дольше {slowest:?}");
    put(&smoke::sheet(), IVec2::new(16, size.y - CELL / 2), 1.0);
    let mut file = format!("P6 {} {} 255\n", size.x, size.y).into_bytes();
    file.extend(rgb.into_iter().flatten());
    std::fs::write(folder.join("cars.ppm"), file).unwrap();

    // Полосы сверху, север вверху: синие — полосы, белые — повороты, красные — участки.
    const DOT: f32 = 8.0;
    let (low, high) = (Vec2::new(-15000.0, -9000.0), Vec2::new(2200.0, 1000.0));
    let size = ((high - low) / DOT).as_ivec2();
    let mut rgb = vec![[40u8, 52, 44]; (size.x * size.y) as usize];
    for track in &ROADS.tracks {
        for step in 0..(track.long / 4.0) as i32 {
            let along = step as f32 * 4.0;
            let at = ((track.point(along) - low) / DOT).as_ivec2();
            let is_zone = track
                .zones
                .iter()
                .any(|zone| (zone.from..zone.to).contains(&along));
            if at.cmpge(IVec2::ZERO).all() && at.cmplt(size).all() {
                rgb[((size.y - 1 - at.y) * size.x + at.x) as usize] = match track.is_turn {
                    true => [240, 240, 240],
                    false if is_zone => [230, 80, 70],
                    false => [110, 170, 240],
                };
            }
        }
    }
    let mut file = format!("P6 {} {} 255\n", size.x, size.y).into_bytes();
    file.extend(rgb.into_iter().flatten());
    std::fs::write(folder.join("roads.ppm"), file).unwrap();
}
