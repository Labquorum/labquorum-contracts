#![no_std]

pub mod errors;
pub mod events;
pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{
    Address, Bytes, BytesN, Env, String, Symbol, Vec, contract, contractclient, contractimpl, token,
};

use crate::errors::EscrowError;
use crate::events::{AdminNominated, AdminTransferred, BountyCancelled, BountyClaimed, BountyCreated, BountyDeadlineExtended, BountyExpired, BountyFinalized, BountyPoolToppedUp, BountyToppedUp, ClaimSlashed, ReplicationSubmitted, SubmissionRejected, TreasuryUpdated, VerdictCast, VerdictCommitted, ContractUpgraded};
use crate::types::{
    BPS_DENOMINATOR, Bounty, BountyStatus, DataKey, EscrowConfig, INSTANCE_BUMP_AMOUNT,
    INSTANCE_LIFETIME_THRESHOLD, PERSISTENT_BUMP_AMOUNT, PERSISTENT_LIFETIME_THRESHOLD,
    ProtocolParams, VerdictOutcome, VoteRecord,
};

#[contractclient(name = "ReviewerRegistryClient")]
pub trait ReviewerRegistryInterface {
    fn is_active_reviewer(env: Env, reviewer: Address, domain: Symbol) -> bool;
    fn get_params(env: Env) -> ProtocolParams;
    fn record_verdict_stats(env: Env, reviewer: Address, agreed_with_quorum: bool);
}

#[allow(clippy::too_many_arguments)]
#[contractclient(name = "ReplicationRegistryClient")]
pub trait ReplicationRegistryInterface {
    #[allow(clippy::too_many_arguments)]
    fn mint_certificate(
        env: Env,
        bounty_id: u64,
        artifact_hash: BytesN<32>,
        target_uri: String,
        report_hash: BytesN<32>,
        report_uri: String,
        domain: Symbol,
        replicator: Address,
        outcome: VerdictOutcome,
        quorum_votes: u32,
    ) -> u64;
}

#[contract]
pub struct BountyEscrow;

fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
}

fn extend_persistent(env: &Env, key: &DataKey) {
    env.storage().persistent().extend_ttl(
        key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}

fn read_config(env: &Env) -> Result<EscrowConfig, EscrowError> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(EscrowError::NotInitialized)
}

fn read_bounty(env: &Env, bounty_id: u64) -> Result<Bounty, EscrowError> {
    let key = DataKey::Bounty(bounty_id);
    let bounty = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(EscrowError::BountyNotFound)?;
    extend_persistent(env, &key);
    Ok(bounty)
}

fn save_bounty(env: &Env, bounty: &Bounty) {
    let key = DataKey::Bounty(bounty.id);
    env.storage().persistent().set(&key, bounty);
    extend_persistent(env, &key);
}

fn compute_claim_bond(reward_amount: i128, params: &ProtocolParams) -> Result<i128, EscrowError> {
    let pct_bond = reward_amount
        .checked_mul(i128::from(params.min_bond_bps))
        .ok_or(EscrowError::Overflow)?
        .checked_div(BPS_DENOMINATOR)
        .ok_or(EscrowError::Overflow)?;
    let floored = if pct_bond > params.min_bond_amount {
        pct_bond
    } else {
        params.min_bond_amount
    };
    Ok(if floored > reward_amount {
        reward_amount
    } else {
        floored
    })
}

#[allow(clippy::too_many_arguments)]
fn distribute_pool_to_voters(
    env: &Env,
    token_client: &token::Client,
    escrow_addr: &Address,
    treasury: &Address,
    voters: &Vec<Address>,
    bounty_id: u64,
    winning_outcome: VerdictOutcome,
    pool_amount: i128,
    registry_client: &ReviewerRegistryClient,
) -> Result<(), EscrowError> {
    let mut concurring: Vec<Address> = Vec::new(env);
    for voter in voters.iter() {
        let vote_key = DataKey::Vote(bounty_id, voter.clone());
        if let Some(vote) = env
            .storage()
            .persistent()
            .get::<DataKey, VoteRecord>(&vote_key)
        {
            let agreed = vote.verdict == winning_outcome;
            registry_client.record_verdict_stats(&voter, &agreed);
            if agreed {
                concurring.push_back(voter);
            }
        }
    }

    let count = i128::from(concurring.len());
    if count > 0 && pool_amount > 0 {
        let per_reviewer = pool_amount
            .checked_div(count)
            .ok_or(EscrowError::Overflow)?;
        let distributed = per_reviewer
            .checked_mul(count)
            .ok_or(EscrowError::Overflow)?;
        let remainder = pool_amount
            .checked_sub(distributed)
            .ok_or(EscrowError::Overflow)?;
        if per_reviewer > 0 {
            for reviewer in concurring.iter() {
                token_client.transfer(escrow_addr, &reviewer, &per_reviewer);
            }
        }
        if remainder > 0 {
            token_client.transfer(escrow_addr, treasury, &remainder);
        }
    } else if pool_amount > 0 {
        token_client.transfer(escrow_addr, treasury, &pool_amount);
    }

    Ok(())
}

