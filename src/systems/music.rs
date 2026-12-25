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

//! The music from 1986, note for note: see MUSIC, WIN, BANKRUPT and FINDCASH in
//! assets/original_miner.txt. The Apple ][ could only click its speaker on and off, so this makes
//! square waves too.

use crate::systems::game::Phase;
use crate::systems::sound::Muted;
use bevy::{audio::Volume, prelude::*};

/// A pitch in semitones, or zero for a rest, and how long to play it. As in Apple Pascal's NOTE.
type Note = (i32, i32);

/// What we take the units of length to be. This sets the tempo.
const UNIT_SECONDS: f32 = 0.006;
/// Middle C.
const PITCH_12: f32 = 261.63;

const RATE: u32 = 22050;
const LOUDNESS: f32 = 0.6;
const VOLUME: f32 = 0.14;

fn title() -> Vec<Note> {
    let mut notes: Vec<Note> = [
        [(12, 4), (17, 2), (21, 4), (17, 4), (0, 4)].as_slice(),
        &[(12, 4), (17, 2), (21, 4), (17, 4), (0, 4)],
        &[(12, 4), (17, 2), (19, 4), (21, 4), (19, 4)],
        &[(17, 4), (16, 2), (17, 4), (19, 4), (0, 4)],
        &[(12, 4), (17, 2), (21, 4), (17, 4), (0, 4)],
        &[(12, 4), (17, 2), (21, 4), (17, 4), (0, 2)],
        &[(17, 4), (19, 4), (21, 4), (19, 2), (21, 4)],
        &[(17, 4), (0, 2)],
    ]
    .concat()
    .into_iter()
    .map(|(pitch, part)| (pitch, 160 / part))
    .collect();
    // A slide down to the bottom.
    notes.extend((2..=20).rev().map(|pitch| (pitch, 2)));
    notes.extend([(2, 10), (0, 250)]);
    notes
}

fn win() -> Vec<Note> {
    const ONE: [i32; 6] = [28, 23, 19, 23, 28, 23];
    const TWO: [i32; 6] = [30, 23, 31, 23, 30, 23];
    const THREE: [i32; 6] = [31, 23, 30, 23, 31, 23];
    const FOUR: [i32; 6] = [15, 23, 11, 23, 15, 23];
    const FIVE: [i32; 6] = [16, 23, 19, 23, 28, 23];
    let mut notes = vec![];
    for (bars, end) in [
        ([ONE, ONE, TWO, THREE].as_slice(), None),
        (&[ONE, ONE, TWO], Some(28)),
        (&[FOUR, FIVE, TWO, THREE], None),
        (&[FOUR, FIVE, TWO], Some(28)),
    ] {
        notes.extend(bars.concat().into_iter().map(|pitch| (pitch, 20)));
        notes.extend(end.map(|pitch| (pitch, 100)));
    }
    notes.push((0, 200));
    notes
}

fn bankrupt() -> Vec<Note> {
    let quarters = [
        [24, 24, 24, 24, 24, 27, 26, 24].as_slice(),
        &[23, 23, 23, 23, 23, 26, 24, 23],
        &[24, 24, 24, 24, 24, 27, 26, 24],
        &[23, 26, 31, 23],
    ]
    .concat();
    let mut notes: Vec<Note> = quarters.into_iter().map(|pitch| (pitch, 80)).collect();
    notes.extend([(24, 160), (24, 160), (0, 250)]);
    notes
}

/// For finding treasure. It waits for the sound of the digging.
fn jingle() -> Vec<Note> {
    vec![
        (0, 60),
        (24, 20),
        (19, 20),
        (19, 20),
        (20, 40),
        (19, 20),
        (0, 40),
        (23, 20),
        (24, 20),
    ]
}

