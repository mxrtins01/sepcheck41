# sepcheck41

sepcheck41 gives Rust developers a regression test for a Soroban fungible token. Pass the local test environment and the token address to the Rust runner to check balance changes, allowance expiration, authorization and events against selected SEP-41 cases. The CLI runs the built-in controls and performs a separate interface inspection on compiled WASM. [SEP-41](https://github.com/stellar/stellar-protocol/blob/4db3e802b2929c865a27bd43f2544c979150137d/ecosystem/sep-0041.md)

## Run the flagship

With Rust 1.95.0, Stellar CLI 28.1.0, Python 3.9+ and the `wasm32v1-none` target installed, run the full verification on local Protocol 30 (`soroban-sdk 30.0.0`). [Toolchain setup](docs/REPRODUCIBILITY.md)

```bash
bash scripts/verify-all.sh ./target/evidence
```

The reference tokens and the built-in Stellar Asset Contract each pass 16 behavioral checks. The authorization suite exercises five operations on both the reference token and SAC. The verifier also requires the deliberate defects to fail the expected checks.

The defective allowance fixture reports an allowance of 90 one ledger after expiry and transfers 10. The paired control rejects that spend. The defective parity command exits `1` with `allowance_expiry_enforcement` as the only unexpected divergence, and the SARIF comparison identifies `SEP41-ALLOWANCE-BOUNDARY-09`. The verification script checks the result as well as the exit code. [Evidence and reproduction](docs/EVIDENCE.md)

## Test your own token

Use the Rust runner in a host integration test where you already register and fund the token. Use separate environments for behavior, authorization, and SAC parity:

```rust
let behavior = sepcheck41::SorobanHostRunner::run_behavioral_suite(
    &env, "my-token", &token_id, &owner, &recipient, &spender,
);
assert!(behavior.all_passed(), "{}", behavior.to_json().unwrap());
```

For a compiled binary without that setup, `wasm` checks the ten SEP-41 declarations and exported ABI, then tries registration and five typed reads when no constructor arguments are required. It returns a separate interface verdict. [Rust integration and WASM commands](docs/CLI_GUIDE.md)

Coverage is limited to the listed local cases. Network transactions, live signatures, custom-account authorization and general token compatibility are outside the tested scope. [Requirement coverage](docs/SEP41_COVERAGE.md) · [Known limitations](docs/KNOWN_LIMITATIONS.md)

## Contribute

See the [development workflow](CONTRIBUTING.md) and [implementation overview](docs/ARCHITECTURE.md). The project is dual-licensed under [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT).
