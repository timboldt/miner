# Miner

**[Play it in your browser](https://timboldt.github.io/miner/)**

## Disclaimer

This is not an officially supported Google product.

## Introduction

This project is a port of an Apple ][ game I wrote in the 1980's. The [original](assets/original_miner.txt) was written in UCSD Pascal.

The original Miner game was the first time I had ever done "structured programming" (as they use to call it), and I had no formal training yet, so it isn't pretty (although it is much more readable than my AppleSoft BASIC code from the same era). It was inspired by a Commodore PET ASCII-based game of the same name.

## Usage Instructions

Collect precious metals and gems to get money. Exchange money for more energy at the bank. (The bank should probably be a saloon, but the 6yo play-tester wanted a bank.)

Player controls:

- Arrow keys - move player and dig dirt. Hold to keep going.
- L - build a ladder.
- Shift - In combination with arrow keys, allows you to remove rock.
- R - request a rescue (for a price).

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
- Esc - hide the list of keys.

![Screenshot](assets/screenshot1.png?raw=true "Screen Shot")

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
