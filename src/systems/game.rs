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
use crate::model::player::Player;
use crate::systems::touch::{OnDark, ShowWith, TouchKey};
use bevy::{color::palettes::css::GOLD, prelude::*};

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Title,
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
            (
                ShowWith::Keyboard,
                Text::new("Press Enter to continue."),
                font(22.0),
            ),
            (
                ShowWith::Touch,
                TouchKey(KeyCode::Enter),
                OnDark,
                Node {
                    padding: UiRect::axes(px(32), px(16)),
                    ..default()
                },
                BackgroundColor::DEFAULT,
                children![(Text::new("Continue"), font(28.0))],
            ),
        ],
    ));
}

pub fn rescue(
    mut player: ResMut<Player>,
    mut request: ResMut<RescueRequest>,
    mut phase: ResMut<Phase>,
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
        *phase = Phase::Bankrupt;
    }
}

pub fn show_ending(
    phase: Res<Phase>,
    mut panel: Single<&mut Visibility, With<EndPanel>>,
    mut title: Single<&mut Text, With<EndTitle>>,
    mut text: Single<&mut Text, (With<EndText>, Without<EndTitle>)>,
) {
    if !phase.is_changed() {
        return;
    }
    **panel = Visibility::Inherited;
    match *phase {
        Phase::Title | Phase::Playing => **panel = Visibility::Hidden,
        Phase::Won => {
            title.0 = "You have won!".into();
            text.0 = "You retire in style.".into();
        }
        Phase::Bankrupt => {
            title.0 = "You went bankrupt!".into();
            text.0 = "You give up mining and take up farming.".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> App {
        let mut app = App::new();
        app.insert_resource(Player::new(45, SKY_HEIGHT))
            .insert_resource(Phase::Playing)
            .insert_resource(Time::<()>::default())
            .init_resource::<RescueRequest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, rescue.run_if(resource_equals(Phase::Playing)));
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
    fn too_many_rescues() {
        let mut app = game();
        for _ in 0..3 {
            assert_eq!(Phase::Playing, *app.world().resource::<Phase>());
            press(&mut app, KeyCode::KeyR);
            press(&mut app, KeyCode::KeyR);
        }
        assert_eq!(Phase::Bankrupt, *app.world().resource::<Phase>());
    }
}
