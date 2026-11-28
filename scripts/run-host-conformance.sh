#!/usr/bin/env bash
set -euo pipefail

echo "Running SEPCheck41 real Soroban host conformance and merged SAC parity tests..."
cargo test
echo "All SEP-41 behavioral conformance and SAC parity checks passed."
