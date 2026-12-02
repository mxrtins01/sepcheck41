# External Validation — OpenZeppelin Stellar Contracts (Unmodified Upstream)

> **Disclaimer:** Testing against unmodified upstream contracts from `OpenZeppelin/stellar-contracts` is an independent technical validation of `sepcheck41`'s external WASM inspection and `contractspecv0` XDR decoding. It does **not** imply endorsement, adoption, or partnership by OpenZeppelin.

## Target Repository

- **Repository:** `https://github.com/OpenZeppelin/stellar-contracts` (read-only clone, unmodified)
- **Tested Upstream Commit:** `122209bad50fef4da5fef87187ad01b24509eb82`
- **Build Command:** `stellar contract build --manifest-path <example>/Cargo.toml` (`stellar 28.1.0`, `wasm32v1-none`)

## Observed Results

### 1. `examples/fungible-pausable` (Full 10-Method SEP-41 Interface + `__constructor`)

- **Artifact:** `fungible_pausable_example.wasm` (10,940 bytes)
- **SHA-256:** `cd51164ddfaa45aa57ae483603722ecb593f8f4127c4df3ff21fd2da3fe6202e`
- **Command:** `cargo run -q -- wasm fungible_pausable_example.wasm --format json`
- **Exit Code:** `1`
- **Verdict:** `INCONCLUSIVE`
- **Findings:**
  - `valid_wasm_header`: `true`
  - `has_contract_spec`: `true`, `contract_spec_parsed`: `true` (16 functions decoded from `contractspecv0` XDR)
  - `missing_sep41_exports`: `[]` (all 10 SEP-41 functions present)
  - `spec_signature_errors`: `[]` (all 10 SEP-41 XDR signatures validated cleanly by type & arity — no false-positive parameter-name failures)
  - `host_registered`: `false` — `contract declares a non-empty __constructor requiring deployment arguments` (`__constructor(String, String, Address, I128)`).

### 2. `examples/fungible-capped` (Partial Interface — Omits `FungibleBurnable`)

- **Artifact:** `fungible_capped_example.wasm` (12,008 bytes)
- **SHA-256:** `ebb031b1c769c8c45b8a9c935c96f2325014400387770ff952fd809e1e3023b5`
- **Command:** `cargo run -q -- wasm fungible_capped_example.wasm --format json`
- **Exit Code:** `1`
- **Verdict:** `INTERFACE_INVALID`
- **Findings:**
  - `valid_wasm_header`: `true`
  - `has_contract_spec`: `true`, `contract_spec_parsed`: `true` (12 functions decoded)
  - `missing_sep41_exports`: `["burn", "burn_from"]`
  - `spec_signature_errors`: `["missing 'burn' in contractspecv0", "missing 'burn_from' in contractspecv0"]`
  - `host_registered`: `false` — `contract declares a non-empty __constructor requiring deployment arguments` (`__constructor(I128)`).

## What This Proves (and What It Does Not Prove)

- **Proven:** `sepcheck41` accurately decodes real third-party `contractspecv0` XDR sections compiled by `soroban-sdk 28.0.0`, distinguishes complete SEP-41 interfaces from partial interfaces lacking `burn`/`burn_from`, avoids parameter-name false positives, and honestly refuses to mark constructor-gated contracts as conformant (`INCONCLUSIVE`, exit code `1`).
- **Not Yet Proven:** Stateful behavioral conformance (`transfer`, `approve`, `transfer_from`, `burn`, `burn_from`, events, auth) against compiled external `.wasm` binaries that require custom `__constructor` arguments. Supporting declarative constructor/mint provisioning profiles for external `.wasm` targets is tracked as the #1 item in the contributor runway ([CONTRIBUTING.md](../CONTRIBUTING.md)).
