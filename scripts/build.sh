#!/bin/bash
# Builds the program into bin/, and then the package into dist/. Needs Rust, its musl target, python3 and dpkg.
#   rustup target add x86_64-unknown-linux-musl
set -eo pipefail; cd "$(dirname "$0")/.."
# The folders of this computer stay out of the program.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/window-shelf"
${CARGO:-cargo} build --locked --release --target x86_64-unknown-linux-musl
mkdir -p bin; cp "${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-musl/release/window-shelf" bin/
bash scripts/package.sh
