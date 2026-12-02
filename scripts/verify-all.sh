#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "1/6 Checking formatting and clippy lints..."
cargo fmt --check
cargo clippy --all-targets -- -D warnings

echo "2/6 Running full sepcheck41 Rust, host, parity, invariant, and CLI E2E test suite..."
cargo test --locked

echo "3/6 Building real Soroban SEP-41 reference WASM fixture..."
WASM_TARGET="wasm32v1-none"
if command -v stellar >/dev/null 2>&1; then
  stellar contract build --manifest-path fixtures/reference_token_wasm/Cargo.toml >/dev/null
else
  if ! rustup target list --installed | grep -qx "$WASM_TARGET"; then
    echo "error: install $WASM_TARGET via 'rustup target add $WASM_TARGET' or install stellar-cli" >&2
    exit 2
  fi
  SOROBAN_SDK_BUILD_SYSTEM_SUPPORTS_SPEC_SHAKING_V2=1 cargo build \
    --manifest-path fixtures/reference_token_wasm/Cargo.toml \
    --target "$WASM_TARGET" --release >/dev/null
fi
REF_WASM="fixtures/reference_token_wasm/target/$WASM_TARGET/release/reference_token_wasm.wasm"

echo "4/6 Running single-command flagship verification experiment (with real WASM artifact)..."
VERIFY_TMP="$(mktemp -t sepcheck41-verify-XXXXXX.json)"
SARIF_TMP="$(mktemp -t sepcheck41-sarif-XXXXXX.json)"
trap 'rm -f "$VERIFY_TMP" "$SARIF_TMP"' EXIT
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

rm -rf test_snapshots
echo "All sepcheck41 verification checks passed."
