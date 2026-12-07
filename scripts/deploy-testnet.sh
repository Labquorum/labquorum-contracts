#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
IDENTITY="${STELLAR_IDENTITY:-labquorum-deployer}"

if ! stellar keys address "$IDENTITY" >/dev/null 2>&1; then
  echo "Generating Testnet keypair '$IDENTITY'..."
  stellar keys generate "$IDENTITY" --network "$NETWORK" --fund
fi

DEPLOYER_ADDR="$(stellar keys address "$IDENTITY")"
echo "Deployer: $DEPLOYER_ADDR"

stellar contract build

echo "Deploying reviewer_registry..."
REVIEWER_REGISTRY_ID="$(stellar contract deploy \
  --wasm target/wasm32v1-none/release/reviewer_registry.wasm \
  --source "$IDENTITY" \
  --network "$NETWORK")"

echo "Deploying replication_registry..."
REPLICATION_REGISTRY_ID="$(stellar contract deploy \
  --wasm target/wasm32v1-none/release/replication_registry.wasm \
  --source "$IDENTITY" \
  --network "$NETWORK")"

echo "Deploying test_faucet..."
TEST_FAUCET_ID="$(stellar contract deploy \
  --wasm target/wasm32v1-none/release/test_faucet.wasm \
  --source "$IDENTITY" \
  --network "$NETWORK")"

echo "Deploying bounty_escrow..."
BOUNTY_ESCROW_ID="$(stellar contract deploy \
  --wasm target/wasm32v1-none/release/bounty_escrow.wasm \
  --source "$IDENTITY" \
  --network "$NETWORK")"

echo "Initializing reviewer_registry..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  initialize \
  --admin "$DEPLOYER_ADDR" \
  --params '{"claim_window_secs":604800,"default_quorum_k":2,"min_bond_amount":"50000000","min_bond_bps":1000,"review_window_secs":432000}'

echo "Wiring reviewer_registry -> bounty_escrow..."
stellar contract invoke --id "$REVIEWER_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  set_escrow --escrow "$BOUNTY_ESCROW_ID"

echo "Initializing replication_registry..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  initialize --admin "$DEPLOYER_ADDR"

echo "Wiring replication_registry -> bounty_escrow..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  set_escrow --escrow "$BOUNTY_ESCROW_ID"

echo "Wiring replication_registry -> reviewer_registry (steward challenge resolution)..."
stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  set_reviewer_registry --registry "$REVIEWER_REGISTRY_ID"

echo "Initializing test_faucet..."
stellar contract invoke --id "$TEST_FAUCET_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  initialize \
  --admin "$DEPLOYER_ADDR" \
  --decimals 7 \
  --name "LabQuorum Test USDC" \
  --symbol "USDC"

echo "Initializing bounty_escrow..."
stellar contract invoke --id "$BOUNTY_ESCROW_ID" --source "$IDENTITY" --network "$NETWORK" -- \
  initialize \
  --admin "$DEPLOYER_ADDR" \
  --token "$TEST_FAUCET_ID" \
  --reviewer_registry "$REVIEWER_REGISTRY_ID" \
  --replication_registry "$REPLICATION_REGISTRY_ID" \
  --treasury "$DEPLOYER_ADDR"

CHALLENGE_BOND="${CHALLENGE_BOND:-50000000}"
if [ "$CHALLENGE_BOND" != "0" ]; then
  echo "Setting challenge bond to $CHALLENGE_BOND stroops of test USDC..."
  stellar contract invoke --id "$REPLICATION_REGISTRY_ID" --source "$IDENTITY" --network "$NETWORK" -- \
    set_challenge_bond --token "$TEST_FAUCET_ID" --amount "$CHALLENGE_BOND"
fi

echo ""
echo "=== LABQUORUM TESTNET DEPLOYMENT COMPLETE ==="
echo "REVIEWER_REGISTRY_CONTRACT_ID=$REVIEWER_REGISTRY_ID"
echo "REPLICATION_REGISTRY_CONTRACT_ID=$REPLICATION_REGISTRY_ID"
echo "BOUNTY_ESCROW_CONTRACT_ID=$BOUNTY_ESCROW_ID"
echo "TEST_FAUCET_CONTRACT_ID=$TEST_FAUCET_ID"
echo ""
echo "NEXT_PUBLIC_REVIEWER_REGISTRY_ID=$REVIEWER_REGISTRY_ID"
echo "NEXT_PUBLIC_REPLICATION_REGISTRY_ID=$REPLICATION_REGISTRY_ID"
echo "NEXT_PUBLIC_BOUNTY_ESCROW_ID=$BOUNTY_ESCROW_ID"
echo "NEXT_PUBLIC_TEST_FAUCET_ID=$TEST_FAUCET_ID"
