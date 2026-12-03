# OpenZeppelin Stellar Contracts inspection

The following artifacts were built without source changes at revision [122209bad50fef4da5fef87187ad01b24509eb82](https://github.com/OpenZeppelin/stellar-contracts/tree/122209bad50fef4da5fef87187ad01b24509eb82). The build used Rust 1.95.0, Stellar CLI 28.1.0, the upstream lockfile and target `wasm32v1-none`. The base-token example wraps the older fungible `Base` implementation with upgrade and access-control functions. The pausable and allowlist examples exercise the newer upstream extension APIs.

From the upstream checkout, build each example below:

```bash
stellar contract build --locked --manifest-path examples/upgradeable/v1/Cargo.toml --out-dir /absolute/path/to/artifacts
stellar contract build --locked --manifest-path examples/fungible-pausable/Cargo.toml --out-dir /absolute/path/to/artifacts
stellar contract build --locked --manifest-path examples/fungible-allowlist/Cargo.toml --out-dir /absolute/path/to/artifacts
stellar contract build --locked --manifest-path examples/fungible-capped/Cargo.toml --out-dir /absolute/path/to/artifacts
```

From the sepcheck41 checkout, run `cargo run --locked -- wasm /absolute/path/to/artifacts/<file>.wasm --format json` once per artifact. Each inspection returned exit 1 with the verdict shown.

| Artifact | SHA-256 | Verdict and reason |
| --- | --- | --- |
| `upgradeable_v1_example.wasm` | `71ebd468e7741d43956416f5bf984cecdf959779fbb375b299aff9316d84d62f` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(Address, I128)` constructor inputs. |
| `fungible_pausable_example.wasm` | `cd51164ddfaa45aa57ae483603722ecb593f8f4127c4df3ff21fd2da3fe6202e` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(String, String, Address, I128)` constructor inputs. |
| `fungible_allowlist_example.wasm` | `e5c977fc5b6a450de0fd3d8424441687fd0be9700ff5f08158633e4fa2d6b4df` | `INCONCLUSIVE`. All ten signatures and exports present. Requires `(String, String, Address, Address, I128)` constructor inputs. |
| `fungible_capped_example.wasm` | `ebb031b1c769c8c45b8a9c935c96f2325014400387770ff952fd809e1e3023b5` | `INTERFACE_INVALID`. Missing `burn` and `burn_from` signatures and exports. |

Registration and live probes were skipped for these artifacts. This comparison exercises static inspection of third-party compiled WASM. External stateful behavior and developer feedback remain open evidence.
