# Verification evidence

## Revision and environment

The local review started from `fae1108f6dbae2fe3d1b87e2c1cb5d8857259f5d` and included an uncommitted worktree patch. The baseline GitHub Actions run passed for the published commit. That run predates the local patch. [Baseline run](https://github.com/mxrtins01/sepcheck41/actions/runs/46973746054)

Local verification used Rust 1.95.0, Cargo 1.95.0, Stellar CLI 28.1.0, Soroban SDK and host 29.0.1, XDR 28.0.0, and target `wasm32v1-none`. The local host defaults to protocol 29. See [the toolchain matrix](REPRODUCIBILITY.md).

## Local commands and results

| Command | Exit | Observed result |
| --- | --- | --- |
| `bash scripts/verify-all.sh` | 0 | All six stages passed. Formatting, strict Clippy, unit and integration tests, locked WASM build, flagship JSON, SARIF, and the negative parity exit check. |
| `cargo test --locked` (inside the script) | 0 | 54 passed, 0 failed, 0 ignored. |
| `cargo run -q --locked -- verify --wasm "$REF_WASM" --format json` | 0 | Three behavioral controls passed 16 checks each. All seven behavioral mutants matched their expected failure sets. Both auth controls passed all five checks and the missing-auth mutant failed all five. |
| `cargo run -q --locked -- compare --format sarif` | 0 | SARIF 2.1.0 reported the exact expected allowance failure. |
| `cargo run -q --locked -- parity --defective --format json` | 1 | Expected rejection of the defective comparison. The reference matrix had two matches and two documented SAC divergences. |

Set `REF_WASM=fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm` after running the verification script. The built file was 4,959 bytes with SHA-256 `8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955`. All ten XDR signatures matched, the host registered the module, and all five live reads returned the expected types. The probes returned decimals 7, String name and symbol, balance 0, and allowance 0. See [external results](EXTERNAL_VALIDATION.md) for independent artifacts.

A before-and-after SHA-256 comparison of the checkout's existing snapshot files confirmed that running the flagship preserved them.

## Negative controls

The table uses requirement IDs without the common `SEP41-` prefix. The expected and observed failure sets matched for every row. All remaining requirements in each row's suite passed.

| Mutant | Single fixture change | Expected and observed failures |
| --- | --- | --- |
| `DefectiveSep41Token` | Reads and spends expired allowance | `ALLOWANCE-BOUNDARY-09` |
| `MissingEventsToken` | Suppresses event emission | `TRANSFER-01`, `TRANSFER-ZERO-02`, `TRANSFER-SELF-03`, `APPROVE-04`, `TRANSFER-FROM-08`, `BURN-11`, `BURN-FROM-12`, `MUXED-TRANSFER-16` |
| `WrongEventPayloadToken` | Emits transfer amount plus one, including delegated transfers | `TRANSFER-01`, `TRANSFER-ZERO-02`, `TRANSFER-SELF-03`, `TRANSFER-FROM-08`, `MUXED-TRANSFER-16` |
| `NegativeAmountToken` | Allows a negative direct transfer | `NEGATIVE-AMOUNT-13` |
| `WrongBalanceMutationToken` | Credits one less on positive direct transfers, including self and muxed transfers | `TRANSFER-01`, `TRANSFER-SELF-03`, `MUXED-TRANSFER-16` |
| `WrongAllowanceMutationToken` | Leaves allowance unchanged on delegated transfers | `TRANSFER-FROM-08`, `ALLOWANCE-BOUNDARY-09` |
| `AcceptsPastApproveToken` | Allows positive approval with a past expiration ledger | `APPROVE-PAST-LEDGER-06` |
| `MissingAuthToken` | Omits signer checks in the five token mutations | `AUTH-TRANSFER-01`, `AUTH-APPROVE-02`, `AUTH-TRANSFER-FROM-03`, `AUTH-BURN-04`, `AUTH-BURN-FROM-05` |
