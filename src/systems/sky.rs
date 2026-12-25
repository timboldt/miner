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

//! The sky, with clouds drifting by behind the buildings.

use crate::constants::*;
use crate::systems::miner::world_position;
use bevy::prelude::*;

const CLOUD_SIZE: UVec2 = uvec2(112, 40);

/// Where the sky starts and ends, in tiles. The outermost columns of the map are border.
const LEFT: f32 = 0.5;
const RIGHT: f32 = MAP_WIDTH as f32 - 1.5;

/// Clouds fade in and out over this many tiles, so that they don't stick out over the border.
const FADE: f32 = 2.0;

#[derive(Component)]
pub struct Cloud {
    /// Tiles per second.
    speed: f32,
}

pub fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let size = vec2(RIGHT - LEFT, SKY_HEIGHT as f32);
    let center = vec2((LEFT + RIGHT) / 2.0, (SKY_HEIGHT + 1) as f32 / 2.0);
    commands.spawn((
        Sprite {
            image: asset_server.load("sky.png"),
            custom_size: Some(size * TILE_SIZE as f32),
            ..default()
        },
        Transform::from_translation(world_position(center, SKY_Z)),
    ));

    let image = asset_server.load("clouds.png");
    let layout =
        texture_atlas_layouts.add(TextureAtlasLayout::from_grid(CLOUD_SIZE, 3, 1, None, None));
    // Position in tiles, which cloud, and speed. Further up is closer to us, and so faster.
    for (x, y, index, speed) in [
        (4.0, 1.1, 0, 0.16),
        (10.5, 1.9, 1, 0.09),
        (16.0, 1.3, 2, 0.14),
        (22.5, 1.8, 1, 0.10),
        (27.0, 1.0, 2, 0.17),
        (33.5, 1.4, 0, 0.13),
        (38.5, 1.9, 1, 0.08),
        (44.0, 1.2, 2, 0.15),
    ] {
        commands.spawn((
            Cloud { speed },
            Sprite::from_atlas_image(
                image.clone(),
                TextureAtlas {
                    layout: layout.clone(),
                    index,
                },
            ),
            Transform::from_translation(world_position(vec2(x, y), CLOUD_Z)),
        ));
    }
}

pub fn drift(time: Res<Time>, mut clouds: Query<(&Cloud, &mut Transform, &mut Sprite)>) {
    for (cloud, mut tf, mut sprite) in &mut clouds {
        let x = tf.translation.x / TILE_SIZE as f32 + cloud.speed * time.delta_secs();
        let x = if x > RIGHT { LEFT } else { x };
        tf.translation.x = x * TILE_SIZE as f32;
        sprite.color.set_alpha(cloud_alpha(x));
    }
}

/// How visible a cloud is, given the position of its middle: not at all while any of it would
/// stick out of the sky.
fn cloud_alpha(x: f32) -> f32 {
    let half = CLOUD_SIZE.x as f32 / 2.0 / TILE_SIZE as f32;
    let room = (x - half - LEFT).min(RIGHT - half - x);
    (room / FADE).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_stay_inside_the_sky() {
        assert_eq!(0.0, cloud_alpha(LEFT));
        assert_eq!(0.0, cloud_alpha(LEFT + 0.8));
        assert_eq!(1.0, cloud_alpha((LEFT + RIGHT) / 2.0));
        assert_eq!(0.0, cloud_alpha(RIGHT - 0.8));
        assert_eq!(0.0, cloud_alpha(RIGHT));
    }
}
