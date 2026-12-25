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

use bevy::{asset::AssetMetaCheck, prelude::*};
use bevy_simple_tilemap::prelude::*;

mod constants;
use constants::*;

mod model;
use model::elevator::Elevator;
use model::player::Player;

mod systems;
use systems::game::Outcome;

fn main() {
    App::new()
        .add_plugins(
            // Nearest-neighbor sampling keeps adjacent tiles in the tileset from
            // bleeding into each other.
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(AssetPlugin {
                    // We have no .meta files; on the web, looking for them is a 404 per asset.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Miner".into(),
                        // These two only matter on the web: see web/index.html.
                        canvas: Some("#game".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(SimpleTileMapPlugin)
        .insert_resource(ClearColor(Color::srgb(0.4, 0.4, 0.4)))
        .insert_resource(Time::<Fixed>::from_seconds(ELEVATOR_STEP_SECONDS))
        .insert_resource(Elevator::new(MAX_ELEVATOR_DEPTH))
        .insert_resource(Player::new(PLAYER_START_X, PLAYER_START_Y))
        .insert_resource(systems::sound::Muted(false))
        .add_message::<systems::player::Dug>()
        .add_message::<systems::player::News>()
        .insert_resource(Outcome::Playing)
        .init_resource::<systems::game::RescueRequest>()
        .add_message::<systems::player::Blocked>()
        .add_message::<systems::input::LadderBuilt>()
        .add_systems(
            Startup,
            (
                systems::render::setup,
                systems::miner::setup.after(systems::render::setup),
                systems::sky::setup,
                systems::sound::setup,
                systems::text::setup,
                systems::notice::setup,
                systems::game::setup,
                systems::help::setup,
            ),
        )
        .add_systems(FixedUpdate, systems::elevator::move_elevator)
        .add_systems(
            Update,
            (
                // Input, then movement, then drawing the result.
                (
                    systems::input::build_ladder,
                    systems::input::player_input,
                    systems::input::elevator_input,
                    systems::game::rescue,
                )
                    .chain()
                    .run_if(resource_equals(Outcome::Playing)),
                systems::player::move_player.run_if(resource_equals(Outcome::Playing)),
                systems::game::restart.run_if(not(resource_equals(Outcome::Playing))),
                (
                    systems::sound::toggle_mute,
                    systems::sound::play_effects,
                    systems::notice::explain_problems,
                    systems::notice::tell_news,
                    systems::notice::show,
                    systems::sound::play_elevator,
                    systems::sound::apply_mute,
                )
                    .chain(),
                (
                    systems::miner::show_elevator,
                    systems::miner::show_miner,
                    systems::effects::break_tiles,
                    systems::effects::animate,
                )
                    .chain(),
                (
                    systems::input::camera_input,
                    systems::render::update_tilemap,
                    systems::sky::drift,
                    systems::text::update_money,
                    systems::text::update_supplies,
                    systems::text::update_muted,
                    systems::help::toggle_help,
                    systems::game::show_outcome,
                ),
            )
                .chain(),
        )
        .run();
}