/// The correction that takes the harshness out of the jumps in a square wave. The phase goes from
/// 0 to 1, in steps of the given size.
fn smooth(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;
        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

fn samples(notes: &[Note]) -> Vec<i16> {
    let mut out = vec![];
    for &(pitch, length) in notes {
        let count = (length as f32 * UNIT_SECONDS * RATE as f32) as usize;
        if pitch == 0 {
            out.resize(out.len() + count, 0);
            continue;
        }
        let step = PITCH_12 * 2f32.powf((pitch - 12) as f32 / 12.0) / RATE as f32;
        // Tiny gaps, to tell repeated notes apart.
        let gap = (RATE as usize / 100).min(count / 4);
        let ramp = (RATE as usize / 500).min(count / 4).max(1);
        let mut phase = 0.0;
        for i in 0..count {
            let half = (phase + 0.5) % 1.0;
            let square = if phase < 0.5 { 1.0 } else { -1.0 };
            let wave = square + smooth(phase, step) - smooth(half, step);
            let left = (count - gap).saturating_sub(i);
            let envelope = (i.min(left) as f32 / ramp as f32).min(1.0);
            out.push((wave * envelope * LOUDNESS * i16::MAX as f32) as i16);
            phase = (phase + step) % 1.0;
        }
    }
    out
}

/// A WAV file with the notes in it.
fn record(notes: &[Note]) -> AudioSource {
    let samples = samples(notes);
    let size = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(size as usize + 44);
    wav.extend(b"RIFF");
    wav.extend((size + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    AudioSource { bytes: wav.into() }
}

#[derive(Resource)]
pub struct Tunes {
    title: Handle<AudioSource>,
    win: Handle<AudioSource>,
    bankrupt: Handle<AudioSource>,
    pub jingle: Handle<AudioSource>,
}

impl FromWorld for Tunes {
    fn from_world(world: &mut World) -> Self {
        let mut sources = world.resource_mut::<Assets<AudioSource>>();
        Tunes {
            title: sources.add(record(&title())),
            win: sources.add(record(&win())),
            bankrupt: sources.add(record(&bankrupt())),
            jingle: sources.add(record(&jingle())),
        }
    }
}

#[derive(Component)]
pub struct Music;

/// Plays the tune that goes with the screen, over and over.
pub fn play(
    mut commands: Commands,
    phase: Res<Phase>,
    tunes: Res<Tunes>,
    muted: Res<Muted>,
    playing: Query<Entity, With<Music>>,
) {
    if !phase.is_changed() {
        return;
    }
    for entity in &playing {
        commands.entity(entity).despawn();
    }
    let tune = match *phase {
        Phase::Title => &tunes.title,
        Phase::Playing => return,
        Phase::Won => &tunes.win,
        Phase::Bankrupt => &tunes.bankrupt,
    };
    commands.spawn((
        Music,
        AudioPlayer::new(tune.clone()),
        PlaybackSettings {
            muted: muted.0,
            ..PlaybackSettings::LOOP.with_volume(Volume::Linear(VOLUME))
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pairs of numbers in calls to a procedure, in a part of the original program.
    fn original(from: &str, to: &str, call: &str) -> Vec<Note> {
        let source = include_str!("../../assets/original_miner.txt");
        let start = source.find(from).unwrap();
        let part = &source[start..start + source[start..].find(to).unwrap()];
        part.split(call)
            .skip(1)
            .map(|rest| {
                let (pitch, length) = rest.split_once(')').unwrap().0.split_once(',').unwrap();
                (
                    pitch.trim().parse().unwrap(),
                    length.trim().parse().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn title_matches_the_original() {
        let notes = original("PROCEDURE MUSIC;\nBEGIN", "FOR LOOP", " N (");
        assert_eq!(37, notes.len());
        let ours = title();
        for (ours, (pitch, part)) in ours.iter().zip(&notes) {
            assert_eq!((*pitch, 160 / part), *ours);
        }
        assert_eq!(notes.len() + 19 + 2, ours.len());
    }

    #[test]
    fn jingle_matches_the_original() {
        let notes = original("PROCEDURE FINDCASH;", "END;\n\nPROCEDURE DRILL", "NOTE (");
        assert_eq!(notes, jingle()[1..]);
    }

    #[test]
    fn plays_in_tune() {
        // A in the octave of middle C is 440 Hz: count how often the wave goes up.
        let second = (1.0 / UNIT_SECONDS) as i32;
        let wave = samples(&[(21, second)]);
        let ups = wave.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count();
        assert!((430..=442).contains(&ups), "{ups}");
    }

    #[test]
    fn stays_in_range_and_ends_quietly() {
        for notes in [title(), win(), bankrupt(), jingle()] {
            let wave = samples(&notes);
            let loudest = wave.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((15000..30000).contains(&loudest), "{loudest}");
            assert!(wave.last().unwrap().unsigned_abs() < 3000);
        }
    }
}
