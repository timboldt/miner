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

//! Short messages: what just happened, or why something didn't work, which also gets a clunk.

use crate::model::player::Player;
use crate::model::rules::{Hazard, LOW_SUPPLIES, RESCUE_PRICE, WINNING_MONEY};
use crate::systems::game::RescueRequest;
use crate::systems::player::{Blocked, News};
use crate::systems::sound::{Muted, Sounds};
use crate::systems::touch::{CONTROLS_HEIGHT, TouchMode};
use bevy::prelude::*;

/// Longer messages get longer.
const SHOW_SECONDS: f32 = 2.5;
const SHOW_SECONDS_PER_LETTER: f32 = 0.09;
/// Holding down a key keeps on failing. That is still the same problem, so only clunk again after
/// a break that is longer than the time between repeats.
const SAME_PROBLEM_SECONDS: f32 = 0.35;

#[derive(Component)]
pub struct Notice {
    /// A new message to show, and whether it is good news.
    next: Option<(String, bool)>,
    /// The last thing that went wrong, and how long ago.
    last: Option<(Blocked, f32)>,
    /// How much longer to show the message.
    left: f32,
    /// Whether the message on the screen is good news.
    good: bool,
    was_low: bool,
}

#[derive(Component)]
pub struct NoticeRow;

impl Notice {
    /// Returns true if this is a new problem.
    fn report(&mut self, problem: Blocked) -> bool {
        let known =
            matches!(self.last, Some((p, age)) if p == problem && age < SAME_PROBLEM_SECONDS);
        self.last = Some((problem, 0.0));
        !known
    }
}

fn problem_message(problem: Blocked, touch: bool) -> &'static str {
    if touch {
        match problem {
            Blocked::NoSupplies => {
                return "Out of supplies! Buy more at a store, or tap Rescue.";
            }
            Blocked::RockNeedsShift => return "That's rock. Hold Hammer to break it.",
            Blocked::WaterNeedsShift => return "That's water. Hold Hammer to bail it out.",
            Blocked::ClimbNeedsLadder => return "Nothing to climb. Tap Ladder to build one.",
            _ => {}
        }
    }
    match problem {
        Blocked::NoSupplies => "Out of supplies! Buy more at a store, or press R for a rescue.",
        Blocked::RockNeedsShift => "That's rock. Hold Shift to break it.",
        Blocked::RockNeedsSupplies => "Not enough supplies to break this rock.",
        Blocked::WaterNeedsShift => "That's water. Hold Shift to bail it out.",
        Blocked::WaterNeedsSupplies => "Not enough supplies to bail out the water.",
        Blocked::ClimbNeedsLadder => "Nothing to climb. Press L to build a ladder.",
        Blocked::Topsoil => {
            "The ground is too stony to dig here. Find a ladder, or take the elevator."
        }
        Blocked::NothingToDeposit => "Come back when you have cash to deposit.",
        Blocked::NothingToBuy => "You can't carry any more supplies.",
        Blocked::NoMoney => "You have no money in the bank.",
    }
}

fn news_message(news: News, touch: bool) -> String {
    match news {
        News::Welcome => {
            let help = if touch { "Tap Help" } else { "Press ?" };
            format!("Bank more than ${WINNING_MONEY} to retire in style. {help} for help.")
        }
        News::Found { value, price } => {
            let name = ["Silver", "Gold", "Platinum", "Gems"][value.min(3) as usize];
            format!("{name}! Worth ${price}.")
        }
        News::Hazard(Hazard::CaveIn) => "Cave-in!".into(),
        News::Hazard(Hazard::Flood) => {
            "You hit a spring! Every tunnel from here down is flooded.".into()
        }
        News::Deposited(amount) => format!("Deposited ${amount}."),
        News::Bought(amount) => format!("Bought supplies for ${amount}."),
    }
}

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    // Centered near the bottom of the window, clear of the miner and the help.
    commands.spawn((
        NoticeRow,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(32),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            Notice {
                next: None,
                last: None,
                left: 0.0,
                good: true,
                was_low: false,
            },
            Visibility::Hidden,
            Node {
                padding: UiRect::axes(px(16), px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
            children![(
                Text::default(),
                TextFont {
                    font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
            )],
        )],
    ));
}

/// Keeps clear of the touch controls.
pub fn place(mode: Res<TouchMode>, mut row: Single<&mut Node, With<NoticeRow>>) {
    row.bottom = px(if mode.0 { CONTROLS_HEIGHT } else { 32.0 });
}

pub fn explain_problems(
    mut commands: Commands,
    sounds: Res<Sounds>,
    muted: Res<Muted>,
    mode: Res<TouchMode>,
    mut blocked: MessageReader<Blocked>,
    mut notice: Single<&mut Notice>,
) {
    for &problem in blocked.read() {
        // Still leaning on the door after doing business there.
        let done = matches!(problem, Blocked::NothingToDeposit | Blocked::NothingToBuy);
        if done && notice.good && notice.left > 0.0 {
            continue;
        }
        if notice.report(problem) {
            sounds.play_clunk(&mut commands, &muted);
        }
        notice.next = Some((problem_message(problem, mode.0).into(), false));
    }
}

pub fn tell_news(
    player: Res<Player>,
    rescue: Res<RescueRequest>,
    mode: Res<TouchMode>,
    mut news: MessageReader<News>,
    mut notice: Single<&mut Notice>,
) {
    let low = player.supplies() < LOW_SUPPLIES;
    if low && !notice.was_low {
        notice.next = Some(("Supplies are running low!".into(), false));
    }
    notice.was_low = low;
    for &news in news.read() {
        notice.next = Some((news_message(news, mode.0), true));
    }
    if rescue.seconds > 0.0 {
        let again = if mode.0 { "Tap Rescue" } else { "Press R" };
        let message = if player.can_afford_rescue() {
            format!("A rescue costs ${RESCUE_PRICE}. {again} again to pay.")
        } else {
            format!("You can't pay the ${RESCUE_PRICE} for a rescue. {again} again to give up.")
        };
        notice.next = Some((message, false));
    }
}

pub fn show(
    time: Res<Time>,
    notice: Single<(&mut Notice, &mut Visibility, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let (mut notice, mut visibility, children) = notice.into_inner();
    notice.left -= time.delta_secs();
    if let Some((_, age)) = &mut notice.last {
        *age += time.delta_secs();
    }
    if let Some((message, good)) = notice.next.take() {
        notice.left = SHOW_SECONDS.max(message.len() as f32 * SHOW_SECONDS_PER_LETTER);
        notice.good = good;
        for &child in children {
            if let Ok(mut text) = texts.get_mut(child) {
                text.set_if_neq(Text(message.clone()));
            }
        }
    }
    visibility.set_if_neq(if notice.left > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clunks_once_while_a_key_is_held() {
        let mut notice = Notice {
            next: None,
            last: None,
            left: 0.0,
            good: false,
            was_low: false,
        };
        assert!(notice.report(Blocked::Topsoil));
        notice.last = Some((Blocked::Topsoil, 0.25));
        assert!(!notice.report(Blocked::Topsoil));
        // Something else is news right away.
        assert!(notice.report(Blocked::RockNeedsShift));
        // So is trying again later.
        notice.last = Some((Blocked::RockNeedsShift, 1.0));
        assert!(notice.report(Blocked::RockNeedsShift));
    }
}
