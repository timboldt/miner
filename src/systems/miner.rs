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

//! Draws the miner and the elevator, gliding between tiles.
//!
//! The rules of the game move `Player` and `Elevator` a whole tile at a time. Nothing here affects
//! that: the sprites just follow along behind.

use std::collections::VecDeque;

use crate::constants::*;
use crate::model::elevator::Elevator;
use crate::model::map::{Map, TileType};
use crate::model::player::Player;
use crate::systems::player::Dug;
use bevy::prelude::*;

/// Speeds are in tiles per second.
const MOVE_SPEED: f32 = 7.0;
/// How much faster to go for each tile that we have fallen behind.
const CATCH_UP: f32 = 7.0;
/// Slightly faster than the elevator really is, so that it never falls behind.
const ELEVATOR_SPEED: f32 = 1.05 / ELEVATOR_STEP_SECONDS as f32;
/// For getting the miner's feet onto the elevator's floor.
const BOARDING_SPEED: f32 = 30.0;

/// The picture of the car is this much taller than a tile, to fit the roof above the miner.
const CAR_HEADROOM: f32 = 0.25;
/// Where the cable comes out from under the top of the tower, in tiles from the top of the map.
const CABLE_TOP: f32 = SKY_HEIGHT as f32 - 1.5 + 17.0 / 32.0;

const SWING_SECONDS: f32 = 0.28;

// Frames in miner.png. See scripts/make-art.py.
const IDLE: usize = 0;
const WALK: usize = 2;
const WALK_FRAMES: usize = 6;
const CLIMB: usize = 8;
const FALL: usize = 10;
const DIG: usize = 12;
const DIG_FRAMES: usize = 4;

/// The miner, as seen on the screen. Positions are in tiles, with y pointing down.
#[derive(Component)]
pub struct Miner {
    position: Vec2,
    /// Tiles that the player has already been to, but the sprite hasn't. The last is where the
    /// player is now.
    path: VecDeque<IVec2>,
    /// The player's tile, last time we looked.
    tile: IVec2,
    /// Time left in the current swing of the pickaxe.
    swing: f32,
    /// Tiles moved, to pace the legs.
    distance: f32,
}

