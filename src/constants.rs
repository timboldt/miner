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

pub const TILE_SIZE: i32 = 64;
pub const MAP_WIDTH: i32 = 50;
pub const MAP_HEIGHT: i32 = 50;
pub const PLAYER_START_X: i32 = MAP_WIDTH - 5;
pub const PLAYER_START_Y: i32 = SKY_HEIGHT;
pub const RESCUE_X: i32 = 30;
pub const RESCUE_Y: i32 = SKY_HEIGHT;
pub const MAX_ELEVATOR_DEPTH: i32 = MAP_HEIGHT - SKY_HEIGHT - 2;
pub const ELEVATOR_STEP_SECONDS: f64 = 0.1;
pub const ELEVATOR_SHAFT_X: i32 = MAP_WIDTH - 3;
pub const SKY_HEIGHT: i32 = 3;
pub const GRASS_LEVEL: i32 = SKY_HEIGHT + 1;

/// Tilemap layer for the parts of the elevator that don't move.
pub const ELEVATOR_LAYER: i32 = 2;

// Sprites, from back to front. The tilemap is at zero.
pub const SKY_Z: f32 = -2.0;
pub const CLOUD_Z: f32 = -1.0;
pub const BUILDING_Z: f32 = 0.5;
pub const BREAKING_TILE_Z: f32 = 1.0;
pub const ELEVATOR_BACK_Z: f32 = 1.5;
pub const PLAYER_Z: f32 = 2.0;
pub const CABLE_Z: f32 = 3.0;
pub const ELEVATOR_Z: f32 = 4.0;
pub const DEBRIS_Z: f32 = 5.0;

pub enum SpriteIndex {
    Empty = 0,
    Dirt,

    Stone0 = 2,

    // Four of each, side by side.
    Grass = 25,
    Topsoil = 35,
    Border = 8,
    Sky,

    Ladder = 11,
    Cracks,
    Water0 = 13,

    Silver = 17,
    Gold,
    Gems,
    Platinum = 10,

    TowerTopLeft = 20,
    TowerTopRight,
    TowerBottomLeft = 30,
    TowerBottomRight,
}
