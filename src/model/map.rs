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
use bevy::prelude::Resource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileType {
    Bank,
    Border,
    Dirt,
    Empty,
    Grass,
    Ladder,
    /// Sandstone, limestone, granite and bedrock, from 0 to 3.
    Rock {
        hardness: u8,
    },
    Sky,
    Store,
    /// Too tough to dig, like the grass on top of it.
    Topsoil,
    /// Silver, gold, platinum and gems, from 0 to 3.
    Treasure {
        value: u8,
    },
    Void,
    Water,
}

/// The mine at the start of the game, straight from the 1986 disk. The energy tanks (E) of the
/// original are general stores now.
const MINE: &str = include_str!("../../assets/original_mine.txt");

/// Not in the original: a reward for breaking into the bedrock vault at the bottom.
const VAULT_GEMS: [(i32, i32); 2] = [(26, 48), (27, 48)];

#[derive(Resource)]
pub struct Map {
    tiles: Vec<TileType>,
}

impl Map {
    pub fn new() -> Self {
        let mut map = Map::from_text(MINE).expect("the mine should be readable");
        for (x, y) in VAULT_GEMS {
            map.set_tile(x, y, TileType::Treasure { value: 3 });
        }
        map
    }

    /// Reads a drawing of the mine, with a line for each row and a character for each tile.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut tiles = Vec::with_capacity((MAP_WIDTH * MAP_HEIGHT) as usize);
        for (y, line) in text.lines().enumerate() {
            if line.chars().count() != MAP_WIDTH as usize {
                return None;
            }
            for c in line.chars() {
                tiles.push(match c {
                    '#' => TileType::Border,
                    '=' if y as i32 == GRASS_LEVEL => TileType::Grass,
                    '=' => TileType::Topsoil,
                    '.' => TileType::Dirt,
                    's' => TileType::Rock { hardness: 0 },
                    'l' => TileType::Rock { hardness: 1 },
                    'g' => TileType::Rock { hardness: 2 },
                    'b' => TileType::Rock { hardness: 3 },
                    '0'..='3' => TileType::Treasure {
                        value: c as u8 - b'0',
                    },
                    '~' => TileType::Water,
                    'H' => TileType::Ladder,
                    '$' => TileType::Bank,
                    'E' => TileType::Store,
                    // The tower (T) is drawn separately.
                    ' ' | 'T' if y as i32 <= SKY_HEIGHT => TileType::Sky,
                    ' ' => TileType::Empty,
                    _ => return None,
                });
            }
        }
        (tiles.len() == (MAP_WIDTH * MAP_HEIGHT) as usize).then_some(Map { tiles })
    }

    /// The opposite of `from_text`.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for row in self.tiles.chunks(MAP_WIDTH as usize) {
            text.extend(row.iter().map(|tile| match tile {
                TileType::Border | TileType::Void => '#',
                TileType::Grass | TileType::Topsoil => '=',
                TileType::Dirt => '.',
                TileType::Rock { hardness } => ['s', 'l', 'g', 'b'][(*hardness).min(3) as usize],
                TileType::Treasure { value } => (b'0' + (*value).min(3)) as char,
                TileType::Water => '~',
                TileType::Ladder => 'H',
                TileType::Bank => '$',
                TileType::Store => 'E',
                TileType::Sky | TileType::Empty => ' ',
            }));
            text.push('\n');
        }
        text
    }

    fn contains(x: i32, y: i32) -> bool {
        (0..MAP_WIDTH).contains(&x) && (0..MAP_HEIGHT).contains(&y)
    }

    pub fn tile(&self, x: i32, y: i32) -> TileType {
        if Self::contains(x, y) {
            self.tiles[(x + y * MAP_WIDTH) as usize]
        } else {
            TileType::Void
        }
    }

    pub fn set_tile(&mut self, x: i32, y: i32, t: TileType) {
        assert!(Self::contains(x, y), "Invalid tile location.");
        self.tiles[(x + y * MAP_WIDTH) as usize] = t;
    }

    /// The top left corners of all of the buildings of a kind.
    pub fn buildings(&self, kind: TileType) -> Vec<(i32, i32)> {
        let mut corners = vec![];
        for y in 0..MAP_HEIGHT {
            for x in 0..MAP_WIDTH {
                if self.tile(x, y) == kind
                    && self.tile(x - 1, y) != kind
                    && self.tile(x, y - 1) != kind
                {
                    corners.push((x, y));
                }
            }
        }
        corners
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_works() {
        let m = Map::new();
        assert_eq!(TileType::Void, m.tile(-1, -1));
        assert_eq!(TileType::Border, m.tile(0, 0));
        assert_eq!(TileType::Sky, m.tile(1, 1));
        assert_eq!(TileType::Grass, m.tile(1, GRASS_LEVEL));
        assert_eq!(TileType::Topsoil, m.tile(1, GRASS_LEVEL + 1));
        assert_eq!(TileType::Dirt, m.tile(1, GRASS_LEVEL + 2));
        assert_eq!(TileType::Border, m.tile(MAP_WIDTH - 1, 19));
        assert_eq!(TileType::Void, m.tile(MAP_WIDTH, 20));
    }

    #[test]
    fn everything_is_in_its_place() {
        let m = Map::new();
        assert_eq!(vec![(7, 2), (40, 2)], m.buildings(TileType::Bank));
        assert_eq!(vec![(1, 2), (27, 2)], m.buildings(TileType::Store));
        assert_eq!(TileType::Sky, m.tile(PLAYER_START_X, PLAYER_START_Y));
        for y in GRASS_LEVEL..MAP_HEIGHT - 1 {
            assert_eq!(TileType::Empty, m.tile(ELEVATOR_SHAFT_X, y));
        }
        // A rescue leaves you on top of a ladder, next to a store.
        assert_eq!(TileType::Sky, m.tile(RESCUE_X, RESCUE_Y));
        assert_eq!(TileType::Ladder, m.tile(RESCUE_X, RESCUE_Y + 1));
    }

    #[test]
    fn gems_are_locked_in() {
        // Spread out from the gems, without breaking any bedrock.
        let m = Map::new();
        let mut seen = vec![VAULT_GEMS[0]];
        let mut next = 0;
        while let Some(&(x, y)) = seen.get(next) {
            next += 1;
            for tile in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let solid = matches!(
                    m.tile(tile.0, tile.1),
                    TileType::Rock { hardness: 3 } | TileType::Border
                );
                if !solid && !seen.contains(&tile) {
                    seen.push(tile);
                }
            }
        }
        assert!(seen.contains(&VAULT_GEMS[1]));
        assert_eq!(6, seen.len());
    }

    #[test]
    fn set_tile_works() {
        let mut m = Map::new();
        assert_eq!(TileType::Dirt, m.tile(2, 10));
        m.set_tile(2, 10, TileType::Rock { hardness: 2 });
        assert_eq!(TileType::Rock { hardness: 2 }, m.tile(2, 10));
    }
}
