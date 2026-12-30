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

//! The title screen, and saving and loading the game.

use crate::constants::*;
use crate::model::elevator::Elevator;
use crate::model::map::Map;
use crate::model::player::Player;
use crate::model::rules::MAX_SKILL;
use crate::model::save::{self, Game};
use crate::systems::game::{Phase, RescueRequest};
use crate::systems::help::HelpPanel;
use crate::systems::player::News;
use crate::systems::render::Tileset;
use crate::systems::storage;
use crate::systems::touch::{OnDark, ShowWith, TouchKey, TouchMode};
use bevy::{color::palettes::css::GOLD, prelude::*};

/// How often to save the game.
const SAVE_SECONDS: f32 = 2.0;

#[derive(Resource)]
pub struct Menu {
    /// For a new game.
    skill: i32,
    /// What was saved last, if there is a game to continue.
    saved: Option<String>,
    until_save: f32,
}

/// The saved game, or else a new one.
pub fn load() -> (Game, Menu) {
    let game = storage::read().and_then(|text| save::decode(&text));
    let saved = game
        .as_ref()
        .map(|g| save::encode(&g.player, &g.elevator, &g.map));
    let game = game.unwrap_or_else(|| Game::new(crate::model::rules::DEFAULT_SKILL));
    let menu = Menu {
        skill: game.player.skill(),
        saved,
        until_save: 0.0,
    };
    (game, menu)
}

#[derive(Component)]
pub struct TitlePanel;

#[derive(Component)]
pub enum TitleLine {
    Continue,
    NewGame,
    Skill,
}

#[derive(Component)]
pub struct TitleButton;

/// The title from 1986, built out of the same things: granite, a ladder, limestone, sandstone and
/// dirt. (The N was bedrock, but that is too dark now.)
const TITLE: [&str; 5] = [
    "g...g.H.l...l.ssss.ddd.",
    "gg.gg.H.ll..l.s....d..d",
    "g.g.g.H.l.l.l.ssss.ddd.",
    "g...g.H.l..ll.s....d..d",
    "g...g.H.l...l.ssss.d..d",
];

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands, tileset: Res<Tileset>) {
    let font = |size| TextFont {
        font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    let column = |gap| Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(gap),
        ..default()
    };
    // Only looks like one on a touch screen.
    let button = |key| {
        (
            TouchKey(key),
            TitleButton,
            OnDark,
            Node::default(),
            BackgroundColor::DEFAULT,
        )
    };
    // Half the size of a tile, so that the pixels stay square.
    let tile = px(TILE_SIZE / 2);

    commands
        .spawn((
            TitlePanel,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                ..column(28)
            },
            BackgroundColor(Color::srgb(0.07, 0.05, 0.04)),
            // Above everything but the help.
            GlobalZIndex(1),
        ))
        .with_children(|panel| {
            panel.spawn(column(0)).with_children(|title| {
                for row in TITLE {
                    title.spawn(Node::default()).with_children(|tiles| {
                        for c in row.chars() {
                            let size = Node {
                                width: tile,
                                height: tile,
                                ..default()
                            };
                            let sprite = match c {
                                'g' => SpriteIndex::Stone0 as u32 + 2,
                                'l' => SpriteIndex::Stone0 as u32 + 1,
                                's' => SpriteIndex::Stone0 as u32,
                                'H' => SpriteIndex::Ladder as u32,
                                'd' => SpriteIndex::Dirt as u32,
                                _ => {
                                    tiles.spawn(size);
                                    continue;
                                }
                            };
                            tiles.spawn((tileset.ui_image(sprite), size));
                        }
                    });
                }
            });
            panel.spawn((Text::new("by Tim Boldt"), font(28.0), TextColor(GOLD.into())));
            panel.spawn((
                column(10),
                children![
                    (button(KeyCode::Enter), children![(Text::default(), font(26.0), TitleLine::Continue)]),
                    (button(KeyCode::KeyN), children![(Text::default(), font(26.0), TitleLine::NewGame)]),
                ],
            ));
            panel.spawn((
                column(4),
                children![
                    (
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: px(24),
                            ..default()
                        },
                        children![
                            (button(KeyCode::ArrowLeft), ShowWith::Touch, children![(Text::new("−"), font(32.0))]),
                            (Text::default(), font(26.0), TitleLine::Skill),
                            (button(KeyCode::ArrowRight), ShowWith::Touch, children![(Text::new("+"), font(32.0))]),
                        ],
                    ),
                    (
                        ShowWith::Keyboard,
                        Text::new("Left and Right, or 1 to 8, to change. Treasure is worth less at higher levels."),
                        font(18.0),
                    ),
                    (
                        ShowWith::Touch,
                        Text::new("Treasure is worth less at higher levels."),
                        font(18.0),
                    ),
                ],
            ));
            panel.spawn((
                ShowWith::Keyboard,
                Text::new("?: Help     M: Sound off or on"),
                font(18.0),
            ));
        });
}

