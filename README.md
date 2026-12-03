# sepcheck41

**SEP-41 Soroban Token Behavioral Conformance, Authorization Enforcement, External WASM Inspector, and SAC Parity Suite.**

## The Developer Problem

Stellar's [SEP-0041](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md) defines the standard token interface on Soroban (`allowance`, `approve`, `balance`, `transfer`, `transfer_from`, `burn`, `burn_from`, `decimals`, `name`, `symbol`). Existing static validators (such as Stellar `wallet-backend`'s `wasmspec.Match`) check whether function signatures exist in `contractspecv0`, but **interface presence does not prove behavioral conformance**. Subtle bugs in allowance expiration boundaries (`live_until_ledger`), missing or malformed SEP-41 events (single-value/vec vs. map payloads), missing `require_auth()` checks, negative-amount handling, or Stellar Asset Contract (SAC) trustline/clawback divergences silently break wallets, indexers, and DeFi protocols.

**Who uses `sepcheck41`:** Stellar/Soroban smart-contract developers implementing, auditing, or integrating SEP-41 tokens and SAC-compatible DeFi protocols.

## What `sepcheck41` Verifies (and What It Does Not)

### Verified
- **16-Check Live Soroban Host Behavioral Suite (`sac`, `compare`, `verify`):** Executes real invocations inside `soroban-sdk 29.0.1` verifying transfers, zero/self transfers, `approve` overwrites and past-ledger rejections, `transfer_from`, exact `live_until_ledger` expiration boundaries, `burn`, `burn_from`, negative-amount and over-balance rejections, state preservation on failure, metadata, `MuxedAddress` transfers, and **actual XDR event validation** for both SEP-41 v0.5.2 event formats (single-value/vec and map).
- **5-Check Genuine Authorization Enforcement (`auth`):** Runs **without** `env.mock_all_auths()`, verifying that missing authorization and wrong signers are rejected on `transfer`, `approve`, `transfer_from`, `burn`, and `burn_from`, while exact required signers succeed.
- **Seven Behavioral Negative Controls and One Authorization Control (`verify`):** Checks exact failure sets for missing events, wrong event payloads, expired-allowance acceptance, missing `require_auth`, negative amounts, wrong balance mutations, wrong allowance mutations, and past-ledger `approve` acceptance.
- **Dual-Execution SAC v2 vs. Custom Token Parity (`parity`):** Runs identical scenarios on both `StellarAssetContract-v2` and a custom SEP-41 contract, preserving raw outcomes, distinguishing documented SAC divergences (`deauthorized_trustline_transfer`, `issuer_clawback`) from unexpected violations, and exiting `1` on unexpected divergence (`parity --defective`).
- **External `.wasm` Interface & Read-Probe Inspection (`wasm`):** Computes SHA-256 hashes, decodes `contractspecv0` XDR function signatures (by type and arity, avoiding parameter-name false positives), verifies all 10 SEP-41 exports, registers in the Soroban host, and runs 5 live read probes with explicit verdicts (`INTERFACE_VALID`, `INTERFACE_INVALID`, `PARTIAL_VERIFICATION`, `INCONCLUSIVE`, `EXECUTION_ERROR`).

### Explicitly Not Verified
- `sepcheck41 wasm` does **not** claim full stateful behavioral conformance for arbitrary external `.wasm` binaries that require custom `__constructor` arguments or custom mint functions (those are honestly classified as `INCONCLUSIVE` or `PARTIAL_VERIFICATION`, never as `BEHAVIOR_PASS`).
- Custom smart-account `__check_auth` signatures and live RPC network queries are out of scope. See [docs/KNOWN_LIMITATIONS.md](docs/KNOWN_LIMITATIONS.md).

## Quick Start & Flagship Demonstration

The verification script uses Rust 1.95.0, Stellar CLI 28.1.0, and the `wasm32v1-none` target. See [the reproducibility guide](docs/REPRODUCIBILITY.md) for setup.

```bash
# 1. Run the single-command flagship verification experiment (formatting, Clippy, tests, real WASM build, verify, SARIF, negative parity exit check)
./scripts/verify-all.sh

# 2. Run the flagship CLI directly
cargo run --locked -- verify --format markdown

# 3. Inspect a compiled external .wasm token
cargo run --locked -- wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format json
```

### Expected Output With the Reference WASM

Run `cargo run --locked -- verify --wasm fixtures/reference_token_wasm/target/wasm32v1-none/release/reference_token_wasm.wasm --format markdown`.

```markdown
# sepcheck41 Flagship Verification Report

- **Overall Passed:** true
- **Controls (SAC v2, Ref Vec, Ref Map):** true
- **Behavioral Negative Controls Matched (7/7):** true
- **Genuine Authorization Enforcement (SAC, Ref, MissingAuth mutant):** true
- **SAC Parity (Reference PASS + Defective FAIL):** true
- **External WASM:** InterfaceValid (sha256=8ed2758c44dcb98879b0264ee7af1e162484f44d27bb70f70c3fbf3aa9db0955)
```

### Expected Deliberate Failure (`parity --defective`)

```bash
cargo run -q --locked -- parity --defective --format markdown
# Exits with code 1; marks allowance_expiry_enforcement as UnexpectedDivergence
```

## Documentation & Public Evidence

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — System design and module responsibilities
- [docs/SEP41_COVERAGE.md](docs/SEP41_COVERAGE.md) — Requirement-to-test mapping for SEP-0041 v0.5.2
- [docs/CLI_GUIDE.md](docs/CLI_GUIDE.md) — Complete CLI reference and exit codes
- [docs/EVIDENCE.md](docs/EVIDENCE.md) — Reproducible command log, exit codes, and SHA-256 artifact hashes
- [docs/EXTERNAL_VALIDATION.md](docs/EXTERNAL_VALIDATION.md) — Independent validation against unmodified upstream `OpenZeppelin/stellar-contracts`
- [docs/KNOWN_LIMITATIONS.md](docs/KNOWN_LIMITATIONS.md) — Explicit scope boundaries
- [docs/REPRODUCIBILITY.md](docs/REPRODUCIBILITY.md) — Clean-checkout reproduction steps
- [CONTRIBUTING.md](CONTRIBUTING.md) — Contributor workflow and open engineering runway

## License

Dual-licensed under [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT).
