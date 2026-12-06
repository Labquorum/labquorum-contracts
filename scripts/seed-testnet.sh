#!/usr/bin/env bash
set -euo pipefail

NETWORK="${STELLAR_NETWORK:-testnet}"
SPONSOR="labquorum-deployer"
CLAIMANT="labquorum-claimant"
REV1="labquorum-reviewer-1"
REV2="labquorum-reviewer-2"

: "${REVIEWER_REGISTRY_CONTRACT_ID:?Set REVIEWER_REGISTRY_CONTRACT_ID}"
: "${REPLICATION_REGISTRY_CONTRACT_ID:?Set REPLICATION_REGISTRY_CONTRACT_ID}"
: "${BOUNTY_ESCROW_CONTRACT_ID:?Set BOUNTY_ESCROW_CONTRACT_ID}"
: "${TEST_FAUCET_CONTRACT_ID:?Set TEST_FAUCET_CONTRACT_ID}"

for id in "$SPONSOR" "$CLAIMANT" "$REV1" "$REV2"; do
  if ! stellar keys address "$id" >/dev/null 2>&1; then
    echo "Generating & funding Testnet identity '$id'..."
    stellar keys generate "$id" --network "$NETWORK" --fund
  fi
done

SPONSOR_ADDR="$(stellar keys address "$SPONSOR")"
CLAIMANT_ADDR="$(stellar keys address "$CLAIMANT")"
REV1_ADDR="$(stellar keys address "$REV1")"
REV2_ADDR="$(stellar keys address "$REV2")"

echo "Minting Test USDC to sponsor and claimant..."
stellar contract invoke --id "$TEST_FAUCET_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  mint --to "$SPONSOR_ADDR" --amount 5000000000 >/dev/null
stellar contract invoke --id "$TEST_FAUCET_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  mint --to "$CLAIMANT_ADDR" --amount 2000000000 >/dev/null

echo "Registering accredited Testnet reviewers..."
AFF_HASH="1111111111111111111111111111111111111111111111111111111111111111"
stellar contract invoke --id "$REVIEWER_REGISTRY_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  register_reviewer --reviewer "$REV1_ADDR" --domain CS_SYS --affiliation_hash "$AFF_HASH" >/dev/null || true
stellar contract invoke --id "$REVIEWER_REGISTRY_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  register_reviewer --reviewer "$REV2_ADDR" --domain ALL --affiliation_hash "$AFF_HASH" >/dev/null || true

DEADLINE="$(( $(date +%s) + 30 * 86400 ))"
ART1="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
REP1="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
NOTES1="cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
ART2="dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"

echo "Creating Bounty #1 (Raft Consensus TLA+ Lab)..."
B1_ID="$(stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  create_bounty \
  --sponsor "$SPONSOR_ADDR" \
  --title "Reproduce MIT 6.824 Raft Consensus TLA+ Spec" \
  --artifact_hash "$ART1" \
  --rubric_uri "https://github.com/Labquorum/labquorum-web/blob/main/docs/protocol-mechanics.md" \
  --domain CS_SYS \
  --reward_amount 500000000 \
  --reviewer_pool 100000000 \
  --required_quorum 2 \
  --claim_deadline "$DEADLINE")"
echo "Created Bounty ID: $B1_ID"

echo "Claiming & submitting replication for Bounty $B1_ID..."
stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$CLAIMANT" --network "$NETWORK" -- \
  claim_bounty --claimant "$CLAIMANT_ADDR" --bounty_id "$B1_ID" >/dev/null
stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$CLAIMANT" --network "$NETWORK" -- \
  submit_replication --claimant "$CLAIMANT_ADDR" --bounty_id "$B1_ID" --report_hash "$REP1" --report_uri "ipfs://bafybeireplicatedraftreport" >/dev/null

echo "Casting 2-of-2 Reproduced quorum verdicts..."
stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$REV1" --network "$NETWORK" -- \
  cast_verdict --reviewer "$REV1_ADDR" --bounty_id "$B1_ID" --verdict '"Reproduced"' --notes_hash "$NOTES1" >/dev/null
stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$REV2" --network "$NETWORK" -- \
  cast_verdict --reviewer "$REV2_ADDR" --bounty_id "$B1_ID" --verdict '"Reproduced"' --notes_hash "$NOTES1" >/dev/null

echo "Creating Open Bounty #2 (CRISPR Off-Target Notebook)..."
B2_ID="$(stellar contract invoke --id "$BOUNTY_ESCROW_CONTRACT_ID" --source "$SPONSOR" --network "$NETWORK" -- \
  create_bounty \
  --sponsor "$SPONSOR_ADDR" \
  --title "Reproduce CRISPR Off-Target Benchmark Notebook" \
  --artifact_hash "$ART2" \
  --rubric_uri "https://github.com/Labquorum/labquorum-web/blob/main/docs/guides/sponsors.md" \
  --domain BIOMED \
  --reward_amount 750000000 \
  --reviewer_pool 150000000 \
  --required_quorum 2 \
  --claim_deadline "$DEADLINE")"
echo "Created Open Bounty ID: $B2_ID"

echo "Seed complete! Bounty $B1_ID finalized with Certificate; Bounty $B2_ID open."
