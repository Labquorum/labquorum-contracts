#![no_std]

pub mod errors;
pub mod events;
pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{Address, BytesN, Env, String, Symbol, Vec, contract, contractimpl};

use crate::errors::RepRegistryError;
use crate::events::{CertificateDisputed, CertificateMinted};
use crate::types::{
    DataKey, INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD, PERSISTENT_BUMP_AMOUNT,
    PERSISTENT_LIFETIME_THRESHOLD, ReplicationCertificate, VerdictOutcome,
};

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
        env.storage().instance().set(&DataKey::Admin, &pending);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        extend_instance(env);
        Ok(())
    }

    /// Binds the authorized `BountyEscrow` contract allowed to mint certificates.
    pub fn set_escrow(env: &Env, escrow: Address) -> Result<(), RepRegistryError> {
        let admin = read_admin(env)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::EscrowContract, &escrow);
        extend_instance(env);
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

        let key = DataKey::Cert(cert_id);
        let mut cert: ReplicationCertificate = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(RepRegistryError::CertNotFound)?;
        cert.disputed = disputed;
        env.storage().persistent().set(&key, &cert);
        extend_persistent(env, &key);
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

    pub fn get_admin(env: &Env) -> Result<Address, RepRegistryError> {
        read_admin(env)
    }
}
