# Astraguard Contracts

[![Soroban Contract CI](https://github.com/Astraguard/Contracts/actions/workflows/contract-ci.yml/badge.svg)](https://github.com/Astraguard/Contracts/actions/workflows/contract-ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Soroban smart contracts for Astraguard, the trust and safety layer for Stellar: conditional payment escrow with dispute resolution, an insurance pool that backs verified projects with real coverage, and a registry anchor that timestamps confirmed fraud flags on-chain for public auditability.

> **Project status: pre-audit, testnet only.** These contracts have **not** been audited and are **not** deployed to mainnet. Do not use them to hold real value. The gates for mainnet are in [`docs/mainnet-readiness.md`](docs/mainnet-readiness.md); vulnerabilities go through [SECURITY.md](SECURITY.md).

This repository is the **on-chain layer only**: escrow, insurance pool, and registry anchor contracts. Astraguard is three repositories:

| Repo | What it does | How it talks to these contracts |
|---|---|---|
| **Astraguard/Contracts** (this repo) | Soroban contracts: escrow, insurance pool, registry anchor | n/a |
| [Astraguard/Backend](https://github.com/Astraguard/Backend) | Indexers, trust scoring, fraud review, public API ([OpenAPI spec](https://github.com/Astraguard/Backend/blob/main/src/api/openapi.yaml)) | Its oracle signer set calls `set_coverage`, `anchor_flag` and `supersede_flag`; its indexer consumes the contracts' events |
| [Astraguard/Frontend](https://github.com/Astraguard/Frontend) | Dashboard, browser extension, embeddable trust widgets | Users sign `create` / `release` / `dispute` / `file_claim` etc. with their wallet; reads come from the Backend API |

Per-contract storage, auth, events and errors are documented in [ARCHITECTURE.md](ARCHITECTURE.md).

## Overview

Astraguard's contracts give the Stellar ecosystem safety primitives that rarely exist on-chain: payments that only release when a condition is actually met (or an arbiter says otherwise), capital-backed insurance for projects that pass off-chain verification, and a public, immutable record of confirmed fraud that any wallet or protocol can check before trusting a counterparty.

Every privileged write — coverage decisions, fraud flags — is gated to the oracle, an M-of-N `MultisigConfig` signer set; nothing in these contracts trusts off-chain data except through that signer set. Escrow disputes are decided by a per-escrow arbiter `MultisigConfig`.

## Features

- **Conditional Escrow**: Funds lock on `create` and release to the seller once the buyer confirms, the timeout passes, or a dispute is resolved
- **Dispute Resolution**: Either the buyer or the seller can raise a dispute; the escrow's designated arbiter issues a binding decision — including a partial split
- **Insurance Pool**: Premiums fund a shared pool; the oracle grants coverage to verified projects within a solvency-ratio cap, and a claims committee approves or rejects payouts
- **Registry Anchor**: Confirmed fraud flags are timestamped from the ledger clock (not caller-supplied) and anchored permanently, with lookups by subject
- **Timelocked Admin Handover**: Every contract's admin can only be changed via a 48-hour propose → accept flow, so a compromised or malicious admin key can't take effect silently
- **TTL-Managed Storage**: Every write to persistent storage bumps that entry's TTL, and every state-changing call bumps the contract instance's TTL, so escrows/claims/flags don't silently expire off the ledger

## Repository Layout

```
astraguard-contracts/
├── contracts/
│   ├── shared/            # astraguard-shared: access control, timelock, TTL helpers
│   │   └── src/{access,timelock,ttl}.rs
│   ├── escrow/             # Conditional payment escrow
│   │   └── src/{lib,test}.rs
│   ├── insurance-pool/     # Premiums, coverage, claims, payouts
│   │   └── src/{lib,test}.rs
│   └── registry-anchor/    # On-chain anchor of confirmed fraud flags
│       └── src/{lib,test}.rs
├── scripts/
│   ├── build.sh             # cargo build + stellar contract optimize, all contracts
│   └── deploy.sh             # deploy all three to a given network, record IDs
├── deployments/
│   ├── testnet.json          # contract IDs per network, filled in by deploy.sh
│   └── mainnet.json
├── tests/README.md          # scope for future cross-contract integration tests
└── Cargo.toml                # Rust workspace
```

## Architecture

```mermaid
graph TB
    subgraph Users
        BY[Buyer]
        SE[Seller]
        AR[Arbiter]
        OR[Oracle — backend-controlled]
        CM[Claims Committee]
        VI[Victim / Claimant]
    end

    subgraph Contract["Smart Contracts (Soroban / Rust)"]
        ESC[escrow — create / release / dispute / resolve]
        POOL[insurance-pool — coverage, claims, payouts]
        REG[registry-anchor — confirmed fraud flags]
        SHR[shared — access control, timelock, TTL]
    end

    subgraph Stellar["Stellar Network"]
        LEDGER[Ledger]
        ASSET[Token Contract — e.g. USDC]
    end

    BY -->|create, funds locked| ESC
    BY -->|release| ESC
    BY -->|dispute| ESC
    SE -->|dispute| ESC
    AR -->|resolve| ESC
    ESC -->|transfer| ASSET

    SE -->|deposit_premium| POOL
    OR -->|set_coverage| POOL
    VI -->|file_claim| POOL
    CM -->|approve_claim / reject_claim| POOL
    POOL -->|payout| ASSET

    OR -->|anchor_flag| REG
    REG -->|timestamp from ledger| LEDGER

    ESC -.-> SHR
    POOL -.-> SHR
    REG -.-> SHR
```

### Core Components

- **`contracts/escrow`**: Locks buyer funds, releases to the seller on confirmation/timeout, and settles arbiter decisions on disputes
- **`contracts/insurance-pool`**: Collects premiums, tracks per-project coverage under a solvency-ratio cap, and runs claims through committee approval before payout
- **`contracts/registry-anchor`**: Oracle-only append of confirmed fraud flags, hashed and timestamped, queryable by subject
- **`contracts/shared`** (`astraguard-shared`): Common admin/oracle access control (`access.rs`), the timelocked admin-handover flow (`timelock.rs`), and TTL-bump helpers (`ttl.rs`) used by all three contracts

### Escrow Split Model

Outcomes enforced on-chain once an arbiter resolves a dispute (`Decision`):

| Decision              | Seller      | Buyer      |
|------------------------|------------|------------|
| No dispute (`release`) | 100%       | 0%         |
| `ReleaseToSeller`       | 100%       | 0%         |
| `RefundToBuyer`         | 0%         | 100%       |
| `Split(seller_bps)`     | `seller_bps` / 10000 | remainder |

## Tech Stack

| Component        | Technology                | Purpose                                                         |
|-------------------|---------------------------|-------------------------------------------------------------------|
| Smart Contracts   | Rust + Soroban SDK 26     | Escrow, insurance pool, registry anchor                           |
| Asset Settlement  | Any Soroban token contract (e.g. Stellar USDC) | Escrow funding, premiums, insurance payouts       |
| Wallet / Auth     | Freighter Wallet (via the frontend repo) | Signs buyer/seller/arbiter/committee transactions   |
| Off-chain Indexing| Contract events           | Consumed by the backend indexer, not by this repo                 |

## Smart Contract Functions

### `escrow`

- `initialize(admin)` — one-time setup
- `create(buyer, seller, arbiter, asset, amount, timeout, conditions)` — locks `amount` of `asset` from `buyer`; `arbiter` is a `MultisigConfig` (M-of-N signer set); `conditions` is the hash of an off-chain terms document
- `release(escrow_id)` — buyer-authorized any time, or permissionless once `timeout` has passed
- `dispute(escrow_id, caller, reason)` — `caller` must be the buyer or seller
- `resolve(escrow_id, decision)` — arbiter multisig M-of-N binding resolution
- `get_escrow(escrow_id)` — full record and status
- `propose_admin(candidate)` / `accept_admin()` — timelocked admin handover

### `insurance-pool`

- `initialize(admin, oracle, asset, coverage_ratio_bps, committee, approval_threshold)`
- `deposit_premium(from, project, amount)` — funds flowing into the pool
- `set_coverage(project, status, amount)` — **oracle-only**; rejected if it would push total active coverage past `coverage_ratio_bps` of the pool's balance
- `file_claim(project, victim, amount, evidence_hash)` — requires the project to have `Active` coverage
- `approve_claim(claim_id, member)` — committee member vote; claim becomes payable once `approval_threshold` distinct members have approved
- `reject_claim(claim_id, member)` — any single committee member can reject a still-`Filed` claim
- `payout(claim_id)` — disburses an `Approved` claim from pooled capital
- `get_coverage(project)`, `get_claim(claim_id)`, `pool_balance()` — queries
- `add_committee_member(member)` / `remove_committee_member(member)` — **admin-only** committee management
- `propose_admin(candidate)` / `accept_admin()`, `propose_oracle(config)` / `accept_oracle()` — timelocked admin and oracle rotation

### `registry-anchor`

- `initialize(admin, oracle)`
- `anchor_flag(subject, record_hash, category)` — **oracle-only**; timestamp is taken from the ledger clock, not a caller-supplied argument, so flags can't be backdated; returns `flag_id`
- `supersede_flag(flag_id, reason_hash)` — **oracle-only**; marks a previously anchored flag as retracted/corrected without deleting the original record (tamper-evidence is preserved). `reason_hash` is the hash of the off-chain correction document. Returns the written `Supersession`. Errors with `AlreadySuperseded` if called twice on the same flag.
- `get_flag(flag_id)` — returns the raw `Flag`; does **not** indicate supersession on its own
- `get_supersession(flag_id)` — returns `Some(Supersession)` if the flag has been retracted, `None` if it is still live
- `get_flag_with_supersession(flag_id)` — preferred query; returns `FlagWithSupersession { flag, supersession }` where `supersession` is `SupersessionState::Live` or `SupersessionState::Superseded(Supersession)`, so consumers can distinguish live from retracted in a single call
- `get_flags_for_subject(subject)` — returns all flag ids ever anchored against `subject`, including superseded ones; call `get_flag_with_supersession` on each id and filter out those whose state is `Superseded` to see only live flags
- `propose_admin(candidate)` / `accept_admin()`, `propose_oracle(config)` / `accept_oracle()` — timelocked admin and oracle rotation

## Escrow Lifecycle — Sequence Diagram

```mermaid
sequenceDiagram

    actor Buyer
    actor Seller
    actor Arbiter
    participant Contract as escrow
    participant Asset as Token Contract

    rect rgb(235, 245, 255)
        Note over Buyer,Contract: Create — one signed transaction
        Buyer->>Contract: create(seller, arbiter, asset, amount, timeout, conditions)
        Contract->>Asset: transfer(buyer → contract, amount)
        Contract-->>Buyer: escrow_id, status = Active
    end

    rect rgb(240, 255, 240)
        Note over Seller,Contract: Happy path
        Buyer->>Contract: release(escrow_id)
        Contract->>Asset: transfer(contract → seller, amount)
        Contract-->>Seller: status = Released
    end

    rect rgb(255, 235, 235)
        Note over Buyer,Arbiter: Dispute path
        Buyer->>Contract: dispute(escrow_id, buyer, reason)
        Contract-->>Contract: status = Disputed
        Arbiter->>Contract: resolve(escrow_id, decision)
        Contract->>Asset: transfer(s) per decision
        Contract-->>Buyer: status = Resolved
        Contract-->>Seller: status = Resolved
    end
```

## Escrow Lifecycle — State Machine

`EscrowStatus`, enforced by `contracts/escrow/src/lib.rs`:

```
┌────────┐
│ Active │  ← create() locked funds; buyer or seller may act
└───┬────┘
    │
    ├─────────────────────┐
    │                      │
    ▼                      ▼
┌──────────┐         ┌──────────┐
│ Released │         │ Disputed │  ← buyer or seller called dispute()
└──────────┘         └────┬─────┘
 (terminal)                │
                           ▼
                     ┌──────────┐
                     │ Resolved │  ← arbiter called resolve() (terminal)
                     └──────────┘
```

### Valid Transitions

| From      | To        | Trigger                                                        |
|-----------|-----------|------------------------------------------------------------------|
| Active    | Released  | Buyer calls `release`, or anyone after `timeout`                 |
| Active    | Disputed  | Buyer or seller calls `dispute`                                   |
| Disputed  | Resolved  | Arbiter calls `resolve` — funds move per `Decision`                |

## Insurance Claim Lifecycle

`ClaimStatus`, enforced by `contracts/insurance-pool/src/lib.rs`:

```
Filed ──approve_claim (≥ threshold)──▶ Approved ──payout──▶ PaidOut
  │
  └──reject_claim (any 1 committee member)──▶ Rejected (terminal)
```

## Security Features

1. **Escrow Fund Isolation**: Each escrow's funds and status are tracked independently — no commingling across buyers or sellers
2. **Arbiter/Committee-Gated Actions**: `resolve` requires multisig authorisation from the escrow's arbiter `MultisigConfig`; `set_coverage`/`anchor_flag`/`supersede_flag` require multisig authorisation from the oracle `MultisigConfig` (the contract requires the **first `threshold` signers in list order** — see [ARCHITECTURE.md](ARCHITECTURE.md#accessrs-roles)); `approve_claim`/`reject_claim` require committee membership — all enforced via `require_auth` on each signer, not just a convention. A single compromised key cannot unilaterally resolve disputes or anchor false flags.
3. **Atomic Settlement**: Release, dispute-split, and claim payouts move funds in the same transaction as the state transition — no partial payouts
4. **Solvency Guard**: `insurance-pool` rejects new active coverage that would push total exposure past `coverage_ratio_bps` of the pool's actual token balance
5. **Immutable Registry**: Anchored fraud flags cannot be edited or deleted once confirmed; timestamps come from the ledger clock, not the caller. If the oracle anchors a flag in error, `supersede_flag` attaches a `Supersession` record alongside the original without touching it — the original entry remains on-chain for tamper-evidence, while the supersession signals to consumers that the flag has been retracted
6. **Timelocked Admin Handover**: Admin changes require a `propose_admin` → 48h wait → `accept_admin` flow on every contract (`astraguard-shared::timelock`)
7. **TTL Extension**: Every persistent write and every state-changing call bumps storage TTL (`astraguard-shared::ttl`) so live data doesn't expire off the ledger between accesses
8. **Checks-Effects-Interactions**: `escrow::release`/`resolve` and `insurance-pool::payout` write settled state (status, TTL, coverage totals) before invoking the token contract's `transfer`, not after — a panicking or malicious `asset` contract can't reenter to see (or exploit) stale `Active`/`Approved` state, and a failed transfer still rolls back the whole call in Soroban, so this costs nothing on the success path
9. **Freeze Semantics on Payout**: `insurance-pool::payout` re-checks the project's coverage status at disbursement time, not just at `file_claim`. If the oracle suspends or removes coverage after a claim is filed or approved (e.g. because a fraud flag is anchored via the registry), `payout` returns `CoverageSuspended` and no funds move — the claim stays in `Approved` state for the committee to re-evaluate

**Known gaps, called out rather than hidden:** The contracts are unaudited. There is no pause/circuit-breaker function and no upgrade entrypoint; none is implemented, so none is claimed here. `initialize` requires no auth, so initialize immediately after deploying. The full list is in [ARCHITECTURE.md → Known limitations](ARCHITECTURE.md#known-limitations). TTL threshold/bump constants in `ttl.rs` are reasonable starting values, not tuned against a specific network's rent-fee economics yet. `env.events().publish(...)` is deprecated in favor of the `#[contractevent]` macro (soroban-sdk 26); migrating changes the on-chain event encoding, so it's left as a deliberate follow-up rather than a drive-by rename — see Roadmap.

## Quick Start

### Prerequisites

| Tool | Version | Where it's pinned |
|---|---|---|
| Rust | **1.100.1** with `rustfmt`, `clippy` | `rust-toolchain.toml` (rustup installs it automatically) |
| wasm target | `wasm32v1-none` | `rust-toolchain.toml` (required by soroban-sdk ≥ 22) |
| soroban-sdk | **=26.1.0** | `[workspace.dependencies]` in `Cargo.toml` |
| stellar-cli | **30.0.1** | `.github/workflows/contract-ci.yml` ([install guide](https://developers.stellar.org/docs/tools/cli/install-cli), e.g. `cargo install --locked stellar-cli@30.0.1`) |

### 1. Set up from a fresh clone

```bash
git clone https://github.com/Astraguard/Contracts.git
cd Contracts
rustup show          # installs the pinned toolchain, wasm target and components
stellar --version    # expect 30.0.1
```

### 2. Check, test and build

These are the same commands CI runs:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # no network, account or secrets needed
bash scripts/build.sh           # stellar contract build (optimized) + wasm sizes
```

The optimized contracts are written to `target/wasm32v1-none/release/{escrow,insurance_pool,registry_anchor}.wasm`.

### 3. Deploy to testnet

Use a **throwaway** identity. Never commit keys; `stellar keys` stores them outside the repo.

```bash
stellar keys generate astraguard-dev --network testnet --fund
./scripts/deploy.sh testnet astraguard-dev
```

`deploy.sh` deploys all three contracts and writes their IDs to `deployments/testnet.json`. It does **not** call `initialize`, and `initialize` requires no auth, so initialize right away (step 4).

**Deployed testnet contract IDs:** none yet — every entry in [`deployments/testnet.json`](deployments/testnet.json) is `null`. Deployments are recorded there when made.

### 4. Initialize and invoke on testnet

The examples below use a 1-of-1 multisig controlled by the same throwaway key, so the CLI can sign everything; production roles are M-of-N signer sets. Run `stellar contract invoke --id <ID> --network testnet -- <function> --help` to see every argument's expected format.

```bash
ME=$(stellar keys public-key astraguard-dev)
XLM=$(stellar contract id asset --asset native --network testnet)   # native XLM token contract
ESCROW=$(jq -r '.contracts.escrow' deployments/testnet.json)
POOL=$(jq -r '.contracts["insurance-pool"]' deployments/testnet.json)
REGISTRY=$(jq -r '.contracts["registry-anchor"]' deployments/testnet.json)
ONE_OF_ONE="{\"signers\":[\"$ME\"],\"threshold\":1}"
HASH=0000000000000000000000000000000000000000000000000000000000000001   # BytesN<32> as hex
inv() { stellar contract invoke --source astraguard-dev --network testnet --id "$@"; }
```

**escrow**: lock 1 XLM (amounts are in stroops), then release, or dispute and resolve:

```bash
inv $ESCROW -- initialize --admin $ME
SELLER=$(stellar keys generate seller --network testnet --fund >/dev/null && stellar keys public-key seller)
ID=$(inv $ESCROW -- create --buyer $ME --seller $SELLER --arbiter "$ONE_OF_ONE" \
      --asset $XLM --amount 10000000 --timeout $(( $(date +%s) + 3600 )) --conditions $HASH)
inv $ESCROW -- get_escrow --escrow_id $ID
inv $ESCROW -- release --escrow_id $ID              # buyer confirms before timeout
# or: inv $ESCROW -- dispute --escrow_id $ID --caller $ME --reason $HASH
#     inv $ESCROW -- resolve --escrow_id $ID --decision '{"Split":6000}'   # or ReleaseToSeller / RefundToBuyer
```

**insurance-pool**: fund the pool, grant coverage, file → approve → pay a claim:

```bash
inv $POOL -- initialize --admin $ME --oracle "$ONE_OF_ONE" --asset $XLM \
   --coverage_ratio_bps 5000 --committee "[\"$ME\"]" --approval_threshold 1
PROJECT=$(stellar keys generate project --network testnet >/dev/null && stellar keys public-key project)
inv $POOL -- deposit_premium --from $ME --project $PROJECT --amount 100000000
inv $POOL -- set_coverage --project $PROJECT --status Active --amount 20000000
CLAIM=$(inv $POOL -- file_claim --project $PROJECT --victim $ME --amount 5000000 --evidence_hash $HASH)
inv $POOL -- approve_claim --claim_id $CLAIM --member $ME
inv $POOL -- payout --claim_id $CLAIM
inv $POOL -- get_claim --claim_id $CLAIM
```

**registry-anchor**: anchor, query and supersede a flag:

```bash
inv $REGISTRY -- initialize --admin $ME --oracle "$ONE_OF_ONE"
FLAG=$(inv $REGISTRY -- anchor_flag --subject $PROJECT --record_hash $HASH --category Scam)
inv $REGISTRY -- get_flags_for_subject --subject $PROJECT
inv $REGISTRY -- supersede_flag --flag_id $FLAG --reason_hash $HASH
inv $REGISTRY -- get_flag_with_supersession --flag_id $FLAG
```

## How It Works

1. **Escrow** — Buyer calls `create`; funds lock in one signed transaction. The buyer calls `release` to confirm (or anyone can, once `timeout` has passed) and funds go to the seller. Either party can `dispute`; the arbiter's `resolve` call is final and moves funds per its `Decision`.
2. **Insurance** — Premiums accumulate via `deposit_premium`. The oracle (driven by the backend's trust-score service) grants `Active` coverage via `set_coverage`, capped by the solvency guard. A victim files a claim; the claims committee reaches `approval_threshold` via `approve_claim` (or any member can `reject_claim`); an approved claim is disbursed via `payout`.
3. **Registry** — Once the backend's two-person review confirms a fraud report, the oracle calls `anchor_flag`. The hash and ledger timestamp are permanent; anyone can call `get_flags_for_subject` before trusting an address. If a flag was anchored in error, the oracle calls `supersede_flag` — the original record stays on-chain for tamper-evidence and a `Supersession` is attached alongside it. Consumers should use `get_flag_with_supersession` to distinguish live flags from retracted ones.

## Testing

```bash
cargo test --workspace                 # everything
cargo test -p insurance-pool           # one crate
```

Tests use soroban-sdk `testutils` only (contracts and Stellar Asset Contracts registered in-test); they need no network, funded account or secrets. Current unit tests, per crate:
- **escrow** (`contracts/escrow/src/test.rs`): create + release; dispute → `Split`, `ReleaseToSeller` and `RefundToBuyer` resolutions; non-party cannot dispute; invalid arbiter config; timelocked admin handover
- **insurance-pool** (`contracts/insurance-pool/src/test.rs`): premium → coverage → claim → approval → payout; solvency-ratio rejection; committee rejection; non-member cannot approve/reject; invalid oracle config; admin and oracle handover
- **registry-anchor** (`contracts/registry-anchor/src/test.rs`): anchor + query by id and subject; flags accumulate per subject; `supersede_flag` happy path, `AlreadySuperseded`, `FlagNotFound`; `get_supersession` and `get_flag_with_supersession` live vs retracted; invalid oracle config; admin and oracle handover
- **shared** (`contracts/shared/src`): admin and oracle timelocks; event publishing encoding

Not yet covered: auth-failure tests (every test currently uses `mock_all_auths`), event assertions per contract, most error paths, and cross-contract integration scenarios (see `tests/README.md`). These are tracked as contributor issues.

## MVP Scope

The initial testnet MVP focuses on a single end-to-end flow:

1. Buyer creates and funds an escrow for a seller under a defined condition
2. Seller receives funds on release, or either party raises a dispute for the arbiter to resolve

Insurance pool and registry anchor are scaffolded and unit-tested but not yet wired into a real backend oracle or a real multisig committee.

## Roadmap

- [x] Conditional escrow (`create` / `release` / `dispute` / `resolve`) with a full state machine and unit tests
- [x] Insurance pool with solvency-capped coverage, claim approval/rejection, and payout
- [x] Registry anchor for confirmed fraud flags
- [x] Oracle-only `supersede_flag` for retraction-without-deletion (tamper-evidence preserved)
- [x] Timelocked admin handover and persistent-storage TTL management on all three contracts
- [x] CI: build + test on every push/PR
- [x] Checks-effects-interactions ordering on all fund-transferring calls (`escrow::release`/`resolve`, `insurance-pool::payout`)
- [x] Freeze semantics for `insurance-pool::payout` — coverage status is re-checked at payout time; a project suspended or removed after filing/approval returns `CoverageSuspended` and blocks disbursement
- [ ] Migrate event emission from `env.events().publish(...)` to the `#[contractevent]` macro
- [x] Replace single-address `arbiter`/`oracle` with M-of-N `MultisigConfig` signer sets (claims-committee members are still individual addresses; the committee as a whole is M-of-N via `approval_threshold`)
- [ ] Cross-contract integration tests (see `tests/README.md`)
- [ ] Validate TTL threshold/bump constants against target network rent economics
- [ ] Pause / circuit breaker (#9)
- [ ] External audit
- [ ] Mainnet launch — see [`docs/mainnet-readiness.md`](docs/mainnet-readiness.md) for the full gate checklist (closes #11)

## Dependencies

- `soroban-sdk = "=26.1.0"` — Soroban smart contract SDK (the only external dependency; pinned exactly in `Cargo.toml`)

## Error Codes

### `escrow`

| Code | Error | Cause |
|------|-------|-------|
| 1 | `AlreadyInitialized` | `initialize` called twice |
| 2 | `EscrowNotFound` | Invalid or unknown `escrow_id` |
| 3 | `InvalidAmount` | `amount <= 0` in `create` |
| 4 | `InvalidTimeout` | `timeout` is not in the future |
| 5 | `NotParty` | `dispute` caller is neither buyer nor seller |
| 6 | `AlreadySettled` | `release`/`dispute` called on a non-`Active` escrow |
| 7 | `NotDisputed` | `resolve` called on an escrow that isn't `Disputed` |
| 8 | `InvalidSplit` | `Decision::Split` basis points > 10000 |
| 9 | `InvalidArbiterConfig` | `arbiter.threshold` is zero or exceeds the signer count |

### `insurance-pool`

| Code | Error | Cause |
|------|-------|-------|
| 1 | `AlreadyInitialized` | `initialize` called twice |
| 2 | `ProjectNotCovered` | `file_claim` against a project without `Active` coverage |
| 3 | `ClaimNotFound` | Invalid or unknown `claim_id` |
| 4 | `InvalidAmount` | Non-positive amount in `deposit_premium`/`file_claim`, or negative `set_coverage` amount |
| 5 | `CoverageExceedsSolvency` | New active coverage would exceed `coverage_ratio_bps` of the pool balance |
| 6 | `NotCommitteeMember` | `approve_claim`/`reject_claim` caller isn't in the committee |
| 7 | `ClaimNotApproved` | `payout` called on a claim that isn't `Approved` |
| 8 | `ClaimAlreadySettled` | `approve_claim`/`reject_claim` called on a claim that isn't `Filed` |
| 9 | `InsufficientPoolBalance` | `payout` amount exceeds the pool's current token balance |
| 10 | `AlreadyCommitteeMember` | `add_committee_member` called for an address already on the committee |
| 11 | `MemberNotFound` | `remove_committee_member` called for an address not on the committee |
| 12 | `CoverageSuspended` | `payout` called for a claim whose project's coverage is no longer `Active`; suspension after filing or approval blocks payout (Freeze semantics) |
| 13 | `InvalidOracleConfig` | `oracle.threshold` is zero or exceeds the signer count at `initialize` |

### `registry-anchor`

| Code | Error | Cause |
|------|-------|-------|
| 1 | `AlreadyInitialized` | `initialize` called twice |
| 2 | `FlagNotFound` | Invalid or unknown `flag_id` in any flag query or `supersede_flag` |
| 3 | `AlreadySuperseded` | `supersede_flag` called on a flag that has already been superseded |
| 4 | `InvalidOracleConfig` | `oracle.threshold` is zero or exceeds the signer count at `initialize` |

## Events

| Contract | Event | Emitted When |
|----------|-------|---------------|
| escrow | `created` | `create` locks funds |
| escrow | `released` | `release` settles to the seller |
| escrow | `disputed` | `dispute` freezes an active escrow |
| escrow | `resolved` | `resolve` executes the arbiter's decision |
| insurance-pool | `premium` | `deposit_premium` receives funds |
| insurance-pool | `coverage` | `set_coverage` changes a project's status/amount |
| insurance-pool | `claim_filed` | `file_claim` registers a new claim |
| insurance-pool | `claim_rejected` | `reject_claim` rejects a filed claim |
| insurance-pool | `claim_paid` | `payout` disburses an approved claim |
| insurance-pool | `committee_added` | `add_committee_member` adds a new committee member |
| insurance-pool | `committee_removed` | `remove_committee_member` removes a committee member |
| registry-anchor | `flagged` | `anchor_flag` anchors a confirmed fraud flag |
| registry-anchor | `flag_superseded` | `supersede_flag` retracts a previously anchored flag |
| all three | `admin_proposed` | `propose_admin` starts the 48h timelock |
| all three | `admin_changed` | `accept_admin` completes the handover |
| insurance-pool, registry-anchor | `oracle_proposed` | `propose_oracle` starts the 48h oracle rotation timelock |
| insurance-pool, registry-anchor | `oracle_changed` | `accept_oracle` completes the oracle rotation |

## License

Licensed under the [Apache License, Version 2.0](LICENSE), the same license as [Astraguard/Frontend](https://github.com/Astraguard/Frontend).

## Support

- GitHub Issues: [Create an issue](https://github.com/Astraguard/Contracts/issues)
- Stellar Discord: https://discord.gg/stellar
- Stellar Developers: https://developers.stellar.org

## Contributing / Drips Wave

Contributions are welcome, and this repo takes part in the [Stellar Wave on Drips](https://www.drips.network/wave).

1. Read [CONTRIBUTING.md](CONTRIBUTING.md) (local checks, test expectations, contract change rules) and [ARCHITECTURE.md](ARCHITECTURE.md).
2. Pick an open issue with scope and acceptance criteria and **get assigned through Drips Wave before starting**.
3. Open a PR that says `Closes #N` and fills in the PR template's checks and "Contract impact" section.

Maintainers aim to respond to PRs within 48 hours. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md), and report vulnerabilities privately per [SECURITY.md](SECURITY.md).

**If you run `cargo update`:** `soroban-env-host` (a transitive dev/test dependency of `soroban-sdk`) declares `ed25519-dalek = ">=2.0.0"` with no upper bound. `soroban-sdk` itself pins `^2`. If a new `ed25519-dalek` major version is published, an unconstrained `cargo update` can resolve two incompatible major versions into the tree and fail to build with a `CryptoRng`/`rand_core` trait-bound error. If that happens, re-pin with `cargo update -p ed25519-dalek --precise <latest 2.x>` rather than chasing the newer major version.
