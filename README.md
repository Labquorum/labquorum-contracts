<p align="center">
  <a href="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml">
    <img src="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <img src="https://img.shields.io/badge/soroban--sdk-30.0.0-blue" alt="soroban-sdk 30.0.0" />
  <img src="https://img.shields.io/badge/rust-1.99-orange" alt="rust 1.99" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-green" alt="Apache 2.0" />
  <img src="https://img.shields.io/badge/tests-39%20passing-brightgreen" alt="39 tests passing" />
</p>

# LabQuorum — Contracts | [Documentation](https://labquorum.github.io/labquorum-web/)

> **Live on Stellar Testnet (v0.5.0):** [BountyEscrow](https://stellar.expert/explorer/testnet/contract/CD2WQTZ7J5A6NP4PHKCO3OC7BDFFHXMT537XJRWB7M2LP3OLCRAVR6ZZ) · [ReviewerRegistry](https://stellar.expert/explorer/testnet/contract/CCW35QEFNFZPGA2LY4J5DJWEN2TSSS5CEXFD7ETS5GHXUX7C6OCUCBFC) · [ReplicationRegistry](https://stellar.expert/explorer/testnet/contract/CDXVFILDZK4NHW2HPX62YOSYUQVQNXOIFZHRJIUMEFWGA2LHRT5N4JWC) · [TestFaucet](https://stellar.expert/explorer/testnet/contract/CDI27GKE6V2BARDWUURG7L3S4HDAR4L2EDHHTXC2FGQUCSUTHCALFFNQ) · [Seeded Settlement TX](https://stellar.expert/explorer/testnet/tx/aede308010eca49048b295c414208fff401d6cc7efb67a9926d20fa296af30ef)

Soroban smart contracts for **LabQuorum**, an open-science and curriculum replication bounty protocol on Stellar.

University departments, research labs, and open-courseware authors lock USDC bounties against SHA-256 commits of published code, datasets, or lab manuals. Independent student researchers stake a refundable 10% anti-sybil bond to claim a replication window and submit a content-addressed verification report. Accredited domain reviewers cast signed verdicts (`Reproduced`, `FailedToReproduce`, `Inconclusive`); once M-of-N quorum consensus is reached, `bounty_escrow` atomically pays the replicator, splits the reviewer fee pool across concurring voters, returns the bond, and mints a permanent certificate on `replication_registry`.

**No PII or raw datasets touch the ledger.** Contracts store 32-byte SHA-256 commitments, coarse domain symbols (`CS_SYS`, `STEM`, `BIOMED`, `ECON`, `OER`), and public report URIs.

## Deployed Testnet Contracts

| Contract | Role | Testnet Contract ID | Explorer |
|---|---|---|---|
| `reviewer_registry` | Accredited domain reviewers, stewards & params | `CCW35QEFNFZPGA2LY4J5DJWEN2TSSS5CEXFD7ETS5GHXUX7C6OCUCBFC` | [View](https://stellar.expert/explorer/testnet/contract/CCW35QEFNFZPGA2LY4J5DJWEN2TSSS5CEXFD7ETS5GHXUX7C6OCUCBFC) |
| `replication_registry` | Immutable replication certificates indexed by SHA-256 | `CDXVFILDZK4NHW2HPX62YOSYUQVQNXOIFZHRJIUMEFWGA2LHRT5N4JWC` | [View](https://stellar.expert/explorer/testnet/contract/CDXVFILDZK4NHW2HPX62YOSYUQVQNXOIFZHRJIUMEFWGA2LHRT5N4JWC) |
| `bounty_escrow` | USDC escrow, claim bonds, M-of-N quorum settlement | `CD2WQTZ7J5A6NP4PHKCO3OC7BDFFHXMT537XJRWB7M2LP3OLCRAVR6ZZ` | [View](https://stellar.expert/explorer/testnet/contract/CD2WQTZ7J5A6NP4PHKCO3OC7BDFFHXMT537XJRWB7M2LP3OLCRAVR6ZZ) |
| `test_faucet` | SEP-41 test USDC with 100 USDC / 24h faucet drip | `CDI27GKE6V2BARDWUURG7L3S4HDAR4L2EDHHTXC2FGQUCSUTHCALFFNQ` | [View](https://stellar.expert/explorer/testnet/contract/CDI27GKE6V2BARDWUURG7L3S4HDAR4L2EDHHTXC2FGQUCSUTHCALFFNQ) |

## Quick Start

```bash
cargo test --workspace
stellar contract build
```

Deploy your own Testnet instance in dependency order:

```bash
./scripts/deploy-testnet.sh
```

From v0.6.0 every contract exposes an admin-only `upgrade(new_wasm_hash)` and a `version()` read, so new releases ship **in place** — contract IDs and on-chain state are preserved:

```bash
./scripts/upgrade-testnet.sh                       # all four contracts
./scripts/upgrade-testnet.sh replication_registry  # or just one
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
