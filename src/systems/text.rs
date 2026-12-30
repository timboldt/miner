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

use crate::model::player::Player;
use crate::model::rules::LOW_SUPPLIES;
use crate::systems::sound::Muted;
use crate::systems::touch::ShowWith;
use bevy::{
    color::palettes::css::{GOLD, ORANGE, SILVER, TOMATO},
    prelude::*,
};

#[derive(Component)]
pub struct MoneyText;

#[derive(Component)]
pub struct CashText;

#[derive(Component)]
pub struct SuppliesText;

#[derive(Component)]
pub struct MutedText;

const FONT_SIZE: FontSize = FontSize::Px(30.0);

pub fn setup(asset_server: Res<AssetServer>, mut commands: Commands) {
    let label_font = TextFont {
        font: asset_server.load("fonts/FiraSans-Bold.ttf").into(),
        font_size: FONT_SIZE,
        ..default()
    };
    let value_font = TextFont {
        font: asset_server.load("fonts/FiraMono-Medium.ttf").into(),
        font_size: FONT_SIZE,
        ..default()
    };

    // A row along the top of the window: "Bank: $1000  Cash: $0  Supplies: 500  ?: Help  Sound off"
    commands.spawn((
        Node {
            column_gap: px(16),
            padding: UiRect::axes(px(12), px(4)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        children![
            (
                Text::new("Bank: "),
                label_font.clone(),
                children![(
                    TextSpan::default(),
                    value_font.clone(),
                    TextColor(GOLD.into()),
                    MoneyText,
                )],
            ),
            (
                Text::new("Cash: "),
                label_font.clone(),
                children![(
                    TextSpan::default(),
                    value_font.clone(),
                    TextColor(GOLD.into()),
                    CashText,
                )],
            ),
            (
                Text::new("Supplies: "),
                label_font.clone(),
                children![(
                    TextSpan::default(),
                    value_font,
                    TextColor(ORANGE.into()),
                    SuppliesText,
                )],
            ),
            (ShowWith::Keyboard, Text::new("?: Help"), label_font.clone()),
            (
                Text::new("Sound off"),
                label_font,
                TextColor(SILVER.into()),
                Visibility::Hidden,
                MutedText,
            ),
        ],
    ));
}

pub fn update_money(
    player: Res<Player>,
    mut money: Single<&mut TextSpan, With<MoneyText>>,
    mut cash: Single<&mut TextSpan, (With<CashText>, Without<MoneyText>)>,
) {
    money.0 = format!("${}", player.money());
    cash.0 = format!("${}", player.cash());
}

pub fn update_supplies(
    player: Res<Player>,
    span: Single<(&mut TextSpan, &mut TextColor), With<SuppliesText>>,
) {
    let (mut span, mut color) = span.into_inner();
    span.0 = player.supplies().to_string();
    color.0 = if player.supplies() < LOW_SUPPLIES {
        TOMATO.into()
    } else {
        ORANGE.into()
    };
}

pub fn update_muted(muted: Res<Muted>, mut visibility: Single<&mut Visibility, With<MutedText>>) {
    **visibility = if muted.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
}