fn clear_votes(env: &Env, bounty_id: u64, voters: &Vec<Address>) {
    for voter in voters.iter() {
        env.storage()
            .persistent()
            .remove(&DataKey::Vote(bounty_id, voter));
    }
    env.storage()
        .persistent()
        .remove(&DataKey::BountyVoters(bounty_id));

    let committers_key = DataKey::BountyCommitters(bounty_id);
    if let Some(committers) = env
        .storage()
        .persistent()
        .get::<DataKey, Vec<Address>>(&committers_key)
    {
        for committer in committers.iter() {
            env.storage()
                .persistent()
                .remove(&DataKey::VerdictCommit(bounty_id, committer));
        }
        env.storage().persistent().remove(&committers_key);
    }
}

fn validate_reviewer_eligibility(
    env: &Env,
    cfg: &EscrowConfig,
    bounty: &Bounty,
    reviewer: &Address,
    now: u64,
) -> Result<(), EscrowError> {
    if bounty.status != BountyStatus::Submitted {
        return Err(EscrowError::InvalidStatus);
    }
    if now > bounty.review_expires_at {
        return Err(EscrowError::ReviewWindowExpired);
    }
    reviewer.require_auth();

    if bounty.sponsor == *reviewer || bounty.claimant.as_ref() == Some(reviewer) {
        return Err(EscrowError::ConflictOfInterest);
    }

    let registry_client = ReviewerRegistryClient::new(env, &cfg.reviewer_registry);
    if !registry_client.is_active_reviewer(reviewer, &bounty.domain) {
        return Err(EscrowError::ReviewerNotAccredited);
    }

    let vote_key = DataKey::Vote(bounty.id, reviewer.clone());
    if env.storage().persistent().has(&vote_key) {
        return Err(EscrowError::AlreadyVoted);
    }
    Ok(())
}

fn compute_verdict_commitment(
    env: &Env,
    verdict: VerdictOutcome,
    notes_hash: &BytesN<32>,
    salt: &BytesN<32>,
) -> Result<BytesN<32>, EscrowError> {
    let outcome_tag: u8 = match verdict {
        VerdictOutcome::Reproduced => 1,
        VerdictOutcome::FailedToReproduce => 2,
        VerdictOutcome::Inconclusive => 3,
        VerdictOutcome::Pending => return Err(EscrowError::InvalidStatus),
    };
    let mut preimage = Bytes::new(env);
    preimage.push_back(outcome_tag);
    preimage.append(&Bytes::from_array(env, &notes_hash.to_array()));
    preimage.append(&Bytes::from_array(env, &salt.to_array()));
    Ok(env.crypto().sha256(&preimage).to_bytes())
}

