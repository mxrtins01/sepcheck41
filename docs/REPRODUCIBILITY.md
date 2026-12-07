# Reproducibility Guide

The flagship checks run from a clean checkout without developer-local paths, secrets or live network RPC. Installing the toolchain and fetching dependencies may require network access.

## Supported Toolchain

| Purpose | Rust / Cargo | Soroban SDK / host | Stellar CLI | Stellar XDR | Runtime |
| --- | --- | --- | --- | --- | --- |
| Tested verification baseline | 1.95.0 / 1.95.0 | 29.0.1 / 29.0.1 | 28.1.0 | 28.0.0 | Local protocol 29 |

`rust-toolchain.toml` selects Rust 1.95.0 with `rustfmt`, `clippy` and the `wasm32v1-none` target. Install Stellar CLI 28.1.0 for your platform. The Ubuntu x86_64 workflow uses the release `.deb` and checks its SHA-256 before installation. [Stellar CLI release](https://github.com/stellar/stellar-cli/releases/tag/v28.1.0) · [CI setup](../.github/workflows/ci.yml)

The SDK 30 reference WASM build and Protocol 30 runtime behavior remain unverified.

## Clean-Checkout Verification (1 Command)

```bash
git clone https://github.com/mxrtins01/sepcheck41.git
cd sepcheck41
stellar --version # must report 28.1.0
bash scripts/verify-all.sh
```

For exact-revision replay and persistent copies of `verify-report.json`, `compare.sarif.json` and `verification-versions.txt`, see [the evidence page](EVIDENCE.md). CI uploads those files as `sepcheck41-verification-reports` for 30 days.

## Individual Reproducible Commands

```bash
# 1. Formatting and strict Clippy lints
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# 2. Full automated test suite in a temporary source copy
bash scripts/run-host-conformance.sh

# 3. Flagship host assertions without the optional WASM input
cargo run --locked -- verify --format markdown
cargo run --locked -- verify --format json --out verify-host-only.json

# 4. Individual subcommands
cargo run --locked -- sac --format markdown
cargo run --locked -- auth --format markdown
cargo run --locked -- compare --format sarif --out compare.sarif.json
cargo run --locked -- parity --format markdown

# 5. Expected-negative parity check (MUST exit 1)
cargo run --locked -- parity --defective --format json

# 6. Build and inspect the real compiled SEP-41 reference WASM artifact
stellar contract build --locked --manifest-path fixtures/reference_token_wasm/Cargo.toml
cargo run --locked -- wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format json
```

## Repeatability

The flagship host executions start in fresh local `soroban_sdk::Env` instances with explicit ledger sequences (`1000` for behavioral and authorization suites, `500` for SAC parity). Compare verdicts and requirement IDs when repeating runs. The evidence page records the reference WASM hash observed on the pinned baseline. Toolchain changes can change the generated binary.
