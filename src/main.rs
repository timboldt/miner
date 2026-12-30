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

use bevy::{asset::AssetMetaCheck, input::keyboard::keyboard_input_system, prelude::*};
use bevy_simple_tilemap::prelude::*;

mod constants;
use constants::*;

mod model;

mod systems;
use systems::game::Phase;

fn main() {
    let (game, menu) = systems::title::load();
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
        .insert_resource(game.player)
        .insert_resource(game.elevator)
        .insert_resource(game.map)
        .insert_resource(menu)
        .init_resource::<systems::music::Tunes>()
        .insert_resource(systems::sound::Muted(false))
        .insert_resource(systems::touch::detect())
        .init_resource::<systems::touch::Fingers>()
        .add_message::<systems::player::Dug>()
        .add_message::<systems::player::News>()
        .insert_resource(Phase::Title)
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
                systems::title::setup.after(systems::render::setup),
                systems::help::setup,
                systems::touch::setup,
            ),
        )
        .add_systems(
            PreUpdate,
            systems::touch::press_keys.before(keyboard_input_system),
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
                    .run_if(resource_equals(Phase::Playing)),
                systems::player::move_player.run_if(resource_equals(Phase::Playing)),
                (
                    systems::title::choose.run_if(resource_equals(Phase::Title)),
                    systems::title::save.run_if(resource_equals(Phase::Playing)),
                    systems::title::leave_ending.run_if(
                        resource_equals(Phase::Won).or_else(resource_equals(Phase::Bankrupt)),
                    ),
                )
                    // Only one of these, so that a key doesn't count twice.
                    .distributive_run_if(not(resource_changed::<Phase>)),
                (
                    systems::sound::toggle_mute,
                    systems::sound::play_effects,
                    systems::notice::explain_problems,
                    systems::notice::tell_news,
                    systems::notice::show,
                    systems::sound::play_elevator,
                    systems::music::play,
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
                    systems::game::show_ending,
                    systems::title::show,
                    (systems::touch::show_mode, systems::notice::place)
                        .distributive_run_if(resource_changed::<systems::touch::TouchMode>),
                    systems::touch::show_controls,
                ),
            )
                .chain(),
        )
        .run();
}
