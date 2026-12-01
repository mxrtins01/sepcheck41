# sepcheck41

SEP-41 Soroban Token Behavioral Conformance, External WASM Inspector, and SAC Parity Suite.

## Overview

SEP-0041 standardizes the token interface on Soroban (`balance`, `transfer`, `transfer_from`, `approve`, `allowance`, `burn`, `burn_from`, `decimals`, `name`, `symbol`). Subtle behavioral discrepancies in allowance expiration, event emission, authorization enforcement, and Stellar Asset Contract (SAC) trustline/clawback rules can break DeFi integrations.

`sepcheck41` executes real Soroban host invocations inside `soroban-sdk` (`29.0.1`) to verify:

- **Real SAC v2 Behavioral Conformance (`sac`)**: Instantiates a live `StellarAssetContract` via `env.register_stellar_asset_contract_v2` and verifies 10 live SEP-41 behavioral invariants: transfers, zero-amount transfers, approvals, `transfer_from`, allowance expiry, `burn`, negative-amount rejection, insufficient-balance rejection, `burn_from`, and metadata (`decimals`/`name`/`symbol`).
- **Falsifiable Reference vs. Defective Proof (`compare`)**: Runs the identical 10-check Soroban host suite against a conforming `ReferenceSep41Token` (PASS) and an intentionally defective `DefectiveSep41Token` (FAIL on allowance expiry).
- **Merged SAC vs. Custom Token Dual-Execution Parity Matrix (`parity`)**: Deploys **both** a live Stellar Asset Contract v2 (`register_stellar_asset_contract_v2`) and a live custom SEP-41 contract (`ReferenceSep41Token`) in the same `soroban_sdk::Env`, executing identical operations on both sides (`standard_transfer`, `deauthorized_trustline_transfer`, `issuer_clawback`, `allowance_expiry_enforcement`) to prove real observed protocol divergences with zero hardcoded expectations.
- **External `.wasm` Interface & Live Read Probe (`wasm`)**: Enforces a strict 5-condition interface-probe gate (`valid_wasm_header`, `contractspecv0` custom section present, Soroban host registration, all 10 SEP-41 exports, AND 5/5 live Soroban host read probes: `decimals`, `name`, `symbol`, `balance`, `allowance`).

## Scope & Honest Limitations

- `sepcheck41`'s primary differentiation is **behavioral conformance and SAC interoperability testing**, not static export-name discovery.
- Passing `sepcheck41 wasm` proves that an external `.wasm` binary carries `contractspecv0`, exports all 10 SEP-41 names, registers in the Soroban host, and answers all 5 read-only probes (`decimals`, `name`, `symbol`, `balance`, `allowance`). It does **not** claim full stateful mutation conformance (`transfer`, `transfer_from`, `burn_from`, allowance expiry) for arbitrary uninitialized `.wasm` binaries that lack a standardized constructor/mint interface.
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
