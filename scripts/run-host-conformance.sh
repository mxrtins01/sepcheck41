#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK=$(mktemp -d)
WORK=$(cd "$WORK" && pwd)
trap 'rm -rf -- "$WORK"' EXIT
mkdir "$WORK/tmp"
export TMPDIR="$WORK/tmp"
cp -R "$ROOT_DIR"/{rust-toolchain.toml,Cargo.toml,Cargo.lock,docs,src,tests,examples} "$WORK/"
export CARGO_TARGET_DIR="$ROOT_DIR/target/verification-host"
export CARGO_INCREMENTAL=0
cd "$WORK"
cargo test --locked
