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

//! What it looks like when a tile breaks: it cracks and shrinks away, and bits fly off.

use crate::constants::*;
use crate::model::map::TileType;
use crate::systems::miner::world_position;
use crate::systems::player::Dug;
use crate::systems::render::{Tileset, sprite_index};
use bevy::prelude::*;

const BREAK_SECONDS: f32 = 0.2;
const GRAVITY: f32 = 900.0;

/// Something that disappears by itself.
#[derive(Component)]
pub struct Fading {
    age: f32,
    lifetime: f32,
}

/// Debris flies; without this, a fading sprite shrinks in place.
#[derive(Component)]
pub struct Velocity(Vec2);

pub fn break_tiles(mut commands: Commands, mut dug: MessageReader<Dug>, tileset: Res<Tileset>) {
    for dig in dug.read() {
        let center = vec2(dig.x as f32, dig.y as f32);

        // The map has already changed, so put a picture of the old tile over top.
        commands.spawn((
            tileset.sprite(sprite_index(dig.tile)),
            Transform::from_translation(world_position(center, BREAKING_TILE_Z)),
            Fading {
                age: 0.0,
                lifetime: BREAK_SECONDS,
            },
            children![(
                tileset.sprite(SpriteIndex::Cracks as u32),
                Transform::from_xyz(0.0, 0.0, 0.1),
            )],
        ));

        let (count, colors) = debris(dig.tile);
        for i in 0..count {
            let angle = rand::random_range(0.0..std::f32::consts::TAU);
            let direction = Vec2::from_angle(angle);
            let start = world_position(center, DEBRIS_Z) + (direction * 14.0).extend(0.0);
            let speed = rand::random_range(60.0..200.0);
            commands.spawn((
                // Whole art pixels, which are two of ours.
                Sprite::from_color(
                    colors[i % colors.len()],
                    Vec2::splat(2.0 * rand::random_range(2..=4) as f32),
                ),
                Transform::from_translation(start),
                Velocity(direction * speed + vec2(0.0, 120.0)),
                Fading {
                    age: 0.0,
                    lifetime: rand::random_range(0.3..0.6),
                },
            ));
        }
    }
}

/// How many bits fly off a tile, and in which colors.
fn debris(tile: TileType) -> (usize, [Color; 3]) {
    let (count, colors) = match tile {
        TileType::Rock { .. } => (14, [0x8a8578, 0x5f5b52, 0xaaa595]),
        TileType::Water => (16, [0x3a8ee6, 0x8cc4ff, 0x1f63b8]),
        TileType::Treasure { value: 0 } => (18, [0xd3dde5, 0xf7fbff, 0x7c8a99]),
        TileType::Treasure { value: 1 } => (18, [0xffdc4a, 0xfff6ad, 0xc98a12]),
        TileType::Treasure { value: 2 } => (18, [0x7cc3cc, 0xc2f0f2, 0x3f7f8c]),
        TileType::Treasure { .. } => (18, [0xff7fb2, 0xffc9de, 0xc22c74]),
        _ => (12, [0xb5803f, 0x8f6229, 0xd0a05c]),
    };
    (
        count,
        colors.map(|c| Srgba::rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).into()),
    )
}

pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(
        Entity,
        &mut Fading,
        &mut Transform,
        &mut Sprite,
        Option<&mut Velocity>,
    )>,
) {
    let seconds = time.delta_secs();
    for (entity, mut fading, mut tf, mut sprite, velocity) in &mut query {
        fading.age += seconds;
        if fading.age >= fading.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let left = 1.0 - fading.age / fading.lifetime;
        if let Some(mut velocity) = velocity {
            velocity.0.y -= GRAVITY * seconds;
            tf.translation += (velocity.0 * seconds).extend(0.0);
            sprite.color.set_alpha((left * 2.0).min(1.0));
        } else {
            // Hold together long enough to show the cracks.
            tf.scale = Vec2::splat((left * 1.6).min(1.0)).extend(1.0);
        }
    }
}
