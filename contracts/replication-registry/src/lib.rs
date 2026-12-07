#![no_std]

pub mod errors;
pub mod events;
pub mod types;

#[cfg(test)]
mod test;
#[cfg(test)]
mod test_challenge;

use soroban_sdk::{
    Address, BytesN, Env, String, Symbol, Vec, contract, contractclient, contractimpl, token,
};

use crate::errors::RepRegistryError;
use crate::events::{AdminNominated, AdminTransferred, CertificateDisputed, CertificateMinted, ChallengeBondSettled, ChallengeBondUpdated, ChallengeOpened, ChallengeResolved, EscrowUpdated, ReviewerRegistryUpdated, ContractUpgraded};
use crate::types::{
    CHALLENGE_WINDOW_SECS, CertificateChallenge, ChallengeBond, ChallengeBondConfig,
    ChallengeStatus, DataKey, INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD,
    MAX_EVIDENCE_URI_LEN, PERSISTENT_BUMP_AMOUNT, PERSISTENT_LIFETIME_THRESHOLD,
    ReplicationCertificate, VerdictOutcome,
};

/// Minimal view of `reviewer_registry` used to authorize domain stewards.
#[contractclient(name = "ReviewerRegistryClient")]
pub trait ReviewerRegistryInterface {
    fn get_domain_steward(env: Env, domain: Symbol) -> Option<Address>;
}

#[contract]
pub struct ReplicationRegistry;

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

fn read_cert(env: &Env, cert_id: u64) -> Result<ReplicationCertificate, RepRegistryError> {
    env.storage()
        .persistent()
        .get(&DataKey::Cert(cert_id))
        .ok_or(RepRegistryError::CertNotFound)
}

fn write_cert(env: &Env, cert: &ReplicationCertificate) {
    let key = DataKey::Cert(cert.cert_id);
    env.storage().persistent().set(&key, cert);
    extend_persistent(env, &key);
}

fn write_challenge(env: &Env, challenge: &CertificateChallenge) {
    let key = DataKey::Challenge(challenge.challenge_id);
    env.storage().persistent().set(&key, challenge);
    extend_persistent(env, &key);
}

/// Returns true when `caller` is the admin or the configured steward of `domain`.
fn is_admin_or_steward(
    env: &Env,
    caller: &Address,
    domain: &Symbol,
) -> Result<bool, RepRegistryError> {
    if *caller == read_admin(env)? {
        return Ok(true);
    }
    let registry: Option<Address> = env.storage().instance().get(&DataKey::ReviewerRegistry);
    if let Some(registry) = registry {
        let steward = ReviewerRegistryClient::new(env, &registry).get_domain_steward(domain);
        return Ok(steward.as_ref() == Some(caller));
    }
    Ok(false)
}

fn read_admin(env: &Env) -> Result<Address, RepRegistryError> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(RepRegistryError::NotInitialized)
}

