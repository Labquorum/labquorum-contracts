#!/usr/bin/env bash
set -euo pipefail

# Workshop cohort airdrop helper invoking TestFaucetToken.batch_mint (max 50 recipients per call).
# Usage: ./scripts/workshop-airdrop.sh recipients.txt [amount_usdc]

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  echo "Usage: $0 <addresses_file> [amount_usdc=100]" >&2
  exit 1
fi

ADDR_FILE="$1"
AMOUNT_USDC="${2:-100}"

if [ ! -f "$ADDR_FILE" ]; then
  echo "Error: address file '$ADDR_FILE' not found" >&2
  exit 1
fi

AMOUNT_STROOPS="$(python3 -c 'import decimal, sys; print(int(decimal.Decimal(sys.argv[1]) * decimal.Decimal("10000000")))' "$AMOUNT_USDC")"
if [ "$AMOUNT_STROOPS" -le 0 ]; then
  echo "Error: amount_usdc must be positive" >&2
  exit 1
fi

JSON_RECIPIENTS="$(python3 -c '
import json, sys
addrs = [line.strip() for line in open(sys.argv[1]) if line.strip() and not line.strip().startswith("#")]
if not addrs:
    raise SystemExit("Error: no recipient addresses found")
if len(addrs) > 50:
    raise SystemExit(f"Error: {len(addrs)} addresses exceeds batch_mint cap of 50")
print(json.dumps(addrs))
' "$ADDR_FILE")"

NETWORK="${STELLAR_NETWORK:-testnet}"
SOURCE_KEY="${STELLAR_IDENTITY:-labquorum-deployer}"
TEST_FAUCET_ID="${TEST_FAUCET_CONTRACT_ID:-CDI27GKE6V2BARDWUURG7L3S4HDAR4L2EDHHTXC2FGQUCSUTHCALFFNQ}"

echo "Airdropping $AMOUNT_USDC USDC ($AMOUNT_STROOPS stroops) each via $TEST_FAUCET_ID on $NETWORK..."
stellar contract invoke \
  --id "$TEST_FAUCET_ID" \
  --source "$SOURCE_KEY" \
  --network "$NETWORK" \
  -- batch_mint \
  --recipients "$JSON_RECIPIENTS" \
  --amount_each "$AMOUNT_STROOPS"
