# Scripts

The repository keeps four helper scripts in `scripts/`. They are not part of the
library build; use them to verify a checkout or to reproduce the evidence in
`docs/EVIDENCE.md`. Paths are relative to the repository root.

## Requirements

- Rust 1.95.0 through `rust-toolchain.toml`, plus the `wasm32v1-none` target (rustup).
- Bash for the shell scripts.
- Python 3.9+ for `check-flagship-reports.py`.
- Stellar CLI 28.1.0 for the full and Testnet scripts. `verify-all.sh` refuses to run
  unless `stellar --version` starts with `stellar 28.1.0 `; the Testnet script only
  needs a Stellar CLI that supports `contract invoke ... --send=no`.

## `scripts/verify-all.sh`

Full local verification: formatting, Clippy, tests, WASM build, CLI exit checks and
independent report validation.

- Scope: offline once the toolchain is installed. It runs the whole pipeline in a
  temporary source copy and optionally copies the reports.
- Prerequisites: Bash, Rust 1.95.0 with `wasm32v1-none`, Stellar CLI 28.1.0,
  Python 3.9+.
- Arguments: optional `$1` = output directory for the generated reports (created if
  missing). Without it the reports stay in the temporary directory.
- Steps: `cargo fmt --check` (workspace and reference WASM crate), `cargo clippy
  --locked --all-targets -- -D warnings`, `cargo test --locked`, build the
  `sepcheck41` binary, build the reference WASM with `stellar contract build
  --locked`, run `verify`, `compare` (SARIF) and `parity` (control), run
  `parity --defective` and require exit 1, then validate every report with
  `check-flagship-reports.py`.
- Exit codes: `2` when Stellar CLI 28.1.0 or Python 3.9+ is missing; `1` when any
  step fails, including when the defective parity does not exit 1; `0` on success.
- Example: `bash scripts/verify-all.sh ./target/evidence`.

## `scripts/run-host-conformance.sh`

Host-only conformance tests: compiles and runs the Rust test suite against the local
Soroban host, without building the reference WASM or using Stellar CLI/Python.

- Scope: offline host tests in a temporary source copy; isolates SDK snapshots.
- Prerequisites: Bash, Rust 1.95.0 (toolchain pin), Cargo.
- Arguments: none.
- Exit codes: the `cargo test --locked` exit status (`0` success, non-zero failure).
- Example: `bash scripts/run-host-conformance.sh`.

## `scripts/check-flagship-reports.py`

Independent validator for reports produced by `verify-all.sh` (or by the CLI
manually). It re-reads the JSON/SARIF reports and the WASM, checks the behavioral
and authorization controls, the isolated mutants, the parity files and the
expired-allowance spend; it does not run the CLI.

- Scope: offline; Python standard library only.
- Prerequisites: Python 3.9+, a report directory containing `verify-report.json`,
  `compare.sarif.json`, `parity-control.json` and `parity-defective.json`, and the
  freshly built `reference_token_wasm.wasm`.
- Arguments: `<reports-dir> <wasm-path>` (two positional paths).
- Exit codes: `0` and prints `Verified report content and the expired-allowance
  spend.` on success; `1` with `Invalid flagship evidence: ...` on a missing file,
  malformed JSON or a failed assertion.
- Example:
  `python3 scripts/check-flagship-reports.py target/evidence target/evidence/reference_token_wasm.wasm`.

## `scripts/verify-testnet-sac.sh`

Opt-in, read-only check of the metadata of the live Testnet SAC contracts (USDC and
native XLM). It uses `--send=no`, so it submits no transactions and needs no secret
keys; it only needs network access to Testnet and a source account for the simulation.

- Scope: live Testnet read-only; not part of `verify-all.sh`.
- Prerequisites: Bash, Stellar CLI with `contract invoke` (CI uses 28.1.0), Testnet access.
- Arguments: optional `$1` = source account used for the simulation; defaults to
  `GBEX7KZDHTCM5MMQNNNYHULQWHL6PR3JY7NDQB5EQHA566FBUKFJLBJZ`.
- Checks: USDC SAC decimals `7`, symbol `"USDC"`, name `"USDC:..."`; native XLM SAC
  decimals `7`, symbol and name `"native"`.
- Exit codes: `0` when both contracts pass; `1` on a mismatch (prints `FAIL ...` to
  stderr) or when a Stellar invocation fails.
- Example: `bash scripts/verify-testnet-sac.sh` or
  `bash scripts/verify-testnet-sac.sh <SOURCE_ACCOUNT>`.