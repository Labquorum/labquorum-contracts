#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"

REVIEWER_REGISTRY_ID="${REVIEWER_REGISTRY_CONTRACT_ID:-CB5K73PKOA7ODCNP53PS64ME5R4VFKILT577IKTNNKSQRP344AFHWOCF}"
REPLICATION_REGISTRY_ID="${REPLICATION_REGISTRY_CONTRACT_ID:-CDAP3W3VQTTBBPE5VIS3POKPBPHALF26KYJUPCCBPRNXBLQHT5GHHFDV}"
BOUNTY_ESCROW_ID="${BOUNTY_ESCROW_CONTRACT_ID:-CDOM3BBCQ3PAODJLF77S4D2VUCYPWKS5LJ47ERNH7CB65KX7RHZZNNLT}"

echo "Checking reviewer_registry.reviewer_count..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- reviewer_count

echo "Checking replication_registry.cert_count..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- cert_count

echo "Checking bounty_escrow.bounty_count..."
stellar contract invoke --id "$BOUNTY_ESCROW_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- bounty_count

echo "Fetching seeded Certificate #1..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- get_certificate --cert_id 1

echo "All Testnet read checks passed."
