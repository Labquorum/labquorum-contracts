#!/usr/bin/env bash
set -euo pipefail

OWNER="${GITHUB_OWNER:-Labquorum}"

ensure_label() {
  local repo="$1" name="$2" color="$3" desc="$4"
  gh label create "$name" --repo "$OWNER/$repo" --color "$color" --description "$desc" --force >/dev/null 2>&1 || true
}

create_issue() {
  local repo="$1" title="$2" labels="$3" body="$4"
  gh issue create --repo "$OWNER/$repo" --title "$title" --label "$labels" --body "$body"
}

for repo in labquorum-contracts labquorum-indexer labquorum-web; do
  ensure_label "$repo" "good first issue" "7057ff" "Scoped starter task"
  ensure_label "$repo" "complexity:medium" "fbca04" "Medium Wave complexity (150 pts)"
  ensure_label "$repo" "complexity:high" "d93f0b" "High Wave complexity (200 pts)"
  ensure_label "$repo" "enhancement" "0e8a16" "New protocol feature"
  ensure_label "$repo" "security" "b60205" "Security or invariant test"
done

# --- labquorum-contracts ---
create_issue "labquorum-contracts" \
  "feat(bounty-escrow): add batch_expire_bounties keeper entrypoint" \
  "enhancement,complexity:medium" \
  "## Summary
