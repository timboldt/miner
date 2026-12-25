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
use crate::model::map::{Map, TileType};
use crate::model::player::Player;
use bevy::{math::ivec3, prelude::*};
use bevy_simple_tilemap::prelude::*;

const WATER_FRAMES: u32 = 4;
const RIPPLE_SECONDS: f32 = 0.3;

/// The tileset, for things that are drawn as sprites because they move.
#[derive(Resource)]
pub struct Tileset {
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

impl Tileset {
    pub fn sprite(&self, index: u32) -> Sprite {
        Sprite::from_atlas_image(
            self.image.clone(),
            TextureAtlas {
                layout: self.layout.clone(),
                index: index as usize,
            },
        )
    }
}

pub fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    // Load tilesheet texture and describe how it is divided into tiles.
    let image = asset_server.load("64x64_tileset.png");
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(TILE_SIZE as u32), 10, 4, None, None);
    let layout_handle = texture_atlas_layouts.add(layout);
    commands.insert_resource(Tileset {
        image: image.clone(),
        layout: layout_handle.clone(),
    });

    // Disable MSAA, as it produces weird rendering artifacts.
    commands.spawn((Camera2d, Msaa::Off));

    // TileMap doesn't pull in a Transform by itself, and isn't drawn without one.
    commands.spawn((TileMap::new(image, layout_handle), Transform::default()));

    commands.insert_resource(Map::new(MAP_WIDTH as usize, MAP_HEIGHT as usize));
}

pub fn update_tilemap(
    player: Res<Player>,
    map: Res<Map>,
    time: Res<Time>,
    mut last_ripple: Local<u32>,
    mut query: Query<&mut TileMap>,
) {
    let ripple = (time.elapsed_secs() / RIPPLE_SECONDS) as u32 % WATER_FRAMES;
    let rippled = ripple != *last_ripple;
    *last_ripple = ripple;

    for mut tm in query.iter_mut() {
        if tm.is_added() || rippled {
            // First time through, or the water moved: draw the whole map.
            for x in 0..MAP_WIDTH {
                for y in 0..MAP_HEIGHT {
                    set_tile(&mut tm, x, -y, map.tile(x, y), ripple);
                }
            }

            // The elevator's tower. The car and cable move: see miner.rs.
            for (x, y, sprite) in [
                (0, 2, SpriteIndex::TowerTopLeft),
                (1, 2, SpriteIndex::TowerTopRight),
                (0, 1, SpriteIndex::TowerBottomLeft),
                (1, 1, SpriteIndex::TowerBottomRight),
            ] {
                tm.set_tile(
                    ivec3(ELEVATOR_SHAFT_X + x, y - GRASS_LEVEL, ELEVATOR_LAYER),
                    Some(Tile {
                        sprite_index: sprite as u32,
                        ..Default::default()
                    }),
                );
            }
        } else {
            // Otherwise, only the area around the player can change.
            for x in player.x - 10..=player.x + 10 {
                for y in player.y - 10..=player.y + 10 {
                    set_tile(&mut tm, x, -y, map.tile(x, y), ripple);
                }
            }
        }

        // For now, just draw the bank over top.
        // TODO: Make the bank a real entity.
        tm.set_tile(
            ivec3(MAP_WIDTH - 10, 1 - SKY_HEIGHT, 0),
            Some(Tile {
                sprite_index: SpriteIndex::BankTopLeft as u32,
                ..Default::default()
            }),
        );
        tm.set_tile(
            ivec3(MAP_WIDTH - 9, 1 - SKY_HEIGHT, 0),
            Some(Tile {
                sprite_index: SpriteIndex::BankTopRight as u32,
                ..Default::default()
            }),
        );
        tm.set_tile(
            ivec3(MAP_WIDTH - 10, -SKY_HEIGHT, 0),
            Some(Tile {
                sprite_index: SpriteIndex::BankBottomLeft as u32,
                ..Default::default()
            }),
        );
        tm.set_tile(
            ivec3(MAP_WIDTH - 9, -SKY_HEIGHT, 0),
            Some(Tile {
                sprite_index: SpriteIndex::BankBottomRight as u32,
                ..Default::default()
            }),
        );
    }
}

fn set_tile(tm: &mut TileMap, x: i32, y: i32, t: TileType, ripple: u32) {
    if t == TileType::Void {
        return;
    }
    let ripple = if t == TileType::Water { ripple } else { 0 };
    tm.set_tile(
        ivec3(x, y, 0),
        Some(Tile {
            sprite_index: sprite_index(t) + ripple,
            ..Default::default()
        }),
    )
}

/// Where to find the picture of a tile in the tileset.
pub fn sprite_index(t: TileType) -> u32 {
    match t {
        TileType::Empty => SpriteIndex::Empty as u32,
        TileType::Sky => SpriteIndex::Sky as u32,
        TileType::Grass => SpriteIndex::Grass as u32,
        TileType::Dirt => SpriteIndex::Dirt as u32,
        TileType::Ladder => SpriteIndex::Ladder as u32,
        TileType::Rock { hardness } => {
            (SpriteIndex::Stone0 as u8 + core::cmp::min(hardness, 3)) as u32
        }
        TileType::Treasure { value } => {
            (SpriteIndex::Treasure0 as u8 + core::cmp::min(value, 2)) as u32
        }
        TileType::Water => SpriteIndex::Water0 as u32,
        _ => SpriteIndex::Border as u32,
    }
}
