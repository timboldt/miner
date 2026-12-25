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
use crate::model::rules::{self, Find, Hazard};
use crate::systems::game::Outcome;
use bevy::prelude::*;
use rand::random_range;

/// The player broke into a tile, whatever turned out to be in there.
#[derive(Message)]
pub struct Dug {
    pub x: i32,
    pub y: i32,
    /// What the tile was before.
    pub tile: TileType,
}

/// Something happened that the player should hear about.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Found { value: u8, price: i32 },
    Hazard(Hazard),
    Deposited(i32),
    Bought(i32),
}

/// The player tried to do something, and couldn't.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    NoSupplies,
    RockNeedsShift,
    RockNeedsSupplies,
    WaterNeedsShift,
    WaterNeedsSupplies,
    ClimbNeedsLadder,
    Topsoil,
    NothingToDeposit,
    NothingToBuy,
    NoMoney,
}

pub fn move_player(
    mut player: ResMut<Player>,
    mut map: ResMut<Map>,
    mut outcome: ResMut<Outcome>,
    elev: Res<Elevator>,
    mut dug: MessageWriter<Dug>,
    mut news: MessageWriter<News>,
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
    let (x, y) = (player.target_x, player.target_y);
    let tile = map.tile(x, y);
    let dig = Dug { x, y, tile };
    match tile {
        TileType::Dirt => {
            // It has to be enough for the worst case.
            if player.supplies() < rules::DIRT_COST {
                blocked.write(Blocked::NoSupplies);
            } else {
                dug.write(dig);
                dig_dirt(&mut player, &mut map, &mut news);
            }
        }
        TileType::Rock { hardness } => {
            if !player.rock_hammer {
                blocked.write(Blocked::RockNeedsShift);
            } else if !player.use_supplies(rules::rock_cost(hardness)) {
                blocked.write(Blocked::RockNeedsSupplies);
            } else {
                dug.write(dig);
                map.set_tile(x, y, TileType::Empty);
            }
        }
        TileType::Water => {
            if !player.rock_hammer {
                blocked.write(Blocked::WaterNeedsShift);
            } else if !player.use_supplies(rules::WATER_COST) {
                blocked.write(Blocked::WaterNeedsSupplies);
            } else {
                dug.write(dig);
                map.set_tile(x, y, TileType::Empty);
            }
        }
        TileType::Treasure { value } => {
            let price = rules::treasure_price(
                value,
                random_range(0..rules::AMOUNT_ROLLS),
                random_range(0..rules::AMOUNT_ROLLS),
            );
            player.receive_cash(price);
            dug.write(dig);
            news.write(News::Found { value, price });
            map.set_tile(x, y, TileType::Empty);
        }
        TileType::Grass | TileType::Topsoil => {
            blocked.write(Blocked::Topsoil);
        }
        TileType::Bank => {
            match player.deposit() {
                0 => {
                    blocked.write(Blocked::NothingToDeposit);
                }
                amount => {
                    news.write(News::Deposited(amount));
                }
            }
            if player.money() > rules::WINNING_MONEY {
                *outcome = Outcome::Won;
            }
        }
        TileType::Store => {
            if player.supplies() == rules::MAX_SUPPLIES {
                blocked.write(Blocked::NothingToBuy);
            } else {
                match player.buy_supplies() {
                    0 => {
                        blocked.write(Blocked::NoMoney);
                    }
                    amount => {
                        news.write(News::Bought(amount));
                    }
                }
            }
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
    let (x, y) = match map.tile(player.target_x, player.target_y) {
        TileType::Empty | TileType::Ladder | TileType::Sky => (player.target_x, player.target_y),
        // If we haven't moved there yet, we aren't going to.
        _ => (player.x, player.y),
    };
    player.move_to(x, y);
}

/// Digs up the dirt at the target. All sorts of things can be in there.
fn dig_dirt(player: &mut Player, map: &mut Map, news: &mut MessageWriter<News>) {
    let (x, y) = (player.target_x, player.target_y);
    let find = rules::find(random_range(0..rules::FIND_ROLLS));
    player.use_supplies(if find == Find::Rock {
        rules::HIT_ROCK_COST
    } else {
        rules::DIRT_COST
    });
    map.set_tile(
        x,
        y,
        match find {
            Find::Rock => TileType::Rock {
                hardness: rules::rock(random_range(0..rules::ROCK_ROLLS), player.y),
            },
            Find::Treasure => TileType::Treasure {
                value: rules::treasure(
                    random_range(0..rules::TREASURE_ROLLS),
                    player.y,
                    rand::random(),
                    rand::random(),
                ),
            },
            Find::Nothing | Find::Hazard => TileType::Empty,
        },
    );
    if find == Find::Hazard
        && let Some(hazard) = rules::hazard(random_range(0..rules::HAZARD_ROLLS), player.y)
    {
        match hazard {
            Hazard::Flood => flood(map, player),
            Hazard::CaveIn => cave_in(map, player),
        }
        news.write(News::Hazard(hazard));
    }
}

/// Fills every tunnel at the player's level and below, except for the elevator shaft. Ladders
/// keep the water out.
fn flood(map: &mut Map, player: &Player) {
    // Digging sideways, the player escapes into the hole. Digging down, the hole fills up.
    let dry = if player.target_y == player.y {
        (player.target_x, player.target_y)
    } else {
        (player.x, player.y)
    };
    for y in player.y..MAP_HEIGHT {
        for x in 0..ELEVATOR_SHAFT_X {
            if map.tile(x, y) == TileType::Empty && (x, y) != dry {
                map.set_tile(x, y, TileType::Water);
            }
        }
    }
}

/// Drops dirt all around, on top of anything: tunnels, ladders, rocks and even treasure.
fn cave_in(map: &mut Map, player: &Player) {
    let reach = rules::CAVE_IN_REACH;
    for _ in 0..rules::CAVE_IN_LOADS {
        let x = player.target_x + random_range(-reach..=reach);
        let y = player.target_y + random_range(-reach..=reach);
        if (1..ELEVATOR_SHAFT_X).contains(&x)
            && (GRASS_LEVEL + 2..MAP_HEIGHT - 1).contains(&y)
            && (x, y) != (player.x, player.y)
        {
            map.set_tile(x, y, TileType::Dirt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game(App);

    impl Game {
        /// Starts at (5, 20), which is a hole with dirt all around.
        fn new() -> Self {
            Self::at(5, 20)
        }

        fn at(x: i32, y: i32) -> Self {
            let mut map = Map::new();
            if y > SKY_HEIGHT {
                map.set_tile(x, y, TileType::Empty);
            }
            let mut app = App::new();
            app.add_message::<Dug>()
                .add_message::<News>()
                .add_message::<Blocked>()
                .insert_resource(map)
                .insert_resource(Outcome::Playing)
                .insert_resource(Player::new(x, y))
                .insert_resource(Elevator::new(MAX_ELEVATOR_DEPTH))
                .add_systems(Update, move_player);
            Game(app)
        }

        fn player(&mut self) -> Mut<'_, Player> {
            self.0.world_mut().resource_mut::<Player>()
        }

        fn map(&mut self) -> Mut<'_, Map> {
            self.0.world_mut().resource_mut::<Map>()
        }

        fn set(mut self, dx: i32, dy: i32, tile: TileType) -> Self {
            let (x, y) = (self.player().x + dx, self.player().y + dy);
            self.map().set_tile(x, y, tile);
            self
        }

        fn supplies(mut self, supplies: i32) -> Self {
            let mut player = self.player();
            let used = player.supplies() - supplies;
            player.use_supplies(used);
            self
        }

        /// Tries to move, and returns the complaints.
        fn go(&mut self, dx: i32, dy: i32, shift: bool) -> Vec<Blocked> {
            let mut player = self.player();
            player.target_x += dx;
            player.target_y += dy;
            player.rock_hammer = shift;
            // The second time around, there is nothing new to complain about.
            self.0.update();
            self.0.update();
            self.0
                .world_mut()
                .resource_mut::<Messages<Blocked>>()
                .drain()
                .collect()
        }

        fn position(&mut self) -> (i32, i32) {
            (self.player().x, self.player().y)
        }
    }

    const LIMESTONE: TileType = TileType::Rock { hardness: 1 };

    #[test]
    fn says_why_not() {
        use Blocked::*;
        use TileType::*;
        for (dx, dy, tile, supplies, shift, expected) in [
            (1, 0, Dirt, 3, false, NoSupplies),
            (1, 0, LIMESTONE, 500, false, RockNeedsShift),
            (1, 0, LIMESTONE, 14, true, RockNeedsSupplies),
            (1, 0, Water, 500, false, WaterNeedsShift),
            (1, 0, Water, 29, true, WaterNeedsSupplies),
            (0, -1, TileType::Topsoil, 500, false, Blocked::Topsoil),
            (0, -1, Empty, 500, false, ClimbNeedsLadder),
        ] {
            let mut game = Game::new().set(dx, dy, tile).supplies(supplies);
            assert_eq!(vec![expected], game.go(dx, dy, shift));
            assert_eq!((5, 20), game.position());
            assert_eq!(supplies, game.player().supplies());
        }
    }

    #[test]
    fn breaking_through_costs_supplies() {
        for (tile, cost) in [
            (LIMESTONE, 15),
            (TileType::Water, 30),
            (TileType::Ladder, 0),
            (TileType::Treasure { value: 1 }, 0),
        ] {
            let mut game = Game::new().set(1, 0, tile);
            assert!(game.go(1, 0, true).is_empty());
            assert_eq!((6, 20), game.position());
            assert_eq!(500 - cost, game.player().supplies());
        }
    }

    #[test]
    fn dirt_costs_one_or_four() {
        for _ in 0..200 {
            let mut game = Game::new();
            assert!(game.go(1, 0, false).is_empty());
            let rock = matches!(game.map().tile(6, 20), TileType::Rock { .. });
            let cost = if rock { 1 } else { 4 };
            assert_eq!(500 - cost, game.player().supplies());
        }
    }

    #[test]
    fn treasure_overhead_does_not_lift_you() {
        let mut game = Game::new().set(0, -1, TileType::Treasure { value: 0 });
        assert!(game.go(0, -1, false).is_empty());
        assert_eq!((5, 20), game.position());
        assert!(game.player().cash() > 0);
        assert_eq!(TileType::Empty, game.map().tile(5, 19));
    }

    #[test]
    fn bank_takes_cash_and_is_solid() {
        let mut game = Game::at(39, SKY_HEIGHT);
        assert_eq!(vec![Blocked::NothingToDeposit], game.go(1, 0, false));
        game.player().receive_cash(4000);
        assert!(game.go(1, 0, false).is_empty());
        assert_eq!((39, SKY_HEIGHT), game.position());
        assert_eq!(5000, game.player().money());
        // It takes more than that.
        assert_eq!(Outcome::Playing, *game.0.world().resource::<Outcome>());
        game.player().receive_cash(1);
        game.go(1, 0, false);
        assert_eq!(Outcome::Won, *game.0.world().resource::<Outcome>());
    }

    #[test]
    fn store_sells_supplies() {
        let mut game = Game::at(29, SKY_HEIGHT);
        assert_eq!(vec![Blocked::NothingToBuy], game.go(-1, 0, false));
        game = game.supplies(100);
        assert!(game.go(-1, 0, false).is_empty());
        assert_eq!((29, SKY_HEIGHT), game.position());
        assert_eq!(
            (600, 500),
            (game.player().money(), game.player().supplies())
        );
        game = game.supplies(0);
        game.go(-1, 0, false);
        game = game.supplies(0);
        game.go(-1, 0, false);
        game = game.supplies(0);
        assert_eq!(vec![Blocked::NoMoney], game.go(-1, 0, false));
    }

    #[test]
    fn flood_fills_everything_below() {
        let mut map = Map::new();
        for (x, y) in [(5, 20), (6, 20), (9, 19), (20, 20), (30, 40)] {
            map.set_tile(x, y, TileType::Empty);
        }
        map.set_tile(7, 30, TileType::Ladder);
        let mut player = Player::new(5, 20);
        player.target_x = 6;
        flood(&mut map, &player);
        assert_eq!(TileType::Empty, map.tile(6, 20));
        assert_eq!(TileType::Empty, map.tile(9, 19));
        assert_eq!(TileType::Water, map.tile(20, 20));
        assert_eq!(TileType::Water, map.tile(30, 40));
        assert_eq!(TileType::Ladder, map.tile(7, 30));
        assert_eq!(TileType::Empty, map.tile(ELEVATOR_SHAFT_X, 40));
    }

    #[test]
    fn cave_in_stays_underground() {
        // Next to the shaft, right below the topsoil, and in the bottom corner.
        for (x, y) in [(46, 6), (1, 48)] {
            for _ in 0..200 {
                let mut map = Map::new();
                map.set_tile(x, y, TileType::Empty);
                cave_in(&mut map, &Player::new(x, y));
                assert_eq!(TileType::Empty, map.tile(x, y));
                assert_eq!(TileType::Topsoil, map.tile(x, 5));
                assert_eq!(TileType::Empty, map.tile(ELEVATOR_SHAFT_X, y));
                assert_eq!(TileType::Border, map.tile(x, MAP_HEIGHT - 1));
                assert_eq!(TileType::Border, map.tile(0, y));
            }
        }
    }
}