fn apply_verdict_and_settle(
    env: &Env,
    cfg: &EscrowConfig,
    mut bounty: Bounty,
    reviewer: Address,
    verdict: VerdictOutcome,
    notes_hash: BytesN<32>,
    now: u64,
) -> Result<(), EscrowError> {
    let bounty_id = bounty.id;
    let vote_key = DataKey::Vote(bounty_id, reviewer.clone());
    let record = VoteRecord {
        reviewer: reviewer.clone(),
        verdict,
        notes_hash: notes_hash.clone(),
        cast_at: now,
    };
    env.storage().persistent().set(&vote_key, &record);
    extend_persistent(env, &vote_key);

    let voters_key = DataKey::BountyVoters(bounty_id);
    let mut voters: Vec<Address> = env
        .storage()
        .persistent()
        .get(&voters_key)
        .unwrap_or_else(|| Vec::new(env));
    voters.push_back(reviewer.clone());
    env.storage().persistent().set(&voters_key, &voters);
    extend_persistent(env, &voters_key);

    match verdict {
        VerdictOutcome::Reproduced => {
            bounty.reproduced_votes = bounty
                .reproduced_votes
                .checked_add(1)
                .ok_or(EscrowError::Overflow)?;
        }
        VerdictOutcome::FailedToReproduce => {
            bounty.failed_votes = bounty
                .failed_votes
                .checked_add(1)
                .ok_or(EscrowError::Overflow)?;
        }
        VerdictOutcome::Inconclusive => {
            bounty.inconclusive_votes = bounty
                .inconclusive_votes
                .checked_add(1)
                .ok_or(EscrowError::Overflow)?;
        }
        VerdictOutcome::Pending => return Err(EscrowError::InvalidStatus),
    }

    VerdictCast {
        bounty_id,
        reviewer,
        verdict,
        notes_hash,
    }
    .publish(env);

    let quorum_count = match verdict {
        VerdictOutcome::Reproduced => bounty.reproduced_votes,
        VerdictOutcome::FailedToReproduce => bounty.failed_votes,
        VerdictOutcome::Inconclusive => bounty.inconclusive_votes,
        VerdictOutcome::Pending => return Err(EscrowError::InvalidStatus),
    };

    if quorum_count >= bounty.required_quorum {
        let registry_client = ReviewerRegistryClient::new(env, &cfg.reviewer_registry);
        let token_client = token::Client::new(env, &cfg.token);
        let escrow_addr = env.current_contract_address();

        if verdict == VerdictOutcome::Inconclusive {
            let bond = bounty.claim_bond_held;
            bounty.claim_bond_held = 0;
            distribute_pool_to_voters(
                env,
                &token_client,
                &escrow_addr,
                &cfg.treasury,
                &voters,
                bounty_id,
                VerdictOutcome::Inconclusive,
                bond,
                &registry_client,
            )?;
            clear_votes(env, bounty_id, &voters);

            bounty.claimant = None;
            bounty.claim_expires_at = 0;
            bounty.report_hash = None;
            bounty.report_uri = None;
            bounty.review_expires_at = 0;
            bounty.reproduced_votes = 0;
            bounty.failed_votes = 0;
            bounty.inconclusive_votes = 0;

            let reopened = now < bounty.claim_deadline;
            if reopened {
                bounty.status = BountyStatus::Open;
            } else {
                bounty.status = BountyStatus::Expired;
                let refund = bounty
                    .reward_amount
                    .checked_add(bounty.reviewer_pool)
                    .ok_or(EscrowError::Overflow)?;
                token_client.transfer(&escrow_addr, &bounty.sponsor, &refund);
            }
            save_bounty(env, &bounty);

            SubmissionRejected {
                bounty_id,
                bond_slashed: bond,
                reopened,
            }
            .publish(env);
        } else {
            let replicator = bounty.claimant.clone().ok_or(EscrowError::InvalidStatus)?;
            let report_hash = bounty
                .report_hash
                .clone()
                .ok_or(EscrowError::InvalidStatus)?;
            let report_uri = bounty
                .report_uri
                .clone()
                .ok_or(EscrowError::InvalidStatus)?;

            let replicator_payout = bounty
                .reward_amount
                .checked_add(bounty.claim_bond_held)
                .ok_or(EscrowError::Overflow)?;
            bounty.claim_bond_held = 0;
            token_client.transfer(&escrow_addr, &replicator, &replicator_payout);

            distribute_pool_to_voters(
                env,
                &token_client,
                &escrow_addr,
                &cfg.treasury,
                &voters,
                bounty_id,
                verdict,
                bounty.reviewer_pool,
                &registry_client,
            )?;

            let rep_client = ReplicationRegistryClient::new(env, &cfg.replication_registry);
            let cert_id = rep_client.mint_certificate(
                &bounty_id,
                &bounty.artifact_hash,
                &bounty.rubric_uri,
                &report_hash,
                &report_uri,
                &bounty.domain,
                &replicator,
                &verdict,
                &quorum_count,
            );

            bounty.status = BountyStatus::Finalized;
            bounty.final_outcome = verdict;
            bounty.certificate_id = Some(cert_id);
            save_bounty(env, &bounty);

            BountyFinalized {
                bounty_id,
                outcome: verdict,
                replicator,
                reward_paid: bounty.reward_amount,
                reviewer_fee_paid: bounty.reviewer_pool,
                certificate_id: cert_id,
            }
            .publish(env);
        }
    } else {
        save_bounty(env, &bounty);
    }

    extend_instance(env);
    Ok(())
}

fn expire_single_bounty(env: &Env, cfg: &EscrowConfig, bounty_id: u64) -> Result<(), EscrowError> {
    let mut bounty = read_bounty(env, bounty_id)?;
    let now = env.ledger().timestamp();
    let token_client = token::Client::new(env, &cfg.token);
    let escrow_addr = env.current_contract_address();

    let (sponsor_refund, bond_refund) = match bounty.status {
        BountyStatus::Open => {
            if now < bounty.claim_deadline {
                return Err(EscrowError::DeadlineNotReached);
            }
            let refund = bounty
                .reward_amount
                .checked_add(bounty.reviewer_pool)
                .ok_or(EscrowError::Overflow)?;
            (refund, 0i128)
        }
        BountyStatus::Submitted => {
            if now <= bounty.review_expires_at {
                return Err(EscrowError::ReviewWindowActive);
            }
            let refund = bounty
                .reward_amount
                .checked_add(bounty.reviewer_pool)
                .ok_or(EscrowError::Overflow)?;
            let bond = bounty.claim_bond_held;
            bounty.claim_bond_held = 0;
            if bond > 0
                && let Some(claimant) = bounty.claimant.as_ref()
            {
                token_client.transfer(&escrow_addr, claimant, &bond);
            }
            (refund, bond)
        }
        _ => return Err(EscrowError::InvalidStatus),
    };

    bounty.status = BountyStatus::Expired;
    save_bounty(env, &bounty);
    token_client.transfer(&escrow_addr, &bounty.sponsor, &sponsor_refund);

    BountyExpired {
        bounty_id,
        sponsor_refund,
        claimant_bond_refund: bond_refund,
    }
    .publish(env);

    Ok(())
}

