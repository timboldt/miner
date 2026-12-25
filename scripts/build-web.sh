#!/usr/bin/env bash
# Builds the web version of the game into dist/.
#
# Needs: rustup target add wasm32-unknown-unknown
#        cargo install wasm-bindgen-cli --locked --version <version in Cargo.lock>
set -euo pipefail
cd "$(dirname "$0")/.."

# The wasm-bindgen tool must be exactly the version the game was built against.
want=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
have=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
if [[ "$have" != "$want" ]]; then
    echo "Need wasm-bindgen $want, found ${have:-none}. Run:" >&2
    echo "  cargo install wasm-bindgen-cli --locked --version $want" >&2
    exit 1
fi

cargo build --locked --profile wasm-release --target wasm32-unknown-unknown

rm -rf dist
mkdir dist
wasm-bindgen --target web --no-typescript \
    --remove-name-section --remove-producers-section --out-dir dist \
    target/wasm32-unknown-unknown/wasm-release/miner.wasm
cp web/index.html dist/
cp -r assets dist/
# Only for people who read the source.
rm dist/assets/screenshot1.png dist/assets/original_*.txt

echo "Built dist/. To play: python3 -m http.server -d dist 8080"
