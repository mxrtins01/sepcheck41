# Contributing to sepcheck41

Install Rust through rustup. The checkout selects Rust 1.95.0, rustfmt, Clippy and `wasm32v1-none`. Full verification also uses Bash, Python 3.9+ and Stellar CLI 28.1.0. [Toolchain and setup](docs/REPRODUCIBILITY.md)

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
bash scripts/run-host-conformance.sh
bash scripts/verify-all.sh ./target/evidence
```

The scripts run Rust tests in a temporary source copy to isolate SDK snapshots. Use the full verification for changes to the fixture, CLI, reports or assertions. It builds the actual WASM and retains the checked outputs in the optional argument directory. The [CLI and Rust guide](docs/CLI_GUIDE.md) shows how stateful setup differs from inspection. Script reference: [docs/SCRIPTS.md](docs/SCRIPTS.md) lists what each script does, its prerequisites and exit codes.

Map changed checks to the relevant SEP-41 clause or label them as harness-specific. For a changed assertion, include a working control and a regression that fails for the intended reason. Use targeted authorization in the authorization suite. Preserve the distinction between a setup error, a measured invariant violation and an incomplete result.

## Contributor runway

- [Mutation testing and negative controls](docs/MUTATION_TESTING.md)

1. Exercise maximum amounts, zero-amount delegated transfers, and changes to allowance expiry on overwrite.
2. Expand delegated-burn boundary checks, including rollback and expiry preservation after repeated burns.
3. Add a protocol-specific replay before extending the supported host range.
4. Model custom-account signer and sub-invocation authorization separately from the root mock cases.
5. Extend SAC comparisons to funded non-issuer classic trustlines and legacy memo events.
6. Publish a versioned JSON report schema and improve diagnostics for interrupted stateful cases.
7. Evaluate reusing a compatible stateful fuzzer for generated sequences alongside the fixed SEP-41 cases.

Changes use the existing `Apache-2.0 OR MIT` license. [Apache-2.0](LICENSE-APACHE) · [MIT](LICENSE-MIT)
