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

//! A list of the available keys, shown and hidden with "?".

use crate::systems::touch::ShowWith;
use bevy::{
    color::palettes::css::GOLD,
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
};

#[derive(Component)]
pub struct HelpPanel;

const FONT_SIZE: FontSize = FontSize::Px(20.0);

/// Section titles, each with its keys and what they do.
type Help = &'static [(&'static str, &'static [(&'static str, &'static str)])];

/// Keep in sync with input.rs and README.md.
const KEYBOARD_HELP: Help = &[
    (
        "Player",
        &[
            ("Arrows", "Move, dig, and visit buildings"),
            ("Shift+Arrows", "Break rock, bail out water"),
            ("L", "Build a ladder"),
            ("R", "Call for a rescue ($500)"),
        ],
    ),
    (
        "Elevator",
        &[
            ("Up/Down", "Ride, when inside"),
            ("Space", "Summon to your level"),
            ("H", "Send home (to the top)"),
            ("B", "Send to the bottom"),
        ],
    ),
    ("Zoom", &[("Z", "Zoom out"), ("X", "Zoom in")]),
    ("Sound", &[("M", "Turn sound off or on")]),
    (
        "Help",
        &[
            ("?", "Show or hide this"),
            ("Esc", "Hide this, or go to the title"),
        ],
    ),
];

/// Keep in sync with touch.rs and README.md.
const TOUCH_HELP: Help = &[
    (
        "Player",
        &[
            ("Arrows", "Move, dig, and visit buildings"),
            ("Hammer", "Hold to break rock, bail out water"),
            ("Ladder", "Build a ladder"),
            ("Rescue", "Call for a rescue ($500)"),
        ],
    ),
    (
        "Elevator",
        &[
            ("Up/Down", "Ride, when inside"),
            ("Call", "Summon to your level"),
        ],
    ),
    ("Zoom", &[("Pinch", "Zoom out or in")]),
    (
        "Other",
        &[
            ("Menu", "Go to the title"),
            ("Help", "Show or hide this"),
            ("Sound", "Turn sound off or on"),
        ],
    ),
];

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    let title_font = TextFont {
        font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
        font_size: FONT_SIZE,
        ..default()
    };
    let key_font = TextFont {
        font: asset_server.load("fonts/FiraMono-Medium.ttf").into(),
        font_size: FONT_SIZE,
        ..default()
    };

    // The game goes on while this is open, so stay out of the middle, where the player is.
    commands
        .spawn((
            HelpPanel,
            GlobalZIndex(2),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: px(48),
                left: px(8),
                padding: UiRect::all(px(16)),
                display: Display::Grid,
                grid_template_columns: vec![GridTrack::auto(), GridTrack::auto()],
                column_gap: px(24),
                row_gap: px(4),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
        ))
        .with_children(|panel| {
            let lines = [
                (ShowWith::Keyboard, KEYBOARD_HELP),
                (ShowWith::Touch, TOUCH_HELP),
            ];
            for (show, (title, keys)) in lines
                .into_iter()
                .flat_map(|(show, help)| help.iter().map(move |section| (show, section)))
            {
                panel.spawn((
                    show,
                    Text::new(*title),
                    title_font.clone(),
                    TextColor(GOLD.into()),
                    Node {
                        grid_column: GridPlacement::span(2),
                        ..default()
                    },
                ));
                for (key, action) in *keys {
                    panel.spawn((show, Text::new(*key), key_font.clone()));
                    panel.spawn((show, Text::new(*action), title_font.clone()));
                }
            }
        });
}

/// Looks at the typed character, not the physical key, since "?" moves around between keyboard
/// layouts. This reads messages because `ButtonInput<Key>` can get stuck on shifted characters:
/// letting go of Shift first means that "/" is released, and "?" never is.
pub fn toggle_help(
    mut keys: MessageReader<KeyboardInput>,
    mut visibility: Single<&mut Visibility, With<HelpPanel>>,
) {
    for key in keys.read() {
        if !key.state.is_pressed() || key.repeat {
            continue;
        }
        match &key.logical_key {
            Key::Character(c) if c == "?" => {
                visibility.toggle_visible_hidden();
            }
            Key::Escape => **visibility = Visibility::Hidden,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::ButtonState;

    fn press(app: &mut App, key_code: KeyCode, logical_key: Key, repeat: bool) -> Visibility {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        *app.world_mut()
            .query_filtered::<&Visibility, With<HelpPanel>>()
            .single(app.world())
            .unwrap()
    }

    #[test]
    fn question_mark_toggles_and_escape_hides() {
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .add_systems(Update, toggle_help);
        app.world_mut().spawn((HelpPanel, Visibility::Hidden));
        let question = || Key::Character("?".into());

        // On a US keyboard, and then on a German one.
        assert_eq!(
            Visibility::Visible,
            press(&mut app, KeyCode::Slash, question(), false)
        );
        assert_eq!(
            Visibility::Hidden,
            press(&mut app, KeyCode::Minus, question(), false)
        );

        // Holding the key down doesn't flicker.
        press(&mut app, KeyCode::Slash, question(), false);
        assert_eq!(
            Visibility::Visible,
            press(&mut app, KeyCode::Slash, question(), true)
        );

        // Escape only ever hides.
        for _ in 0..2 {
            assert_eq!(
                Visibility::Hidden,
                press(&mut app, KeyCode::Escape, Key::Escape, false)
            );
        }
    }
}
