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

//! Prices and odds. These are from the 1986 game, except that there are more gems: see
//! assets/original_miner.txt.
//!
//! Anything random is a function of a roll of the dice, so that it can be tested.

pub const STARTING_MONEY: i32 = 1000;
/// You retire in style with more than this in the bank.
pub const WINNING_MONEY: i32 = 5000;
pub const RESCUE_PRICE: i32 = 500;

/// One dollar buys one unit of supplies.
pub const MAX_SUPPLIES: i32 = 500;
pub const LOW_SUPPLIES: i32 = 50;

pub const DIRT_COST: i32 = 4;
/// Digging up a rock only costs this much. Breaking it is extra.
pub const HIT_ROCK_COST: i32 = 1;
pub const WATER_COST: i32 = 30;
pub const LADDER_COST: i32 = 8;

/// From 1, where treasure is worth a lot, to 8, where it hardly pays for the digging.
pub const MAX_SKILL: i32 = 8;
pub const DEFAULT_SKILL: i32 = 4;

/// Cost of breaking sandstone, limestone, granite and bedrock.
pub fn rock_cost(hardness: u8) -> i32 {
    match hardness {
        0 => 10,
        1 => 15,
        2 => 25,
        _ => 40,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Find {
    Nothing,
    Rock,
    Treasure,
    /// Which may turn out to be nothing.
    Hazard,
}

pub const FIND_ROLLS: i32 = 25;
pub fn find(roll: i32) -> Find {
    match roll {
        0..=4 => Find::Rock,
        5 => Find::Treasure,
        6 => Find::Hazard,
        _ => Find::Nothing,
    }
}

// In all of these, y is the player's row. It is six in the first row of dirt.

pub const ROCK_ROLLS: i32 = 50;
/// How hard a rock is.
pub fn rock(roll: i32, y: i32) -> u8 {
    ((roll + y + 1) / 25).clamp(0, 3) as u8
}

pub const TREASURE_ROLLS: i32 = 200;
/// Silver, gold, platinum or gems, as 0 to 3. The flip turns half of the platinum into gold. The
/// original did that to the gems as well, which left about one in the whole mine.
pub fn treasure(roll: i32, y: i32, flip: bool) -> u8 {
    match ((roll + y - 6) / 74).clamp(0, 3) as u8 {
        2 if flip => 1,
        value => value,
    }
}

pub const AMOUNT_ROLLS: i32 = 3;
/// What a treasure sells for. Each roll is from 0 to 2.
pub fn treasure_price(value: u8, skill: i32, roll1: i32, roll2: i32) -> i32 {
    let price = match value {
        0 => 200,
        1 => 350,
        2 => 500,
        _ => 1250,
    };
    price * (roll1 + roll2 + 1) / (skill + 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    /// Water fills every tunnel at this level and below.
    Flood,
    CaveIn,
}

pub const HAZARD_ROLLS: i32 = 60;
pub fn hazard(roll: i32, y: i32) -> Option<Hazard> {
    match (roll + y - 6) / 35 {
        1 => Some(Hazard::CaveIn),
        2 => Some(Hazard::Flood),
        _ => None,
    }
}

/// A cave-in drops this many loads of dirt, up to this many tiles away.
pub const CAVE_IN_LOADS: i32 = 20;
pub const CAVE_IN_REACH: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: i32 = 6;
    const BOTTOM: i32 = 48;

    /// How many of the rolls come out as each of the numbers from 0 to 3.
    fn count(rolls: i32, f: impl Fn(i32) -> usize) -> [i32; 4] {
        let mut counts = [0; 4];
        for roll in 0..rolls {
            counts[f(roll)] += 1;
        }
        counts
    }

    #[test]
    fn finds() {
        let of = |f| (0..FIND_ROLLS).filter(|r| find(*r) == f).count();
        assert_eq!(5, of(Find::Rock));
        assert_eq!(1, of(Find::Treasure));
        assert_eq!(1, of(Find::Hazard));
        assert_eq!(18, of(Find::Nothing));
    }

    #[test]
    fn rock_gets_harder() {
        let rocks = |y| count(ROCK_ROLLS, |r| rock(r, y) as usize);
        assert_eq!([18, 25, 7, 0], rocks(TOP));
        assert_eq!([0, 1, 25, 24], rocks(BOTTOM));
    }

    #[test]
    fn treasure_gets_better() {
        let treasures = |y, flip| count(TREASURE_ROLLS, |r| treasure(r, y, flip) as usize);
        assert_eq!([74, 74, 52, 0], treasures(TOP, false));
        assert_eq!([74, 126, 0, 0], treasures(TOP, true));
        assert_eq!([32, 74, 74, 20], treasures(BOTTOM, false));
        assert_eq!([32, 148, 0, 20], treasures(BOTTOM, true));
    }

    #[test]
    fn prices() {
        assert_eq!(40, treasure_price(0, 4, 0, 0));
        assert_eq!(210, treasure_price(1, 4, 1, 1));
        assert_eq!(1250, treasure_price(3, 4, 2, 2));
        assert_eq!(525, treasure_price(1, 1, 1, 1));
        assert_eq!(22, treasure_price(0, 8, 0, 0));
    }

    #[test]
    fn floods_are_deep() {
        let hazards = |y| {
            count(HAZARD_ROLLS, |r| match hazard(r, y) {
                None => 0,
                Some(Hazard::CaveIn) => 1,
                Some(Hazard::Flood) => 2,
            })
        };
        assert_eq!([35, 25, 0, 0], hazards(TOP));
        assert_eq!([0, 28, 32, 0], hazards(BOTTOM));
    }
}
