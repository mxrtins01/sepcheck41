# Verification Evidence Log

This file records reproducible verification evidence for `sepcheck41`. All checks below were executed locally on a clean build without developer-local paths or mocked claims.

## Environment & Toolchain

- **Rust / Cargo:** `rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0 (f2d3ce0bd 2026-03-21)`
- **Soroban SDK:** `soroban-sdk 29.0.1` (`soroban-env-host 29.0.1`, `stellar-xdr 28.0.0`)
- **Stellar CLI:** `stellar 28.1.0`
- **WASM Target:** `wasm32v1-none`
- **SEP-41 Reference Spec:** `SEP-0041 v0.5.2` (Updated 2026-08-24)

## Artifact Hashes (SHA-256)

| Artifact | Size | SHA-256 | Verdict |
| :--- | :---: | :--- | :---: |
| `fixtures/reference_token_wasm/.../reference_token_wasm.wasm` | 4,959 B | `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955` | `INTERFACE_VALID` (5/5 read probes) |
| Upstream OpenZeppelin `fungible_pausable_example.wasm` (`122209ba`) | 10,940 B | `cd51164ddfaa45aa57ae483603722ecb593f8f4127c4df3ff21fd2da3fe6202e` | `INCONCLUSIVE` (all 10 SEP-41 specs valid; requires `__constructor`) |
| Upstream OpenZeppelin `fungible_capped_example.wasm` (`122209ba`) | 12,008 B | `ebb031b1c769c8c45b8a9c935c96f2325014400387770ff952fd809e1e3023b5` | `INTERFACE_INVALID` (missing `burn`, `burn_from`) |

## Executed Commands & Observed Outcomes

| Step | Command | Expected Exit | Observed Exit | Result |
| :--- | :--- | :---: | :---: | :---: |
| Format check | `cargo fmt --check` | `0` | `0` | PASS |
| Strict lints | `cargo clippy --all-targets -- -D warnings` | `0` | `0` | PASS |
| Full test suite | `cargo test --locked` | `0` | `0` | PASS (46/46 tests) |
| Flagship experiment | `./scripts/verify-all.sh` | `0` | `0` | PASS (6/6 stages) |
| Real SAC v2 behavioral suite | `cargo run -q -- sac --format markdown` | `0` | `0` | PASS (16/16 checks, 8 validated host events) |
| Genuine auth enforcement | `cargo run -q -- auth --format json` | `0` | `0` | PASS (SAC 5/5 PASS, Ref 5/5 PASS, MissingAuth mutant 5/5 FAIL) |
| Isolated defects (7 mutants) | `cargo run -q -- verify --format json` | `0` | `0` | PASS (7/7 isolated defects caught on exact requirement IDs) |
| SAC parity (positive) | `cargo run -q -- parity --format markdown` | `0` | `0` | PASS (2 matches, 2 documented SAC divergences) |
| SAC parity (negative) | `cargo run -q -- parity --defective --format json` | `1` | `1` | PASS (exited `1` on `UNEXPECTED_DIVERGENCE`) |
| External WASM (reference) | `cargo run -q -- wasm fixtures/.../reference_token_wasm.wasm` | `0` | `0` | PASS (`INTERFACE_VALID`, 5/5 read probes) |

## Hosted CI Status

The [CI workflow](../.github/workflows/ci.yml) runs the verification suite on pushes to `main` and on pull requests targeting `main`. See [GitHub Actions](https://github.com/mxrtins01/sepcheck41/actions) for hosted results and downloadable reports.