pub fn show(
    phase: Res<Phase>,
    menu: Res<Menu>,
    player: Res<Player>,
    mut panel: Single<&mut Visibility, With<TitlePanel>>,
    mode: Res<TouchMode>,
    mut lines: Query<(&TitleLine, &mut Text)>,
    mut buttons: Query<(&TouchKey, &mut Node), With<TitleButton>>,
) {
    panel.set_if_neq(if *phase == Phase::Title {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if *phase != Phase::Title {
        return;
    }
    let saved = menu.saved.is_some();
    let key = |name: &str| {
        if mode.0 {
            String::new()
        } else {
            format!("{name}: ")
        }
    };
    let padding = if mode.0 {
        UiRect::axes(px(24), px(12))
    } else {
        UiRect::ZERO
    };
    for (button, mut node) in &mut buttons {
        // There may be no game to replace.
        let hidden = button.0 == KeyCode::KeyN && !saved;
        let padding = if hidden { UiRect::ZERO } else { padding };
        if node.padding != padding {
            node.padding = padding;
        }
    }
    for (line, mut text) in &mut lines {
        text.set_if_neq(Text(match line {
            TitleLine::Continue if saved => format!(
                "{}Continue at skill level {}, with ${} in the bank",
                key("Enter"),
                player.skill(),
                player.money()
            ),
            TitleLine::Continue => key("Enter") + "New game",
            TitleLine::NewGame if saved => key("N") + "New game, instead of the saved one",
            TitleLine::NewGame => String::new(),
            TitleLine::Skill if saved => format!("Skill level for a new game: {}", menu.skill),
            TitleLine::Skill => format!("Skill level: {}", menu.skill),
        }));
    }
}

const DIGITS: [(KeyCode, KeyCode); MAX_SKILL as usize] = [
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
    (KeyCode::Digit5, KeyCode::Numpad5),
    (KeyCode::Digit6, KeyCode::Numpad6),
    (KeyCode::Digit7, KeyCode::Numpad7),
    (KeyCode::Digit8, KeyCode::Numpad8),
];

pub fn choose(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    mut phase: ResMut<Phase>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut news: MessageWriter<News>,
) {
    if keyboard_input.just_pressed(KeyCode::ArrowLeft) {
        menu.skill = (menu.skill - 1).max(1);
    }
    if keyboard_input.just_pressed(KeyCode::ArrowRight) {
        menu.skill = (menu.skill + 1).min(MAX_SKILL);
    }
    for (skill, (digit, numpad)) in (1..).zip(DIGITS) {
        if keyboard_input.any_just_pressed([digit, numpad]) {
            menu.skill = skill;
        }
    }

    let enter = keyboard_input.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    let new = keyboard_input.just_pressed(KeyCode::KeyN);
    if new || (enter && menu.saved.is_none()) {
        insert(&mut commands, Game::new(menu.skill));
        news.write(News::Welcome);
    } else if !enter {
        return;
    }
    menu.until_save = 0.0;
    *phase = Phase::Playing;
}

fn insert(commands: &mut Commands, game: Game) {
    commands.insert_resource(game.player);
    commands.insert_resource(game.elevator);
    commands.insert_resource(game.map);
}

/// Saves the game every now and then, and right away when going back to the title screen.
pub fn save(
    mut menu: ResMut<Menu>,
    mut phase: ResMut<Phase>,
    mut rescue: ResMut<RescueRequest>,
    game: (Res<Player>, Res<Elevator>, Res<Map>),
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    help: Single<&Visibility, With<HelpPanel>>,
) {
    // Escape closes the help first.
    let quit = keyboard_input.just_pressed(KeyCode::Escape) && **help == Visibility::Hidden;
    menu.until_save -= time.delta_secs();
    if quit || menu.until_save <= 0.0 {
        menu.until_save = SAVE_SECONDS;
        let text = save::encode(&game.0, &game.1, &game.2);
        if menu.saved.as_ref() != Some(&text) {
            if let Err(e) = storage::write(&text) {
                warn_once!("Can't save the game: {e}");
            }
            menu.saved = Some(text);
        }
    }
    if quit {
        menu.skill = game.0.skill();
        rescue.seconds = 0.0;
        *phase = Phase::Title;
    }
}

/// After winning or losing, there is nothing left to continue.
pub fn leave_ending(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    mut phase: ResMut<Phase>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    if menu.saved.take().is_some() {
        storage::delete();
    }
    if keyboard_input.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        insert(&mut commands, Game::new(menu.skill));
        *phase = Phase::Title;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(saved: Option<String>) -> App {
        let game = Game::new(4);
        let mut app = App::new();
        app.add_message::<News>()
            .insert_resource(Phase::Title)
            .insert_resource(Menu {
                skill: 4,
                saved,
                until_save: 1.0,
            })
            .insert_resource(game.player)
            .insert_resource(game.elevator)
            .insert_resource(game.map)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, choose.run_if(resource_equals(Phase::Title)));
        app.world_mut().resource_mut::<Player>().receive_cash(77);
        app
    }

    fn press(app: &mut App, key: KeyCode) -> (Phase, i32, i32) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        let player = app.world().resource::<Player>();
        (
            *app.world().resource::<Phase>(),
            player.skill(),
            player.cash(),
        )
    }

    #[test]
    fn new_game_uses_the_chosen_skill() {
        let mut app = title(None);
        press(&mut app, KeyCode::ArrowRight);
        press(&mut app, KeyCode::ArrowRight);
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!((Phase::Playing, 5, 0), press(&mut app, KeyCode::Enter));

        let mut app = title(None);
        press(&mut app, KeyCode::Digit8);
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!((Phase::Playing, 8, 0), press(&mut app, KeyCode::Enter));
    }

    #[test]
    fn enter_continues_and_n_starts_over() {
        let mut app = title(Some(String::new()));
        press(&mut app, KeyCode::Digit2);
        assert_eq!((Phase::Playing, 4, 77), press(&mut app, KeyCode::Enter));

        let mut app = title(Some(String::new()));
        press(&mut app, KeyCode::Digit2);
        assert_eq!((Phase::Playing, 2, 0), press(&mut app, KeyCode::KeyN));
    }
}
