# OpenZeppelin Stellar Contracts inspection

The following artifacts were built without source changes at revision [122209bad50fef4da5fef87187ad01b24509eb82](https://github.com/OpenZeppelin/stellar-contracts/tree/122209bad50fef4da5fef87187ad01b24509eb82). The build used Rust 1.95.0, Stellar CLI 28.1.0, the upstream lockfile and target `wasm32v1-none`. The base-token example wraps the older fungible `Base` implementation with upgrade and access-control functions. The pausable and allowlist examples exercise the newer upstream extension APIs.

Clone the pinned revision into a temporary directory. Set `RUSTUP_TOOLCHAIN=1.95.0` for the upstream builds to select the tested Rust version. Keep `OZ_ARTIFACTS` available for the inspection and pausable replay.

```bash
OZ_SOURCE=$(mktemp -d)
OZ_ARTIFACTS=$(mktemp -d)
git clone https://github.com/OpenZeppelin/stellar-contracts.git "$OZ_SOURCE"
git -C "$OZ_SOURCE" checkout --detach 122209bad50fef4da5fef87187ad01b24509eb82

(
  set -e
  cd "$OZ_SOURCE"
  export RUSTUP_TOOLCHAIN=1.95.0
  for example in upgradeable/v1 fungible-pausable fungible-allowlist fungible-capped; do
    stellar contract build --locked --manifest-path "examples/$example/Cargo.toml" --out-dir "$OZ_ARTIFACTS"
  done
)
sha256sum "$OZ_ARTIFACTS"/*.wasm
```

For the historical inspection, run from revision `1834e5c`: `cargo run --locked -- wasm "$OZ_ARTIFACTS/fungible_pausable_example.wasm" --format json`. Repeat with each filename below. Each inspection returned exit `1` with the verdict shown.

| Artifact | SHA-256 | Verdict and reason |
| --- | --- | --- |
| `upgradeable_v1_example.wasm` | `71ebd468e7741d43956416f5bf984cecdf959779fbb375b299aff9316d84d62f` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(Address, I128)` constructor inputs. |
| `fungible_pausable_example.wasm` | `cd51164ddfaa45aa57ae483603722ecb593f8f4127c4df3ff21fd2da3fe6202e` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(String, String, Address, I128)` constructor inputs. |
| `fungible_allowlist_example.wasm` | `e5c977fc5b6a450de0fd3d8424441687fd0be9700ff5f08158633e4fa2d6b4df` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(String, String, Address, Address, I128)` constructor inputs. |
| `fungible_capped_example.wasm` | `ebb031b1c769c8c45b8a9c935c96f2325014400387770ff952fd809e1e3023b5` | `INTERFACE_INVALID`. Missing `burn` and `burn_from` signatures and exports. |

The CLI skipped registration and live probes for all four artifacts. These verdicts cover static inspection only. The capped artifact shows that the interface gate detects missing methods. It supplies no positive behavioral evidence.

## Local stateful experiment on the pausable example

The unmodified `fungible_pausable_example.wasm` with the hash above passed all 16 behavioral and all five authorization checks on local protocol 29. This experiment called the existing `SorobanHostRunner` against the compiled bytecode. It supplied the four constructor arguments explicitly, including an initial supply of 1,000 units for the test owner. It ran each suite in a fresh host and used blanket mock authorization only in the behavioral run.

The result covers one binary in its initial unpaused state and the listed SEP-41 cases. Pause administration, other external binaries and full SEP-41 compliance remain outside the experiment. The stock `wasm` command still reports `INCONCLUSIVE` for this binary. The hosted flagship run did not include the experiment. [Host checks](SEP41_COVERAGE.md)

To reproduce, first build the pausable example above. For the historical result use revision `1834e5c`. To replay on your current checkout, copy the local source into a temporary directory. Save the Rust snippet below as `examples/oz_pausable.rs` in that copy.

```bash
HOST_COPY=$(mktemp -d)
cp -R Cargo.toml Cargo.lock rust-toolchain.toml src "$HOST_COPY/"
mkdir -p "$HOST_COPY/examples"
cd "$HOST_COPY"
```

```rust
use sepcheck41::SorobanHostRunner;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String,
};

fn main() {
    let wasm = std::fs::read(std::env::args_os().nth(1).expect("WASM path")).unwrap();
    let label = "OpenZeppelin fungible-pausable";
    let mut reports = Vec::new();
    for behavior in [true, false] {
        let env = Env::default();
        env.ledger().with_mut(|ledger| ledger.sequence_number = 1000);
        let owner = Address::generate(&env);
        let recipient = Address::generate(&env);
        let spender = Address::generate(&env);
        let token = env.register(
            wasm.as_slice(),
            (
                String::from_str(&env, "Pausable"),
                String::from_str(&env, "PAUSE"),
                &owner,
                1_000i128,
            ),
        );
        let report = if behavior {
            env.mock_all_auths();
            SorobanHostRunner::run_behavioral_suite(
                &env, label, &token, &owner, &recipient, &spender,
            )
        } else {
            SorobanHostRunner::run_auth_enforcement_suite(
                &env, label, &token, &owner, &recipient, &spender,
            )
        };
        reports.push(report);
    }
    println!("{}", serde_json::to_string_pretty(&reports).unwrap());
    std::process::exit(i32::from(reports.iter().any(|report| !report.all_passed())));
}
```

```bash
PAUSABLE_WASM="$OZ_ARTIFACTS/fungible_pausable_example.wasm"
PAUSABLE_SHA=cd51164ddfaa45aa57ae483603722ecb593f8f4127c4df3ff21fd2da3fe6202e
printf '%s  %s\n' "$PAUSABLE_SHA" "$PAUSABLE_WASM" | sha256sum -c - &&
  cargo run -q --locked --example oz_pausable -- "$PAUSABLE_WASM" > oz-pausable-stateful.json &&
  jq -e '
    map([.suite_kind, (.checks | length)]) == [["behavioral", 16], ["auth-enforcement", 5]]
    and all(.[]; .verdict == "BEHAVIOR_PASS" and all(.checks[]; .status == "PASS" and .passed))
  ' oz-pausable-stateful.json
```

The checksum must match before execution. Expect exit `0` and `true` from the JSON assertion. The pinned pausable artifact was rebuilt and the stateful replay was repeated locally on 2026-12-07. This is an independent implementation sample, with no external adoption or hosted execution attached to it.

## Live Stellar Testnet SAC read-only check

To verify SEP-41 metadata reads (`decimals`, `symbol`, `name`) against live deployed Stellar Asset Contracts on Stellar Testnet (Protocol 30) without submitting transactions or supplying private keys, run:

```bash
bash scripts/verify-testnet-sac.sh
```

Observed on `2026-12-08` against Stellar Testnet (`protocolVersion: 30`, ledger `6143298`, Stellar CLI `28.1.0`, `--send=no`):

| Contract | Contract ID | `decimals` | `symbol` | `name` |
| --- | --- | ---: | --- | --- |
| Testnet USDC SAC | `CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA` | `7` | `"USDC"` | `"USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5"` |
| Testnet Native XLM SAC | `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` | `7` | `"native"` | `"native"` |

This check verifies read-only SEP-41 metadata surface on live Testnet SAC instances; stateful mutations and authorization enforcement remain covered by the deterministic local Soroban host suites.
