#![no_std]

pub mod errors;
pub mod events;
pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{
    Address, BytesN, Env, String, Symbol, Vec, contract, contractimpl, symbol_short,
};

use crate::errors::RegistryError;
use crate::events::{AdminNominated, AdminTransferred, ParamsUpdated, RegistryInitialized, ReviewerAffiliationUpdated, ReviewerRegistered, ReviewerStatusUpdated, StewardUpdated, ContractUpgraded};
use crate::types::{
    DataKey, INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD, PERSISTENT_BUMP_AMOUNT,
    PERSISTENT_LIFETIME_THRESHOLD, ProtocolParams, ReviewerProfile,
};

#[contract]
pub struct ReviewerRegistry;

fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
}

fn extend_reviewer(env: &Env, key: &DataKey) {
    env.storage().persistent().extend_ttl(
        key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}

fn validate_params(params: &ProtocolParams) -> Result<(), RegistryError> {
    if params.min_bond_bps > 5_000
        || params.min_bond_amount < 0
        || params.default_quorum_k == 0
        || params.claim_window_secs < 60
        || params.review_window_secs < 60
    {
        return Err(RegistryError::InvalidParams);
    }
    Ok(())
}

fn read_admin(env: &Env) -> Result<Address, RegistryError> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(RegistryError::NotInitialized)
}

fn authorize_admin_or_steward(
    env: &Env,
    caller: &Address,
    domain: &Symbol,
) -> Result<(), RegistryError> {
    let admin = read_admin(env)?;
    if *caller == admin {
        admin.require_auth();
        return Ok(());
    }
    let steward_key = DataKey::DomainSteward(domain.clone());
    let assigned: Address = env
        .storage()
        .persistent()
        .get(&steward_key)
        .ok_or(RegistryError::UnauthorizedSteward)?;
    if assigned != *caller {
        return Err(RegistryError::UnauthorizedSteward);
    }
    caller.require_auth();
    Ok(())
}

fn update_reviewer_active(env: &Env, reviewer: Address, active: bool) -> Result<(), RegistryError> {
    let key = DataKey::Reviewer(reviewer.clone());
    let mut profile: ReviewerProfile = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(RegistryError::ReviewerNotFound)?;
    profile.active = active;
    env.storage().persistent().set(&key, &profile);
    extend_reviewer(env, &key);
    extend_instance(env);

    ReviewerStatusUpdated { reviewer, active }.publish(env);
    Ok(())
}

fn insert_reviewer(
    env: &Env,
    reviewer: Address,
    domain: Symbol,
    affiliation_hash: BytesN<32>,
) -> Result<(), RegistryError> {
    let key = DataKey::Reviewer(reviewer.clone());
    if env.storage().persistent().has(&key) {
        return Err(RegistryError::ReviewerAlreadyExists);
    }

    let profile = ReviewerProfile {
        reviewer: reviewer.clone(),
        domain: domain.clone(),
        affiliation_hash: affiliation_hash.clone(),
        active: true,
        verdicts_submitted: 0,
        quorum_agreements: 0,
        registered_at: env.ledger().timestamp(),
    };
    env.storage().persistent().set(&key, &profile);
    extend_reviewer(env, &key);

    let count: u64 = env
        .storage()
        .instance()
        .get(&DataKey::ReviewerCount)
        .unwrap_or(0);
    let next_count = count.checked_add(1).ok_or(RegistryError::Overflow)?;
    env.storage()
        .instance()
        .set(&DataKey::ReviewerCount, &next_count);

    // Map index to reviewer for pagination
    let index_key = DataKey::ReviewersPaginated(count);
    env.storage().persistent().set(&index_key, &reviewer);
    extend_reviewer(env, &index_key);

    extend_instance(env);

    ReviewerRegistered {
        reviewer,
        domain,
        affiliation_hash,
    }
    .publish(env);
    Ok(())
}

