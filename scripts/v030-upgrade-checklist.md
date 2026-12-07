# LabQuorum v0.3.0 Testnet Redeployment & Smoke Checklist

> Use this runbook when deploying a fresh v0.3.0 instance to Stellar Testnet containing `commit_verdict` / `reveal_verdict`, `top_up_bounty` / `top_up_bounty_with_pool`, `get_bounties_by_status`, `update_affiliation_hash`, and `TestFaucetToken.batch_mint`.

## 1. Pre-Flight Verification

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo test --workspace
cargo build --workspace --target wasm32v1-none --release
```

Ensure `stellar keys address "${STELLAR_IDENTITY:-labquorum-deployer}"` is funded on Testnet (`stellar keys fund ... --network testnet`).

## 2. Fresh Contract Deployment

Run the dependency-ordered deployer:

```bash
./scripts/deploy-testnet.sh
```

Record the four printed contract IDs and export them for smoke verification, `labquorum-indexer`, and `labquorum-web`:

```bash
export REVIEWER_REGISTRY_CONTRACT_ID=<C...>
export REPLICATION_REGISTRY_CONTRACT_ID=<C...>
export BOUNTY_ESCROW_CONTRACT_ID=<C...>
export TEST_FAUCET_CONTRACT_ID=<C...>
```

Update `deployments/testnet.json`, `README.md`, `labquorum-indexer/.env.example`, `labquorum-indexer/render.yaml`, and `labquorum-web/apps/web/src/lib/config.ts` with the new contract IDs.

## 3. Seed & Baseline Read Checks

```bash
./scripts/seed-testnet.sh
./scripts/verify-testnet.sh
```

## 4. v0.3.0 Feature Smoke Invocations

1. **Workshop Batch Airdrop (`test_faucet.batch_mint`)**:

   ```bash
   ./scripts/workshop-airdrop.sh <RECIPIENT_1>,<RECIPIENT_2> 1000000000
   ```

2. **Reviewer Affiliation Rotation (`reviewer_registry.update_affiliation_hash`)**:

   ```bash
   stellar contract invoke \
     --id "$REVIEWER_REGISTRY_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     update_affiliation_hash \
     --caller "$(stellar keys address "${STELLAR_IDENTITY:-labquorum-deployer}")" \
     --reviewer <REVIEWER_ADDR> \
     --affiliation_hash <64_HEX_SHA256>
   ```

3. **Bounty Reward & Pool Top-Up (`bounty_escrow.top_up_bounty_with_pool`)**:

   ```bash
   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     top_up_bounty_with_pool \
     --sponsor "$(stellar keys address "${STELLAR_IDENTITY:-labquorum-deployer}")" \
     --bounty_id 2 \
     --reward_delta 100000000 \
     --pool_delta 20000000
   ```

4. **Status Queue Read (`bounty_escrow.get_bounties_by_status`)**:

   ```bash
   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" \
     --send=no -- \
     get_bounties_by_status --status Open --offset 0 --limit 10
   ```

5. **Two-Phase Blinded Commit-Reveal (`commit_verdict` -> `get_verdict_commitment` -> `reveal_verdict`)**:

   Compute `commitment = sha256(outcome_tag[1|2|3] || notes_hash_32 || salt_32)`:

   ```bash
   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source <REVIEWER_KEY> \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     commit_verdict \
     --reviewer <REVIEWER_ADDR> \
     --bounty_id <BOUNTY_ID> \
     --commitment <64_HEX_COMMITMENT>

   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source <REVIEWER_KEY> \
     --network "${STELLAR_NETWORK:-testnet}" \
     --send=no -- \
     get_verdict_commitment \
     --bounty_id <BOUNTY_ID> \
     --reviewer <REVIEWER_ADDR>

   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source <REVIEWER_KEY> \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     reveal_verdict \
     --reviewer <REVIEWER_ADDR> \
     --bounty_id <BOUNTY_ID> \
     --verdict Reproduced \
     --notes_hash <64_HEX_NOTES> \
     --salt <64_HEX_SALT>
   ```

6. **v0.4.0 Governance & Queue Helpers (`extend_claim_deadline`, `set_reviewer_status_by_steward`, `batch_register_reviewers`, `get_committers`)**:

   ```bash
   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     extend_claim_deadline \
     --sponsor "$(stellar keys address "${STELLAR_IDENTITY:-labquorum-deployer}")" \
     --bounty_id 2 \
     --new_deadline <FUTURE_UNIX_TIMESTAMP>

   stellar contract invoke \
     --id "$BOUNTY_ESCROW_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" \
     --send=no -- \
     get_committers --bounty_id <BOUNTY_ID>
   ```

7. **v0.5.0 Certificate Challenges (`open_challenge` -> `resolve_challenge`)**:

   `deploy-testnet.sh` binds `replication_registry.set_reviewer_registry` so domain stewards can rule on challenges.

   ```bash
   stellar contract invoke \
     --id "$REPLICATION_REGISTRY_CONTRACT_ID" \
     --source labquorum-reviewer-1 \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     open_challenge \
     --challenger "$(stellar keys address labquorum-reviewer-1)" \
     --cert_id 1 \
     --evidence_hash <64_HEX_SHA256> \
     --evidence_uri <EVIDENCE_URI>

   stellar contract invoke \
     --id "$REPLICATION_REGISTRY_CONTRACT_ID" \
     --source "${STELLAR_IDENTITY:-labquorum-deployer}" \
     --network "${STELLAR_NETWORK:-testnet}" -- \
     resolve_challenge \
     --resolver "$(stellar keys address "${STELLAR_IDENTITY:-labquorum-deployer}")" \
     --challenge_id 1 \
     --upheld false
   ```