Add a permissionless \`batch_expire_bounties(caller: Address, bounty_ids: Vec<u64>)\` helper so keepers and frontends can reclaim expired open or unreviewed bounties in a single transaction.

## Acceptance Criteria
- [ ] Iterate through \`bounty_ids\` safely with bounded vector length (\`<= 20\`)
- [ ] Skip already-finalized or non-expired IDs without reverting the whole batch, or return structured counts
- [ ] Add unit tests covering mixed valid and expired bounty IDs

## Tech Stack
- Rust, Soroban SDK 30.0.0, wasm32v1-none"

create_issue "labquorum-contracts" \
  "feat(reviewer-registry): add domain steward delegation for multi-university review" \
  "enhancement,complexity:high" \
  "## Summary
Allow the protocol admin to appoint per-domain academic stewards (e.g., university department chairs) who can accredit and suspend reviewers only within their assigned \`Symbol\` domain.

## Acceptance Criteria
- [ ] Store \`DataKey::DomainSteward(Symbol)\` with TTL extension
- [ ] Allow either global \`admin\` or the matching domain steward to call \`register_reviewer\`
- [ ] Emit \`StewardUpdated\` event via \`#[contractevent]\`
- [ ] Add auth tests verifying cross-domain isolation

## Tech Stack
- Rust, Soroban SDK 30.0.0"

create_issue "labquorum-contracts" \
  "feat(bounty-escrow): support commit-reveal reviewer verdicts to prevent herding" \
  "enhancement,complexity:high" \
  "## Summary
Add an optional commit-reveal phase (\`commit_verdict\` + \`reveal_verdict\`) so reviewers commit \`sha256(verdict || salt || notes_hash)\` before seeing peer votes.

## Acceptance Criteria
- [ ] Add \`commit_hash: BytesN<32>\` temporary/persistent state per \`(bounty_id, reviewer)\`
- [ ] Enforce reveal window before tallying quorum
- [ ] Unit tests verifying hash mismatch rejection and full quorum settlement

## Tech Stack
- Rust, Soroban SDK 30.0.0"

create_issue "labquorum-contracts" \
  "test(bounty-escrow): add fuzz and invariant tests for zero-stroop escrow reconciliation" \
  "security,complexity:medium" \
  "## Summary
Add property-style and edge-case tests verifying that \`token.balance(&escrow) == sum(active_bounty_deposits)\` across partial votes, odd 3-way splits, bond slashes, and cancellations.

## Acceptance Criteria
- [ ] Test 3, 5, and 7 reviewer splits with non-divisible pools
- [ ] Verify treasury remainder equals \`pool % concurring_count\`
- [ ] Verify contract balance reaches zero after all bounties settle

## Tech Stack
- Rust, Soroban testutils"

create_issue "labquorum-contracts" \
  "feat(replication-registry): add get_certificates_paginated view helper" \
  "good first issue,enhancement" \
  "## Summary
Expose \`get_certificates_paginated(offset: u64, limit: u32) -> Vec<ReplicationCertificate>\` so RPC-only clients can browse certificates without an indexer.

## Acceptance Criteria
- [ ] Clamp \`limit\` to max 25 entries per call
- [ ] Return empty \`Vec\` when \`offset > cert_count\`
- [ ] Add unit test covering pagination boundaries

## Tech Stack
- Rust, Soroban SDK 30.0.0"

# --- labquorum-indexer ---
create_issue "labquorum-indexer" \
  "feat(api): add cursor-based pagination and total count headers to /api/v1/bounties" \
  "good first issue,enhancement" \
  "## Summary
Extend \`GET /api/v1/bounties\` with \`limit\`, \`offset\`, and \`total\` response fields across both \`MemoryStore\` and \`PostgresStore\`.

## Acceptance Criteria
- [ ] Default \`limit=20\`, max \`100\`
- [ ] Return \`{ bounties, total, limit, offset }\` JSON payload
- [ ] Add unit test in \`internal/api/server_test.go\`

## Tech Stack
- Go 1.25, PostgreSQL (pgx/v5)"

create_issue "labquorum-indexer" \
  "feat(indexer): hydrate initial bounty title and rubric_uri via Soroban getLedgerEntries" \
  "enhancement,complexity:high" \
  "## Summary
\`BountyCreated\` events intentionally omit long strings like \`title\` and \`rubric_uri\` to save ledger footprint. Hydrate those fields directly from \`bounty_escrow\` persistent ledger state when indexing a new bounty.

## Acceptance Criteria
- [ ] Call Soroban RPC \`getLedgerEntries\` or \`simulateTransaction\` for \`get_bounty(id)\`
- [ ] Decode \`Bounty\` ScVal struct and persist \`title\` and \`rubric_uri\`
- [ ] Add unit test with mocked Soroban RPC JSON response

## Tech Stack
- Go 1.25, stellar/go-stellar-sdk/xdr"

create_issue "labquorum-indexer" \
  "feat(api): add RSS/Atom and JSON feed for newly certified replication artifacts" \
  "good first issue,enhancement" \
  "## Summary
Expose \`GET /api/v1/certificates/feed.json\` so university libraries and CI bots can subscribe to newly verified replication outcomes.

## Acceptance Criteria
- [ ] Return latest 50 certificates sorted by \`cert_id DESC\`
- [ ] Include \`artifact_hash\`, \`outcome\`, \`domain\`, and \`report_uri\`
- [ ] Add handler test in \`internal/api/server_test.go\`

## Tech Stack
- Go 1.25, net/http"

create_issue "labquorum-indexer" \
  "test(store): add PostgreSQL integration test suite against ephemeral Docker DB" \
  "complexity:medium,enhancement" \
  "## Summary
Add build-tagged (\`//go:build integration\`) tests exercising \`PostgresStore\` migrations, upserts, vote clearing, and stats aggregation.

## Acceptance Criteria
- [ ] Cover \`Migrate\`, \`UpsertBounty\`, \`ClearVotes\`, and \`GetStats\`
- [ ] Document test run command in README and CI workflow

## Tech Stack
- Go 1.25, PostgreSQL"

# --- labquorum-web ---
create_issue "labquorum-web" \
  "feat(web): add GitHub commit & DOI auto-prefill on Create Bounty form" \
  "good first issue,enhancement" \
  "## Summary
Allow sponsors to paste a GitHub repository URL + commit SHA or Crossref DOI to auto-populate title, summary, and deterministic artifact hash preview.

## Acceptance Criteria
- [ ] Fetch public Crossref metadata from \`api.crossref.org/works/{doi}\`
- [ ] Compute SHA-256 preview cleanly without blocking manual edits
- [ ] Handle network errors gracefully

## Tech Stack
- Next.js 16, TypeScript, Tailwind CSS"

create_issue "labquorum-web" \
  "feat(sdk): add direct RPC fallback reader when indexer is offline" \
  "complexity:medium,enhancement" \
  "## Summary
Add \`LabQuorumClient.getBountyFromRpc(id)\` and \`getCertificatesByArtifactFromRpc(hash)\` so the web UI can degrade gracefully to pure Soroban RPC reads if the indexer is sleeping.

## Acceptance Criteria
- [ ] Parse \`Bounty\` and \`ReplicationCertificate\` ScVal structs into SDK types
- [ ] Add unit tests in \`packages/sdk/src/sdk.test.ts\`

## Tech Stack
- TypeScript, @stellar/stellar-sdk"

create_issue "labquorum-web" \
  "feat(web): add My Activity dashboard for sponsor, claimant, and reviewer wallets" \
  "complexity:medium,enhancement" \
  "## Summary
Add a \`/dashboard\` route showing bounties sponsored by, claimed by, or awaiting review from the currently connected Stellar wallet.

## Acceptance Criteria
- [ ] Filter bounties by connected wallet across Sponsor, Claimant, and Reviewer tabs
- [ ] Show claim countdown timers and bond-at-risk alerts
- [ ] Ensure \`pnpm --filter @labquorum/web build\` passes

## Tech Stack
- Next.js 16, React 19, @labquorum/sdk"

create_issue "labquorum-web" \
  "feat(web): add embeddable SVG replication verification badge endpoint" \
  "good first issue,enhancement" \
  "## Summary
Add a Next.js route \`/api/badge/[artifactHash]\` that returns an SVG status badge (\"LabQuorum: Reproduced\", \"FailedToReproduce\", or \"Unverified\") for academic READMEs.

## Acceptance Criteria
- [ ] Query indexer \`/api/v1/certificates/by-artifact/{hash}\`
- [ ] Return valid \`image/svg+xml\` with cache headers
- [ ] Link badge snippet on \`/verify\` page

## Tech Stack
- Next.js App Router, TypeScript"

echo "All Stellar Wave issues created."
