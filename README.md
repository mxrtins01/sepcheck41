# sepcheck41

SEP-41 Soroban Token Behavioral Conformance, External WASM Inspector, and SAC Parity Suite.

## Overview

SEP-0041 standardizes the token interface on Soroban (`balance`, `transfer`, `transfer_from`, `approve`, `allowance`, `burn`, `burn_from`, `decimals`, `name`, `symbol`). Subtle behavioral discrepancies in allowance expiration, event emission, authorization enforcement, and Stellar Asset Contract (SAC) trustline/clawback rules can break DeFi integrations.

`sepcheck41` executes real Soroban host invocations inside `soroban-sdk` (`29.0.1`) to verify:

- **Real SAC v2 Conformance (`sac`)**: Instantiates a live `StellarAssetContract` via `env.register_stellar_asset_contract_v2` and verifies transfers, zero-amount transfers, approvals, `transfer_from`, allowance expiry, and burns.
- **Falsifiable Reference vs. Defective Proof (`compare`)**: Runs the identical Soroban host suite against a conforming `ReferenceSep41Token` (PASS) and an intentionally defective `DefectiveSep41Token` (FAIL on allowance expiry).
- **Merged SAC vs. Custom Token Parity Matrix (`parity`)**: Exercises Stellar-specific issuer flags (`AUTH_REVOCABLE`, `AUTH_CLAWBACK_ENABLED`), `set_authorized(false)` trustline freezes, and issuer `clawback` to expose protocol-level divergences between native SACs and custom SEP-41 WASM tokens.
- **External `.wasm` Loader & Inspector (`wasm`)**: Parses WebAssembly binary sections (`contractspecv0`, function exports), checks all 10 required SEP-41 entrypoints, and attempts live contract registration in `soroban_sdk::Env`.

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