#[contractimpl]
impl ReplicationRegistry {
    /// Initializes the certificate registry with the protocol `admin`.
    pub fn initialize(env: &Env, admin: Address) -> Result<(), RepRegistryError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(RepRegistryError::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::CertCount, &0u64);
        extend_instance(env);
        Ok(())
    }

    /// Starts a two-step admin transfer by nominating a pending admin.
    pub fn nominate_admin(env: &Env, new_admin: Address) -> Result<(), RepRegistryError> {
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
    pub fn accept_admin(env: &Env) -> Result<(), RepRegistryError> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(RepRegistryError::NoPendingAdmin)?;
        pending.require_auth();
        let previous = read_admin(env)?;
        env.storage().instance().set(&DataKey::Admin, &pending);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        extend_instance(env);
        AdminTransferred { previous, new_admin: pending }.publish(env);
        Ok(())
    }

    /// Upgrades this contract's code in place to an already-uploaded WASM `new_wasm_hash`.
    ///
    /// Storage and the contract ID are preserved. Admin only.
    pub fn upgrade(env: &Env, new_wasm_hash: BytesN<32>) -> Result<(), RepRegistryError> {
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

    /// Binds the authorized `BountyEscrow` contract allowed to mint certificates.
    pub fn set_escrow(env: &Env, escrow: Address) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::EscrowContract, &escrow);
        extend_instance(env);
        EscrowUpdated { escrow }.publish(env);
        Ok(())
    }

    /// Mints an immutable replication certificate on quorum settlement (`Reproduced` / `FailedToReproduce`).
    #[allow(clippy::too_many_arguments)]
    pub fn mint_certificate(
        env: &Env,
        bounty_id: u64,
        artifact_hash: BytesN<32>,
        target_uri: String,
        report_hash: BytesN<32>,
        report_uri: String,
        domain: Symbol,
        replicator: Address,
        outcome: VerdictOutcome,
        quorum_votes: u32,
    ) -> Result<u64, RepRegistryError> {
        let escrow: Address = env
            .storage()
            .instance()
            .get(&DataKey::EscrowContract)
            .ok_or(RepRegistryError::NotInitialized)?;
        escrow.require_auth();

        let current: u64 = env
            .storage()
            .instance()
            .get(&DataKey::CertCount)
            .unwrap_or(0);
        let cert_id = current.checked_add(1).ok_or(RepRegistryError::Overflow)?;
        env.storage().instance().set(&DataKey::CertCount, &cert_id);

        let cert = ReplicationCertificate {
            cert_id,
            bounty_id,
            artifact_hash: artifact_hash.clone(),
            target_uri,
            report_hash,
            report_uri,
            domain: domain.clone(),
            replicator: replicator.clone(),
            outcome,
            quorum_votes,
            issued_at: env.ledger().timestamp(),
            disputed: false,
        };

        let cert_key = DataKey::Cert(cert_id);
        env.storage().persistent().set(&cert_key, &cert);
        extend_persistent(env, &cert_key);

        let art_key = DataKey::ArtifactCerts(artifact_hash.clone());
        let mut list: Vec<u64> = env
            .storage()
            .persistent()
            .get(&art_key)
            .unwrap_or_else(|| Vec::new(env));
        list.push_back(cert_id);
        env.storage().persistent().set(&art_key, &list);
        extend_persistent(env, &art_key);
        extend_instance(env);

        CertificateMinted {
            cert_id,
            bounty_id,
            artifact_hash,
            replicator,
            domain,
            outcome,
            quorum_votes,
        }
        .publish(env);

        Ok(cert_id)
    }

    /// Marks or clears `disputed` status on an existing certificate as protocol admin.
    pub fn flag_disputed(env: &Env, cert_id: u64, disputed: bool) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();

        let mut cert = read_cert(env, cert_id)?;
        cert.disputed = disputed;
        write_cert(env, &cert);
        extend_instance(env);

        CertificateDisputed { cert_id, disputed }.publish(env);
        Ok(())
    }

    /// Fetches a single certificate by 1-based ID and extends its persistent TTL.
    pub fn get_certificate(env: &Env, cert_id: u64) -> Option<ReplicationCertificate> {
        let key = DataKey::Cert(cert_id);
        let cert = env.storage().persistent().get(&key);
        if cert.is_some() {
            extend_persistent(env, &key);
        }
        cert
    }

    /// Returns up to 25 certificates starting from 0-based `offset`.
    pub fn get_certificates_paginated(
        env: &Env,
        offset: u64,
        limit: u32,
    ) -> Vec<ReplicationCertificate> {
        let mut out = Vec::new(env);
        let total = Self::cert_count(env);
        if offset >= total || limit == 0 {
            return out;
        }
        let capped = if limit > 25 { 25u64 } else { u64::from(limit) };
        let start = offset.saturating_add(1);
        let end = start.saturating_add(capped).min(total.saturating_add(1));
        for cert_id in start..end {
            if let Some(cert) = Self::get_certificate(env, cert_id) {
                out.push_back(cert);
            }
        }
        out
    }

    pub fn get_certs_by_artifact(env: &Env, artifact_hash: BytesN<32>) -> Vec<u64> {
        let key = DataKey::ArtifactCerts(artifact_hash);
        let list: Option<Vec<u64>> = env.storage().persistent().get(&key);
        if let Some(v) = list {
            extend_persistent(env, &key);
            v
        } else {
            Vec::new(env)
        }
    }

    pub fn cert_count(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::CertCount)
            .unwrap_or(0)
    }

    /// Binds `reviewer_registry` so domain stewards can resolve challenges in their domain.
    pub fn set_reviewer_registry(env: &Env, registry: Address) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::ReviewerRegistry, &registry);
        extend_instance(env);
        ReviewerRegistryUpdated { registry }.publish(env);
        Ok(())
    }

    /// Returns the bound `reviewer_registry` address, if configured.
    pub fn get_reviewer_registry(env: &Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::ReviewerRegistry)
    }

    /// Sets the bond a challenger must lock to open a challenge. An `amount` of 0 removes the bond.
    ///
    /// The bond is refunded if the challenge is upheld and paid to the certificate's replicator if
    /// it is rejected, so frivolous challenges cost the challenger and compensate the replicator.
    pub fn set_challenge_bond(
        env: &Env,
        token: Address,
        amount: i128,
    ) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        if amount < 0 {
            return Err(RepRegistryError::InvalidBond);
        }
        if amount == 0 {
            env.storage()
                .instance()
                .remove(&DataKey::ChallengeBondConfig);
        } else {
            env.storage().instance().set(
                &DataKey::ChallengeBondConfig,
                &ChallengeBondConfig {
                    token: token.clone(),
                    amount,
                },
            );
        }
        extend_instance(env);
        ChallengeBondUpdated { token, amount }.publish(env);
        Ok(())
    }

    /// Returns the current challenge bond, if one is configured.
    pub fn get_challenge_bond(env: &Env) -> Option<ChallengeBondConfig> {
        env.storage().instance().get(&DataKey::ChallengeBondConfig)
    }

    /// Returns the bond still locked by an open challenge, if any.
    pub fn get_challenge_bond_held(env: &Env, challenge_id: u64) -> Option<ChallengeBond> {
        env.storage()
            .persistent()
            .get(&DataKey::ChallengeBond(challenge_id))
    }

    /// Opens a public challenge against `cert_id` with a SHA-256 evidence commitment and URI.
    ///
    /// Allowed within [`CHALLENGE_WINDOW_SECS`] of issuance, by anyone except the certificate's
    /// replicator, while no other challenge is open and the certificate is not already disputed.
    /// When a challenge bond is configured, the challenger must authorize transferring it here.

    /// Returns the challenge window in seconds. Defaults to [`CHALLENGE_WINDOW_SECS`].
    pub fn get_challenge_window(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::ChallengeWindow)
            .unwrap_or(CHALLENGE_WINDOW_SECS)
    }

    /// Sets the challenge window in seconds. Restricted to admin.
    /// Values must be between 1 day and 180 days inclusive.
    pub fn set_challenge_window(env: &Env, secs: u64) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();

        const MIN_WINDOW: u64 = 86_400; // 1 day
        const MAX_WINDOW: u64 = 15_552_000; // 180 days

        if secs < MIN_WINDOW || secs > MAX_WINDOW {
            return Err(RepRegistryError::InvalidChallengeWindow);
        }

        env.storage().instance().set(&DataKey::ChallengeWindow, &secs);
        events::ChallengeWindowUpdated { secs }.publish(env);

        Ok(())
    }

    pub fn open_challenge(
        env: &Env,
        challenger: Address,
        cert_id: u64,
        evidence_hash: BytesN<32>,
        evidence_uri: String,
    ) -> Result<u64, RepRegistryError> {
        challenger.require_auth();
        let cert = read_cert(env, cert_id)?;
        if cert.replicator == challenger {
            return Err(RepRegistryError::SelfChallenge);
        }
        if cert.disputed {
            return Err(RepRegistryError::CertAlreadyDisputed);
        }
        let now = env.ledger().timestamp();
        if now > cert.issued_at.saturating_add(Self::get_challenge_window(env)) {
            return Err(RepRegistryError::ChallengeWindowClosed);
        }
        if evidence_uri.is_empty() || evidence_uri.len() > MAX_EVIDENCE_URI_LEN {
            return Err(RepRegistryError::InvalidEvidence);
        }
        let open_key = DataKey::OpenChallenge(cert_id);
        if env.storage().persistent().has(&open_key) {
            return Err(RepRegistryError::ChallengeAlreadyOpen);
        }

        let challenge_id = Self::challenge_count(env)
            .checked_add(1)
            .ok_or(RepRegistryError::Overflow)?;
        env.storage()
            .instance()
            .set(&DataKey::ChallengeCount, &challenge_id);

        let challenge = CertificateChallenge {
            challenge_id,
            cert_id,
            challenger: challenger.clone(),
            evidence_hash: evidence_hash.clone(),
            evidence_uri: evidence_uri.clone(),
            opened_at: now,
            status: ChallengeStatus::Open,
            resolver: None,
            resolved_at: 0,
        };
        write_challenge(env, &challenge);

        let mut bond_amount: i128 = 0;
        if let Some(cfg) = Self::get_challenge_bond(env) {
            token::Client::new(env, &cfg.token).transfer(
                &challenger,
                env.current_contract_address(),
                &cfg.amount,
            );
            bond_amount = cfg.amount;
            let bond_key = DataKey::ChallengeBond(challenge_id);
            env.storage().persistent().set(
                &bond_key,
                &ChallengeBond {
                    token: cfg.token,
                    amount: cfg.amount,
                },
            );
            extend_persistent(env, &bond_key);
        }

        env.storage().persistent().set(&open_key, &challenge_id);
        extend_persistent(env, &open_key);

        let list_key = DataKey::CertChallenges(cert_id);
        let mut list: Vec<u64> = env
            .storage()
            .persistent()
            .get(&list_key)
            .unwrap_or_else(|| Vec::new(env));
        list.push_back(challenge_id);
        env.storage().persistent().set(&list_key, &list);
        extend_persistent(env, &list_key);
        extend_instance(env);

        ChallengeOpened {
            challenge_id,
            cert_id,
            challenger,
            evidence_hash,
            evidence_uri,
            bond_amount,
        }
        .publish(env);

        Ok(challenge_id)
    }

    /// Resolves an open challenge as admin or the steward of the certificate's domain.
    ///
    /// Upholding marks the certificate `disputed`; rejecting leaves it untouched. Either way the
    /// certificate becomes challengeable again (until its window closes).
    pub fn resolve_challenge(
        env: &Env,
        resolver: Address,
        challenge_id: u64,
        upheld: bool,
    ) -> Result<(), RepRegistryError> {
        resolver.require_auth();
        let mut challenge =
            Self::get_challenge(env, challenge_id).ok_or(RepRegistryError::ChallengeNotFound)?;
        if challenge.status != ChallengeStatus::Open {
            return Err(RepRegistryError::ChallengeNotOpen);
        }
        let mut cert = read_cert(env, challenge.cert_id)?;
        if !is_admin_or_steward(env, &resolver, &cert.domain)? {
            return Err(RepRegistryError::Unauthorized);
        }

        challenge.status = if upheld {
            ChallengeStatus::Upheld
        } else {
            ChallengeStatus::Rejected
        };
        challenge.resolver = Some(resolver.clone());
        challenge.resolved_at = env.ledger().timestamp();
        write_challenge(env, &challenge);
        env.storage()
            .persistent()
            .remove(&DataKey::OpenChallenge(challenge.cert_id));

        if upheld {
            cert.disputed = true;
            write_cert(env, &cert);
            CertificateDisputed {
                cert_id: cert.cert_id,
                disputed: true,
            }
            .publish(env);
        }
        extend_instance(env);

        ChallengeResolved {
            challenge_id,
            cert_id: challenge.cert_id,
            resolver,
            upheld,
        }
        .publish(env);

        let bond_key = DataKey::ChallengeBond(challenge_id);
        if let Some(bond) = env
            .storage()
            .persistent()
            .get::<DataKey, ChallengeBond>(&bond_key)
        {
            env.storage().persistent().remove(&bond_key);
            let recipient = if upheld {
                challenge.challenger.clone()
            } else {
                cert.replicator.clone()
            };
            token::Client::new(env, &bond.token).transfer(
                &env.current_contract_address(),
                &recipient,
                &bond.amount,
            );
            ChallengeBondSettled {
                challenge_id,
                cert_id: challenge.cert_id,
                recipient,
                amount: bond.amount,
                refunded: upheld,
            }
            .publish(env);
        }
        Ok(())
    }

    /// Fetches a challenge by 1-based ID.
    pub fn get_challenge(env: &Env, challenge_id: u64) -> Option<CertificateChallenge> {
        let key = DataKey::Challenge(challenge_id);
        let challenge = env.storage().persistent().get(&key);
        if challenge.is_some() {
            extend_persistent(env, &key);
        }
        challenge
    }

    /// Returns all challenge IDs ever filed against `cert_id`, oldest first.
    pub fn get_cert_challenges(env: &Env, cert_id: u64) -> Vec<u64> {
        env.storage()
            .persistent()
            .get(&DataKey::CertChallenges(cert_id))
            .unwrap_or_else(|| Vec::new(env))
    }

    /// Returns the currently open challenge ID for `cert_id`, if any.
    pub fn get_open_challenge(env: &Env, cert_id: u64) -> Option<u64> {
        env.storage()
            .persistent()
            .get(&DataKey::OpenChallenge(cert_id))
    }

    /// Returns up to 25 challenges starting from 0-based `offset`.
    pub fn get_challenges_paginated(
        env: &Env,
        offset: u64,
        limit: u32,
    ) -> Vec<CertificateChallenge> {
        let mut out = Vec::new(env);
        let total = Self::challenge_count(env);
        if offset >= total || limit == 0 {
            return out;
        }
        let capped = u64::from(limit.min(25));
        let start = offset.saturating_add(1);
        let end = start.saturating_add(capped).min(total.saturating_add(1));
        for id in start..end {
            if let Some(c) = Self::get_challenge(env, id) {
                out.push_back(c);
            }
        }
        out
    }

    /// Total number of challenges ever opened.
    pub fn challenge_count(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::ChallengeCount)
            .unwrap_or(0)
    }

    pub fn get_admin(env: &Env) -> Result<Address, RepRegistryError> {
        read_admin(env)
    }
}
