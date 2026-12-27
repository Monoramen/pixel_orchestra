use bevy::{prelude::*,render::view::screenshot::{Screenshot,save_to_disk}};
use pixel_orchestra::{GamePlugin, camera::FullScreen, player::Player, state::GameState, world::to_screen};
fn main() {
    App::new().add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()).set(WindowPlugin {
        primary_window: Some(Window { title: "Pixel Orchestra — menu check".into(),
            resolution:(1440u32,810u32).into(), ..default() }), ..default()
    })).add_plugins(GamePlugin { seed:7, all_found:std::env::args().any(|s|s=="all"),rhodes:false,weather:Some(pixel_orchestra::weather::Weather::Sun),season:None,style:None,skin:None,save_folder:None })
        .insert_resource(FullScreen(false)).add_systems(Update, check).run();
}
fn check(mut commands:Commands, mut frame:Local<usize>,state:Res<State<GameState>>,mut next:ResMut<NextState<GameState>>, mut players:Query<&mut Player>,mut exit:MessageWriter<AppExit>){
    if *state.get()==GameState::Loading{return;}
    *frame+=1;
    match *frame {
        18=>{commands.spawn(Screenshot::primary_window()).observe(save_to_disk("target/menu-art/game.png"));},
        30=>next.set(GameState::Places),
        42=>next.set(GameState::Explore),
        47=>for mut p in &mut players {*p=Player::new(to_screen(Vec2::new(136.,640.)));},
        95=>{commands.spawn(Screenshot::primary_window()).observe(save_to_disk("target/menu-art/ramon.png"));},
        110=>{exit.write(AppExit::Success);},
        _=>()
    }
}
