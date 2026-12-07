#!/usr/bin/env bash
# Upgrade deployed LabQuorum contracts in place (contract IDs and storage are preserved).
#
# Usage: ./scripts/upgrade-testnet.sh [contract ...]
#   contract: reviewer_registry | replication_registry | bounty_escrow | test_faucet
#   (default: all four). Contract IDs are read from deployments/testnet.json.
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
IDENTITY="${STELLAR_IDENTITY:-labquorum-deployer}"
MANIFEST="${MANIFEST:-deployments/testnet.json}"

declare -A JSON_KEY=(
  [reviewer_registry]=reviewerRegistry
  [replication_registry]=replicationRegistry
  [bounty_escrow]=bountyEscrow
  [test_faucet]=testFaucet
)

TARGETS=("$@")
if [ ${#TARGETS[@]} -eq 0 ]; then
  TARGETS=(reviewer_registry replication_registry bounty_escrow test_faucet)
fi

stellar contract build

for name in "${TARGETS[@]}"; do
  key="${JSON_KEY[$name]:-}"
  if [ -z "$key" ]; then
    echo "Unknown contract '$name'" >&2
    exit 1
  fi
  id="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['contracts'][sys.argv[2]])" "$MANIFEST" "$key")"
  wasm="target/wasm32v1-none/release/${name}.wasm"

  before="$(stellar contract invoke --id "$id" --source "$IDENTITY" --network "$NETWORK" --send=no -- version 2>/dev/null || echo '"pre-0.6.0"')"
  echo "Uploading $wasm..."
  hash="$(stellar contract upload --wasm "$wasm" --source "$IDENTITY" --network "$NETWORK")"
  echo "Upgrading $name ($id) to WASM $hash..."
  stellar contract invoke --id "$id" --source "$IDENTITY" --network "$NETWORK" -- \
    upgrade --new_wasm_hash "$hash" >/dev/null
  after="$(stellar contract invoke --id "$id" --source "$IDENTITY" --network "$NETWORK" --send=no -- version)"
  echo "$name: $before -> $after"
done

echo "Upgrade complete. Run ./scripts/verify-testnet.sh to confirm state survived."
