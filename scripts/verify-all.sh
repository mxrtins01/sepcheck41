#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
WORK=$(mktemp -d)
WORK=$(cd "$WORK" && pwd)
trap 'rm -rf -- "$WORK"' EXIT
mkdir "$WORK/project" "$WORK/tmp"
export TMPDIR="$WORK/tmp"
cp -R rust-toolchain.toml Cargo.toml Cargo.lock docs src tests examples "$WORK/project/"
export CARGO_TARGET_DIR="$ROOT_DIR/target"
cd "$WORK/project"

echo "1/6 Checking formatting and clippy lints..."
cargo fmt --check
cargo clippy --all-targets -- -D warnings

echo "2/6 Running full sepcheck41 Rust, host, parity, invariant, and CLI E2E test suite..."
cargo test --locked

echo "3/6 Building real Soroban SEP-41 reference WASM fixture..."
WASM_TARGET="wasm32v1-none"
cd "$ROOT_DIR"
unset CARGO_TARGET_DIR
if ! command -v stellar >/dev/null || [[ "$(stellar --version)" != "stellar 28.1.0 "* ]]; then
  echo "Install Stellar CLI 28.1.0 for the reference build" >&2
  exit 2
fi
stellar contract build --locked --manifest-path fixtures/reference_token_wasm/Cargo.toml >/dev/null
REF_WASM="$ROOT_DIR/fixtures/reference_token_wasm/target/$WASM_TARGET/release/reference_token_wasm.wasm"

echo "4/6 Running single-command flagship verification experiment (with real WASM artifact)..."
cd "$WORK/project"
export CARGO_TARGET_DIR="$ROOT_DIR/target"
VERIFY_TMP="$WORK/verify.json"
SARIF_TMP="$WORK/compare.sarif"

cargo run -q --locked -- verify --wasm "$REF_WASM" --format json --out "$VERIFY_TMP" >/dev/null

echo "5/6 Exporting SARIF v2.1.0 comparative defect report..."
cargo run -q --locked -- compare --format sarif --out "$SARIF_TMP" >/dev/null

echo "6/6 Verifying expected-negative SAC parity exit code (--defective must exit 1)..."
set +e
cargo run -q --locked -- parity --defective --format json >/dev/null
DEF_EXIT=$?
set -e
if [ "$DEF_EXIT" -ne 1 ]; then
  echo "error: expected 'parity --defective' to exit 1, got $DEF_EXIT" >&2
  exit 1
fi

echo "All sepcheck41 verification checks passed."
