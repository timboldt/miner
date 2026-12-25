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
use crate::systems::miner::world_position;
use bevy::{math::ivec3, prelude::*};
use bevy_simple_tilemap::prelude::*;

const GROUND_VARIANTS: u32 = 4;
const WATER_FRAMES: u32 = 4;
const RIPPLE_SECONDS: f32 = 0.3;

/// The tileset, for things that are drawn as sprites because they move.
#[derive(Resource)]
pub struct Tileset {
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

impl Tileset {
    fn atlas(&self, index: u32) -> TextureAtlas {
        TextureAtlas {
            layout: self.layout.clone(),
            index: index as usize,
        }
    }

    pub fn sprite(&self, index: u32) -> Sprite {
        Sprite::from_atlas_image(self.image.clone(), self.atlas(index))
    }

    pub fn ui_image(&self, index: u32) -> ImageNode {
        ImageNode::from_atlas_image(self.image.clone(), self.atlas(index))
    }
}

pub fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    map: Res<Map>,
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

    // Anchored by the middle of the building.
    for (kind, picture, size) in [
        (TileType::Bank, "bank.png", vec2(3.0, 2.0)),
        (TileType::Store, "store.png", vec2(2.0, 2.0)),
    ] {
        for (x, y) in map.buildings(kind) {
            let center = vec2(x as f32, y as f32) + (size - 1.0) / 2.0;
            commands.spawn((
                Sprite::from_image(asset_server.load(picture)),
                Transform::from_translation(world_position(center, BUILDING_Z)),
            ));
        }
    }
}

pub fn update_tilemap(
    map: Res<Map>,
    time: Res<Time>,
    mut last_ripple: Local<u32>,
    mut query: Query<&mut TileMap>,
) {
    let ripple = (time.elapsed_secs() / RIPPLE_SECONDS) as u32 % WATER_FRAMES;
    let rippled = ripple != *last_ripple;
    *last_ripple = ripple;

    for mut tm in query.iter_mut() {
        if tm.is_added() || rippled || map.is_changed() {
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
        }
    }
}

fn set_tile(tm: &mut TileMap, x: i32, y: i32, t: TileType, ripple: u32) {
    if t == TileType::Void {
        return;
    }
    let variant = match t {
        TileType::Water => ripple,
        TileType::Grass | TileType::Topsoil => x as u32 % GROUND_VARIANTS,
        _ => 0,
    };
    tm.set_tile(
        ivec3(x, y, 0),
        Some(Tile {
            sprite_index: sprite_index(t) + variant,
            ..Default::default()
        }),
    )
}

/// Where to find the picture of a tile in the tileset.
pub fn sprite_index(t: TileType) -> u32 {
    match t {
        TileType::Empty => SpriteIndex::Empty as u32,
        // The buildings are sprites, on top of the sky.
        TileType::Sky | TileType::Bank | TileType::Store => SpriteIndex::Sky as u32,
        TileType::Grass => SpriteIndex::Grass as u32,
        TileType::Dirt => SpriteIndex::Dirt as u32,
        TileType::Ladder => SpriteIndex::Ladder as u32,
        TileType::Rock { hardness } => {
            (SpriteIndex::Stone0 as u8 + core::cmp::min(hardness, 3)) as u32
        }
        TileType::Treasure { value: 0 } => SpriteIndex::Silver as u32,
        TileType::Treasure { value: 1 } => SpriteIndex::Gold as u32,
        TileType::Treasure { value: 2 } => SpriteIndex::Platinum as u32,
        TileType::Treasure { .. } => SpriteIndex::Gems as u32,
        TileType::Topsoil => SpriteIndex::Topsoil as u32,
        TileType::Water => SpriteIndex::Water0 as u32,
        _ => SpriteIndex::Border as u32,
    }
}
