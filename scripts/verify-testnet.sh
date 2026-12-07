#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"

REVIEWER_REGISTRY_ID="${REVIEWER_REGISTRY_CONTRACT_ID:-CCW35QEFNFZPGA2LY4J5DJWEN2TSSS5CEXFD7ETS5GHXUX7C6OCUCBFC}"
REPLICATION_REGISTRY_ID="${REPLICATION_REGISTRY_CONTRACT_ID:-CDXVFILDZK4NHW2HPX62YOSYUQVQNXOIFZHRJIUMEFWGA2LHRT5N4JWC}"
BOUNTY_ESCROW_ID="${BOUNTY_ESCROW_CONTRACT_ID:-CD2WQTZ7J5A6NP4PHKCO3OC7BDFFHXMT537XJRWB7M2LP3OLCRAVR6ZZ}"

echo "Checking reviewer_registry.reviewer_count..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- reviewer_count

echo "Checking replication_registry.cert_count..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- cert_count

echo "Checking bounty_escrow.bounty_count..."
stellar contract invoke --id "$BOUNTY_ESCROW_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- bounty_count

echo "Fetching seeded Certificate #1..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- get_certificate --cert_id 1

echo "All Testnet read checks passed."
