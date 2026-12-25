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

//! Tells the player why something didn't work, with a short message and a clunk.

use crate::systems::player::Blocked;
use crate::systems::sound::{Muted, Sounds};
use bevy::prelude::*;

const SHOW_SECONDS: f32 = 2.5;
/// Holding down a key keeps on failing. That is still the same problem, so only clunk again after
/// a break that is longer than the time between repeats.
const SAME_PROBLEM_SECONDS: f32 = 0.35;

#[derive(Component)]
pub struct Notice {
    /// The last thing that went wrong, and how long ago.
    last: Option<(Blocked, f32)>,
}

impl Notice {
    /// Returns true if this is news.
    fn report(&mut self, problem: Blocked) -> bool {
        let known =
            matches!(self.last, Some((p, age)) if p == problem && age < SAME_PROBLEM_SECONDS);
        self.last = Some((problem, 0.0));
        !known
    }
}

fn message(problem: Blocked) -> &'static str {
    match problem {
        Blocked::NoEnergy => "Out of energy! Buy more at the bank, or press R for a rescue.",
        Blocked::RockNeedsShift => "That's rock. Hold Shift to break it.",
        Blocked::RockNeedsEnergy => "Not enough energy to break this rock.",
        Blocked::ClimbNeedsLadder => "Nothing to climb. Press L to build a ladder.",
        Blocked::Grass => "You can't dig through the grass.",
        Blocked::Water => "You can't go through water.",
    }
}

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    // Centered near the bottom of the window, clear of the miner and the help.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(32),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            Notice { last: None },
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

pub fn explain(
    mut commands: Commands,
    time: Res<Time>,
    sounds: Res<Sounds>,
    muted: Res<Muted>,
    mut blocked: MessageReader<Blocked>,
    notice: Single<(&mut Notice, &mut Visibility, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let (mut notice, mut visibility, children) = notice.into_inner();
    if let Some((_, age)) = &mut notice.last {
        *age += time.delta_secs();
        if *age > SHOW_SECONDS {
            notice.last = None;
            *visibility = Visibility::Hidden;
        }
    }
    for &problem in blocked.read() {
        if notice.report(problem) {
            sounds.play_clunk(&mut commands, &muted);
        }
        *visibility = Visibility::Inherited;
        for &child in children {
            if let Ok(mut text) = texts.get_mut(child) {
                text.0 = message(problem).into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clunks_once_while_a_key_is_held() {
        let mut notice = Notice { last: None };
        assert!(notice.report(Blocked::Water));
        notice.last = Some((Blocked::Water, 0.25));
        assert!(!notice.report(Blocked::Water));
        // Something else is news right away.
        assert!(notice.report(Blocked::RockNeedsShift));
        // So is trying again later.
        notice.last = Some((Blocked::RockNeedsShift, 1.0));
        assert!(notice.report(Blocked::RockNeedsShift));
    }
}
