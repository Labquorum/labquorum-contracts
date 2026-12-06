#![no_std]

pub mod errors;
pub mod events;
pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, symbol_short, Address, BytesN, Env, Symbol};

use crate::errors::RegistryError;
use crate::events::{
    ParamsUpdated, RegistryInitialized, ReviewerRegistered, ReviewerStatusUpdated, StewardUpdated,
};
use crate::types::{
    DataKey, ProtocolParams, ReviewerProfile, INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD,
    PERSISTENT_BUMP_AMOUNT, PERSISTENT_LIFETIME_THRESHOLD,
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
        env.storage()
            .instance()
            .set(&DataKey::ReviewerCount, &0u64);
        extend_instance(env);

        RegistryInitialized {
            admin,
            default_quorum_k: params.default_quorum_k,
            min_bond_bps: params.min_bond_bps,
        }
        .publish(env);
        Ok(())
    }

    pub fn nominate_admin(env: &Env, new_admin: Address) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);
        extend_instance(env);
        Ok(())
    }

    pub fn accept_admin(env: &Env) -> Result<(), RegistryError> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(RegistryError::NoPendingAdmin)?;
        pending.require_auth();
        env.storage().instance().set(&DataKey::Admin, &pending);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        extend_instance(env);
        Ok(())
    }

    pub fn set_escrow(env: &Env, escrow: Address) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::EscrowContract, &escrow);
        extend_instance(env);
        Ok(())
    }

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

    pub fn get_domain_steward(env: &Env, domain: Symbol) -> Option<Address> {
        let key = DataKey::DomainSteward(domain);
        let addr = env.storage().persistent().get(&key);
        if addr.is_some() {
            extend_reviewer(env, &key);
        }
        addr
    }

    pub fn set_reviewer_status(
        env: &Env,
        reviewer: Address,
        active: bool,
    ) -> Result<(), RegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();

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

    pub fn is_active_reviewer(env: &Env, reviewer: Address, domain: Symbol) -> bool {
        let key = DataKey::Reviewer(reviewer);
        let Some(profile): Option<ReviewerProfile> = env.storage().persistent().get(&key) else {
            return false;
        };
        extend_reviewer(env, &key);
        profile.active && (profile.domain == domain || profile.domain == symbol_short!("ALL"))
    }

    pub fn get_reviewer(env: &Env, reviewer: Address) -> Option<ReviewerProfile> {
        let key = DataKey::Reviewer(reviewer);
        let profile = env.storage().persistent().get(&key);
        if profile.is_some() {
            extend_reviewer(env, &key);
        }
        profile
    }

    pub fn get_params(env: &Env) -> Result<ProtocolParams, RegistryError> {
        env.storage()
            .instance()
            .get(&DataKey::Params)
            .ok_or(RegistryError::NotInitialized)
    }

    pub fn get_admin(env: &Env) -> Result<Address, RegistryError> {
        read_admin(env)
    }

    pub fn reviewer_count(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::ReviewerCount)
            .unwrap_or(0)
    }
}
