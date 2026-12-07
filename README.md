<p align="center">
  <a href="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml">
    <img src="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <img src="https://img.shields.io/badge/soroban--sdk-30.0.0-blue" alt="soroban-sdk 30.0.0" />
  <img src="https://img.shields.io/badge/rust-1.99-orange" alt="rust 1.99" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-green" alt="Apache 2.0" />
  <img src="https://img.shields.io/badge/tests-30%20passing-brightgreen" alt="30 tests passing" />
</p>

# LabQuorum — Contracts | [Documentation](https://labquorum.github.io/labquorum-web/)

> **Live on Stellar Testnet (v0.2.0):** [BountyEscrow](https://stellar.expert/explorer/testnet/contract/CDOM3BBCQ3PAODJLF77S4D2VUCYPWKS5LJ47ERNH7CB65KX7RHZZNNLT) · [ReviewerRegistry](https://stellar.expert/explorer/testnet/contract/CB5K73PKOA7ODCNP53PS64ME5R4VFKILT577IKTNNKSQRP344AFHWOCF) · [ReplicationRegistry](https://stellar.expert/explorer/testnet/contract/CDAP3W3VQTTBBPE5VIS3POKPBPHALF26KYJUPCCBPRNXBLQHT5GHHFDV) · [TestFaucet](https://stellar.expert/explorer/testnet/contract/CALUO3SDSOKJVAJXOIU2F4RUB74GXRU427RKNIOCZHADWE3EDJPGHEGX) · [Seeded Settlement TX](https://stellar.expert/explorer/testnet/tx/17f7d3e1bbe90748f563da5a659a2f65df8ba304e064ba295e8c77e2df598367)

Soroban smart contracts for **LabQuorum**, an open-science and curriculum replication bounty protocol on Stellar.

University departments, research labs, and open-courseware authors lock USDC bounties against SHA-256 commits of published code, datasets, or lab manuals. Independent student researchers stake a refundable 10% anti-sybil bond to claim a replication window and submit a content-addressed verification report. Accredited domain reviewers cast signed verdicts (`Reproduced`, `FailedToReproduce`, `Inconclusive`); once M-of-N quorum consensus is reached, `bounty_escrow` atomically pays the replicator, splits the reviewer fee pool across concurring voters, returns the bond, and mints a permanent certificate on `replication_registry`.

**No PII or raw datasets touch the ledger.** Contracts store 32-byte SHA-256 commitments, coarse domain symbols (`CS_SYS`, `STEM`, `BIOMED`, `ECON`, `OER`), and public report URIs.

## Deployed Testnet Contracts

| Contract | Role | Testnet Contract ID | Explorer |
|---|---|---|---|
| `reviewer_registry` | Accredited domain reviewers, stewards & params | `CB5K73PKOA7ODCNP53PS64ME5R4VFKILT577IKTNNKSQRP344AFHWOCF` | [View](https://stellar.expert/explorer/testnet/contract/CB5K73PKOA7ODCNP53PS64ME5R4VFKILT577IKTNNKSQRP344AFHWOCF) |
| `replication_registry` | Immutable replication certificates indexed by SHA-256 | `CDAP3W3VQTTBBPE5VIS3POKPBPHALF26KYJUPCCBPRNXBLQHT5GHHFDV` | [View](https://stellar.expert/explorer/testnet/contract/CDAP3W3VQTTBBPE5VIS3POKPBPHALF26KYJUPCCBPRNXBLQHT5GHHFDV) |
| `bounty_escrow` | USDC escrow, claim bonds, M-of-N quorum settlement | `CDOM3BBCQ3PAODJLF77S4D2VUCYPWKS5LJ47ERNH7CB65KX7RHZZNNLT` | [View](https://stellar.expert/explorer/testnet/contract/CDOM3BBCQ3PAODJLF77S4D2VUCYPWKS5LJ47ERNH7CB65KX7RHZZNNLT) |
| `test_faucet` | SEP-41 test USDC with 100 USDC / 24h faucet drip | `CALUO3SDSOKJVAJXOIU2F4RUB74GXRU427RKNIOCZHADWE3EDJPGHEGX` | [View](https://stellar.expert/explorer/testnet/contract/CALUO3SDSOKJVAJXOIU2F4RUB74GXRU427RKNIOCZHADWE3EDJPGHEGX) |

## Quick Start

```bash
cargo test --workspace
stellar contract build
```

Deploy your own Testnet instance in dependency order:

```bash
./scripts/deploy-testnet.sh
```

## Related Repositories

- [`labquorum-indexer`](https://github.com/Labquorum/labquorum-indexer) — Go Soroban RPC event indexer, PostgreSQL store, and REST API
- [`labquorum-web`](https://github.com/Labquorum/labquorum-web) — TypeScript SDK (`@labquorum/sdk`), Next.js app, and documentation site

## Maintainers

| Maintainer | GitHub | Role |
|---|---|---|
| Maintainer | [@smog123](https://github.com/smog123) | Protocol & Soroban Contracts |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

<a href="https://github.com/Labquorum/labquorum-contracts/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Labquorum/labquorum-contracts" alt="Contributors" />
</a>
