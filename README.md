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

> **Live on Stellar Testnet (v0.4.0):** [BountyEscrow](https://stellar.expert/explorer/testnet/contract/CC6NKALATRV6SQKC57JPBLIH2OZSY6YZ63X3BJJWPNVJCXE27FQJ3R3S) · [ReviewerRegistry](https://stellar.expert/explorer/testnet/contract/CCMLTSBQC7VM5HSCSBBWTXAKGTW6O4PVYLIZCUTOQF3QF2C32PRTG2OY) · [ReplicationRegistry](https://stellar.expert/explorer/testnet/contract/CBU7WG3JMWI2FZCAMULLCVINWCKJC2KV4ANKNFY3MPVRFJZTPABNJXRR) · [TestFaucet](https://stellar.expert/explorer/testnet/contract/CCNQRNGWP7H3KSYOLVPEMOITD6BAC3SKVGJWF3UVW4RLL5WPSZ7Q2W3X) · [Seeded Settlement TX](https://stellar.expert/explorer/testnet/tx/23cd89c8115d4636a9344f185896369d7c90117499b89aca7c1afc68b9985a11)

Soroban smart contracts for **LabQuorum**, an open-science and curriculum replication bounty protocol on Stellar.

University departments, research labs, and open-courseware authors lock USDC bounties against SHA-256 commits of published code, datasets, or lab manuals. Independent student researchers stake a refundable 10% anti-sybil bond to claim a replication window and submit a content-addressed verification report. Accredited domain reviewers cast signed verdicts (`Reproduced`, `FailedToReproduce`, `Inconclusive`); once M-of-N quorum consensus is reached, `bounty_escrow` atomically pays the replicator, splits the reviewer fee pool across concurring voters, returns the bond, and mints a permanent certificate on `replication_registry`.

**No PII or raw datasets touch the ledger.** Contracts store 32-byte SHA-256 commitments, coarse domain symbols (`CS_SYS`, `STEM`, `BIOMED`, `ECON`, `OER`), and public report URIs.

## Deployed Testnet Contracts

| Contract | Role | Testnet Contract ID | Explorer |
|---|---|---|---|
| `reviewer_registry` | Accredited domain reviewers, stewards & params | `CCMLTSBQC7VM5HSCSBBWTXAKGTW6O4PVYLIZCUTOQF3QF2C32PRTG2OY` | [View](https://stellar.expert/explorer/testnet/contract/CCMLTSBQC7VM5HSCSBBWTXAKGTW6O4PVYLIZCUTOQF3QF2C32PRTG2OY) |
| `replication_registry` | Immutable replication certificates indexed by SHA-256 | `CBU7WG3JMWI2FZCAMULLCVINWCKJC2KV4ANKNFY3MPVRFJZTPABNJXRR` | [View](https://stellar.expert/explorer/testnet/contract/CBU7WG3JMWI2FZCAMULLCVINWCKJC2KV4ANKNFY3MPVRFJZTPABNJXRR) |
| `bounty_escrow` | USDC escrow, claim bonds, M-of-N quorum settlement | `CC6NKALATRV6SQKC57JPBLIH2OZSY6YZ63X3BJJWPNVJCXE27FQJ3R3S` | [View](https://stellar.expert/explorer/testnet/contract/CC6NKALATRV6SQKC57JPBLIH2OZSY6YZ63X3BJJWPNVJCXE27FQJ3R3S) |
| `test_faucet` | SEP-41 test USDC with 100 USDC / 24h faucet drip | `CCNQRNGWP7H3KSYOLVPEMOITD6BAC3SKVGJWF3UVW4RLL5WPSZ7Q2W3X` | [View](https://stellar.expert/explorer/testnet/contract/CCNQRNGWP7H3KSYOLVPEMOITD6BAC3SKVGJWF3UVW4RLL5WPSZ7Q2W3X) |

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