#[contractimpl]
impl ReviewerRegistry {
    /// Initializes protocol admin and governance parameters once.
    ///
    /// # Example
    /// ```text
    /// initialize(&admin, &ProtocolParams { min_bond_bps: 1000, ... })
    /// ```
    pub fn initialize(
        env: &Env,
        admin: Address,
        params: ProtocolParams,
    ) -> Result<(), RegistryError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(RegistryError::AlreadyInitialized);
        }
        admin.require_auth();
        validate_params(&params)?;

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Params, &params);
        env.storage().instance().set(&DataKey::ReviewerCount, &0u64);
        extend_instance(env);

        RegistryInitialized {
            admin,
            default_quorum_k: params.default_quorum_k,
            min_bond_bps: params.min_bond_bps,
        }
        .publish(env);
        Ok(())
    }

    /// Starts a two-step admin transfer by nominating a pending admin.
    pub fn nominate_admin(env: &Env, new_admin: Address) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);
        extend_instance(env);
        AdminNominated { nominee: new_admin }.publish(env);
        Ok(())
    }

    /// Completes admin handoff when signed by the nominated address.
    pub fn accept_admin(env: &Env) -> Result<(), RegistryError> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(RegistryError::NoPendingAdmin)?;
        pending.require_auth();
        let previous = env.storage().instance().get(&DataKey::Admin).ok_or(RegistryError::NotInitialized)?;
        env.storage().instance().set(&DataKey::Admin, &pending);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        extend_instance(env);
        AdminTransferred { previous, new_admin: pending }.publish(env);
        Ok(())
    }

    /// Upgrades this contract's code in place to an already-uploaded WASM `new_wasm_hash`.
    ///
    /// Storage and the contract ID are preserved. Admin only.
    pub fn upgrade(env: &Env, new_wasm_hash: BytesN<32>) -> Result<(), RegistryError> {
        let admin: Address = read_admin(env)?;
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

    /// Binds the authorized `BountyEscrow` contract allowed to record verdict statistics.
    pub fn set_escrow(env: &Env, escrow: Address) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::EscrowContract, &escrow);
        extend_instance(env);
        Ok(())
    }

    /// Updates protocol bond and timeout parameters, emitting `ParamsUpdated`.
    pub fn update_params(env: &Env, params: ProtocolParams) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        validate_params(&params)?;
        env.storage().instance().set(&DataKey::Params, &params);
        extend_instance(env);

        ParamsUpdated {
            min_bond_bps: params.min_bond_bps,
            min_bond_amount: params.min_bond_amount,
            default_quorum_k: params.default_quorum_k,
            claim_window_secs: params.claim_window_secs,
            review_window_secs: params.review_window_secs,
        }
        .publish(env);
        Ok(())
    }

    /// Assigns (`Some`) or revokes (`None`) an institutional steward for `domain`.
    pub fn set_domain_steward(
        env: &Env,
        domain: Symbol,
        steward: Option<Address>,
    ) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        let key = DataKey::DomainSteward(domain.clone());
        match steward.as_ref() {
            Some(addr) => {
                env.storage().persistent().set(&key, addr);
                extend_reviewer(env, &key);
            }
            None => {
                env.storage().persistent().remove(&key);
            }
        }
        extend_instance(env);
        StewardUpdated { domain, steward }.publish(env);
        Ok(())
    }

    /// Accredits a reviewer for `domain` (`ALL` grants cross-domain eligibility) as admin.
    pub fn register_reviewer(
        env: &Env,
        reviewer: Address,
        domain: Symbol,
        affiliation_hash: BytesN<32>,
    ) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        insert_reviewer(env, reviewer, domain, affiliation_hash)
    }

    /// Allows the delegated steward of `domain` to accredit a domain-scoped reviewer.
    pub fn register_reviewer_by_steward(
        env: &Env,
        steward: Address,
        reviewer: Address,
        domain: Symbol,
        affiliation_hash: BytesN<32>,
    ) -> Result<(), RegistryError> {
        let key = DataKey::DomainSteward(domain.clone());
        let assigned: Address = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(RegistryError::UnauthorizedSteward)?;
        if assigned != steward {
            return Err(RegistryError::UnauthorizedSteward);
        }
        steward.require_auth();
        insert_reviewer(env, reviewer, domain, affiliation_hash)
    }

    /// Accredits up to 20 reviewers in a single `domain` by protocol admin or the domain's steward.
    pub fn batch_register_reviewers(
        env: &Env,
        caller: Address,
        reviewers: Vec<Address>,
        domain: Symbol,
        affiliation_hashes: Vec<BytesN<32>>,
    ) -> Result<u32, RegistryError> {
        if reviewers.len() != affiliation_hashes.len() {
            return Err(RegistryError::LengthMismatch);
        }
        if reviewers.len() > 20 {
            return Err(RegistryError::BatchTooLarge);
        }
        authorize_admin_or_steward(env, &caller, &domain)?;
        for (reviewer, affiliation_hash) in reviewers.iter().zip(affiliation_hashes.iter()) {
            insert_reviewer(env, reviewer, domain.clone(), affiliation_hash)?;
        }
        Ok(reviewers.len())
    }

    /// Returns the delegated steward address configured for `domain`, if any.
    pub fn get_domain_steward(env: &Env, domain: Symbol) -> Option<Address> {
        let key = DataKey::DomainSteward(domain);
        let addr = env.storage().persistent().get(&key);
        if addr.is_some() {
            extend_reviewer(env, &key);
        }
        addr
    }

    /// Activates or suspends an accredited reviewer account as admin.
    pub fn set_reviewer_status(
        env: &Env,
        reviewer: Address,
        active: bool,
    ) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        update_reviewer_active(env, reviewer, active)
    }

    /// Activates or suspends a reviewer by protocol admin or the active steward of the reviewer's domain.
    pub fn set_reviewer_status_by_steward(
        env: &Env,
        caller: Address,
        reviewer: Address,
        active: bool,
    ) -> Result<(), RegistryError> {
        let key = DataKey::Reviewer(reviewer.clone());
        let profile: ReviewerProfile = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(RegistryError::ReviewerNotFound)?;
        authorize_admin_or_steward(env, &caller, &profile.domain)?;
        update_reviewer_active(env, reviewer, active)
    }

    /// Updates a reviewer's `affiliation_hash` when an institution rotates attestations.
    /// Callable by the protocol admin or the active steward of the reviewer's domain.
    pub fn update_affiliation_hash(
        env: &Env,
        caller: Address,
        reviewer: Address,
        affiliation_hash: BytesN<32>,
    ) -> Result<(), RegistryError> {
        let key = DataKey::Reviewer(reviewer.clone());
        let mut profile: ReviewerProfile = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(RegistryError::ReviewerNotFound)?;
        authorize_admin_or_steward(env, &caller, &profile.domain)?;

        profile.affiliation_hash = affiliation_hash.clone();
        env.storage().persistent().set(&key, &profile);
        extend_reviewer(env, &key);
        extend_instance(env);

        ReviewerAffiliationUpdated {
            reviewer,
            affiliation_hash,
        }
        .publish(env);
        Ok(())
    }

    /// Increments verdict and quorum agreement counters; callable only by bound escrow contract.
    pub fn record_verdict_stats(
        env: &Env,
        reviewer: Address,
        agreed_with_quorum: bool,
    ) -> Result<(), RegistryError> {
        let escrow: Address = env
            .storage()
            .instance()
            .get(&DataKey::EscrowContract)
            .ok_or(RegistryError::NotInitialized)?;
        escrow.require_auth();

        let key = DataKey::Reviewer(reviewer);
        let mut profile: ReviewerProfile = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(RegistryError::ReviewerNotFound)?;

        profile.verdicts_submitted = profile
            .verdicts_submitted
            .checked_add(1)
            .ok_or(RegistryError::Overflow)?;
        if agreed_with_quorum {
            profile.quorum_agreements = profile
                .quorum_agreements
                .checked_add(1)
                .ok_or(RegistryError::Overflow)?;
        }

        env.storage().persistent().set(&key, &profile);
        extend_reviewer(env, &key);
        Ok(())
    }

    /// Returns `true` if `reviewer` is active for `domain` (or accredited under `ALL`).
    pub fn is_active_reviewer(env: &Env, reviewer: Address, domain: Symbol) -> bool {
        let key = DataKey::Reviewer(reviewer);
        let Some(profile): Option<ReviewerProfile> = env.storage().persistent().get(&key) else {
            return false;
        };
        extend_reviewer(env, &key);
        profile.active && (profile.domain == domain || profile.domain == symbol_short!("ALL"))
    }

    /// Returns a reviewer's accreditation profile and extends persistent TTL if present.
    pub fn get_reviewer(env: &Env, reviewer: Address) -> Option<ReviewerProfile> {
        let key = DataKey::Reviewer(reviewer);
        let profile = env.storage().persistent().get(&key);
        if profile.is_some() {
            extend_reviewer(env, &key);
        }
        profile
    }

    /// Returns active protocol parameters (`min_bond_bps`, quorum, window durations).
    pub fn get_params(env: &Env) -> Result<ProtocolParams, RegistryError> {
        env.storage()
            .instance()
            .get(&DataKey::Params)
            .ok_or(RegistryError::NotInitialized)
    }

    /// Returns the active protocol admin address.
    pub fn get_admin(env: &Env) -> Result<Address, RegistryError> {
        read_admin(env)
    }

    /// Returns total registered reviewers.
    pub fn reviewer_count(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::ReviewerCount)
            .unwrap_or(0)
    }

    /// Returns up to 25 reviewer profiles starting from 0-based `offset`.
    pub fn get_reviewers_paginated(env: &Env, offset: u64, limit: u32) -> Vec<ReviewerProfile> {
        let mut out = Vec::new(env);
        let total = Self::reviewer_count(env);
        if offset >= total || limit == 0 {
            return out;
        }
        let capped = if limit > 25 { 25u64 } else { u64::from(limit) };
        let start = offset;
        let end = start.saturating_add(capped).min(total);
        for i in start..end {
            let index_key = DataKey::ReviewersPaginated(i);
            if let Some(reviewer_addr) = env.storage().persistent().get::<DataKey, Address>(&index_key) {
                extend_reviewer(env, &index_key);
                if let Some(profile) = Self::get_reviewer(env, reviewer_addr) {
                    out.push_back(profile);
                }
            }
        }
        out
    }
}
