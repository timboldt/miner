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

use crate::model::rules::*;
use bevy::prelude::Resource;

#[derive(Resource)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub target_x: i32,
    pub target_y: i32,
    pub rock_hammer: bool,
    skill: i32,
    /// In the bank.
    money: i32,
    /// From treasure that hasn't been taken to the bank yet.
    cash: i32,
    supplies: i32,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Player {
            x,
            y,
            target_x: x,
            target_y: y,
            rock_hammer: false,
            skill: DEFAULT_SKILL,
            money: STARTING_MONEY,
            cash: 0,
            supplies: MAX_SUPPLIES,
        }
    }

    pub fn with_skill(mut self, skill: i32) -> Self {
        self.skill = skill;
        self
    }

    /// Picks up a saved game, unless it makes no sense.
    pub fn restore(
        (x, y): (i32, i32),
        skill: i32,
        money: i32,
        cash: i32,
        supplies: i32,
    ) -> Option<Self> {
        let ok = (1..=MAX_SKILL).contains(&skill)
            && money >= 0
            && cash >= 0
            && (0..=MAX_SUPPLIES).contains(&supplies);
        ok.then(|| Player {
            skill,
            money,
            cash,
            supplies,
            ..Player::new(x, y)
        })
    }

    pub fn skill(&self) -> i32 {
        self.skill
    }

    pub fn money(&self) -> i32 {
        self.money
    }

    pub fn cash(&self) -> i32 {
        self.cash
    }

    pub fn supplies(&self) -> i32 {
        self.supplies
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        (self.x, self.y) = (x, y);
        (self.target_x, self.target_y) = (x, y);
    }

    pub fn receive_cash(&mut self, amount: i32) {
        self.cash += amount;
    }

    /// Takes all of the cash to the bank, and returns how much it was.
    pub fn deposit(&mut self) -> i32 {
        let amount = self.cash;
        self.money += amount;
        self.cash = 0;
        amount
    }

    /// Fills up on supplies, as far as the money in the bank goes. Returns the price.
    pub fn buy_supplies(&mut self) -> i32 {
        let amount = (MAX_SUPPLIES - self.supplies).min(self.money);
        self.supplies += amount;
        self.money -= amount;
        amount
    }

    /// Uses up some supplies, or returns false if there aren't enough.
    pub fn use_supplies(&mut self, amount: i32) -> bool {
        let ok = self.supplies >= amount;
        if ok {
            self.supplies -= amount;
        }
        ok
    }

    pub fn can_afford_rescue(&self) -> bool {
        self.money + self.cash >= RESCUE_PRICE
    }

    /// Pays for a rescue, using cash as well. Only call this if we can afford it.
    pub fn pay_for_rescue(&mut self) {
        self.deposit();
        self.money -= RESCUE_PRICE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_works() {
        let p = Player::new(3, 4);
        assert_eq!((3, 4), (p.x, p.y));
        assert_eq!((1000, 0, 500), (p.money(), p.cash(), p.supplies()));
    }

    #[test]
    fn cash_goes_to_the_bank() {
        let mut p = Player::new(0, 0);
        p.receive_cash(40);
        p.receive_cash(2);
        assert_eq!((1000, 42), (p.money(), p.cash()));
        assert_eq!(42, p.deposit());
        assert_eq!((1042, 0), (p.money(), p.cash()));
        assert_eq!(0, p.deposit());
    }

    #[test]
    fn supplies_run_out() {
        let mut p = Player::new(0, 0);
        assert!(p.use_supplies(497));
        assert!(!p.use_supplies(4));
        assert_eq!(3, p.supplies());
        assert!(p.use_supplies(3));
        assert_eq!(0, p.supplies());
    }

    #[test]
    fn supplies_cost_money() {
        let mut p = Player::new(0, 0);
        assert_eq!(0, p.buy_supplies());
        p.use_supplies(500);
        p.receive_cash(1000);
        // Cash is no good at the store.
        assert_eq!(500, p.buy_supplies());
        assert_eq!((500, 500), (p.money(), p.supplies()));
        p.use_supplies(400);
        p.buy_supplies();
        p.use_supplies(400);
        assert_eq!(100, p.buy_supplies());
        assert_eq!((0, 200), (p.money(), p.supplies()));
    }

    #[test]
    fn rescue_takes_cash_too() {
        let mut p = Player::new(0, 0);
        p.pay_for_rescue();
        p.pay_for_rescue();
        assert_eq!(0, p.money());
        p.receive_cash(499);
        assert!(!p.can_afford_rescue());
        p.receive_cash(11);
        assert!(p.can_afford_rescue());
        p.pay_for_rescue();
        assert_eq!((10, 0), (p.money(), p.cash()));
    }
}
