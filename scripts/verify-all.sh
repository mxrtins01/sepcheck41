#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/home/mxr/.cache/soroban29-target}"

echo "1/4 Running full sepcheck41 Rust & E2E test suite..."
cargo test -j 2
rm -rf test_snapshots

echo "2/4 Running live Soroban host SAC v2 conformance check..."
cargo run -q -- sac --format markdown >/dev/null

echo "3/4 Running comparative reference (PASS) vs defective (FAIL) host check (SARIF)..."
SARIF_TMP="$(mktemp -t sepcheck41-sarif-XXXXXX.json)"
trap 'rm -f "$SARIF_TMP"' EXIT
cargo run -q -- compare --format sarif --out "$SARIF_TMP" >/dev/null

echo "4/4 Running SAC vs Custom SEP-41 parity matrix (trustline auth + clawback)..."
cargo run -q -- parity --format markdown >/dev/null

echo "All sepcheck41 verification checks passed."
