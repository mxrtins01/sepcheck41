# Reproduce verification

Install Rust through rustup, Stellar CLI 28.1.0 and Python 3.9 or newer. The repository pin selects Rust and Cargo 1.95.0, rustfmt, Clippy and `wasm32v1-none`. The Ubuntu job verifies the released Stellar CLI package's SHA-256 before installing it. Dependency downloads and toolchain installation may require network access. The tests use a local Soroban host. [Stellar CLI release](https://github.com/stellar/stellar-cli/releases/tag/v28.1.0) · [CI setup](../.github/workflows/ci.yml)

```bash
rustc --version
stellar --version
rustup target list --installed
bash scripts/verify-all.sh ./target/evidence
```

The script runs locked Clippy and Rust tests from a temporary source copy. It builds the reference WASM from its own locked manifest and requires a fresh output. It runs the compiled CLI for the exit checks. Inspect the output directory for the exact binary, flagship JSON, comparison SARIF, and positive and negative parity JSON. Rerun the independent checker with both the report directory and the WASM path.

```bash
python3 scripts/check-flagship-reports.py target/evidence target/evidence/reference_token_wasm.wasm
```

The host runner locks `soroban-sdk 30.0.0`, `soroban-env-host 30.0.1`, and `stellar-xdr 30.0.0` (Protocol 30) in `Cargo.lock`. Behavioral and authorization runs accept `protocol >= 29` and use fresh local fixtures starting at ledger 1000. SAC parity starts at ledger 500. The `fixtures/reference_token_wasm` crate remains locked to `soroban-sdk 29.0.1` for `stellar-cli 28.1.0` reproducibility and is registered and probed on the Protocol 30 host. [Historical hosted replay](EVIDENCE.md#reproduce-the-evidence)
