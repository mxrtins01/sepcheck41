# sepcheck41 Architecture

## Overview

`sepcheck41` is a Soroban SEP-41 behavioral conformance, authorization-enforcement, external WASM inspection, and Stellar Asset Contract (SAC) parity harness built directly on `soroban-sdk` (`30.0.0`, Protocol 30).

```mermaid
flowchart LR
    Caller["Caller-provisioned Env and token address"] --> Host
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
  - `run_auth_enforcement_suite`: checks 5 operations for missing, wrong and correct authorization. It uses targeted `MockAuth` entries without blanket `env.mock_all_auths()` and verifies sampled state after rejection. The successful call must consume the expected root invocation, including signer, contract, method and arguments.
  - Outputs explicit `CheckStatus` (`PASS`, `FAIL`, `UNSUPPORTED`, `INCONCLUSIVE`, `EXECUTION_ERROR`) and `OverallVerdict` (`BEHAVIOR_PASS`, `BEHAVIOR_FAIL`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`), plus JSON, Markdown, and SARIF v2.1.0 exporters.
- **`src/sep41_events.rs`**:
  - Decodes live host `xdr::ContractEvent` records emitted by the target contract and validates SEP-41 v0.5.2 topics and payloads for `approve`, `transfer`, `burn`, `mint`, and `clawback` across **both** single-value/vec and map event data formats (including `to_muxed_id` and additional topics/map keys).
  - Enforces the SEP-41 v0.4.1+ rule that `clawback` must not emit a concurrent `burn` or `transfer` event.
- **`src/fixture_tokens.rs`**:
  - Two reference tokens pass the 16 reported behavioral checks. `ReferenceSep41Token` uses single-value/vector events where applicable and `MapEventsReferenceToken` uses map events.
  - Seven behavioral mutants and the separate `MissingAuthToken` authorization mutant each change one fixture behavior. The flagship checks each mutant's requirement IDs against its reference report and compares its `FAIL` IDs with the expected set. [Expected failure sets](EVIDENCE.md#negative-controls)
- **`src/sac_parity.rs`**:
  - Deploys both a real `StellarAssetContract` v2 (`AUTH_REVOCABLE` + `AUTH_CLAWBACK_ENABLED`) and a custom SEP-41 token in the same `Env`.
  - Records each side's evaluated outcome (`ParityExecutionOutcome`) and classifies the reported scenarios as `MATCH`, `EXPECTED_DIVERGENCE`, `UNEXPECTED_DIVERGENCE`, `INCOMPLETE`, or `EXECUTION_ERROR`.
  - The standalone `parity` command exits `1` for an empty matrix or any entry outside `MATCH` and `EXPECTED_DIVERGENCE`. The integration test checks that the reference matrix contains all four named scenarios. [Parity tests](../tests/sac_parity_test.rs)
- **`src/wasm_loader.rs`**:
  - Computes SHA-256 hashes, validates the WASM module, checks ten SEP-41 XDR declarations by type and arity, and checks required exported names and each function’s core WASM ABI. When the static checks pass and no constructor inputs are declared, it attempts host registration and five read-only probes (`decimals`, `name`, `symbol`, `balance`, `allowance`).
  - Emits explicit verdicts (`INTERFACE_VALID`, `INTERFACE_INVALID`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`).
- **`src/main.rs`**:
  - Subcommands: `verify`, `sac`, `auth`, `compare`, `parity`, `wasm`.
  - Exit codes: `0` = pass, `1` = assertion or inspection did not establish a pass, `2` = CLI/input/IO error.


The host runner reads balances and allowances with checked SDK invocations. An invalid setup or unavailable required read yields a structured execution error. A successful mutation requires both layers of the SDK result to succeed. Negative state cases accept both typed contract errors (`#[contracterror]`) and Soroban contract panic/assert traps (`WasmVm/InvalidAction`, `Context/InvalidAction`, `InvokeError::Abort`), while rejecting `Auth`, `Budget`, `Storage`, and conversion errors and checking sampled state. Fixture-level and SAC tests match exact codes separately. The parity report records a successful expired spend with its ledger, allowance and balance observations. The shell verification then checks the CLI exits and re-reads the emitted files with an independent Python verifier.
