<p align="center">
  <img src=".github/assets/banner.svg" alt="LabQuorum" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml">
    <img src="https://github.com/Labquorum/labquorum-contracts/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <img src="https://img.shields.io/badge/soroban--sdk-30.0.0-blue" alt="soroban-sdk 30.0.0" />
  <img src="https://img.shields.io/badge/rust-1.99-orange" alt="rust 1.99" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-green" alt="Apache 2.0" />
  <img src="https://img.shields.io/badge/tests-42%20passing-brightgreen" alt="42 tests passing" />
</p>

# LabQuorum — Contracts | [Live App](https://labquorum.vercel.app) | [Documentation](https://labquorum.github.io/labquorum-web/)

> **Live on Stellar Testnet (v0.7.0, upgraded in place from v0.6.0):** [BountyEscrow](https://stellar.expert/explorer/testnet/contract/CDDPEMFUP3QHVC4BIDU4MUOYDBNVWFWB3WXXKZVL4TCW7DILOIE46M5F) · [ReviewerRegistry](https://stellar.expert/explorer/testnet/contract/CC4DB2LV2Q3NDIGS5H2TELJUCEJX7BFU6R7YHTLUXWTGEBIZEKKOP5U3) · [ReplicationRegistry](https://stellar.expert/explorer/testnet/contract/CC65YGOBLMTOFTGAHXGYYCQ2JHA2QOFNAD6SELHPTBYHVXRLYPVHNYT2) · [TestFaucet](https://stellar.expert/explorer/testnet/contract/CBTREP3ED7UVH2FT74QFOYC6I6LRZGECCTJFX3XRJZGUIVTPAGOPDAZR) · [Seeded Settlement TX](https://stellar.expert/explorer/testnet/tx/bc584de0c5e297c0d3a01237ec782b41c35f1a0df4f126fedf53b74db8d8304d)

Soroban smart contracts for **LabQuorum**, an open-science and curriculum replication bounty protocol on Stellar.

University departments, research labs, and open-courseware authors lock USDC bounties against SHA-256 commits of published code, datasets, or lab manuals. Independent student researchers stake a refundable 10% anti-sybil bond to claim a replication window and submit a content-addressed verification report. Accredited domain reviewers cast signed verdicts (`Reproduced`, `FailedToReproduce`, `Inconclusive`); once M-of-N quorum consensus is reached, `bounty_escrow` atomically pays the replicator, splits the reviewer fee pool across concurring voters, returns the bond, and mints a permanent certificate on `replication_registry`.

**No PII or raw datasets touch the ledger.** Contracts store 32-byte SHA-256 commitments, coarse domain symbols (`CS_SYS`, `STEM`, `BIOMED`, `ECON`, `OER`), and public report URIs.

## Deployed Testnet Contracts

| Contract | Role | Testnet Contract ID | Explorer |
|---|---|---|---|
| `reviewer_registry` | Accredited domain reviewers, stewards & params | `CC4DB2LV2Q3NDIGS5H2TELJUCEJX7BFU6R7YHTLUXWTGEBIZEKKOP5U3` | [View](https://stellar.expert/explorer/testnet/contract/CC4DB2LV2Q3NDIGS5H2TELJUCEJX7BFU6R7YHTLUXWTGEBIZEKKOP5U3) |
| `replication_registry` | Immutable replication certificates indexed by SHA-256 | `CC65YGOBLMTOFTGAHXGYYCQ2JHA2QOFNAD6SELHPTBYHVXRLYPVHNYT2` | [View](https://stellar.expert/explorer/testnet/contract/CC65YGOBLMTOFTGAHXGYYCQ2JHA2QOFNAD6SELHPTBYHVXRLYPVHNYT2) |
| `bounty_escrow` | USDC escrow, claim bonds, M-of-N quorum settlement | `CDDPEMFUP3QHVC4BIDU4MUOYDBNVWFWB3WXXKZVL4TCW7DILOIE46M5F` | [View](https://stellar.expert/explorer/testnet/contract/CDDPEMFUP3QHVC4BIDU4MUOYDBNVWFWB3WXXKZVL4TCW7DILOIE46M5F) |
| `test_faucet` | SEP-41 test USDC with 100 USDC / 24h faucet drip | `CBTREP3ED7UVH2FT74QFOYC6I6LRZGECCTJFX3XRJZGUIVTPAGOPDAZR` | [View](https://stellar.expert/explorer/testnet/contract/CBTREP3ED7UVH2FT74QFOYC6I6LRZGECCTJFX3XRJZGUIVTPAGOPDAZR) |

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

v0.7.0 shipped this way: all four contracts were upgraded in place on Testnet and `./scripts/verify-testnet.sh` confirmed the seeded bounties, certificate and challenge survived.

### Challenge bonds (v0.7.0)

The admin can require challengers to lock a bond with `set_challenge_bond(token, amount)` (`0` disables it). The bond is snapshotted per challenge when it opens. When the challenge is resolved, the bond is **refunded** if it is upheld and **paid to the certificate's replicator** if it is rejected, and `challenge_bond_settled` records the payout. Testnet requires 5 test USDC per challenge; a rejected bonded challenge paid the replicator in [this transaction](https://stellar.expert/explorer/testnet/tx/9ea8f6be1efeeabd65f9ff78055b843d68f71b5c15c36de0b8455d09e0cfa01e).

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


## Documentation
- [Contract Error Reference](docs/errors.md)
