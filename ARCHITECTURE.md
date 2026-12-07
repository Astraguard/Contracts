# Architecture

This document describes what the contracts **currently do**, derived from the
code in `contracts/`. It is the reference for contributors and auditors. If the
code and this document disagree, the code wins; please open an issue.

> Status: **pre-audit, testnet only.** Nothing here has been audited and no
> contract is deployed to mainnet. See [`docs/mainnet-readiness.md`](docs/mainnet-readiness.md).

- [System context](#system-context)
- [Shared library (`astraguard-shared`)](#shared-library-astraguard-shared)
- [escrow](#escrow)
- [insurance-pool](#insurance-pool)
- [registry-anchor](#registry-anchor)
- [Admin, upgrade and initialization model](#admin-upgrade-and-initialization-model)
- [Known limitations](#known-limitations)

## System context

```mermaid
flowchart LR
    subgraph Offchain["Off-chain (Astraguard/Backend)"]
        SCORE[Trust scoring + fraud review]
        ORACLE[Oracle signer set]
        IDX[Event indexer / API]
    end
    subgraph Onchain["Soroban (this repo)"]
        ESC[escrow]
        POOL[insurance-pool]
        REG[registry-anchor]
    end
    TOKEN[(Token contract, e.g. USDC SAC)]
    UI["Astraguard/Frontend (dashboard, extension, widgets)"]

    SCORE --> ORACLE
    ORACLE -- set_coverage --> POOL
    ORACLE -- anchor_flag / supersede_flag --> REG
    ESC -- transfer --> TOKEN
    POOL -- transfer / balance --> TOKEN
    ESC -. events .-> IDX
    POOL -. events .-> IDX
    REG -. events .-> IDX
    IDX --> UI
    UI -- user-signed txs --> ESC
    UI -- user-signed txs --> POOL
```

The three contracts **do not call each other**. Any linkage (e.g. suspending a
project's coverage after a fraud flag is anchored) happens off-chain through
the oracle signer set. The only cross-contract calls are to the token contract
given as `asset`.

There is no temporary storage in any contract. All data is in **instance** or
**persistent** storage.

## Shared library (`astraguard-shared`)

`contracts/shared` is an `rlib` linked into each contract. Its storage lives in
the calling contract's own storage.

### `access.rs`: roles

| Key (instance) | Type | Used by |
|---|---|---|
| `AccessKey::Admin` | `Address` | all three |
| `AccessKey::OracleMultisig` | `MultisigConfig` | insurance-pool, registry-anchor |

`MultisigConfig { signers: Vec<Address>, threshold: u32 }`.
`require_multisig_auth` panics if `threshold == 0` or `threshold > signers.len()`,
then calls `require_auth()` on **the first `threshold` signers in list order**.
Signers after position `threshold` are never consulted, so the list order is
significant. Duplicate signers are not rejected.

`require_admin()` = `get_admin().require_auth()`. `require_oracle()` =
`get_oracle().require_multisig_auth()`.

### `timelock.rs`: admin and oracle rotation

| Key (instance) | Value |
|---|---|
| `TimelockKey::PendingAdmin` | `{ candidate: Address, ready_at: u64 }` |
| `TimelockKey::PendingOracle` | `{ candidate: MultisigConfig, ready_at: u64 }` |

- `propose_admin_change(candidate)`: **admin auth**. Sets `ready_at = now + 172_800` (48h).
  A new proposal overwrites any pending one. Event `admin_proposed`.
- `execute_admin_change()`: **no auth** (the delay is the safeguard). Panics
  `"no pending admin change"` / `"timelock not elapsed"`. Event `admin_changed`.
- `propose_oracle_change` / `execute_oracle_change`: same, with the 48h
  `ORACLE_TIMELOCK_SECONDS`, events `oracle_proposed` / `oracle_changed`.
  Proposing requires admin auth, not oracle auth.
- There is no cancel. A pending proposal can only be replaced by another proposal.
- These functions do not extend the instance TTL themselves.

### `ttl.rs`: storage lifetime

| Constant | Ledgers | ≈ (5s ledgers) |
|---|---|---|
| `INSTANCE_THRESHOLD_LEDGERS` / `PERSISTENT_THRESHOLD_LEDGERS` | 120,960 | 7 days |
| `INSTANCE_BUMP_LEDGERS` / `PERSISTENT_BUMP_LEDGERS` | 518,400 | 30 days |

`bump_instance()` extends the instance TTL. Contracts call it from `initialize`
and from their state-changing entrypoints, and extend each persistent entry's
TTL when they **write** it. **Read-only getters do not extend TTL.** The values
are not yet validated against network rent economics (#5).

### `events.rs`: event publishing

All events go through `events::publish(env, topics, data)`, a wrapper around
`env.events().publish`. That call is deprecated in soroban-sdk 26; migration
to `#[contractevent]` is tracked in #8. The encoding is a topics tuple (first
topic is a `Symbol` event name) plus one data value.

Shared events, emitted by every contract that exposes the corresponding function:

| Topics | Data |
|---|---|
| `("admin_proposed",)` | `(candidate: Address, ready_at: u64)` |
| `("admin_changed",)` | `new_admin: Address` |
| `("oracle_proposed",)` | `(signers: Vec<Address>, threshold: u32, ready_at: u64)` |
| `("oracle_changed",)` | `(signers: Vec<Address>, threshold: u32)` |

## escrow

`contracts/escrow/src/lib.rs`: holds a buyer's tokens until release or an
arbiter decision.

### Storage

| Key | Storage | Value | TTL |
|---|---|---|---|
| `DataKey::EscrowCount` | instance | `u64`, next escrow id | instance bump |
| `DataKey::Escrow(id)` | persistent | `Escrow` | extended on every write (`create`, `release`, `dispute`, `resolve`) |
| `Admin` (+ `PendingAdmin`) | instance | see shared | |

`Escrow { buyer, seller, arbiter: MultisigConfig, asset, amount: i128,
timeout: u64, conditions: BytesN<32>, status, created_at }`. `conditions` is
the hash of an off-chain terms document.

### Entry points and auth

| Function | Auth | Checks / effects |
|---|---|---|
| `initialize(admin)` | none | `AlreadyInitialized` if admin set |
| `create(buyer, seller, arbiter, asset, amount, timeout, conditions) -> u64` | `buyer` | `amount > 0` (`InvalidAmount`), `timeout > now` (`InvalidTimeout`), `1 <= arbiter.threshold <= signers` (`InvalidArbiterConfig`); transfers `amount` buyer → contract |
| `release(id)` | `buyer` **if** `now < timeout`; otherwise **none** | status must be `Active` (`AlreadySettled`); pays full amount to seller |
| `dispute(id, caller, reason)` | `caller` | `Active` (`AlreadySettled`); caller ∈ {buyer, seller} (`NotParty`) |
| `resolve(id, decision)` | arbiter multisig (first `threshold` signers) | status `Disputed` (`NotDisputed`); `Split(bps)` needs `bps <= 10_000` (`InvalidSplit`) |
| `get_escrow(id)` | none | `EscrowNotFound` |
| `propose_admin` / `accept_admin` | admin / none | shared timelock |

No check that buyer, seller and arbiter signers are distinct (#2).

### State machine

```mermaid
stateDiagram-v2
    [*] --> Active: create (buyer auth, funds locked)
    Active --> Released: release (buyer before timeout, anyone after)
    Active --> Disputed: dispute (buyer or seller)
    Disputed --> Resolved: resolve (arbiter multisig)
    Released --> [*]
    Resolved --> [*]
```

`Decision`: `ReleaseToSeller` (100% seller), `RefundToBuyer` (100% buyer),
`Split(seller_bps)`: seller gets `amount * bps / 10_000` (integer division,
rounds down), buyer gets the remainder. Zero-value transfers are skipped.
Status is written before token transfers (checks-effects-interactions).

### Events

| Topics | Data |
|---|---|
| `("created", id)` | `(buyer, seller, amount)` |
| `("released", id)` | `amount` |
| `("disputed", id)` | `reason: BytesN<32>` |
| `("resolved", id)` | `()`; the decision is not included |

### Errors

`AlreadyInitialized=1, EscrowNotFound=2, InvalidAmount=3, InvalidTimeout=4,
NotParty=5, AlreadySettled=6, NotDisputed=7, InvalidSplit=8,
InvalidArbiterConfig=9`.

## insurance-pool

`contracts/insurance-pool/src/lib.rs`: pooled premiums back oracle-granted
coverage; a committee approves claims.

### Storage

| Key | Storage | Value |
|---|---|---|
| `Asset` | instance | token `Address` |
| `CoverageRatioBps` | instance | `u32` |
| `TotalCoverage` | instance | `i128`, sum of active coverage as tracked by the contract |
| `Committee` | instance | `Vec<Address>` |
| `ApprovalThreshold` | instance | `u32` |
| `ClaimCount` | instance | `u64`, next claim id |
| `Coverage(project)` | persistent | `Coverage { status, amount, updated_at }` |
| `Claim(id)` | persistent | `Claim { project, victim, amount, evidence_hash, status, approvals, filed_at }` |
| `ClaimApproval(id, member)` | persistent | `bool`, one entry per approving member |
| `Admin`, `OracleMultisig` (+ pending) | instance | see shared |

Persistent entries get their TTL extended when written. `deposit_premium`,
`set_coverage`, `file_claim`, `approve_claim`, `reject_claim`, `payout` and the
committee functions bump the instance TTL.

### Entry points and auth

| Function | Auth | Checks / effects |
|---|---|---|
| `initialize(admin, oracle, asset, coverage_ratio_bps, committee, approval_threshold)` | none | `AlreadyInitialized`; oracle threshold valid (`InvalidOracleConfig`). `coverage_ratio_bps` and `approval_threshold` are not range-checked |
| `deposit_premium(from, project, amount)` | `from` | `amount > 0` (`InvalidAmount`); transfers to pool. `project` is only used as an event topic |
| `set_coverage(project, status, amount)` | oracle multisig | `amount >= 0`; solvency guard (below) → `CoverageExceedsSolvency`; non-`Active` status stores amount 0 |
| `file_claim(project, victim, amount, evidence_hash) -> u64` | `victim` | `amount > 0`; project coverage `Active` (`ProjectNotCovered`). Amount is not capped by the coverage amount |
| `approve_claim(id, member)` | `member` | committee member (`NotCommitteeMember`); claim `Filed` (`ClaimAlreadySettled`); a repeat approval by the same member is a no-op; at `approvals >= threshold` → `Approved` |
| `reject_claim(id, member)` | `member` | committee member; claim `Filed`; → `Rejected` (one member suffices) |
| `payout(id)` | **none** (permissionless) | `Approved` (`ClaimNotApproved`); project coverage still `Active` (`CoverageSuspended`); pool balance ≥ amount (`InsufficientPoolBalance`); → `PaidOut`, `TotalCoverage -= amount` (floored at 0), transfer to victim |
| `add_committee_member(member)` / `remove_committee_member(member)` | admin | `AlreadyCommitteeMember` / `MemberNotFound` |
| `get_coverage(project)` | none | default `{ None, 0, 0 }` |
| `get_claim(id)` | none | `ClaimNotFound` |
| `pool_balance()` | none | token balance of the contract |
| `propose_admin` / `accept_admin` / `propose_oracle` / `accept_oracle` | admin / none | shared timelock |

**Solvency guard** (`set_coverage`):
`new_total = TotalCoverage − previous.amount + (status == Active ? amount : 0)`.
If the new status is `Active`, it requires
`new_total <= pool_balance * coverage_ratio_bps / 10_000`. Approved-but-unpaid
claims are not subtracted from the balance (#3).

### Claim state machine

```mermaid
stateDiagram-v2
    [*] --> Filed: file_claim (victim, project coverage Active)
    Filed --> Approved: approve_claim (approvals >= threshold)
    Filed --> Rejected: reject_claim (any one member)
    Approved --> PaidOut: payout (coverage still Active)
    Approved --> Approved: payout fails with CoverageSuspended
    Rejected --> [*]
    PaidOut --> [*]
```

Coverage status: `None` (never set) → `Active` / `Suspended`, set only by
the oracle.

### Events

| Topics | Data |
|---|---|
| `("premium", project)` | `amount` |
| `("coverage", project)` | `(status, stored_amount)` |
| `("claim_filed", id)` | `(project, amount)` |
| `("claim_rejected", id)` | `member` |
| `("claim_paid", id)` | `amount` |
| `("committee_added",)` | `member` |
| `("committee_removed",)` | `member` |

`approve_claim` and `initialize` emit no event.

### Errors

`AlreadyInitialized=1, ProjectNotCovered=2, ClaimNotFound=3, InvalidAmount=4,
CoverageExceedsSolvency=5, NotCommitteeMember=6, ClaimNotApproved=7,
ClaimAlreadySettled=8, InsufficientPoolBalance=9, AlreadyCommitteeMember=10,
MemberNotFound=11, CoverageSuspended=12, InvalidOracleConfig=13`.

## registry-anchor

`contracts/registry-anchor/src/lib.rs`: append-only, oracle-only record of
confirmed fraud flags. Only hashes are on-chain; reports live off-chain.

### Storage

| Key | Storage | Value |
|---|---|---|
| `FlagCount` | instance | `u64`, next flag id |
| `Flag(id)` | persistent | `Flag { subject, record_hash, category, anchored_at, anchored_by: MultisigConfig }`, never modified after write |
| `SubjectFlags(subject)` | persistent | `Vec<u64>` of all flag ids for the subject, rewritten in full on each anchor (unbounded, #4) |
| `Supersession(id)` | persistent | `Supersession { reason_hash, superseded_at, superseded_by: MultisigConfig }` |
| `Admin`, `OracleMultisig` (+ pending) | instance | see shared |

### Entry points and auth

| Function | Auth | Checks / effects |
|---|---|---|
| `initialize(admin, oracle)` | none | `AlreadyInitialized`; `InvalidOracleConfig` |
| `anchor_flag(subject, record_hash, category) -> u64` | oracle multisig | `anchored_at` is the ledger timestamp (not caller-supplied); `anchored_by` snapshots the current oracle config; appends id to `SubjectFlags` |
| `supersede_flag(id, reason_hash) -> Supersession` | oracle multisig | `FlagNotFound`; `AlreadySuperseded`; original `Flag` untouched |
| `get_flag(id)` | none | `FlagNotFound` |
| `get_supersession(id) -> Option<Supersession>` | none | `FlagNotFound` if the flag doesn't exist |
| `get_flag_with_supersession(id) -> FlagWithSupersession` | none | `{ flag, supersession: SupersessionState::Live \| Superseded(Supersession) }` |
| `get_flags_for_subject(subject) -> Vec<u64>` | none | all ids, including superseded ones, no pagination |
| `propose_admin` / `accept_admin` / `propose_oracle` / `accept_oracle` | admin / none | shared timelock |

`FlagCategory`: `Scam, RugPull, Phishing, FakeTeam, Other`.

### Events

| Topics | Data |
|---|---|
| `("flagged", subject)` | `flag_id` |
| `("flag_superseded",)` | `(flag_id, superseded_at)` |

### Errors

`AlreadyInitialized=1, FlagNotFound=2, AlreadySuperseded=3, InvalidOracleConfig=4`.

## Admin, upgrade and initialization model

- **Initialization:** each contract is deployed first and initialized in a
  separate `initialize` call that requires **no auth**. `scripts/deploy.sh`
  deploys without initializing, so whoever calls `initialize` first sets the
  admin and oracle. Initialize immediately after deploying (ideally in the same
  workflow) and verify the stored roles.
- **Admin:** a single `Address`, rotated only through the 48h propose/accept
  timelock. In **escrow** the admin has no other power. In **insurance-pool**
  the admin manages the committee and proposes oracle rotations. In
  **registry-anchor** the admin proposes oracle rotations.
- **Oracle:** a `MultisigConfig` (insurance-pool, registry-anchor), rotated
  through the 48h timelock.
- **Upgrades:** no contract exposes an upgrade entrypoint
  (`update_current_contract_wasm` is never called). Deployed code is immutable;
  a fix means deploying a new contract and migrating.
- **Pause:** there is no pause or circuit breaker (#9).

## Known limitations

These are the current behaviour of the code, called out so nobody relies on
guarantees the contracts don't give. Fixes are tracked as issues.

- No pause/circuit breaker (#9); no upgrade path; unauthenticated `initialize`.
- Multisig checks the **first** `threshold` signers, not any M of N, and
  doesn't reject duplicate signers.
- Escrow parties aren't checked for distinctness (#2).
- Solvency guard ignores approved-but-unpaid claims (#3). `payout` reduces
  `TotalCoverage` without changing the project's `Coverage.amount`, so the two
  can diverge. Claim amounts aren't capped by coverage.
- `get_flags_for_subject` is unbounded (#4).
- TTL constants not validated against network rent (#5); getters don't extend
  TTL.
- Deprecated event API (#8); `approve_claim` emits no event; `resolved` omits
  the decision.
- No cross-contract integration tests yet (#7).
