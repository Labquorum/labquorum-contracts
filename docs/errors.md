# Contract Error Reference

This document lists the error codes returned by LabQuorum smart contracts. Errors are typically returned as `Error(Contract, #code)`.

## RepRegistryError (replication-registry)

| Code | Name | Returned By | Meaning / How to Fix |
|------|------|-------------|----------------------|
| 1 | AlreadyInitialized | initialize | Contract is already setup. |
| 2 | NotInitialized | nominate_admin, upgrade, set_escrow, mint_certificate, flag_disputed, set_reviewer_registry, set_challenge_bond, open_challenge, resolve_challenge, get_admin | Call `initialize` first. |
| 3 | CertNotFound | flag_disputed, resolve_challenge | The requested certificate ID does not exist. |
| 4 | Overflow | mint_certificate, open_challenge | Numeric overflow in internal counters. |
| 5 | NoPendingAdmin | accept_admin | No admin nomination was found to accept. |
| 6 | ChallengeWindowClosed | open_challenge | The 30-day window to challenge this certificate has passed. |
| 7 | ChallengeAlreadyOpen | open_challenge | This certificate is already being challenged. |
| 8 | ChallengeNotFound | resolve_challenge | The requested challenge ID does not exist. |
| 9 | ChallengeNotOpen | resolve_challenge | The challenge has already been resolved or is not in an open state. |
| 10 | Unauthorized | nominate_admin, upgrade, set_escrow, flag_disputed, set_reviewer_registry, set_challenge_bond, resolve_challenge | Caller does not have admin permissions for this action. |
| 11 | InvalidEvidence | open_challenge | The challenge evidence hash is invalid or missing. |
| 12 | SelfChallenge | open_challenge | You cannot challenge a certificate you minted yourself. |
| 13 | CertAlreadyDisputed | flag_disputed | The certificate is already marked as disputed. |
| 14 | InvalidBond | set_challenge_bond, open_challenge | The challenge bond amount or token configuration is invalid. |

## EscrowError (bounty-escrow)

| Code | Name | Returned By | Meaning / How to Fix |
|------|------|-------------|----------------------|
| 1 | AlreadyInitialized | initialize | Contract is already setup. |
| 2 | NotInitialized | nominate_admin, accept_admin, upgrade, update_treasury, create_bounty, top_up_bounty, extend_claim_deadline, cancel_bounty, claim_bounty, slash_expired_claim, submit_replication, cast_verdict, commit_verdict, reveal_verdict, expire_bounty, get_config | Call `initialize` first. |
| 3 | InvalidAmount | initialize, create_bounty, top_up_bounty | Amount must be positive. |
| 4 | InvalidDeadline | create_bounty, extend_claim_deadline | Deadline must be in the future. |
| 5 | InvalidQuorum | create_bounty | Quorum must be between 1 and the total number of reviewers. |
| 6 | BountyNotFound | top_up_bounty, extend_claim_deadline, cancel_bounty, claim_bounty, slash_expired_claim, submit_replication, cast_verdict, commit_verdict, reveal_verdict, expire_bounty | The requested bounty ID does not exist. |
| 7 | InvalidStatus | cancel_bounty, claim_bounty, submit_replication, cast_verdict, reveal_verdict | The bounty is not in the required state (e.g. Open, Pending) for this action. |
| 8 | SelfClaimForbidden | claim_bounty | Sponsors cannot claim their own bounties. |
| 9 | ClaimWindowActive | cancel_bounty, expire_bounty | Cannot cancel or expire a bounty while the claim window is still active. |
| 10 | ClaimWindowExpired | claim_bounty, submit_replication | The deadline for claiming or submitting work has passed. |
| 11 | UnauthorizedClaimant | submit_replication | Only the accepted claimant can submit replication work. |
| 12 | ReviewerNotAccredited | cast_verdict, commit_verdict | The caller is not a registered reviewer in the required domain. |
| 13 | ConflictOfInterest | cast_verdict, commit_verdict | Sponsors or claimants cannot vote on their own bounties. |
| 14 | AlreadyVoted | cast_verdict, commit_verdict | You have already cast or committed a verdict for this bounty. |
| 15 | ReviewWindowExpired | cast_verdict, reveal_verdict | The window for reviewers to vote or reveal has closed. |
| 16 | ReviewWindowActive | claim_bounty, slash_expired_claim | Cannot claim or slash while a review is currently in progress. |
| 17 | DeadlineNotReached | expire_bounty | Cannot expire a bounty before its claim deadline has passed. |
| 18 | Overflow | create_bounty, submit_replication | Numeric overflow in internal counters or balances. |
| 19 | BatchTooLarge | batch_expire_bounties | Too many bounties in a single batch call. |
| 20 | AlreadyCommitted | commit_verdict | A commitment has already been made for this vote. |
| 21 | CommitmentMissing | reveal_verdict | No commitment was found to reveal against. |
| 22 | InvalidCommitment | reveal_verdict | The revealed salt and vote do not match the stored commitment. |
| 23 | NoPendingAdmin | accept_admin | No admin nomination was found to accept. |

## RegistryError (reviewer-registry)

| Code | Name | Returned By | Meaning / How to Fix |
|------|------|-------------|----------------------|
| 1 | AlreadyInitialized | initialize | Contract is already setup. |
| 2 | NotInitialized | nominate_admin, accept_admin, upgrade, set_escrow, update_params, set_domain_steward, register_reviewer_by_steward, batch_register_reviewers, set_reviewer_status, set_reviewer_status_by_steward, update_affiliation_hash, record_verdict_stats, get_params, get_admin | Call `initialize` first. |
| 3 | InvalidParams | initialize, update_params | Protocol parameters (e.g. fees, limits) are invalid. |
| 4 | ReviewerAlreadyExists | register_reviewer, register_reviewer_by_steward | This address is already registered as a reviewer. |
| 5 | ReviewerNotFound | set_reviewer_status, set_reviewer_status_by_steward, update_affiliation_hash, record_verdict_stats | The requested reviewer address is not registered. |
| 6 | NoPendingAdmin | accept_admin | No admin nomination was found to accept. |
| 7 | Overflow | register_reviewer, record_verdict_stats | Numeric overflow in internal counters or stats. |
| 8 | UnauthorizedSteward | register_reviewer_by_steward, set_reviewer_status_by_steward | Caller is not the authorized steward for the reviewer's domain. |
| 9 | BatchTooLarge | batch_register_reviewers | Too many reviewers in a single batch registration. |
| 10 | LengthMismatch | batch_register_reviewers | Input array lengths do not match. |

## TokenError (test-faucet)

| Code | Name | Returned By | Meaning / How to Fix |
|------|------|-------------|----------------------|
| 1 | AlreadyInitialized | initialize | Faucet is already setup. |
| 2 | NotInitialized | upgrade, mint, batch_mint, faucet_drip, transfer, transfer_from, burn, burn_from | Call `initialize` first. |
| 3 | InvalidAmount | mint, batch_mint, transfer, transfer_from, burn, burn_from | Amount must be positive. |
| 4 | InsufficientBalance | transfer, transfer_from, burn, burn_from | Sender does not have enough tokens. |
| 5 | InsufficientAllowance | transfer_from, burn_from | Spender has not been granted enough allowance. |
| 6 | FaucetCooldown | faucet_drip | You have already requested tokens recently. Wait for the cooldown. |
| 7 | Overflow | mint, batch_mint, transfer, transfer_from | Numeric overflow in token balance. |
| 8 | BatchTooLarge | batch_mint | Too many addresses in a single batch mint. |
