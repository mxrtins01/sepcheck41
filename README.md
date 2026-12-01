# sepcheck41

SEP-41 Soroban Token Behavioral Conformance, External WASM Inspector, and SAC Parity Suite.

## Overview

SEP-0041 standardizes the token interface on Soroban (`balance`, `transfer`, `transfer_from`, `approve`, `allowance`, `burn`, `burn_from`, `decimals`, `name`, `symbol`). Subtle behavioral discrepancies in allowance expiration, event emission, authorization enforcement, and Stellar Asset Contract (SAC) trustline/clawback rules can break DeFi integrations.

`sepcheck41` executes real Soroban host invocations inside `soroban-sdk` (`29.0.1`) to verify:

- **Real SAC v2 Conformance (`sac`)**: Instantiates a live `StellarAssetContract` via `env.register_stellar_asset_contract_v2` and verifies transfers, zero-amount transfers, approvals, `transfer_from`, allowance expiry, and burns.
- **Falsifiable Reference vs. Defective Proof (`compare`)**: Runs the identical Soroban host suite against a conforming `ReferenceSep41Token` (PASS) and an intentionally defective `DefectiveSep41Token` (FAIL on allowance expiry).
- **Merged SAC vs. Custom Token Dual-Execution Parity Matrix (`parity`)**: Deploys **both** a live Stellar Asset Contract v2 (`register_stellar_asset_contract_v2`) and a live custom SEP-41 contract (`ReferenceSep41Token`) in the same `soroban_sdk::Env`, executing identical operations on both sides (`standard_transfer`, `deauthorized_trustline_transfer`, `issuer_clawback`, `allowance_expiry_enforcement`) to prove real observed protocol divergences with zero hardcoded expectations.
- **External `.wasm` Loader & Live Host Probe (`wasm`)**: Parses WebAssembly binary sections (`contractspecv0`, function exports), checks all 10 required SEP-41 export names, attempts live registration in `soroban_sdk::Env`, and executes 5 live read probes (`decimals`, `name`, `symbol`, `balance`, `allowance`) when host registration succeeds.

## Scope & Honest Limitations

- Full stateful behavioral conformance (`transfer`, `transfer_from`, `approve`, `allowance` expiry, `burn`) requires an initialized token with minted balances; for arbitrary external `.wasm` binaries without a standardized constructor/mint interface, `sepcheck41 wasm` performs export/spec inspection + live read-only host probes rather than claiming full stateful mutation coverage.
- Built and verified against `soroban-sdk 29.0.1` (Protocol 28/29 host environment).

## Build & Run

Requires Rust 1.85+ (`soroban-sdk 29.0.1`).

```bash
# Run live SEP-41 conformance suite against a real Stellar Asset Contract v2
cargo run -- sac --format markdown

# Run comparative reference (PASS) vs defective (FAIL) Soroban host check and export SARIF v2.1.0
cargo run -- compare --format sarif --out sepcheck41-report.sarif.json

# Run SAC vs Custom SEP-41 parity matrix (trustline auth freeze + clawback)
cargo run -- parity --format markdown

# Inspect an external compiled .wasm token binary
cargo run -- wasm path/to/token.wasm --format json
```

## Verification

Run the single-command reviewer verification script (unit tests, live Soroban host conformance, SAC parity, and E2E CLI checks):

```bash
./scripts/verify-all.sh
```

Or run Cargo directly:

```bash
cargo test
```

## License

Apache-2.0 OR MIT
