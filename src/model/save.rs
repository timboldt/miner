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

//! Saved games: a line of numbers, and then a drawing of the mine.

use crate::constants::*;
use crate::model::elevator::Elevator;
use crate::model::map::{Map, TileType};
use crate::model::player::Player;

/// Change this when old saved games don't work any more.
const HEADER: &str = "miner-1";

pub struct Game {
    pub player: Player,
    pub elevator: Elevator,
    pub map: Map,
}

impl Game {
    pub fn new(skill: i32) -> Self {
        Game {
            player: Player::new(PLAYER_START_X, PLAYER_START_Y).with_skill(skill),
            elevator: Elevator::new(MAX_ELEVATOR_DEPTH),
            map: Map::new(),
        }
    }
}

pub fn encode(player: &Player, elevator: &Elevator, map: &Map) -> String {
    format!(
        "{HEADER} {} {} {} {} {} {} {}\n{}",
        player.x,
        player.y,
        player.skill(),
        player.money(),
        player.cash(),
        player.supplies(),
        elevator.depth(),
        map.to_text()
    )
}

/// Returns nothing if the text isn't a saved game that we can use.
pub fn decode(text: &str) -> Option<Game> {
    let (first, mine) = text.split_once('\n')?;
    let numbers = first.strip_prefix(HEADER)?;
    let numbers: Vec<i32> = numbers
        .split_whitespace()
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    let [x, y, skill, money, cash, supplies, depth] = numbers[..] else {
        return None;
    };
    let map = Map::from_text(mine)?;
    if !matches!(
        map.tile(x, y),
        TileType::Sky | TileType::Empty | TileType::Ladder
    ) {
        return None;
    }
    Some(Game {
        player: Player::restore((x, y), skill, money, cash, supplies)?,
        elevator: Elevator::new(MAX_ELEVATOR_DEPTH).at(depth),
        map,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(game: &Game) -> String {
        encode(&game.player, &game.elevator, &game.map)
    }

    #[test]
    fn round_trip() {
        let mut game = Game::new(7);
        game.player.receive_cash(120);
        game.player.use_supplies(33);
        game.player.move_to(8, 20);
        game.elevator = game.elevator.at(12);
        for (x, tile) in [
            (8, TileType::Empty),
            (9, TileType::Water),
            (10, TileType::Ladder),
            (11, TileType::Treasure { value: 0 }),
            (12, TileType::Treasure { value: 3 }),
            (13, TileType::Rock { hardness: 0 }),
            (14, TileType::Rock { hardness: 3 }),
        ] {
            game.map.set_tile(x, 20, tile);
        }
        let loaded = decode(&text(&game)).unwrap();
        assert_eq!(text(&game), text(&loaded));
        for y in 0..MAP_HEIGHT {
            for x in 0..MAP_WIDTH {
                assert_eq!(game.map.tile(x, y), loaded.map.tile(x, y));
            }
        }
        assert_eq!(7, loaded.player.skill());
        assert_eq!((1000, 120), (loaded.player.money(), loaded.player.cash()));
        assert_eq!(
            (467, 12),
            (loaded.player.supplies(), loaded.elevator.depth())
        );
        assert!(!loaded.elevator.is_moving());
    }

    #[test]
    fn rejects_nonsense() {
        let good = text(&Game::new(4));
        assert!(decode(&good).is_some());
        for bad in [
            String::new(),
            "hello".into(),
            good.replace("miner-1", "miner-0"),
            // Inside the bank, and off the map.
            good.replacen("45 3", "41 3", 1),
            good.replacen("45 3", "99 3", 1),
            // No such skill level, and too many supplies.
            good.replacen("45 3 4", "45 3 9", 1),
            good.replacen("500", "501", 1),
            good.replacen('.', "?", 1),
            good[..good.len() - 10].into(),
            good.clone() + "#",
        ] {
            assert!(decode(&bad).is_none(), "{bad}");
        }
    }
}
