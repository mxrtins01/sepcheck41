# sepcheck41

**An independent behavioral SEP-41 conformance verification suite for Soroban token implementations.**

## The Developer Problem

A Soroban token can expose every required function and still let a spender use an expired allowance, omit the event an indexer expects, or accept a call without the required authorization. `sepcheck41` exercises these cases and compares selected outcomes with the Stellar Asset Contract (SAC). [SEP-0041 token interface](https://github.com/stellar/stellar-protocol/blob/4db3e802b2929c865a27bd43f2544c979150137d/ecosystem/sep-0041.md)

## Verification coverage

- `sac`, `compare` and `verify` run 16 deterministic behavioral checks per target in a real local Soroban host. They cover transfers, allowance accounting and expiry, burns, metadata, rejection cases and emitted XDR events in single-value/vector and map formats.
- `auth` and `verify` run five separate authorization checks without blanket mock authorization. Missing and wrong signers must fail without changing sampled state. The exact required owner or spender must succeed with targeted `MockAuth`.
- `verify` requires exact failure sets for seven behavioral mutants and the separate `MissingAuthToken` authorization mutant. It exports machine-readable JSON. `compare` exports SARIF for the deliberate allowance-expiry defect.
- `parity` compares four SAC v2 and custom-token outcomes. Standard transfers and allowance expiry match. Deauthorization and issuer clawback exhibit the expected SAC differences.
- `wasm` validates the module, ten SEP-41 XDR declarations and required export names. Where the interface passes and deployment needs no constructor arguments, it attempts local registration and five read probes. `INTERFACE_VALID` covers those checks only.

The CLI's WASM inspection leaves third-party stateful behavior unevaluated. Custom smart-account signatures, live RPC and untested SEP-41 cases are outside the suite's scope. [Known limitations](docs/KNOWN_LIMITATIONS.md)

## Quick Start & Flagship Demonstration

The tested baseline is Rust and Cargo 1.95.0, Soroban SDK and host 29.0.1, Stellar CLI 28.1.0, Stellar XDR 28.0.0, and local protocol 29. Install the `wasm32v1-none` target for the reference build. [Reproducibility guide](docs/REPRODUCIBILITY.md)

```bash
# 1. Run the single-command flagship verification experiment (formatting, Clippy, tests, real WASM build, verify, SARIF, negative parity exit check)
bash scripts/verify-all.sh

# 2. Run the flagship CLI directly
cargo run --locked -- verify --format markdown

# 3. Inspect the compiled reference token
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
- [docs/EVIDENCE.md](docs/EVIDENCE.md) — Exact reviewed commit, successful CI run, and `sepcheck41-verification-reports` reproduction
- [docs/EXTERNAL_VALIDATION.md](docs/EXTERNAL_VALIDATION.md) — OpenZeppelin WASM inspection and a separately provisioned pausable-token experiment
- [docs/KNOWN_LIMITATIONS.md](docs/KNOWN_LIMITATIONS.md) — Explicit scope boundaries
- [docs/REPRODUCIBILITY.md](docs/REPRODUCIBILITY.md) — Clean-checkout reproduction steps
- [CONTRIBUTING.md](CONTRIBUTING.md) — Contributor workflow and open engineering runway

## License

Dual-licensed under [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT).
