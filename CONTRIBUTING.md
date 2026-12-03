# Contributing to `sepcheck41`

Thank you for your interest in improving SEP-41 behavioral conformance testing for Soroban tokens.

## Prerequisites

- Rust 1.95.0 and Stellar CLI 28.1.0 for the verification script
- WebAssembly target for compiling the reference WASM fixture:
  ```bash
  rustup target add wasm32v1-none
  ```

## Local Development & Verification

```bash
# Format and lint
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Run all unit, host, parity, state-machine, and CLI E2E tests
cargo test --locked

# Run the full single-command flagship verification experiment
./scripts/verify-all.sh
```

## Contribution Guidelines

1. Every behavioral conformance check must map to an explicit [SEP-0041](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md) requirement.
2. Every new behavioral check should include:
   - A positive control proving conformant tokens pass (`StellarAssetContract-v2` and `ReferenceSep41Token`).
   - An isolated single-defect negative control proving a deliberately non-conformant token fails with an actionable diagnostic.
3. Never use `env.mock_all_auths()` inside authorization-enforcement tests.
4. Keep external WASM verdicts honest: never report interface-only or partial read-probe checks as full behavioral conformance.

## Open Engineering Areas (Contributor Runway)

1. **Constructor / Provisioning Adapter for External WASMs:** Support a declarative JSON constructor + mint provisioning profile so `sepcheck41 wasm` can execute stateful behavioral checks against arbitrary external `.wasm` tokens with custom constructors (e.g. OpenZeppelin Stellar Contracts).
2. **Additional SEP-41 Edge-Case Coverage:** Overflow/i128::MAX boundary checks, repeated `approve` TTL extension behavior, and `transfer_from` / `burn_from` zero-amount calls with expired or missing allowances.
3. **Additional External Token Validation Targets:** Validate unmodified upstream WASM builds of Soroswap LP tokens, Blend pool tokens, and OpenZeppelin pausable/capped SEP-41 variants.
4. **Property-Based Host Fuzzing:** Add `proptest` state-machine generators over Soroban host sequences to fuzz balance conservation, allowance expiry, and auth invariants.
5. **Custom-Account & Signature Auth Testing:** Extend `auth` beyond source-account `MockAuth` to custom smart-account `__check_auth` contracts and multi-signer sub-invocations.
6. **CAP-0067 / Additional Topic Interoperability Checks:** Add fixture coverage for CAP-0067-specific optional topic contents and legacy SAC memo encodings. The current validator accepts extra topics and symbol-keyed map entries.
7. **Deterministic JSON Schema & GitHub Code Scanning SARIF Annotations:** Publish a versioned JSON Schema for `verify` / `sac` / `wasm` reports and add line/artifact location metadata to SARIF outputs.

## License

Dual-licensed under `Apache-2.0 OR MIT` (see [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT)). By submitting a pull request, you agree that your contribution is licensed under the same dual license.
