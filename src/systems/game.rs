//  Copyright 2022 Google LLC
//
//  Licensed under the Apache License, Version 2.0 (the "License");
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at
//
//      https://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.

#![warn(clippy::all)]

//! Rescues, and the end of the game.

use crate::constants::*;
use crate::model::elevator::Elevator;
use crate::model::map::Map;
use crate::model::player::Player;
use bevy::{color::palettes::css::GOLD, prelude::*};

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won,
    Bankrupt,
}

/// The player pressed R. It is expensive, and can lose the game, so it takes a second press.
#[derive(Resource, Default)]
pub struct RescueRequest {
    /// Time left to confirm.
    pub seconds: f32,
}

const CONFIRM_SECONDS: f32 = 4.0;

#[derive(Component)]
pub struct EndPanel;

#[derive(Component)]
pub struct EndTitle;

#[derive(Component)]
pub struct EndText;

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    let font = |size| TextFont {
        font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    commands.spawn((
        EndPanel,
        Visibility::Hidden,
        GlobalZIndex(1),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
        children![
            (
                EndTitle,
                Text::default(),
                font(56.0),
                TextColor(GOLD.into())
            ),
            (EndText, Text::default(), font(28.0)),
            (Text::new("Press Enter to play again."), font(22.0)),
        ],
    ));
}

pub fn rescue(
    mut player: ResMut<Player>,
    mut request: ResMut<RescueRequest>,
    mut outcome: ResMut<Outcome>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    request.seconds = (request.seconds - time.delta_secs()).max(0.0);
    if !keyboard_input.just_pressed(KeyCode::KeyR) {
        return;
    }
    if request.seconds == 0.0 {
        request.seconds = CONFIRM_SECONDS;
        return;
    }
    request.seconds = 0.0;
    if player.can_afford_rescue() {
        player.pay_for_rescue();
        player.move_to(RESCUE_X, RESCUE_Y);
    } else {
        *outcome = Outcome::Bankrupt;
    }
}

pub fn show_outcome(
    outcome: Res<Outcome>,
    mut panel: Single<&mut Visibility, With<EndPanel>>,
    mut title: Single<&mut Text, With<EndTitle>>,
    mut text: Single<&mut Text, (With<EndText>, Without<EndTitle>)>,
) {
    if !outcome.is_changed() {
        return;
    }
    **panel = Visibility::Inherited;
    match *outcome {
        Outcome::Playing => **panel = Visibility::Hidden,
        Outcome::Won => {
            title.0 = "You have won!".into();
            text.0 = "You retire in style.".into();
        }
        Outcome::Bankrupt => {
            title.0 = "You went bankrupt!".into();
            text.0 = "You give up mining and take up farming.".into();
        }
    }
}

pub fn restart(
    mut outcome: ResMut<Outcome>,
    mut player: ResMut<Player>,
    mut map: ResMut<Map>,
    mut elev: ResMut<Elevator>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    if keyboard_input.just_pressed(KeyCode::Enter) {
        *outcome = Outcome::Playing;
        *player = Player::new(PLAYER_START_X, PLAYER_START_Y);
        *map = Map::new();
        *elev = Elevator::new(MAX_ELEVATOR_DEPTH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> App {
        let mut app = App::new();
        app.insert_resource(Player::new(45, SKY_HEIGHT))
            .insert_resource(Map::new())
            .insert_resource(Elevator::new(MAX_ELEVATOR_DEPTH))
            .insert_resource(Outcome::Playing)
            .insert_resource(Time::<()>::default())
            .init_resource::<RescueRequest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(
                Update,
                (
                    rescue.run_if(resource_equals(Outcome::Playing)),
                    restart.run_if(not(resource_equals(Outcome::Playing))),
                )
                    .chain(),
            );
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    #[test]
    fn rescue_needs_confirmation() {
        let mut app = game();
        press(&mut app, KeyCode::KeyR);
        assert_eq!(1000, app.world().resource::<Player>().money());
        press(&mut app, KeyCode::KeyR);
        let player = app.world().resource::<Player>();
        assert_eq!(500, player.money());
        assert_eq!((RESCUE_X, RESCUE_Y), (player.x, player.y));
    }

    #[test]
    fn bankrupt_and_try_again() {
        let mut app = game();
        for _ in 0..3 {
            assert_eq!(Outcome::Playing, *app.world().resource::<Outcome>());
            press(&mut app, KeyCode::KeyR);
            press(&mut app, KeyCode::KeyR);
        }
        assert_eq!(Outcome::Bankrupt, *app.world().resource::<Outcome>());
        press(&mut app, KeyCode::Enter);
        assert_eq!(Outcome::Playing, *app.world().resource::<Outcome>());
        assert_eq!(1000, app.world().resource::<Player>().money());
    }
}
