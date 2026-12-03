# Reproducibility Guide

Every verification claim in `sepcheck41` can be reproduced on a clean checkout without developer-local paths, secrets, or live network RPC access.

## Supported Toolchain

| Purpose | Rust | Soroban SDK / host | Stellar CLI | Protocol |
| --- | --- | --- | --- | --- |
| Supported verification | 1.95.0 | 29.0.1 / 29.0.1 | 28.1.0 | Local protocol 29 |
| Migration investigation | 1.95.0 | 30.0.0 / 30.0.1 | No build certification | SDK 30 defaults to protocol 30 |

SDK 29.0.1's build script reports Stellar CLI 25.2.0 as its minimum for spec shaking. This project pins 28.1.0 and uses it for the locked build of the reference WASM. The minimum CLI itself was not exercised. A separate checkout with SDK 30.0.0 and regenerated locks passed `cargo check --locked --all-targets`. SDK 30 keeps the SEP-41 recipient types and changes the host and XDR dependencies. Treat protocol 30 runtime and build compatibility as unverified.

## Clean-Checkout Verification (1 Command)

```bash
git clone https://github.com/mxrtins01/sepcheck41.git
cd sepcheck41
stellar --version # must report 28.1.0
./scripts/verify-all.sh
```

## Individual Reproducible Commands

```bash
# 1. Formatting and strict Clippy lints
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# 2. Full automated test suite
cargo test --locked

# 3. Single-command flagship experiment (JSON + Markdown)
cargo run --locked -- verify --format markdown
cargo run --locked -- verify --format json --out verify-report.json

# 4. Individual subcommands
cargo run --locked -- sac --format markdown
cargo run --locked -- auth --format markdown
cargo run --locked -- compare --format sarif --out compare.sarif.json
cargo run --locked -- parity --format markdown

# 5. Expected-negative parity check (MUST exit 1)
cargo run --locked -- parity --defective --format json; echo "exit=$?"

# 6. Build and inspect the real compiled SEP-41 reference WASM artifact
stellar contract build --locked --manifest-path fixtures/reference_token_wasm/Cargo.toml
cargo run --locked -- wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format json
```

## Repeatability

All host executions run in fresh, deterministic `soroban_sdk::Env` instances with explicit initial ledger sequences (`1000` for behavioral/auth suites, `500` for SAC parity). Repeated runs produce identical pass/fail verdicts, requirement IDs, and artifact SHA-256 hashes.
