# sepcheck41 Architecture

## Overview

`sepcheck41` is a Soroban SEP-41 behavioral conformance, authorization-enforcement, external WASM inspection, and Stellar Asset Contract (SAC) parity harness built directly on `soroban-sdk` (`29.0.1`).

```mermaid
flowchart LR
    CLI["sepcheck41 CLI (src/main.rs)"] --> Host["SorobanHostRunner (src/host_runner.rs)"]
    CLI --> Parity["SacParityRunner (src/sac_parity.rs)"]
    CLI --> Wasm["External WASM Inspector (src/wasm_loader.rs)"]
    Host --> Events["SEP-41 Event Validator (src/sep41_events.rs)"]
    Host --> Fixtures["Reference & Isolated-Defect Fixtures (src/fixture_tokens.rs)"]
    Host --> SAC["Real StellarAssetContract v2 (soroban_sdk::Env)"]
    Parity --> Events
    Parity --> SAC
    Parity --> Fixtures
    Wasm --> XDR["contractspecv0 XDR Decoder + Live Read Probes"]
```

## Modules

- **`src/host_runner.rs`**:
  - `run_behavioral_suite` / `run_behavioral_suite_with_muxed`: executes 16 live Soroban host checks covering transfers, zero/self transfers, `approve` overwrites and past-ledger rejections, `transfer_from`, exact expiration-ledger boundaries, `burn`, `burn_from`, negative amounts, insufficient balances/allowances, state preservation on failure, metadata, and `MuxedAddress` transfers.
  - `run_auth_enforcement_suite`: executes 5 genuine authorization-enforcement checks **without** `env.mock_all_auths()`, verifying that missing authorization and wrong signers fail while exact required signers succeed.
  - Outputs explicit `CheckStatus` (`PASS`, `FAIL`, `UNSUPPORTED`, `INCONCLUSIVE`, `EXECUTION_ERROR`) and `OverallVerdict` (`BEHAVIOR_PASS`, `BEHAVIOR_FAIL`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`), plus JSON, Markdown, and SARIF v2.1.0 exporters.
- **`src/sep41_events.rs`**:
  - Decodes live host `xdr::ContractEvent` records emitted by the target contract and validates SEP-41 v0.5.2 topics and payloads for `approve`, `transfer`, `burn`, `mint`, and `clawback` across **both** single-value/vec and map event data formats (including `to_muxed_id` and additional topics/map keys).
  - Enforces the SEP-41 v0.4.1+ rule that `clawback` must not emit a concurrent `burn` or `transfer` event.
- **`src/fixture_tokens.rs`**:
  - Two conformant reference tokens (`ReferenceSep41Token` emitting single-value/vec events; `MapEventsReferenceToken` emitting map events).
  - Eight negative-control contracts (`DefectiveSep41Token`, `MissingEventsToken`, `WrongEventPayloadToken`, `MissingAuthToken`, `NegativeAmountToken`, `WrongBalanceMutationToken`, `WrongAllowanceMutationToken`, `AcceptsPastApproveToken`), each changes one fixture behavior. Several checks can exercise the same behavior. The flagship compares the complete failed requirement set for each control.
- **`src/sac_parity.rs`**:
  - Deploys both a real `StellarAssetContract` v2 (`AUTH_REVOCABLE` + `AUTH_CLAWBACK_ENABLED`) and a custom SEP-41 token in the same `Env`.
  - Preserves raw execution outcomes (`ParityExecutionOutcome`) and classifies every scenario into `MATCH`, `EXPECTED_DIVERGENCE`, `UNEXPECTED_DIVERGENCE`, `INCOMPLETE`, or `EXECUTION_ERROR`.
  - Exits non-zero (`1`) whenever an unexpected divergence, missing result, or execution error occurs.
- **`src/wasm_loader.rs`**:
  - Computes SHA-256 artifact hashes, parses WASM headers/sections, decodes `contractspecv0` XDR function signatures (by type and arity, avoiding fragile parameter-name matching), verifies all 10 required SEP-41 exports, attempts live Soroban host registration, and runs 5 read-only probes (`decimals`, `name`, `symbol`, `balance`, `allowance`).
  - Emits explicit verdicts (`INTERFACE_VALID`, `INTERFACE_INVALID`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`).
- **`src/main.rs`**:
  - Subcommands: `verify`, `sac`, `auth`, `compare`, `parity`, `wasm`.
  - Exit codes: `0` = pass, `1` = conformance/assertion failure, `2` = CLI/input/IO error.
