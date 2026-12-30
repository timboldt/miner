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

//! On-screen controls for touch screens. Each one stands in for a key, so the rest of the game only
//! has to know about the keyboard.

use crate::systems::game::Phase;
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput, NativeKey},
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    ui::UiGlobalTransform,
};

/// Whether the player is using a touch screen. If not, there are no controls on the screen.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub struct TouchMode(pub bool);

/// For parts of the screen that only make sense with a keyboard, or only with a touch screen.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum ShowWith {
    Keyboard,
    Touch,
}

/// Something to tap instead of pressing this key.
#[derive(Component, Clone, Copy)]
pub struct TouchKey(pub KeyCode);

/// For buttons on the title screen and such, which wouldn't show up in black.
#[derive(Component)]
pub struct OnDark;

/// Four arrow keys in one, so that a thumb can slide from one to the other.
#[derive(Component)]
pub struct ArrowPad;

/// All the controls for use during the game.
#[derive(Component)]
pub struct Controls;

/// The height of the controls at the bottom of the screen, including the space around them.
pub const CONTROLS_HEIGHT: f32 = BUTTON_SIZE * 2.0 + GAP * 3.0;

const BUTTON_SIZE: f32 = 96.0;
const GAP: f32 = 12.0;
const PAD_SIZE: f32 = BUTTON_SIZE * 2.0 + GAP;

const UP_COLOR: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const ON_DARK_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.15);
const DOWN_COLOR: Color = Color::srgba(0.75, 0.55, 0.1, 0.85);

struct Finger {
    id: u64,
    position: Vec2,
    /// The key it holds down.
    key: Option<KeyCode>,
    on: Target,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Button,
    Pad,
    /// Not on any of the controls.
    Nothing,
}

#[derive(Resource)]
pub struct Fingers {
    down: Vec<Finger>,
    /// How much closer two fingers have come together since the previous frame, as a ratio.
    pub pinch: f32,
}

impl Default for Fingers {
    fn default() -> Self {
        Self {
            down: Vec::new(),
            pinch: 1.0,
        }
    }
}

impl Fingers {
    fn holding(&self, key: KeyCode) -> bool {
        self.down.iter().any(|f| f.key == Some(key))
    }

    /// Gives a finger another key to hold down. Returns the key to release and the one to press.
    fn change_key(
        &mut self,
        index: usize,
        key: Option<KeyCode>,
    ) -> (Option<KeyCode>, Option<KeyCode>) {
        let old = self.down[index].key;
        if old == key {
            return (None, None);
        }
        self.down[index].key = None;
        // Another finger may be on the same key.
        let release = old.filter(|k| !self.holding(*k));
        let press = key.filter(|k| !self.holding(*k));
        self.down[index].key = key;
        (release, press)
    }

    /// The distance between two fingers that aren't on any of the controls.
    fn spread(&self) -> Option<f32> {
        let mut free = self.down.iter().filter(|f| f.on == Target::Nothing);
        let (a, b) = (free.next()?, free.next()?);
        Some(a.position.distance(b.position).max(1.0))
    }
}

/// Which way a finger on the arrow pad points, given its position relative to the middle.
fn arrow(offset: Vec2, current: Option<KeyCode>) -> Option<KeyCode> {
    // Too close to call.
    if offset.length() < PAD_SIZE * 0.08 {
        return current;
    }
    // Near a diagonal, don't flicker between the two.
    let bias = match current {
        Some(KeyCode::ArrowLeft | KeyCode::ArrowRight) => 1.25,
        Some(_) => 0.8,
        None => 1.0,
    };
    Some(if offset.x.abs() * bias > offset.y.abs() {
        if offset.x < 0.0 {
            KeyCode::ArrowLeft
        } else {
            KeyCode::ArrowRight
        }
    } else if offset.y < 0.0 {
        KeyCode::ArrowUp
    } else {
        KeyCode::ArrowDown
    })
}

