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
use bevy::prelude::*;

/// The player broke into a tile, whatever turned out to be in there.
#[derive(Message)]
pub struct Dug {
    pub x: i32,
    pub y: i32,
    /// What the tile was before.
    pub tile: TileType,
}

/// Digging set off something nasty.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Flood,
    CaveIn,
}

/// The player tried to do something, and couldn't.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    NoEnergy,
    RockNeedsShift,
    RockNeedsEnergy,
    ClimbNeedsLadder,
    Grass,
    Water,
}

pub fn move_player(
    mut player: ResMut<Player>,
    mut map: ResMut<Map>,
    elev: Res<Elevator>,
    mut dug: MessageWriter<Dug>,
    mut hazards: MessageWriter<Hazard>,
    mut blocked: MessageWriter<Blocked>,
) {
    let depth = elev.depth();
    let player_in_elevator = player.x == ELEVATOR_SHAFT_X && (player.y - SKY_HEIGHT) == depth;

    if player_in_elevator {
        // Let the elevator move us instead.
        player.target_y = player.y;
    } else if map.tile(player.x, player.y + 1) == TileType::Empty
        && map.tile(player.x, player.y) != TileType::Ladder
    {
        // Fall down.
        player.target_x = player.x;
        player.target_y = player.y + 1;
    }

    // Change the target tile, if needed.
    let tile = map.tile(player.target_x, player.target_y);
    let dig = Dug {
        x: player.target_x,
        y: player.target_y,
        tile,
    };
    match tile {
        TileType::Dirt => {
            if player.use_energy(1) {
                dug.write(dig);
                match rand::random_range(0..50) {
                    0..=9 => {
                        // Rock.
                        map.set_tile(
                            player.target_x,
                            player.target_y,
                            TileType::Rock {
                                hardness: ((rand::random_range(0..50) + player.target_y) / 25)
                                    as u8,
                            },
                        );
                    }
                    10..=12 => {
                        // Treasure.
                        map.set_tile(
                            player.target_x,
                            player.target_y,
                            TileType::Treasure {
                                value: ((rand::random_range(0..50) + player.target_y) / 35) as u8,
                            },
                        );
                    }
                    20 => {
                        // Flooding.
                        hazards.write(Hazard::Flood);
                        for x in (player.target_x - 5)..=(player.target_x + 5) {
                            for y in (player.target_y - 5)..=(player.target_y + 5) {
                                if rand::random_range(0..100) < 10
                                    && (map.tile(x, y) == TileType::Empty
                                        || map.tile(x, y) == TileType::Dirt)
                                    && !(x == player.x && y == player.y)
                                    && x < ELEVATOR_SHAFT_X
                                {
                                    map.set_tile(x, y, TileType::Water);
                                }
                            }
                        }
                    }
                    21 => {
                        // Cave-in.
                        hazards.write(Hazard::CaveIn);
                        for x in (player.target_x - 5)..=(player.target_x + 5) {
                            for y in (player.target_y - 5)..=(player.target_y + 5) {
                                if rand::random_range(0..100) < 50
                                    && (map.tile(x, y) == TileType::Empty
                                        || map.tile(x, y) == TileType::Ladder)
                                    && !(x == player.x && y == player.y)
                                    && x < ELEVATOR_SHAFT_X
                                {
                                    map.set_tile(x, y, TileType::Dirt);
                                }
                            }
                        }
                    }
                    _ => map.set_tile(player.target_x, player.target_y, TileType::Empty),
                }
            } else {
                blocked.write(Blocked::NoEnergy);
            }
        }
        TileType::Rock { hardness } => {
            if !player.rock_hammer {
                blocked.write(Blocked::RockNeedsShift);
            } else if !player.use_energy(3 << hardness) {
                blocked.write(Blocked::RockNeedsEnergy);
            } else {
                dug.write(dig);
                map.set_tile(player.target_x, player.target_y, TileType::Empty);
                player.x = player.target_x;
                player.y = player.target_y;
            }
        }
        TileType::Treasure { value } => {
            // Collect the treasure.
            dug.write(dig);
            player.receive_money((1 << value) * TREASURE_BASE_VALUE);
            map.set_tile(player.target_x, player.target_y, TileType::Empty);
            player.x = player.target_x;
            player.y = player.target_y;
        }
        TileType::Grass => {
            blocked.write(Blocked::Grass);
        }
        TileType::Water => {
            blocked.write(Blocked::Water);
        }
        _ => {}
    }

    // You can't climb up in thin air.
    if !player_in_elevator
        && map.tile(player.x, player.y) == TileType::Empty
        && player.target_y < player.y
    {
        if tile == TileType::Empty {
            blocked.write(Blocked::ClimbNeedsLadder);
        }
        player.target_y = player.y;
    }

    // Move towards target, if possible.
    match map.tile(player.target_x, player.target_y) {
        TileType::Empty | TileType::Ladder | TileType::Sky => {
            // Allow the move.
            player.x = player.target_x;
            player.y = player.target_y;
        }
        _ => {
            // If we haven't moved there yet, we aren't going to.
            player.target_x = player.x;
            player.target_y = player.y;
        }
    }

    // Cash in and recharge.
    if player.x == MAP_WIDTH - 9 && player.y == SKY_HEIGHT {
        player.refill_energy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Has the player try to move from (5, 10), which is a hole with dirt below it, in a map where
    /// the target tile is as given. Returns the complaints.
    fn try_move(dx: i32, dy: i32, tile: TileType, energy: i32, shift: bool) -> Vec<Blocked> {
        let mut map = Map::new(MAP_WIDTH as usize, MAP_HEIGHT as usize);
        map.set_tile(5, 10, TileType::Empty);
        map.set_tile(5 + dx, 10 + dy, tile);
        let mut player = Player::new(5, 10);
        player.use_energy(player.energy() - energy);
        player.target_x += dx;
        player.target_y += dy;
        player.rock_hammer = shift;

        let mut app = App::new();
        app.add_message::<Dug>()
            .add_message::<Hazard>()
            .add_message::<Blocked>()
            .insert_resource(map)
            .insert_resource(player)
            .insert_resource(Elevator::new(MAX_ELEVATOR_DEPTH))
            .add_systems(Update, move_player);
        // The second time around, there is nothing new to complain about.
        app.update();
        app.update();
        app.world_mut()
            .resource_mut::<Messages<Blocked>>()
            .drain()
            .collect()
    }

    #[test]
    fn says_why_not() {
        let rock = TileType::Rock { hardness: 1 };
        assert_eq!(
            vec![Blocked::NoEnergy],
            try_move(1, 0, TileType::Dirt, 0, false)
        );
        assert_eq!(
            vec![Blocked::RockNeedsShift],
            try_move(1, 0, rock, 100, false)
        );
        assert_eq!(
            vec![Blocked::RockNeedsEnergy],
            try_move(1, 0, rock, 5, true)
        );
        assert_eq!(
            vec![Blocked::Water],
            try_move(1, 0, TileType::Water, 100, false)
        );
        assert_eq!(
            vec![Blocked::Grass],
            try_move(0, -1, TileType::Grass, 100, false)
        );
        assert_eq!(
            vec![Blocked::ClimbNeedsLadder],
            try_move(0, -1, TileType::Empty, 100, false)
        );
    }

    #[test]
    fn no_complaints_when_it_works() {
        let rock = TileType::Rock { hardness: 1 };
        for (dx, dy, tile, shift) in [
            (1, 0, TileType::Dirt, false),
            (0, -1, TileType::Dirt, false),
            (1, 0, rock, true),
            (1, 0, TileType::Ladder, false),
            (1, 0, TileType::Treasure { value: 1 }, false),
        ] {
            assert!(try_move(dx, dy, tile, 100, shift).is_empty(), "{tile:?}");
        }
    }
}
