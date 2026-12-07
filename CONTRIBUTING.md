# Contributing to Astraguard Contracts

Thanks for helping make Stellar safer. This repo holds the Soroban contracts
(`escrow`, `insurance-pool`, `registry-anchor`, and the `astraguard-shared`
library). Please read [ARCHITECTURE.md](ARCHITECTURE.md) before changing
contract code. It documents storage, auth, events and errors per contract.

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).
Security problems go through [SECURITY.md](SECURITY.md), never a public issue.

## Picking up work (Drips Wave)

1. Find an open issue. Contributor-ready issues use the **Task** template and
   have scope, acceptance criteria and a complexity estimate.
2. **Get assigned before you start.** Request the issue through
   [Drips Wave](https://www.drips.network/wave) (or comment on the issue if it
   isn't in a Wave). PRs for an issue that is assigned to someone else may be closed.
3. One issue per PR. Keep changes inside the issue's scope; open a new issue
   for anything else you find.
4. Reference the issue in the PR description with `Closes #N`.

Maintainers aim to give a **first review within 48 hours** of a PR being
opened (or marked ready for review), and to re-review within 48 hours of each
update.

## Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Rust | **1.100.1** | Pinned in `rust-toolchain.toml`; `rustup` installs it automatically, with `rustfmt` and `clippy` |
| wasm target | `wasm32v1-none` | Also from `rust-toolchain.toml` (required by soroban-sdk ≥ 22) |
| soroban-sdk | **=26.1.0** | Pinned in `[workspace.dependencies]` in `Cargo.toml` |
| stellar-cli | **30.0.1** | Only needed for building wasm and deploying; [install guide](https://developers.stellar.org/docs/tools/cli/install-cli) |

```bash
git clone https://github.com/Astraguard/Contracts.git
cd Contracts
rustup show   # installs the pinned toolchain, target and components
```

## Required local checks

CI runs exactly these. All must pass before you request review:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
stellar contract build          # or: bash scripts/build.sh (also prints wasm sizes)
```

If you can't install stellar-cli, `cargo build --target wasm32v1-none --release`
checks that the contracts compile to wasm, but CI also runs the optimized build
and fails if any contract exceeds 128 KiB.

### Working on a single crate

```bash
cargo test -p escrow
cargo test -p insurance-pool
cargo test -p registry-anchor
cargo test -p astraguard-shared
cargo test -p escrow create_and_release_happy_path   # one test
```

## Test expectations

Tests live next to the code in `contracts/<name>/src/test.rs` (and in
`#[cfg(test)]` modules in `contracts/shared`). They use soroban-sdk
`testutils`: `Env::default()`, contracts registered in-test with
`env.register(...)`, Stellar Asset Contracts from
`env.register_stellar_asset_contract_v2(...)`. **Tests must not need network
access, a funded account or any secret.**

Every new or changed public function needs:

- **a happy-path test** asserting the resulting state (storage via getters,
  token balances);
- **an auth-failure test**: don't rely only on `env.mock_all_auths()`. Use
  `env.mock_auths(&[...])` with the wrong or missing signer and assert the call
  fails, or assert the exact required auths with `env.auths()`;
- **an error-path test for every `Error` variant it can return**, using the
  `try_` client method: `assert_eq!(client.try_x(..), Err(Ok(Error::Variant)))`;
- **an event assertion** if it emits an event (`env.events().all()`), since
  the off-chain indexer depends on topics and data.

No empty test modules, no `#[ignore]`, and don't delete or weaken an existing
test to make CI pass. If a test exposes a contract bug, say so in the PR rather
than changing contract semantics silently.

### Test snapshots

soroban-sdk writes `test_snapshots/` directories when tests run. They are
**gitignored** in this repo (`**/test_snapshots/` in `.gitignore`); don't
commit them.

## Contract change rules

Call these out in the PR template's "Contract impact" section:

- **Storage / TTL:** new keys must say whether they are instance or persistent
  storage, and must extend TTL on write with the constants in
  `astraguard_shared::ttl`.
- **Auth:** any change to who must `require_auth` gets explicit review. That
  covers escrow buyer/arbiter, oracle multisig, committee, and admin.
- **Events:** emit through `astraguard_shared::events::publish`. Changing an
  event's topics or data breaks the Backend indexer; coordinate in the issue.
- **Errors:** append new `Error` variants with the next free number; never
  renumber existing ones.
- **Fund-moving paths** (`escrow::release`/`resolve`,
  `insurance-pool::payout`) keep checks-effects-interactions ordering: write
  state before calling the token contract.
- Lints: no blanket `#![allow(...)]`. A single targeted `#[allow(...)]` needs
  a comment explaining why.

## Commits and PRs

- Conventional-style subjects are preferred (`fix(escrow): ...`,
  `feat(insurance-pool): ...`, `test(registry-anchor): ...`, `docs: ...`).
- Keep PRs focused; update README.md / ARCHITECTURE.md in the same PR when you
  change behaviour they describe.
- Dependencies are updated by Renovate. Don't bump `soroban-sdk` or the
  toolchain as part of an unrelated change.

## License

By contributing you agree that your contributions are licensed under the
[Apache License 2.0](LICENSE).
