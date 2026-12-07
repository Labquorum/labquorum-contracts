#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"

REVIEWER_REGISTRY_ID="${REVIEWER_REGISTRY_CONTRACT_ID:-CCMLTSBQC7VM5HSCSBBWTXAKGTW6O4PVYLIZCUTOQF3QF2C32PRTG2OY}"
REPLICATION_REGISTRY_ID="${REPLICATION_REGISTRY_CONTRACT_ID:-CBU7WG3JMWI2FZCAMULLCVINWCKJC2KV4ANKNFY3MPVRFJZTPABNJXRR}"
BOUNTY_ESCROW_ID="${BOUNTY_ESCROW_CONTRACT_ID:-CC6NKALATRV6SQKC57JPBLIH2OZSY6YZ63X3BJJWPNVJCXE27FQJ3R3S}"

echo "Checking reviewer_registry.reviewer_count..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- reviewer_count

echo "Checking replication_registry.cert_count..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- cert_count

echo "Checking bounty_escrow.bounty_count..."
stellar contract invoke --id "$BOUNTY_ESCROW_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- bounty_count

echo "Fetching seeded Certificate #1..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- get_certificate --cert_id 1

echo "All Testnet read checks passed."
