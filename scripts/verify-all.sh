#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK=$(mktemp -d)
WORK=$(cd "$WORK" && pwd)
trap 'rm -rf -- "$WORK"' EXIT
mkdir -p "$WORK/project" "$WORK/tmp" "$WORK/reports"
export TMPDIR="$WORK/tmp"
cd "$ROOT_DIR"

if ! command -v stellar >/dev/null || [[ "$(stellar --version)" != "stellar 28.1.0 "* ]]; then
  echo "Install Stellar CLI 28.1.0 for the reference build" >&2
  exit 2
fi
if ! command -v python3 >/dev/null; then
  echo "Install Python 3.9+ to check the flagship reports" >&2
  exit 2
fi
cp -R rust-toolchain.toml Cargo.toml Cargo.lock docs src tests examples "$WORK/project/"
export CARGO_TARGET_DIR="$ROOT_DIR/target/verification-host"
export CARGO_INCREMENTAL=0
cd "$WORK/project"

echo "1/5 Checking formatting and Clippy..."
cargo fmt --check
cargo fmt --manifest-path "$ROOT_DIR/fixtures/reference_token_wasm/Cargo.toml" --check
cargo clippy --locked --all-targets -- -D warnings

echo "2/5 Running locked Rust tests and building the CLI..."
cargo test --locked
cargo build --locked --bin sepcheck41
BIN="$CARGO_TARGET_DIR/debug/sepcheck41"

echo "3/5 Building the reference WASM into a fresh artifact directory..."
cd "$ROOT_DIR"
env -u CARGO_TARGET_DIR stellar contract build --locked \
  --manifest-path fixtures/reference_token_wasm/Cargo.toml --out-dir "$WORK/reports"
REF_WASM="$WORK/reports/reference_token_wasm.wasm"
test -s "$REF_WASM"

echo "4/5 Exercising the CLI, including positive and negative parity..."
REPORTS="$WORK/reports"
cd "$REPORTS"
"$BIN" verify --wasm reference_token_wasm.wasm --format json --out "$REPORTS/verify-report.json" >/dev/null
"$BIN" compare --format sarif --out "$REPORTS/compare.sarif.json" >/dev/null
"$BIN" parity --format json --out "$REPORTS/parity-control.json" >/dev/null
DEF_EXIT=0
"$BIN" parity --defective --format json --out "$REPORTS/parity-defective.json" >/dev/null || DEF_EXIT=$?
if [ "$DEF_EXIT" -ne 1 ]; then
  echo "Expected defective parity to exit 1, got $DEF_EXIT" >&2
  exit 1
fi

echo "5/5 Validating generated reports independently..."
python3 "$ROOT_DIR/scripts/check-flagship-reports.py" "$REPORTS" "$REF_WASM"
if [ "$#" -gt 0 ]; then
  cd "$ROOT_DIR"
  mkdir -p "$1"
  cp "$REPORTS/"* "$1/"
fi
echo "All sepcheck41 verification checks passed."
