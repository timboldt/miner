# Miner

**[Play it in your browser](https://timboldt.github.io/miner/)**

## Disclaimer

This is not an officially supported Google product.

## Introduction

This project is a port of an Apple ][ game I wrote in the 1980's. The [original](assets/original_miner.txt) was written in UCSD Pascal.

The original Miner game was the first time I had ever done "structured programming" (as they use to call it), and I had no formal training yet, so it isn't pretty (although it is much more readable than my AppleSoft BASIC code from the same era). It was inspired by a Commodore PET ASCII-based game of the same name.

## Usage Instructions

You are a 19th-century miner. Bank more than $5,000, and you retire in style.

- Dig up silver, gold, platinum and gems, and take the cash to a bank. The deeper you go, the better the treasure, and the harder the rock.
- Digging uses up supplies. Buy more at a general store, with money from the bank: $1 each, and you can carry 500.
- Walk into a building to do business there. You can't walk through one, so you may have to go underground to get to the other side.
- A rescue costs $500, and leaves you next to a store. If you can't pay, you go bankrupt.
- Pick a skill level from 1 to 8. Treasure is worth less at higher levels.
- The game saves itself. Press Esc to go back to the title screen, and carry on whenever you like.
- Watch out for cave-ins and, further down, springs.

| | Supplies |
|---|---|
| Dirt | 4 |
| Sandstone | 10 |
| Limestone | 15 |
| Granite | 25 |
| Bedrock | 40 |
| Bailing out water | 30 |
| Ladder | 8 |

The mine, the prices and the odds are the ones from 1986, except that gems are a little easier to find. There is a vault at the bottom of the mine that is worth breaking into. The original [mine](assets/original_mine.txt) and [pictures](assets/original_shapes.txt) were recovered from the floppy disk. Back then, the miner had a laser and ran on energy. The music is from the original as well, note for note.

Player controls:

- Arrow keys - move player and dig dirt. Hold to keep going.
- L - build a ladder.
- Shift - in combination with arrow keys, allows you to break rock and bail out water.
- R - call for a rescue (for a price). Press it twice.

Elevator controls:

- Space bar - summon the elevator to your level.
- H - send the elevator home (to the top).
- B - send the elevator to the bottom.

Zoom controls:

- Z - zoom out.
- X - zoom in.

Sound:

- M - turn sound off or on.

Help:

- ? - show or hide the list of keys.
- Esc - hide the list of keys, or go to the title screen.

![Screenshot](assets/screenshot1.png?raw=true "Screen Shot")

Touch screen:

- The controls appear on the screen by themselves on a tablet, or at the first touch.
- Arrow pad - move and dig. Hold to keep going, and slide to change direction.
- Hammer - hold it while moving, to break rock and bail out water.
- Ladder, Call (the elevator), Rescue, Menu, Help and Sound - the same as the keys above.
- Pinch - zoom.
- On an iPad, use Share, then Add to Home Screen, to play without the browser around it.

## Building

To play on the desktop: `cargo run`. (On WSL, if maximizing leaves an outline of the old window behind, use `WAYLAND_DISPLAY= cargo run`.)

To play in a browser:

```sh
rustup target add wasm32-unknown-unknown
./scripts/build-web.sh   # Tells you which wasm-bindgen to install, if needed.
python3 -m http.server -d dist 8080
```

Then open <http://localhost:8080>. Pushing to `main` publishes the same build to GitHub Pages.

## Credits

I originally started with Herbert Wolverson's Rogue Toolkit [Bracket-Lib](https://github.com/amethyst/bracket-lib), which makes 2D game development really simple. I later refactored it to use [Bevy](https://bevyengine.org/) instead.

I also based a lot of the code on what I learned in his book [Hands-on Rust](https://pragprog.com/titles/hwrust/hands-on-rust/), which is a fantastic (and fun!) learning resource.
