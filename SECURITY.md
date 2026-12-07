# Security Policy

> **Status: pre-audit, testnet only.** These contracts have **not** been audited
> and are **not** deployed to Stellar mainnet. Do not use them to hold real
> value. See [`docs/mainnet-readiness.md`](docs/mainnet-readiness.md) for the
> gates that must be met before any mainnet deployment.

## Reporting a vulnerability

Please report vulnerabilities **privately**. Do not open a public issue,
discussion or pull request for a security problem.

- **Primary channel:** [GitHub Security Advisories for Astraguard/Contracts](https://github.com/Astraguard/Contracts/security/advisories/new)
- **Fallback:** `security@astraguard.io`

Include:

- the contract and function (e.g. `insurance-pool::payout`) and the commit SHA;
- what an attacker can do and under which preconditions (who must sign what);
- ideally a failing test using soroban-sdk `testutils` (`Env::default()`,
  explicit auths, contracts registered in-test) that demonstrates the issue.

Never include secret keys (`S...`), seed phrases or `stellar keys` identity
files in a report.

## Response process

- **Initial response:** within 48 hours.
- **Status updates:** at least every 5 business days until resolution.
- **Disclosure:** coordinated with the reporter after a fix is merged (and,
  once anything is deployed, after the fix is deployed).

## Scope

In scope: everything in this repository, in particular

- `contracts/escrow`: fund custody, `release` / `dispute` / `resolve`, split
  arithmetic, arbiter multisig enforcement;
- `contracts/insurance-pool`: premiums, coverage and the solvency guard,
  claim approval/rejection, `payout`, committee and oracle management;
- `contracts/registry-anchor`: oracle-only flag anchoring and supersession,
  integrity and ordering of the flag record;
- `contracts/shared` (`astraguard-shared`): `MultisigConfig` auth, admin and
  oracle timelocks, TTL helpers, event publishing;
- `scripts/` and `.github/workflows/` where they could leak secrets or deploy
  unintended code.

Examples of what we especially want to hear about: authorisation bypass,
funds that can be moved or locked by the wrong party, solvency-accounting
errors, storage entries that can expire or be overwritten unexpectedly, and
ways to forge, backdate or erase registry flags.

## Out of scope

- The off-chain services (trust scoring, oracle signer service, indexer, API):
  report to [Astraguard/Backend](https://github.com/Astraguard/Backend/security/advisories/new).
- The dashboard, browser extension and widgets: report to
  [Astraguard/Frontend](https://github.com/Astraguard/Frontend/security/advisories/new).
- Vulnerabilities in the Stellar network, Soroban host, `soroban-sdk` or
  `stellar-cli` themselves: report upstream to the Stellar Development
  Foundation.
- Issues already tracked publicly in this repository's issues, and gaps listed
  under "Known limitations" in [`ARCHITECTURE.md`](ARCHITECTURE.md).
- Testnet-only operational issues (e.g. a testnet deployment being reset).

## Supported versions

Only the `main` branch is supported. There are no releases yet.