fn apply_bounty_top_up(
    env: &Env,
    sponsor: Address,
    bounty_id: u64,
    reward_delta: i128,
    pool_delta: i128,
) -> Result<i128, EscrowError> {
    let cfg = read_config(env)?;
    let mut bounty = read_bounty(env, bounty_id)?;
    if bounty.status != BountyStatus::Open {
        return Err(EscrowError::InvalidStatus);
    }
    if bounty.sponsor != sponsor {
        return Err(EscrowError::UnauthorizedClaimant);
    }
    let now = env.ledger().timestamp();
    if now >= bounty.claim_deadline {
        return Err(EscrowError::InvalidDeadline);
    }
    sponsor.require_auth();

    let total_delta = reward_delta
        .checked_add(pool_delta)
        .ok_or(EscrowError::Overflow)?;
    let new_reward = bounty
        .reward_amount
        .checked_add(reward_delta)
        .ok_or(EscrowError::Overflow)?;
    let new_pool = bounty
        .reviewer_pool
        .checked_add(pool_delta)
        .ok_or(EscrowError::Overflow)?;

    let token_client = token::Client::new(env, &cfg.token);
    token_client.transfer(&sponsor, env.current_contract_address(), &total_delta);

    bounty.reward_amount = new_reward;
    bounty.reviewer_pool = new_pool;
    save_bounty(env, &bounty);
    extend_instance(env);

    if reward_delta > 0 {
        BountyToppedUp {
            bounty_id,
            sponsor: sponsor.clone(),
            additional_amount: reward_delta,
            new_reward_amount: new_reward,
        }
        .publish(env);
    }
    if pool_delta > 0 {
        BountyPoolToppedUp {
            bounty_id,
            sponsor,
            pool_added: pool_delta,
            new_reviewer_pool: new_pool,
        }
        .publish(env);
    }

    Ok(new_reward)
}

#[contractimpl]
impl BountyEscrow {
    /// Initializes contract references (SEP-41 token, registries, and treasury).
    pub fn initialize(
        env: &Env,
        admin: Address,
        token: Address,
        reviewer_registry: Address,
        replication_registry: Address,
        treasury: Address,
    ) -> Result<(), EscrowError> {
        if env.storage().instance().has(&DataKey::Config) {
            return Err(EscrowError::AlreadyInitialized);
        }
        admin.require_auth();
        let cfg = EscrowConfig {
            admin,
            token,
            reviewer_registry,
            replication_registry,
            treasury,
        };
        env.storage().instance().set(&DataKey::Config, &cfg);
        env.storage().instance().set(&DataKey::BountyCount, &0u64);
        extend_instance(env);
        Ok(())
    }