impl Miner {
    fn new(tile: IVec2) -> Self {
        Miner {
            position: tile.as_vec2(),
            path: VecDeque::new(),
            tile,
            swing: 0.0,
            distance: 0.0,
        }
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    /// Notes where the player is now.
    fn follow(&mut self, tile: IVec2) {
        if tile == self.tile {
            return;
        }
        let step = (tile - self.tile).abs();
        if step.x + step.y > 2 {
            // Rescued! Don't fly through the rock.
            self.path.clear();
            self.position = tile.as_vec2();
        } else {
            self.path.push_back(tile);
        }
        self.tile = tile;
    }

    /// Moves along the path, and returns the direction of travel, or zero when standing still.
    fn advance(&mut self, seconds: f32) -> Vec2 {
        let behind = self.path.len().saturating_sub(1) as f32;
        let mut left = (MOVE_SPEED + CATCH_UP * behind) * seconds;
        let mut direction = Vec2::ZERO;
        while let Some(next) = self.path.front() {
            let offset = next.as_vec2() - self.position;
            let length = offset.length();
            if length > 0.0 {
                direction = offset / length;
            }
            if length > left {
                self.position += direction * left;
                self.distance += left;
                break;
            }
            self.position = next.as_vec2();
            self.distance += length;
            left -= length;
            self.path.pop_front();
        }
        direction
    }

    /// Stands on the elevator's floor. Returns false if still on the way there.
    fn ride(&mut self, elevator_y: f32, seconds: f32) -> bool {
        let shaft = ELEVATOR_SHAFT_X as f32;
        if self.position.x != shaft || (self.position.y - elevator_y).abs() > 1.5 {
            return false;
        }
        self.path.clear();
        self.position.y = move_towards(self.position.y, elevator_y, BOARDING_SPEED * seconds);
        true
    }
}

#[derive(Component)]
pub struct ElevatorCar {
    /// In tiles, from the top of the map.
    y: f32,
}

#[derive(Component)]
pub struct ElevatorCable;

fn move_towards(from: f32, to: f32, step: f32) -> f32 {
    from + (to - from).clamp(-step, step)
}

/// Converts tiles to world coordinates.
pub fn world_position(tile: Vec2, z: f32) -> Vec3 {
    (tile * vec2(1.0, -1.0) * TILE_SIZE as f32).extend(z)
}

pub fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    player: Res<Player>,
    elev: Res<Elevator>,
) {
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(TILE_SIZE as u32), 8, 2, None, None);
    commands.spawn((
        Miner::new(ivec2(player.x, player.y)),
        Sprite::from_atlas_image(
            asset_server.load("miner.png"),
            TextureAtlas {
                layout: texture_atlas_layouts.add(layout),
                index: IDLE,
            },
        ),
    ));
    // The back of the car goes behind the miner, and the front goes in front.
    let car_size = uvec2(TILE_SIZE as u32, 80);
    let car_layout =
        texture_atlas_layouts.add(TextureAtlasLayout::from_grid(car_size, 2, 1, None, None));
    let car_image = asset_server.load("elevator.png");
    let car_sprite = |index| {
        Sprite::from_atlas_image(
            car_image.clone(),
            TextureAtlas {
                layout: car_layout.clone(),
                index,
            },
        )
    };
    commands.spawn((
        ElevatorCar {
            y: (SKY_HEIGHT + elev.depth()) as f32,
        },
        car_sprite(1),
        children![(
            car_sprite(0),
            Transform::from_xyz(0.0, 0.0, ELEVATOR_BACK_Z - ELEVATOR_Z),
        )],
    ));
    commands.spawn((
        ElevatorCable,
        Sprite::from_color(Color::srgb_u8(0x87, 0x94, 0xa0), Vec2::ONE),
    ));
}

pub fn show_elevator(
    elev: Res<Elevator>,
    time: Res<Time>,
    car: Single<(&mut ElevatorCar, &mut Transform)>,
    mut cable_tf: Single<&mut Transform, (With<ElevatorCable>, Without<ElevatorCar>)>,
) {
    let (mut car, mut car_tf) = car.into_inner();
    let x = ELEVATOR_SHAFT_X as f32;

    car.y = move_towards(
        car.y,
        (SKY_HEIGHT + elev.depth()) as f32,
        ELEVATOR_SPEED * time.delta_secs(),
    );
    car_tf.translation = world_position(vec2(x, car.y - CAR_HEADROOM / 2.0), ELEVATOR_Z);

    // The cable runs from the tower to the top of the car.
    let bottom = car.y - 0.5 - CAR_HEADROOM;
    cable_tf.translation = world_position(vec2(x, (CABLE_TOP + bottom) / 2.0), CABLE_Z);
    cable_tf.scale = vec3(4.0, (bottom - CABLE_TOP) * TILE_SIZE as f32, 1.0);
}