/// Whether this device is mostly used by touch. Otherwise, wait for the first touch.
pub fn detect() -> TouchMode {
    #[cfg(target_arch = "wasm32")]
    let touch = web_sys::window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok()?)
        .is_some_and(|m| m.matches());
    #[cfg(not(target_arch = "wasm32"))]
    let touch = false;
    TouchMode(touch)
}

/// Turns touches into key presses, for Bevy to handle like any others.
pub fn press_keys(
    mut mode: ResMut<TouchMode>,
    mut fingers: ResMut<Fingers>,
    mut touches: MessageReader<TouchInput>,
    mut keys: MessageWriter<KeyboardInput>,
    buttons: Query<(
        &TouchKey,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
    pad: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<ArrowPad>>,
) {
    fingers.pinch = 1.0;
    for touch in touches.read() {
        if touch.phase == TouchPhase::Started {
            mode.set_if_neq(TouchMode(true));
        }
        // Where the finger is on the pad, relative to its middle, if there is a pad.
        let on_pad = |anywhere: bool| {
            let (node, transform, visible) = pad.single().ok()?;
            let point = touch.position / node.inverse_scale_factor();
            if !visible.get() || !(anywhere || node.contains_point(*transform, point)) {
                return None;
            }
            Some((point - transform.translation) * node.inverse_scale_factor())
        };

        let spread = fingers.spread();
        let index = fingers.down.iter().position(|f| f.id == touch.id);
        let (release, press) = match (touch.phase, index) {
            (TouchPhase::Started, None) => {
                let button = buttons.iter().find(|(_, node, transform, visible)| {
                    let point = touch.position / node.inverse_scale_factor();
                    visible.get() && node.contains_point(**transform, point)
                });
                let (on, key) = if let Some((key, ..)) = button {
                    (Target::Button, Some(key.0))
                } else if let Some(offset) = on_pad(false) {
                    (Target::Pad, arrow(offset, None))
                } else {
                    (Target::Nothing, None)
                };
                fingers.down.push(Finger {
                    id: touch.id,
                    position: touch.position,
                    key: None,
                    on,
                });
                let last = fingers.down.len() - 1;
                fingers.change_key(last, key)
            }
            (TouchPhase::Started | TouchPhase::Moved, Some(i)) => {
                fingers.down[i].position = touch.position;
                if let (Some(old), Some(new)) = (spread, fingers.spread()) {
                    fingers.pinch *= old / new;
                }
                match on_pad(true) {
                    // A thumb may slide off the edge of the pad without noticing.
                    Some(offset) if fingers.down[i].on == Target::Pad => {
                        let key = arrow(offset, fingers.down[i].key);
                        fingers.change_key(i, key)
                    }
                    _ => (None, None),
                }
            }
            (TouchPhase::Ended | TouchPhase::Canceled, Some(i)) => {
                let change = fingers.change_key(i, None);
                fingers.down.remove(i);
                change
            }
            (_, None) => (None, None),
        };
        for (key, state) in [
            (release, ButtonState::Released),
            (press, ButtonState::Pressed),
        ] {
            if let Some(key_code) = key {
                keys.write(KeyboardInput {
                    key_code,
                    logical_key: logical_key(key_code),
                    state,
                    text: None,
                    repeat: false,
                    window: touch.window,
                });
            }
        }
    }
}

/// Only for the keys that the help looks at.
fn logical_key(key: KeyCode) -> Key {
    match key {
        KeyCode::Slash => Key::Character("?".into()),
        KeyCode::Escape => Key::Escape,
        _ => Key::Unidentified(NativeKey::Unidentified),
    }
}

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    let label = |text: &str, size| {
        (
            Text::new(text),
            TextFont {
                font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
                font_size: FontSize::Px(size),
                ..default()
            },
        )
    };
    let button = |text: &str, key, width, height| {
        (
            TouchKey(key),
            Node {
                width: px(width),
                height: px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(GAP)),
                ..default()
            },
            BackgroundColor(UP_COLOR),
            children![label(text, 22.0)],
        )
    };
    let big = |text, key| button(text, key, BUTTON_SIZE, BUTTON_SIZE);
    let small = |text, key| button(text, key, BUTTON_SIZE, 48.0);
    let corner = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        row_gap: px(GAP),
        ..default()
    };
    let arrow = |text, left, top| {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(left),
                top: px(top),
                width: px(PAD_SIZE / 3.0),
                height: px(PAD_SIZE / 3.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            children![label(text, 48.0)],
        )
    };

    commands
        .spawn((
            Controls,
            ShowWith::Touch,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|controls| {
            controls.spawn((
                Node {
                    top: px(52),
                    right: px(GAP),
                    ..corner.clone()
                },
                children![
                    small("Menu", KeyCode::Escape),
                    small("Help", KeyCode::Slash),
                    small("Sound", KeyCode::KeyM),
                    small("Rescue", KeyCode::KeyR),
                ],
            ));
            controls.spawn((
                Node {
                    bottom: px(GAP),
                    left: px(GAP),
                    ..corner.clone()
                },
                children![
                    big("Call", KeyCode::Space),
                    (
                        Node {
                            column_gap: px(GAP),
                            ..default()
                        },
                        children![
                            big("Hammer", KeyCode::ShiftLeft),
                            big("Ladder", KeyCode::KeyL),
                        ],
                    ),
                ],
            ));
            let third = PAD_SIZE / 3.0;
            controls.spawn((
                ArrowPad,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(GAP),
                    right: px(GAP),
                    width: px(PAD_SIZE),
                    height: px(PAD_SIZE),
                    border_radius: BorderRadius::all(px(GAP * 2.0)),
                    ..default()
                },
                BackgroundColor(UP_COLOR),
                children![
                    arrow("↑", third, 0.0),
                    arrow("←", 0.0, third),
                    arrow("→", third * 2.0, third),
                    arrow("↓", third, third * 2.0),
                ],
            ));
        });
}

