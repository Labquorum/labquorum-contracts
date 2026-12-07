#!/usr/bin/env bash
set -euo pipefail

# Keeper sweep helper for BountyEscrow.batch_expire_bounties (max 20 bounty IDs per call).
# Usage: ./scripts/expire-stale.sh 1 2 3

if [ "$#" -lt 1 ]; then
  echo "Usage: $0 <bounty_id> [bounty_id ... up to 20]" >&2
  exit 1
fi

if [ "$#" -gt 20 ]; then
  echo "Error: batch_expire_bounties supports at most 20 bounty IDs per call." >&2
  exit 1
fi

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"
BOUNTY_ESCROW_ID="${BOUNTY_ESCROW_CONTRACT_ID:-CD2WQTZ7J5A6NP4PHKCO3OC7BDFFHXMT537XJRWB7M2LP3OLCRAVR6ZZ}"

CALLER_ADDR="${CALLER_ADDRESS:-$(stellar keys address "$SOURCE_KEY")}"

JSON_IDS="["
FIRST=1
for id in "$@"; do
  if ! [[ "$id" =~ ^[0-9]+$ ]]; then
    echo "Error: invalid bounty ID '$id'" >&2
    exit 1
  fi
  if [ "$FIRST" -eq 0 ]; then
    JSON_IDS+=","
  fi
  JSON_IDS+="\"$id\""
  FIRST=0
done
JSON_IDS+="]"

echo "Sweeping expired bounties $JSON_IDS on $NETWORK using $BOUNTY_ESCROW_ID..."
stellar contract invoke \
  --id "$BOUNTY_ESCROW_ID" \
  --source "$SOURCE_KEY" \
  --network "$NETWORK" \
  -- batch_expire_bounties \
  --caller "$CALLER_ADDR" \
  --bounty_ids "$JSON_IDS"
