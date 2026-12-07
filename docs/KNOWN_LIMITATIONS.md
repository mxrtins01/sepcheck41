# Known limitations

## Host and provisioning

The Rust runner targets `soroban-sdk 30.0.0` and `soroban-env-host 30.0.1` on local Protocol 30 (and accepts `protocol >= 29` environments). The reference WASM fixture is built with Rust 1.95.0 and Stellar CLI 28.1.0 (`soroban-sdk 29.0.1`) and executed on the Protocol 30 host. Live RPC, transaction execution and mainnet compatibility are outside the evidence. [Reproduction](REPRODUCIBILITY.md)

A caller supplies the token, typed constructor or initialization calls, funding, distinct test actors, and the starting ledger. The behavioral suite advances the ledger and mutates the supplied environment. Use fresh environments for behavior and authorization. The checks assume unpaused actors who can transfer, approve and burn over the sampled amounts. [Rust setup](CLI_GUIDE.md#use-the-rust-runner-with-your-integration-tests)

## WASM

The CLI checks the module, declared XDR signatures, exported function names and core WASM ABI. With no required constructor inputs it attempts local registration and five typed reads. These reads do not assert balance or allowance values, state transitions, authorization or events. The static and read paths may pass a binary with broken mutation logic. A well-formed interface with required constructor inputs produces `INCONCLUSIVE`.

One explicitly provisioned OpenZeppelin pausable binary passed both local Rust suites in the initial unpaused state. This covers that artifact and those inputs. [External validation](EXTERNAL_VALIDATION.md)

## Behavior, authorization and events

The fixed cases sample balances and allowances. They do not measure total supply across arbitrary accounts, general mint or clawback behavior, generated sequences, or every amount and expiration combination. Because SEP-41 does not standardize error codes, the negative state cases accept both typed contract errors (`#[contracterror]`) and Soroban contract panic/assert traps (`WasmVm/InvalidAction`, `Context/InvalidAction`, `InvokeError::Abort`), while rejecting `Auth`, `Budget`, `Storage`, and conversion errors and verifying that sampled state is preserved. Fixture and SAC tests match exact implementation-specific codes separately.

The authorization suite exercises missing, wrong and correct root authorization for five operations. It checks whether the successful call actually consumed the expected root auth entry. The host sometimes reports missing auth as `Context/InvalidAction`. A failed call on its own cannot establish the cause. Custom `__check_auth`, real signatures, source-account settings and nested authorization are outside this suite.

The event checks use successful contract events attributed to the test token. More than one matching event makes a scenario inconclusive. The numeric muxed-address case requires the exact ID. The suite does not exercise legacy memo interoperability with a real classic trustline.

## Stellar Asset Contract

The SAC muxed test sends to the initialized issuer. The expected result is sender debit and a burn event, whereas the custom-token test checks recipient credit and a transfer event with the numeric muxed ID. Funded non-issuer classic trustlines remain outside the muxed case. The CLI `parity` command runs four scenarios using built-in fixtures; Rust callers can run the same four scenarios against their own provisioned token via `SacParityRunner::run_against_custom_contract`. Deauthorization and issuer clawback are SAC-specific cases.

The legacy Rust simulator tests still exist for callers of the older modules. Their results are not Soroban host evidence.
