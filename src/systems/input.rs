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

use crate::constants::*;
use crate::model::elevator::Elevator;
use crate::model::map::{Map, TileType};
use crate::model::player::Player;
use crate::model::rules::LADDER_COST;
use crate::systems::miner::Miner;
use crate::systems::player::Blocked;
use crate::systems::touch::{CONTROLS_HEIGHT, Fingers, TouchMode};
use bevy::prelude::*;

/// The player put up a ladder.
#[derive(Message)]
pub struct LadderBuilt;

const ARROWS: [KeyCode; 4] = [
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
];

/// How long to hold down an arrow key before it starts to repeat.
const HOLD_SECONDS: f32 = 0.25;
/// Just faster than the miner is drawn walking, so that it looks smooth.
const WALK_SECONDS: f32 = 0.14;
/// Slower, to leave time to let go before wasting supplies.
const DIG_SECONDS: f32 = 0.25;

/// Repeats the most recent arrow key for as long as it is held down.
#[derive(Default)]
pub struct HeldArrow {
    key: Option<KeyCode>,
    /// Time until the next step.
    wait: f32,
    repeating: bool,
}

impl HeldArrow {
    /// Returns the key to act on now, if any.
    fn step(&mut self, keys: &ButtonInput<KeyCode>, seconds: f32) -> Option<KeyCode> {
        if let Some(key) = ARROWS.into_iter().find(|k| keys.just_pressed(*k)) {
            *self = HeldArrow {
                key: Some(key),
                wait: HOLD_SECONDS,
                repeating: false,
            };
            return self.key;
        }
        if !self.key.is_some_and(|k| keys.pressed(k)) {
            // Go back to another key that is still down.
            self.key = ARROWS.into_iter().find(|k| keys.pressed(*k));
        }
        self.key?;
        self.wait -= seconds;
        if self.wait > 0.0 {
            return None;
        }
        self.repeating = true;
        self.wait = WALK_SECONDS;
        self.key
    }
}

pub fn player_input(
    mut player: ResMut<Player>,
    map: Res<Map>,
    mut elev: ResMut<Elevator>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut held: Local<HeldArrow>,
) {
    let depth = elev.depth();
    let player_in_elevator = player.x == ELEVATOR_SHAFT_X && (player.y - SKY_HEIGHT) == depth;

    let mut step = held.step(&keyboard_input, time.delta_secs());
    if player_in_elevator && held.repeating {
        // Keep the elevator running, instead of stopping at every level.
        step = held.key;
    }
    match step {
        Some(KeyCode::ArrowLeft) if player.x > 1 => {
            player.target_x = player.x - 1;
        }
        Some(KeyCode::ArrowRight) if player.x < MAP_WIDTH - 3 => {
            player.target_x = player.x + 1;
        }
        Some(KeyCode::ArrowUp) => {
            if player_in_elevator {
                elev.set_target_depth(depth - 1);
            } else if player.y > SKY_HEIGHT {
                player.target_y = player.y - 1;
            }
        }
        Some(KeyCode::ArrowDown) => {
            if player_in_elevator {
                elev.set_target_depth(depth + 1);
            } else if player.y < MAP_HEIGHT - 2 {
                player.target_y = player.y + 1;
            }
        }
        _ => {}
    }
    if step.is_some()
        && !matches!(
            map.tile(player.target_x, player.target_y),
            TileType::Empty | TileType::Ladder | TileType::Sky
        )
    {
        held.wait = held.wait.max(DIG_SECONDS);
    }

    player.rock_hammer =
        keyboard_input.pressed(KeyCode::ShiftLeft) || keyboard_input.pressed(KeyCode::ShiftRight);
}

pub fn build_ladder(
    mut player: ResMut<Player>,
    mut map: ResMut<Map>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut built: MessageWriter<LadderBuilt>,
    mut blocked: MessageWriter<Blocked>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyL)
        && player.x < ELEVATOR_SHAFT_X
        && map.tile(player.x, player.y) == TileType::Empty
    {
        if player.use_supplies(LADDER_COST) {
            map.set_tile(player.x, player.y, TileType::Ladder);
            built.write(LadderBuilt);
        } else {
            blocked.write(Blocked::NoSupplies);
        }
    }
}

pub fn elevator_input(
    mut elev: ResMut<Elevator>,
    player: Res<Player>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    if keyboard_input.just_pressed(KeyCode::Space) {
        elev.set_target_depth(player.y - SKY_HEIGHT);
    } else if keyboard_input.just_pressed(KeyCode::KeyH) {
        elev.set_target_depth(-SKY_HEIGHT);
    } else if keyboard_input.just_pressed(KeyCode::KeyB) {
        elev.set_target_depth(MAP_HEIGHT - SKY_HEIGHT);
    }
}