    /// Starts a two-step admin transfer by nominating a pending admin.
    pub fn nominate_admin(env: &Env, new_admin: Address) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        cfg.admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);
        extend_instance(env);
        AdminNominated { nominee: new_admin }.publish(env);
        Ok(())
    }

    /// Completes admin handoff when signed by the nominated address.
    pub fn accept_admin(env: &Env) -> Result<(), EscrowError> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(EscrowError::NoPendingAdmin)?;
        pending.require_auth();
        let mut cfg = read_config(env)?;
        let previous = cfg.admin.clone();
        cfg.admin = pending.clone();
        env.storage().instance().set(&DataKey::Config, &cfg);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        extend_instance(env);
        AdminTransferred { previous, new_admin: pending }.publish(env);
        Ok(())
    }

    /// Upgrades this contract's code in place to an already-uploaded WASM `new_wasm_hash`.
    ///
    /// Storage and the contract ID are preserved. Admin only.
    pub fn upgrade(env: &Env, new_wasm_hash: BytesN<32>) -> Result<(), EscrowError> {
        let admin: Address = read_config(env)?.admin;
        admin.require_auth();
        env.deployer()
            .update_current_contract(soroban_sdk::ContractExecutable::Wasm(new_wasm_hash.clone()));
        ContractUpgraded { new_wasm_hash }.publish(env);
        Ok(())
    }

    /// Returns the crate version this WASM was built from (e.g. `"0.6.0"`).
    pub fn version(env: &Env) -> String {
        String::from_str(env, env!("CARGO_PKG_VERSION"))
    }

    /// Updates the protocol treasury address that receives pool rounding dust.
    pub fn update_treasury(env: &Env, new_treasury: Address) -> Result<(), EscrowError> {
        let mut cfg = read_config(env)?;
        cfg.admin.require_auth();
        cfg.treasury = new_treasury.clone();
        env.storage().instance().set(&DataKey::Config, &cfg);
        extend_instance(env);
        TreasuryUpdated {
            treasury: new_treasury,
        }
        .publish(env);
        Ok(())
    }

    /// Locks `reward_amount + reviewer_pool` tokens and creates an `Open` replication bounty.
    ///
    /// # Example
    /// ```text
    /// create_bounty(&sponsor, &title, &artifact_sha256, &rubric_uri, &"CS_SYS", 100_0000000, 20_0000000, 2, deadline)
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn create_bounty(
        env: &Env,
        sponsor: Address,
        title: String,
        artifact_hash: BytesN<32>,
        rubric_uri: String,
        domain: Symbol,
        reward_amount: i128,
        reviewer_pool: i128,
        required_quorum: u32,
        claim_deadline: u64,
    ) -> Result<u64, EscrowError> {
        let cfg = read_config(env)?;
        sponsor.require_auth();

        if reward_amount <= 0 || reviewer_pool <= 0 {
            return Err(EscrowError::InvalidAmount);
        }
        if required_quorum == 0 {
            return Err(EscrowError::InvalidQuorum);
        }
        let now = env.ledger().timestamp();
        if claim_deadline <= now {
            return Err(EscrowError::InvalidDeadline);
        }

        let total_deposit = reward_amount
            .checked_add(reviewer_pool)
            .ok_or(EscrowError::Overflow)?;
        let token_client = token::Client::new(env, &cfg.token);
        token_client.transfer(&sponsor, env.current_contract_address(), &total_deposit);

        let current: u64 = env
            .storage()
            .instance()
            .get(&DataKey::BountyCount)
            .unwrap_or(0);
        let bounty_id = current.checked_add(1).ok_or(EscrowError::Overflow)?;
        env.storage()
            .instance()
            .set(&DataKey::BountyCount, &bounty_id);

        let bounty = Bounty {
            id: bounty_id,
            sponsor: sponsor.clone(),
            title,
            artifact_hash: artifact_hash.clone(),
            rubric_uri,
            domain: domain.clone(),
            reward_amount,
            reviewer_pool,
            required_quorum,
            claim_deadline,
            status: BountyStatus::Open,
            claimant: None,
            claim_bond_held: 0,
            claim_expires_at: 0,
            report_hash: None,
            report_uri: None,
            review_expires_at: 0,
            reproduced_votes: 0,
            failed_votes: 0,
            inconclusive_votes: 0,
            final_outcome: VerdictOutcome::Pending,
            certificate_id: None,
            created_at: now,
        };
        save_bounty(env, &bounty);
        extend_instance(env);

        BountyCreated {
            bounty_id,
            sponsor,
            domain,
            artifact_hash,
            reward_amount,
            reviewer_pool,
            required_quorum,
            claim_deadline,
        }
        .publish(env);

        Ok(bounty_id)
    }

    /// Increases `reward_amount` on an `Open` bounty prior to claim deadline.
    /// Restricted to the original sponsor so cancel/expiry refunds remain single-recipient.
    pub fn top_up_bounty(
        env: &Env,
        sponsor: Address,
        bounty_id: u64,
        additional_amount: i128,
    ) -> Result<i128, EscrowError> {
        if additional_amount <= 0 {
            return Err(EscrowError::InvalidAmount);
        }
        apply_bounty_top_up(env, sponsor, bounty_id, additional_amount, 0)
    }

    /// Increases `reward_amount` and/or `reviewer_pool` on an `Open` bounty before claim deadline.
    pub fn top_up_bounty_with_pool(
        env: &Env,
        sponsor: Address,
        bounty_id: u64,
        reward_delta: i128,
        pool_delta: i128,
    ) -> Result<i128, EscrowError> {
        if reward_delta < 0 || pool_delta < 0 {
            return Err(EscrowError::InvalidAmount);
        }
        let total_delta = reward_delta
            .checked_add(pool_delta)
            .ok_or(EscrowError::Overflow)?;
        if total_delta <= 0 {
            return Err(EscrowError::InvalidAmount);
        }
        apply_bounty_top_up(env, sponsor, bounty_id, reward_delta, pool_delta)
    }

    /// Extends `claim_deadline` on an unclaimed `Open` bounty so sponsors avoid re-escrowing.
    pub fn extend_claim_deadline(
        env: &Env,
        sponsor: Address,
        bounty_id: u64,
        new_deadline: u64,
    ) -> Result<(), EscrowError> {
        let _cfg = read_config(env)?;
        let mut bounty = read_bounty(env, bounty_id)?;
        if bounty.status != BountyStatus::Open {
            return Err(EscrowError::InvalidStatus);
        }
        if bounty.sponsor != sponsor {
            return Err(EscrowError::UnauthorizedClaimant);
        }
        let now = env.ledger().timestamp();
        if new_deadline <= bounty.claim_deadline || new_deadline <= now {
            return Err(EscrowError::InvalidDeadline);
        }
        sponsor.require_auth();

        let old_deadline = bounty.claim_deadline;
        bounty.claim_deadline = new_deadline;
        save_bounty(env, &bounty);
        extend_instance(env);

        BountyDeadlineExtended {
            bounty_id,
            sponsor,
            old_deadline,
            new_deadline,
        }
        .publish(env);
        Ok(())
    }

    /// Cancels an unclaimed `Open` bounty and refunds sponsor escrow.
    pub fn cancel_bounty(env: &Env, sponsor: Address, bounty_id: u64) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        let mut bounty = read_bounty(env, bounty_id)?;
        if bounty.status != BountyStatus::Open {
            return Err(EscrowError::InvalidStatus);
        }
        if bounty.sponsor != sponsor {
            return Err(EscrowError::UnauthorizedClaimant);
        }
        sponsor.require_auth();

        let refund = bounty
            .reward_amount
            .checked_add(bounty.reviewer_pool)
            .ok_or(EscrowError::Overflow)?;
        bounty.status = BountyStatus::Cancelled;
        save_bounty(env, &bounty);

        let token_client = token::Client::new(env, &cfg.token);
        token_client.transfer(&env.current_contract_address(), &sponsor, &refund);
        extend_instance(env);

        BountyCancelled {
            bounty_id,
            sponsor,
            refunded_amount: refund,
        }
        .publish(env);

        Ok(())
    }

    /// Stakes the anti-sybil claim bond and assigns the claim window to `claimant`.
    pub fn claim_bounty(env: &Env, claimant: Address, bounty_id: u64) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        let mut bounty = read_bounty(env, bounty_id)?;
        if bounty.status != BountyStatus::Open {
            return Err(EscrowError::InvalidStatus);
        }
        if bounty.sponsor == claimant {
            return Err(EscrowError::SelfClaimForbidden);
        }
        let now = env.ledger().timestamp();
        if now >= bounty.claim_deadline {
            return Err(EscrowError::InvalidDeadline);
        }
        claimant.require_auth();

        let registry_client = ReviewerRegistryClient::new(env, &cfg.reviewer_registry);
        let params = registry_client.get_params();
        let bond = compute_claim_bond(bounty.reward_amount, &params)?;

        if bond > 0 {
            let token_client = token::Client::new(env, &cfg.token);
            token_client.transfer(&claimant, env.current_contract_address(), &bond);
        }

        let expires_at = now
            .checked_add(params.claim_window_secs)
            .ok_or(EscrowError::Overflow)?;
        bounty.status = BountyStatus::Claimed;
        bounty.claimant = Some(claimant.clone());
        bounty.claim_bond_held = bond;
        bounty.claim_expires_at = expires_at;
        save_bounty(env, &bounty);
        extend_instance(env);

        BountyClaimed {
            bounty_id,
            claimant,
            bond_amount: bond,
            claim_expires_at: expires_at,
        }
        .publish(env);

        Ok(())
    }

    /// Slashes a claimant's bond after `claim_expires_at` passes without submission.
    pub fn slash_expired_claim(
        env: &Env,
        caller: Address,
        bounty_id: u64,
    ) -> Result<(), EscrowError> {
        caller.require_auth();
        let cfg = read_config(env)?;
        let mut bounty = read_bounty(env, bounty_id)?;
        if bounty.status != BountyStatus::Claimed {
            return Err(EscrowError::InvalidStatus);
        }
        let now = env.ledger().timestamp();
        if now <= bounty.claim_expires_at {
            return Err(EscrowError::ClaimWindowActive);
        }

        let forfeited = bounty.claim_bond_held;
        bounty.claim_bond_held = 0;
        bounty.claimant = None;
        bounty.claim_expires_at = 0;

        let expired_bounty = now >= bounty.claim_deadline;
        if expired_bounty {
            bounty.status = BountyStatus::Expired;
            let total_refund = bounty
                .reward_amount
                .checked_add(bounty.reviewer_pool)
                .ok_or(EscrowError::Overflow)?
                .checked_add(forfeited)
                .ok_or(EscrowError::Overflow)?;
            save_bounty(env, &bounty);
            let token_client = token::Client::new(env, &cfg.token);
            token_client.transfer(
                &env.current_contract_address(),
                &bounty.sponsor,
                &total_refund,
            );
        } else {
            bounty.status = BountyStatus::Open;
            bounty.reward_amount = bounty
                .reward_amount
                .checked_add(forfeited)
                .ok_or(EscrowError::Overflow)?;
            save_bounty(env, &bounty);
        }
        extend_instance(env);

        ClaimSlashed {
            bounty_id,
            forfeited_bond: forfeited,
            expired_bounty,
        }
        .publish(env);

        Ok(())
    }

    /// Submits replication evidence (`report_hash`, `report_uri`) and opens reviewer voting.
    pub fn submit_replication(
        env: &Env,
        claimant: Address,
        bounty_id: u64,
        report_hash: BytesN<32>,
        report_uri: String,
    ) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        let mut bounty = read_bounty(env, bounty_id)?;
        if bounty.status != BountyStatus::Claimed {
            return Err(EscrowError::InvalidStatus);
        }
        if bounty.claimant.as_ref() != Some(&claimant) {
            return Err(EscrowError::UnauthorizedClaimant);
        }
        claimant.require_auth();

        let now = env.ledger().timestamp();
        if now > bounty.claim_expires_at {
            return Err(EscrowError::ClaimWindowExpired);
        }

        let registry_client = ReviewerRegistryClient::new(env, &cfg.reviewer_registry);
        let params = registry_client.get_params();
        let review_expires = now
            .checked_add(params.review_window_secs)
            .ok_or(EscrowError::Overflow)?;

        bounty.status = BountyStatus::Submitted;
        bounty.report_hash = Some(report_hash.clone());
        bounty.report_uri = Some(report_uri.clone());
        bounty.review_expires_at = review_expires;
        save_bounty(env, &bounty);
        extend_instance(env);

        ReplicationSubmitted {
            bounty_id,
            claimant,
            report_hash,
            report_uri,
            review_expires_at: review_expires,
        }
        .publish(env);

        Ok(())
    }

    /// Records an accredited reviewer's verdict and settles funds once quorum is reached.
    pub fn cast_verdict(
        env: &Env,
        reviewer: Address,
        bounty_id: u64,
        verdict: VerdictOutcome,
        notes_hash: BytesN<32>,
    ) -> Result<(), EscrowError> {
        if verdict == VerdictOutcome::Pending {
            return Err(EscrowError::InvalidStatus);
        }
        let cfg = read_config(env)?;
        let bounty = read_bounty(env, bounty_id)?;
        let now = env.ledger().timestamp();
        validate_reviewer_eligibility(env, &cfg, &bounty, &reviewer, now)?;
        apply_verdict_and_settle(env, &cfg, bounty, reviewer, verdict, notes_hash, now)
    }

    /// Commits a blinded SHA-256 verdict digest before revealing to mitigate reviewer herding.
    pub fn commit_verdict(
        env: &Env,
        reviewer: Address,
        bounty_id: u64,
        commitment: BytesN<32>,
    ) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        let bounty = read_bounty(env, bounty_id)?;
        let now = env.ledger().timestamp();
        validate_reviewer_eligibility(env, &cfg, &bounty, &reviewer, now)?;

        let commit_key = DataKey::VerdictCommit(bounty_id, reviewer.clone());
        if env.storage().persistent().has(&commit_key) {
            return Err(EscrowError::AlreadyCommitted);
        }
        env.storage().persistent().set(&commit_key, &commitment);
        extend_persistent(env, &commit_key);

        let committers_key = DataKey::BountyCommitters(bounty_id);
        let mut committers: Vec<Address> = env
            .storage()
            .persistent()
            .get(&committers_key)
            .unwrap_or_else(|| Vec::new(env));
        committers.push_back(reviewer.clone());
        env.storage().persistent().set(&committers_key, &committers);
        extend_persistent(env, &committers_key);
        extend_instance(env);

        VerdictCommitted {
            bounty_id,
            reviewer,
            commitment,
        }
        .publish(env);
        Ok(())
    }

    /// Reveals a previously committed verdict, verifies its SHA-256 commitment preimage, and settles if quorum is met.
    pub fn reveal_verdict(
        env: &Env,
        reviewer: Address,
        bounty_id: u64,
        verdict: VerdictOutcome,
        notes_hash: BytesN<32>,
        salt: BytesN<32>,
    ) -> Result<(), EscrowError> {
        let cfg = read_config(env)?;
        let bounty = read_bounty(env, bounty_id)?;
        let now = env.ledger().timestamp();
        validate_reviewer_eligibility(env, &cfg, &bounty, &reviewer, now)?;

        let commit_key = DataKey::VerdictCommit(bounty_id, reviewer.clone());
        let expected: BytesN<32> = env
            .storage()
            .persistent()
            .get(&commit_key)
            .ok_or(EscrowError::CommitmentMissing)?;
        let computed = compute_verdict_commitment(env, verdict, &notes_hash, &salt)?;
        if computed != expected {
            return Err(EscrowError::InvalidCommitment);
        }
        env.storage().persistent().remove(&commit_key);

        apply_verdict_and_settle(env, &cfg, bounty, reviewer, verdict, notes_hash, now)
    }

    /// Returns a reviewer's pending blinded verdict commitment for `bounty_id`, if present.
    pub fn get_verdict_commitment(
        env: &Env,
        bounty_id: u64,
        reviewer: Address,
    ) -> Option<BytesN<32>> {
        let key = DataKey::VerdictCommit(bounty_id, reviewer);
        let commit = env.storage().persistent().get(&key);
        if commit.is_some() {
            extend_persistent(env, &key);
        }
        commit
    }

    /// Returns reviewer addresses that currently hold an unrevealed commitment for `bounty_id`.
    pub fn get_committers(env: &Env, bounty_id: u64) -> Vec<Address> {
        let committers_key = DataKey::BountyCommitters(bounty_id);
        let committers: Vec<Address> = env
            .storage()
            .persistent()
            .get(&committers_key)
            .unwrap_or_else(|| Vec::new(env));
        let mut pending = Vec::new(env);
        for committer in committers.iter() {
            if env
                .storage()
                .persistent()
                .has(&DataKey::VerdictCommit(bounty_id, committer.clone()))
            {
                pending.push_back(committer);
            }
        }
        pending
    }

    /// Refunds expired `Open` or unreviewed `Submitted` bounties back to sponsor and claimant.
    pub fn expire_bounty(env: &Env, caller: Address, bounty_id: u64) -> Result<(), EscrowError> {
        caller.require_auth();
        let cfg = read_config(env)?;
        expire_single_bounty(env, &cfg, bounty_id)?;
        extend_instance(env);
        Ok(())
    }

    /// Permissionlessly sweeps up to 20 bounty IDs, returning the count of newly expired bounties.
    pub fn batch_expire_bounties(
        env: &Env,
        caller: Address,
        bounty_ids: Vec<u64>,
    ) -> Result<u32, EscrowError> {
        caller.require_auth();
        if bounty_ids.len() > 20 {
            return Err(EscrowError::BatchTooLarge);
        }
        let cfg = read_config(env)?;
        let mut expired_count = 0u32;
        for bounty_id in bounty_ids.iter() {
            if expire_single_bounty(env, &cfg, bounty_id).is_ok() {
                expired_count = expired_count.checked_add(1).ok_or(EscrowError::Overflow)?;
            }
        }
        extend_instance(env);
        Ok(expired_count)
    }

    /// Loads a single bounty record by ID and extends persistent TTL if found.
    pub fn get_bounty(env: &Env, bounty_id: u64) -> Option<Bounty> {
        let key = DataKey::Bounty(bounty_id);
        let bounty = env.storage().persistent().get(&key);
        if bounty.is_some() {
            extend_persistent(env, &key);
        }
        bounty
    }

    /// Returns up to 25 bounties starting from 0-based `offset`.
    pub fn get_bounties_paginated(env: &Env, offset: u64, limit: u32) -> Vec<Bounty> {
        let mut out = Vec::new(env);
        let total = Self::bounty_count(env);
        if offset >= total || limit == 0 {
            return out;
        }
        let capped = if limit > 25 { 25u64 } else { u64::from(limit) };
        let start = offset.saturating_add(1);
        let end = start.saturating_add(capped).min(total.saturating_add(1));
        for bounty_id in start..end {
            if let Some(bounty) = Self::get_bounty(env, bounty_id) {
                out.push_back(bounty);
            }
        }
        out
    }

    /// Returns up to 25 bounties matching `status`, skipping the first `offset` matches.
    pub fn get_bounties_by_status(
        env: &Env,
        status: BountyStatus,
        offset: u64,
        limit: u32,
    ) -> Vec<Bounty> {
        let mut out = Vec::new(env);
        let total = Self::bounty_count(env);
        if total == 0 || limit == 0 {
            return out;
        }
        let capped = if limit > 25 { 25usize } else { limit as usize };
        let mut skipped = 0u64;
        for bounty_id in 1..=total {
            let key = DataKey::Bounty(bounty_id);
            if let Some(bounty) = env.storage().persistent().get::<DataKey, Bounty>(&key)
                && bounty.status == status
            {
                if skipped < offset {
                    skipped = skipped.saturating_add(1);
                    continue;
                }
                extend_persistent(env, &key);
                out.push_back(bounty);
                if (out.len() as usize) >= capped {
                    break;
                }
            }
        }
        out
    }

    /// Returns all reviewer verdict votes recorded for `bounty_id`.
    pub fn get_votes(env: &Env, bounty_id: u64) -> Vec<VoteRecord> {
        let voters_key = DataKey::BountyVoters(bounty_id);
        let voters: Vec<Address> = env
            .storage()
            .persistent()
            .get(&voters_key)
            .unwrap_or_else(|| Vec::new(env));
        let mut records: Vec<VoteRecord> = Vec::new(env);
        for voter in voters.iter() {
            if let Some(vote) = env
                .storage()
                .persistent()
                .get::<DataKey, VoteRecord>(&DataKey::Vote(bounty_id, voter))
            {
                records.push_back(vote);
            }
        }
        records
    }

    pub fn get_config(env: &Env) -> Result<EscrowConfig, EscrowError> {
        read_config(env)
    }

    pub fn bounty_count(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::BountyCount)
            .unwrap_or(0)
    }
}
