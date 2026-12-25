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

//! Sound effects.

use crate::model::elevator::Elevator;
use crate::model::map::TileType;
use crate::model::rules::Hazard;
use crate::systems::input::LadderBuilt;
use crate::systems::music::Tunes;
use crate::systems::player::{Dug, News};
use bevy::{audio::Volume, prelude::*};

/// Whether the player has turned the sound off.
#[derive(Resource)]
pub struct Muted(pub bool);

/// A recording, and how loud to play it. The volumes even out recordings that were made at very
/// different levels, and keep the ones that play all the time in the background.
struct Clip {
    source: Handle<AudioSource>,
    volume: f32,
}

#[derive(Resource)]
pub struct Sounds {
    dirt: Clip,
    rock: Clip,
    silver: Clip,
    gold: Clip,
    gem: Clip,
    water: Clip,
    cave_in: Clip,
    hammer: Clip,
    clunk: Clip,
    jingle: Clip,
}

impl Sounds {
    /// For when something doesn't work.
    pub fn play_clunk(&self, commands: &mut Commands, muted: &Muted) {
        play(commands, &self.clunk, muted);
    }

    fn dig(&self, tile: TileType) -> &Clip {
        match tile {
            TileType::Rock { .. } => &self.rock,
            TileType::Water => &self.water,
            TileType::Treasure { value: 0 | 2 } => &self.silver,
            TileType::Treasure { value: 1 } => &self.gold,
            TileType::Treasure { .. } => &self.gem,
            _ => &self.dirt,
        }
    }

    fn news(&self, news: News) -> Option<&Clip> {
        match news {
            News::Hazard(Hazard::Flood) => Some(&self.water),
            News::Hazard(Hazard::CaveIn) => Some(&self.cave_in),
            News::Deposited(_) => Some(&self.gold),
            News::Bought(_) => Some(&self.silver),
            News::Found { .. } => Some(&self.jingle),
            News::Welcome => None,
        }
    }
}

const ELEVATOR_VOLUME: f32 = 0.3;
// Fading avoids a click when the elevator starts and stops.
const ELEVATOR_FADE_IN_SECONDS: f32 = 0.08;
const ELEVATOR_FADE_OUT_SECONDS: f32 = 0.35;

/// The sound of the elevator, which is always there, but paused when the elevator isn't moving.
#[derive(Component)]
pub struct ElevatorSound {
    /// From 0 to 1.
    level: f32,
}

pub fn setup(asset_server: Res<AssetServer>, tunes: Res<Tunes>, mut commands: Commands) {
    let clip = |path: &'static str, volume| Clip {
        source: asset_server.load(path),
        volume,
    };
    commands.insert_resource(Sounds {
        dirt: clip("dirt.ogg", 0.5),
        rock: clip("rock.ogg", 0.9),
        silver: clip("silver.ogg", 1.5),
        gold: clip("gold.ogg", 0.55),
        gem: clip("gem.ogg", 0.5),
        water: clip("water.ogg", 0.6),
        cave_in: clip("cave_in.ogg", 0.7),
        hammer: clip("hammer.wav", 0.6),
        clunk: clip("clunk.wav", 0.4),
        jingle: Clip {
            source: tunes.jingle.clone(),
            volume: 0.12,
        },
    });
    commands.spawn((
        ElevatorSound { level: 0.0 },
        AudioPlayer::new(asset_server.load("elevator.ogg")),
        PlaybackSettings::LOOP
            .paused()
            .with_volume(Volume::Linear(0.0)),
    ));
}

pub fn toggle_mute(mut muted: ResMut<Muted>, keyboard_input: Res<ButtonInput<KeyCode>>) {
    if keyboard_input.just_pressed(KeyCode::KeyM) {
        muted.0 = !muted.0;
    }
}

fn play(commands: &mut Commands, clip: &Clip, muted: &Muted) {
    commands.spawn((
        AudioPlayer::new(clip.source.clone()),
        PlaybackSettings {
            muted: muted.0,
            // A little variety, since some of these play over and over.
            speed: rand::random_range(0.93..1.07),
            ..PlaybackSettings::DESPAWN.with_volume(Volume::Linear(clip.volume))
        },
    ));
}

