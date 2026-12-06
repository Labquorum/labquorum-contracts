<p align="center">
  <a href="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml">
    <img src="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <img src="https://img.shields.io/badge/soroban--sdk-30.0.0-blue" alt="soroban-sdk 30.0.0" />
  <img src="https://img.shields.io/badge/rust-1.99-orange" alt="rust 1.99" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-green" alt="Apache 2.0" />
  <img src="https://img.shields.io/badge/tests-10%20passing-brightgreen" alt="10 tests passing" />
</p>

# LabQuorum — Contracts | [Documentation](https://labquorum.github.io/labquorum-web/)

> **Live on Stellar Testnet:** [BountyEscrow](https://stellar.expert/explorer/testnet/contract/CDO3F56WITCUE4OQR7FHC6JVDTCZWRMXFBY5GFLVUV3ONAAXG7DUBT34) · [ReviewerRegistry](https://stellar.expert/explorer/testnet/contract/CATCMBLXKXIOHGXTG3MPKCYT5UZGDRJFTBWQA6FWS74ZGCE7JRSJDOIB) · [ReplicationRegistry](https://stellar.expert/explorer/testnet/contract/CAWDL3YP6A5XTZMYBXZ7LUZG7URL3SSEZ57UHB2CUQLP6MRUNMN7KWX2) · [TestFaucet](https://stellar.expert/explorer/testnet/contract/CBXWVKT7XAEPVTUX23QG7Z6H75G4QBXRDDXUBJQW3SDZ7X4XW63JO2TX)

Soroban smart contracts for **LabQuorum**, an open-science and curriculum replication bounty protocol on Stellar.

University departments, research labs, and open-courseware authors lock USDC bounties against SHA-256 commits of published code, datasets, or lab manuals. Independent student researchers stake a refundable 10% anti-sybil bond to claim a replication window and submit a content-addressed verification report. Accredited domain reviewers cast signed verdicts (`Reproduced`, `FailedToReproduce`, `Inconclusive`); once M-of-N quorum consensus is reached, `bounty_escrow` atomically pays the replicator, splits the reviewer fee pool across concurring voters, returns the bond, and mints a permanent certificate on `replication_registry`.

**No PII or raw datasets touch the ledger.** Contracts store 32-byte SHA-256 commitments, coarse domain symbols (`CS_SYS`, `STEM`, `BIOMED`, `ECON`, `OER`), and public report URIs.

## Deployed Testnet Contracts

| Contract | Role | Testnet Contract ID | Explorer |
|---|---|---|---|
| `reviewer_registry` | Accredited domain reviewers & protocol params | `CATCMBLXKXIOHGXTG3MPKCYT5UZGDRJFTBWQA6FWS74ZGCE7JRSJDOIB` | [View](https://stellar.expert/explorer/testnet/contract/CATCMBLXKXIOHGXTG3MPKCYT5UZGDRJFTBWQA6FWS74ZGCE7JRSJDOIB) |
| `replication_registry` | Immutable replication certificates indexed by SHA-256 | `CAWDL3YP6A5XTZMYBXZ7LUZG7URL3SSEZ57UHB2CUQLP6MRUNMN7KWX2` | [View](https://stellar.expert/explorer/testnet/contract/CAWDL3YP6A5XTZMYBXZ7LUZG7URL3SSEZ57UHB2CUQLP6MRUNMN7KWX2) |
| `bounty_escrow` | USDC escrow, claim bonds, M-of-N quorum settlement | `CDO3F56WITCUE4OQR7FHC6JVDTCZWRMXFBY5GFLVUV3ONAAXG7DUBT34` | [View](https://stellar.expert/explorer/testnet/contract/CDO3F56WITCUE4OQR7FHC6JVDTCZWRMXFBY5GFLVUV3ONAAXG7DUBT34) |
| `test_faucet` | SEP-41 test USDC with 100 USDC / 24h faucet drip | `CBXWVKT7XAEPVTUX23QG7Z6H75G4QBXRDDXUBJQW3SDZ7X4XW63JO2TX` | [View](https://stellar.expert/explorer/testnet/contract/CBXWVKT7XAEPVTUX23QG7Z6H75G4QBXRDDXUBJQW3SDZ7X4XW63JO2TX) |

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
