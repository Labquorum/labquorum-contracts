#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"
BOUNTY_ESCROW_ID="${BOUNTY_ESCROW_CONTRACT_ID:-CDOM3BBCQ3PAODJLF77S4D2VUCYPWKS5LJ47ERNH7CB65KX7RHZZNNLT}"

if [ "$#" -eq 0 ]; then
    echo "Usage: $0 <bounty_id_1> [bounty_id_2] ..."
    exit 1
fi

# Fetch the public key for the caller argument
CALLER_ADDR=$(stellar keys address "$SOURCE_KEY")

# Format arguments as a JSON array for Soroban CLI
IDS_JSON="["
for id in "$@"; do
    IDS_JSON="${IDS_JSON}${id},"
done
IDS_JSON="${IDS_JSON%,}]"

echo "Sweeping expired bounties: $IDS_JSON as $CALLER_ADDR"

stellar contract invoke \
    --id "$BOUNTY_ESCROW_ID" \
    --source "$SOURCE_KEY" \
    --network "$NETWORK" \
    -- \
    batch_expire_bounties \
    --caller "$CALLER_ADDR" \
    --bounty_ids "$IDS_JSON"

echo "Sweep complete."