pub fn play_effects(
    mut commands: Commands,
    sounds: Res<Sounds>,
    muted: Res<Muted>,
    mut dug: MessageReader<Dug>,
    mut news: MessageReader<News>,
    mut built: MessageReader<LadderBuilt>,
) {
    let digs = dug.read().map(|dig| sounds.dig(dig.tile));
    let news = news.read().filter_map(|news| sounds.news(*news));
    let ladders = built.read().map(|_| &sounds.hammer);
    for clip in digs.chain(news).chain(ladders) {
        play(&mut commands, clip, &muted);
    }
}

pub fn play_elevator(
    elev: Res<Elevator>,
    time: Res<Time>,
    // There is no sink until the sound has loaded, or ever, if there is no audio device.
    sound: Option<Single<(&mut ElevatorSound, &mut AudioSink)>>,
) {
    let Some(sound) = sound else { return };
    let (mut sound, mut sink) = sound.into_inner();
    sound.level = fade(sound.level, elev.is_moving(), time.delta_secs());
    sink.set_volume(Volume::Linear(sound.level * ELEVATOR_VOLUME));
    if sound.level > 0.0 {
        sink.play();
    } else {
        sink.pause();
    }
}

fn fade(level: f32, on: bool, seconds: f32) -> f32 {
    if on {
        (level + seconds / ELEVATOR_FADE_IN_SECONDS).min(1.0)
    } else {
        (level - seconds / ELEVATOR_FADE_OUT_SECONDS).max(0.0)
    }
}

/// Silences whatever is already playing, or brings it back.
pub fn apply_mute(muted: Res<Muted>, mut sinks: Query<&mut AudioSink>) {
    for mut sink in &mut sinks {
        if sink.is_muted() != muted.0 {
            sink.toggle_mute();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `play_effects` once, and returns the volume and muting of the sounds that it starts.
    /// Each clip has a volume of its own here, to tell them apart.
    fn play_all(muted: bool, tiles: &[TileType], news: &[News]) -> Vec<(f32, bool)> {
        let clip = |volume| Clip {
            source: Handle::default(),
            volume,
        };
        let mut app = App::new();
        app.add_message::<Dug>()
            .add_message::<News>()
            .add_message::<LadderBuilt>()
            .insert_resource(Muted(muted))
            .insert_resource(Sounds {
                dirt: clip(1.0),
                rock: clip(2.0),
                silver: clip(3.0),
                gold: clip(4.0),
                gem: clip(5.0),
                water: clip(6.0),
                cave_in: clip(7.0),
                hammer: clip(8.0),
                clunk: clip(9.0),
                jingle: clip(10.0),
            })
            .add_systems(Update, play_effects);
        for &tile in tiles {
            app.world_mut().write_message(Dug { x: 0, y: 0, tile });
        }
        for &news in news {
            app.world_mut().write_message(news);
        }
        app.update();
        let mut played: Vec<_> = app
            .world_mut()
            .query::<&PlaybackSettings>()
            .iter(app.world())
            .map(|s| (s.volume.to_linear(), s.muted))
            .collect();
        played.sort_by(|a, b| a.0.total_cmp(&b.0));
        played
    }

    #[test]
    fn each_tile_has_its_sound() {
        let tiles = [
            TileType::Dirt,
            TileType::Rock { hardness: 3 },
            TileType::Treasure { value: 0 },
            TileType::Treasure { value: 1 },
            TileType::Treasure { value: 3 },
            TileType::Water,
        ];
        let volumes: Vec<_> = play_all(false, &tiles, &[]).iter().map(|s| s.0).collect();
        assert_eq!(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], volumes);
    }

    #[test]
    fn hazards_play_on_top_of_digging() {
        let played = play_all(
            false,
            &[TileType::Dirt],
            &[News::Hazard(Hazard::Flood), News::Hazard(Hazard::CaveIn)],
        );
        assert_eq!(vec![(1.0, false), (6.0, false), (7.0, false)], played);
    }

    #[test]
    fn muted_sounds_start_silent() {
        assert_eq!(vec![(1.0, true)], play_all(true, &[TileType::Dirt], &[]));
    }

    #[test]
    fn elevator_fades() {
        assert_eq!(0.0, fade(0.0, false, 0.1));
        assert_eq!(1.0, fade(0.0, true, 1.0));
        assert_eq!(0.0, fade(1.0, false, 1.0));
        let quieter = fade(1.0, false, 0.1);
        assert!(quieter > 0.0 && quieter < 1.0);
    }
}