pub fn camera_input(
    mut tf: Single<&mut Transform, With<Camera2d>>,
    window: Single<&Window>,
    miner: Single<&Miner>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    touch: (Res<TouchMode>, Res<Fingers>),
    time: Res<Time>,
) {
    const ZOOM_SPEED: f32 = 10.0;

    if keyboard_input.pressed(KeyCode::KeyX) {
        tf.scale -= Vec3::splat(ZOOM_SPEED) * time.delta_secs();
    } else if keyboard_input.pressed(KeyCode::KeyZ) {
        tf.scale += Vec3::splat(ZOOM_SPEED) * time.delta_secs();
    }

    let (mode, fingers) = touch;
    if fingers.pinch != 1.0 {
        // No further out than the whole map.
        let whole = Vec2::new(MAP_WIDTH as f32, MAP_HEIGHT as f32) * TILE_SIZE as f32;
        let limit = (whole / window.size().max(Vec2::ONE)).max_element();
        tf.scale = (tf.scale * fingers.pinch).min(Vec3::splat(limit));
    }

    tf.scale = tf.scale.max(Vec3::ONE);
    // Follow the player, but don't show the emptiness beyond the edges of the map.
    let view = window.size() * tf.scale.truncate();
    tf.translation.x = camera_axis(miner.position().x, MAP_WIDTH, view.x, 0.0);
    // Except to keep the bottom of the mine clear of the touch controls.
    let margin = if mode.0 {
        CONTROLS_HEIGHT * tf.scale.y
    } else {
        0.0
    };
    tf.translation.y = -camera_axis(miner.position().y, MAP_HEIGHT, view.y, margin);
}

/// Where to center the camera along one axis, given the player's position in tiles, the number of tiles in the
/// map, the length of the visible area, and how much of it may go past the far end of the map.
fn camera_axis(player: f32, map_tiles: i32, view: f32, margin: f32) -> f32 {
    let tile = TILE_SIZE as f32;
    // Tiles are centered on their coordinates, so the map starts half a tile before zero.
    let min = -tile / 2.0 + view / 2.0;
    let max = (map_tiles as f32 - 0.5) * tile + margin - view / 2.0;
    if min > max {
        // The whole map fits: center it.
        (min + max) / 2.0
    } else {
        (player * tile).clamp(min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many steps a held arrow takes in the given number of frames.
    fn steps(held: &mut HeldArrow, keys: &ButtonInput<KeyCode>, frames: usize) -> usize {
        (0..frames)
            .filter(|_| held.step(keys, 1.0 / 60.0).is_some())
            .count()
    }

    #[test]
    fn tapping_takes_one_step() {
        let (mut held, mut keys) = (HeldArrow::default(), ButtonInput::default());
        keys.press(KeyCode::ArrowLeft);
        assert_eq!(1, steps(&mut held, &keys, 1));
        keys.clear();
        assert_eq!(0, steps(&mut held, &keys, 10));
        keys.release(KeyCode::ArrowLeft);
        assert_eq!(0, steps(&mut held, &keys, 100));
    }

    #[test]
    fn holding_repeats() {
        let (mut held, mut keys) = (HeldArrow::default(), ButtonInput::default());
        keys.press(KeyCode::ArrowLeft);
        assert_eq!(1, steps(&mut held, &keys, 1));
        keys.clear();
        let count = steps(&mut held, &keys, 60);
        assert!((5..=7).contains(&count), "{count}");
    }

    #[test]
    fn latest_arrow_wins() {
        let (mut held, mut keys) = (HeldArrow::default(), ButtonInput::default());
        keys.press(KeyCode::ArrowLeft);
        held.step(&keys, 0.01);
        keys.clear();
        keys.press(KeyCode::ArrowDown);
        assert_eq!(Some(KeyCode::ArrowDown), held.step(&keys, 0.01));
        keys.clear();
        assert_eq!(Some(KeyCode::ArrowDown), held.step(&keys, 1.0));
        keys.release(KeyCode::ArrowDown);
        assert_eq!(Some(KeyCode::ArrowLeft), held.step(&keys, 1.0));
    }

    // A 40-tile map spans -32 to 2528.

    #[test]
    fn camera_follows_player_in_the_middle() {
        assert_eq!(1280.0, camera_axis(20.0, 40, 1000.0, 0.0));
    }

    #[test]
    fn camera_stops_at_map_edges() {
        assert_eq!(-32.0 + 500.0, camera_axis(1.0, 40, 1000.0, 0.0));
        assert_eq!(2528.0 - 500.0, camera_axis(38.0, 40, 1000.0, 0.0));
    }

    #[test]
    fn camera_leaves_room_for_controls_at_the_far_end() {
        assert_eq!(-32.0 + 500.0, camera_axis(1.0, 40, 1000.0, 200.0));
        assert_eq!(2728.0 - 500.0, camera_axis(38.0, 40, 1000.0, 200.0));
    }

    #[test]
    fn camera_centers_map_smaller_than_view() {
        assert_eq!(1248.0, camera_axis(1.0, 40, 5000.0, 0.0));
        assert_eq!(1248.0, camera_axis(38.0, 40, 5000.0, 0.0));
    }
}