pub fn show_miner(
    player: Res<Player>,
    elev: Res<Elevator>,
    map: Res<Map>,
    time: Res<Time>,
    mut dug: MessageReader<Dug>,
    car: Single<&ElevatorCar>,
    miner: Single<(&mut Miner, &mut Sprite, &mut Transform), Without<ElevatorCar>>,
) {
    let (mut miner, mut sprite, mut tf) = miner.into_inner();
    let seconds = time.delta_secs();

    miner.swing = (miner.swing - seconds).max(0.0);
    for dig in dug.read() {
        miner.swing = SWING_SECONDS;
        let dx = dig.x as f32 - miner.position.x;
        // Digging straight up or down doesn't turn us around.
        if dx.abs() > 0.5 {
            sprite.flip_x = dx < 0.0;
        }
    }

    miner.follow(ivec2(player.x, player.y));
    let in_elevator = player.x == ELEVATOR_SHAFT_X && player.y - SKY_HEIGHT == elev.depth();
    let riding = in_elevator && miner.ride(car.y, seconds);
    let direction = if riding {
        Vec2::ZERO
    } else {
        miner.advance(seconds)
    };
    if direction.x != 0.0 && miner.swing == 0.0 {
        sprite.flip_x = direction.x < 0.0;
    }

    let here = miner.position.round().as_ivec2();
    let on_ladder = map.tile(here.x, here.y) == TileType::Ladder;
    let frame = if miner.swing > 0.0 {
        let done = 1.0 - miner.swing / SWING_SECONDS;
        DIG + ((done * DIG_FRAMES as f32) as usize).min(DIG_FRAMES - 1)
    } else if direction.x != 0.0 {
        // A full cycle, which is two steps, every tile and a half.
        WALK + (miner.distance / 1.5 * WALK_FRAMES as f32) as usize % WALK_FRAMES
    } else if direction.y < 0.0 || (direction.y > 0.0 && on_ladder) {
        CLIMB + (miner.distance * 3.0) as usize % 2
    } else if direction.y > 0.0 {
        FALL + (time.elapsed_secs() * 10.0) as usize % 2
    } else {
        // Breathe out, and blink, for a moment every couple of seconds.
        IDLE + usize::from(time.elapsed_secs() % 2.2 > 1.9)
    };
    if let Some(atlas) = &mut sprite.texture_atlas {
        atlas.index = frame;
    }
    tf.translation = world_position(miner.position, PLAYER_Z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glides_to_the_next_tile() {
        let mut m = Miner::new(ivec2(5, 5));
        assert_eq!(Vec2::ZERO, m.advance(0.1));

        m.follow(ivec2(6, 5));
        assert_eq!(Vec2::X, m.advance(0.5 / MOVE_SPEED));
        assert!((m.position().x - 5.5).abs() < 0.001);
        m.advance(1.0);
        assert_eq!(vec2(6.0, 5.0), m.position());
        assert_eq!(Vec2::ZERO, m.advance(0.1));
    }

    #[test]
    fn goes_around_corners() {
        let mut m = Miner::new(ivec2(5, 5));
        m.follow(ivec2(6, 5));
        m.follow(ivec2(6, 6));
        while m.advance(0.01) != Vec2::ZERO {
            // Always lined up with one tile or the other.
            assert!(m.position().x == 6.0 || m.position().y == 5.0);
        }
        assert_eq!(vec2(6.0, 6.0), m.position());
    }

    #[test]
    fn keeps_up_with_a_long_fall() {
        let mut m = Miner::new(ivec2(5, 0));
        for y in 1..=50 {
            m.follow(ivec2(5, y));
        }
        m.advance(0.1);
        for _ in 0..60 {
            m.advance(1.0 / 60.0);
        }
        assert_eq!(vec2(5.0, 50.0), m.position());
    }

    #[test]
    fn rescue_is_immediate() {
        let mut m = Miner::new(ivec2(5, 40));
        m.follow(ivec2(6, 40));
        m.follow(ivec2(ELEVATOR_SHAFT_X, SKY_HEIGHT));
        assert_eq!(
            vec2(ELEVATOR_SHAFT_X as f32, SKY_HEIGHT as f32),
            m.position()
        );
        assert_eq!(Vec2::ZERO, m.advance(0.1));
    }

    #[test]
    fn rides_only_after_boarding() {
        let mut m = Miner::new(ivec2(ELEVATOR_SHAFT_X - 1, 5));
        m.follow(ivec2(ELEVATOR_SHAFT_X, 5));
        assert!(!m.ride(5.0, 0.1));
        m.advance(1.0);
        assert!(m.ride(5.4, 0.1));
        assert_eq!(5.4, m.position().y);
    }
}