/// Switches between keyboard and touch.
pub fn show_mode(mode: Res<TouchMode>, mut nodes: Query<(&ShowWith, &mut Node)>) {
    for (show, mut node) in &mut nodes {
        node.display = if mode.0 == (*show == ShowWith::Touch) {
            // What everything here uses.
            Display::Flex
        } else {
            Display::None
        };
    }
}

pub fn show_controls(
    phase: Res<Phase>,
    mode: Res<TouchMode>,
    fingers: Res<Fingers>,
    mut controls: Single<&mut Visibility, With<Controls>>,
    mut buttons: Query<(&TouchKey, &mut BackgroundColor, Has<OnDark>)>,
) {
    controls.set_if_neq(if *phase == Phase::Playing {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    for (key, mut color, on_dark) in &mut buttons {
        color.set_if_neq(BackgroundColor(if !mode.0 {
            // Such as the lines on the title screen.
            Color::NONE
        } else if fingers.holding(key.0) {
            DOWN_COLOR
        } else if on_dark {
            ON_DARK_COLOR
        } else {
            UP_COLOR
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;

    const LADDER: Vec2 = Vec2::new(50.0, 50.0);
    const HAMMER: Vec2 = Vec2::new(150.0, 50.0);
    const PAD: Vec2 = Vec2::new(500.0, 500.0);
    const EMPTY: Vec2 = Vec2::new(300.0, 300.0);

    /// With two physical pixels per logical one, like an iPad.
    fn node(center: Vec2, size: f32) -> impl Bundle {
        (
            ComputedNode {
                size: Vec2::splat(size * 2.0),
                inverse_scale_factor: 0.5,
                ..default()
            },
            UiGlobalTransform::from_translation(center * 2.0),
            InheritedVisibility::VISIBLE,
        )
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(TouchMode(false))
            .init_resource::<Fingers>()
            .add_systems(
                PreUpdate,
                press_keys.before(bevy::input::keyboard::keyboard_input_system),
            );
        app.world_mut()
            .spawn((TouchKey(KeyCode::KeyL), node(LADDER, 90.0)));
        app.world_mut()
            .spawn((TouchKey(KeyCode::ShiftLeft), node(HAMMER, 90.0)));
        app.world_mut().spawn((ArrowPad, node(PAD, PAD_SIZE)));
        app
    }

    fn touch(app: &mut App, id: u64, phase: TouchPhase, position: Vec2) {
        app.world_mut().write_message(TouchInput {
            phase,
            position,
            window: Entity::PLACEHOLDER,
            force: None,
            id,
        });
    }

    fn keys(app: &App) -> &ButtonInput<KeyCode> {
        app.world().resource()
    }

    #[test]
    fn quick_tap_counts() {
        let mut app = app();
        touch(&mut app, 1, TouchPhase::Started, LADDER);
        touch(&mut app, 1, TouchPhase::Ended, LADDER);
        app.update();
        assert!(app.world().resource::<TouchMode>().0);
        assert!(keys(&app).just_pressed(KeyCode::KeyL));
        assert!(!keys(&app).pressed(KeyCode::KeyL));
        app.update();
        assert!(!keys(&app).just_pressed(KeyCode::KeyL));
    }

    #[test]
    fn hammer_and_arrows_together() {
        let mut app = app();
        touch(&mut app, 1, TouchPhase::Started, HAMMER);
        touch(&mut app, 2, TouchPhase::Started, PAD + Vec2::X * 60.0);
        app.update();
        assert!(keys(&app).pressed(KeyCode::ShiftLeft));
        assert!(keys(&app).pressed(KeyCode::ArrowRight));

        // Slide down, and off the pad.
        touch(&mut app, 2, TouchPhase::Moved, PAD + Vec2::Y * 200.0);
        app.update();
        assert!(!keys(&app).pressed(KeyCode::ArrowRight));
        assert!(keys(&app).pressed(KeyCode::ArrowDown));

        touch(&mut app, 1, TouchPhase::Canceled, HAMMER);
        touch(&mut app, 2, TouchPhase::Ended, PAD);
        app.update();
        assert_eq!(0, keys(&app).get_pressed().count());
    }

    #[test]
    fn two_fingers_on_one_button() {
        let mut app = app();
        touch(&mut app, 1, TouchPhase::Started, HAMMER);
        touch(&mut app, 2, TouchPhase::Started, HAMMER);
        touch(&mut app, 1, TouchPhase::Ended, HAMMER);
        app.update();
        assert!(keys(&app).pressed(KeyCode::ShiftLeft));
        touch(&mut app, 2, TouchPhase::Ended, HAMMER);
        app.update();
        assert!(!keys(&app).pressed(KeyCode::ShiftLeft));
    }

    #[test]
    fn hidden_buttons_do_nothing() {
        let mut app = app();
        let mut visible = app.world_mut().query::<&mut InheritedVisibility>();
        for mut v in visible.iter_mut(app.world_mut()) {
            *v = InheritedVisibility::HIDDEN;
        }
        touch(&mut app, 1, TouchPhase::Started, LADDER);
        touch(&mut app, 2, TouchPhase::Started, PAD + Vec2::X * 60.0);
        app.update();
        assert_eq!(0, keys(&app).get_pressed().count());
    }

    #[test]
    fn pinching_zooms() {
        let mut app = app();
        touch(&mut app, 1, TouchPhase::Started, EMPTY);
        touch(&mut app, 2, TouchPhase::Started, EMPTY + Vec2::X * 100.0);
        app.update();
        assert_eq!(1.0, app.world().resource::<Fingers>().pinch);
        touch(&mut app, 2, TouchPhase::Moved, EMPTY + Vec2::X * 50.0);
        app.update();
        assert_eq!(2.0, app.world().resource::<Fingers>().pinch);
        app.update();
        assert_eq!(1.0, app.world().resource::<Fingers>().pinch);
    }

    #[test]
    fn arrows_stick_near_diagonals() {
        let diagonal = Vec2::new(50.0, 51.0);
        assert_eq!(Some(KeyCode::ArrowDown), arrow(diagonal, None));
        for key in [KeyCode::ArrowRight, KeyCode::ArrowDown] {
            assert_eq!(Some(key), arrow(diagonal, Some(key)));
        }
        assert_eq!(None, arrow(Vec2::ZERO, None));
    }
}
