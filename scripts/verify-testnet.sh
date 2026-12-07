#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"
MANIFEST="${MANIFEST:-deployments/testnet.json}"

# Load deployment IDs from manifest
REVIEWER_REGISTRY_ID="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['contracts']['reviewerRegistry'])" "$MANIFEST")"
REPLICATION_REGISTRY_ID="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['contracts']['replicationRegistry'])" "$MANIFEST")"
BOUNTY_ESCROW_ID="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['contracts']['bountyEscrow'])" "$MANIFEST")"
TEST_FAUCET_ID="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['contracts']['testFaucet'])" "$MANIFEST")"

EXPECTED_VERSION="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['version'])" "$MANIFEST")"

check_version() {
  local name="$1"
  local id="$2"
  echo "Checking $name version..."
  local version
  version=$(stellar contract invoke --id "$id" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- version | tr -d '"')
  echo "  $name: $version"
  if [ "$version" != "$EXPECTED_VERSION" ]; then
    echo "ERROR: $name version mismatch (expected $EXPECTED_VERSION, got $version)" >&2
    exit 1
  fi
}

# 1. Verify versions
check_version "reviewer_registry" "$REVIEWER_REGISTRY_ID"
check_version "replication_registry" "$REPLICATION_REGISTRY_ID"
check_version "bounty_escrow" "$BOUNTY_ESCROW_ID"
check_version "test_faucet" "$TEST_FAUCET_ID"

# 2. Check challenge bond
echo "Checking replication_registry.get_challenge_bond..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- get_challenge_bond

# 3. Existing functional checks
echo "Checking reviewer_registry.reviewer_count..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- reviewer_count

echo "Checking replication_registry.cert_count..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- cert_count

echo "Checking bounty_escrow.bounty_count..."
stellar contract invoke --id "$BOUNTY_ESCROW_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- bounty_count

echo "Fetching seeded Certificate #1..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$SOURCE_KEY" --network "$NETWORK" --send=no -- get_certificate --cert_id 1

echo "All Testnet read checks passed (versions and functional state verified)."
