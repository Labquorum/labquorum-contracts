use soroban_sdk::{Address, BytesN, String, Symbol, contractevent};

use crate::types::VerdictOutcome;

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateMinted {
    #[topic]
    pub cert_id: u64,
    #[topic]
    pub bounty_id: u64,
    pub artifact_hash: BytesN<32>,
    pub replicator: Address,
    pub domain: Symbol,
    pub outcome: VerdictOutcome,
    pub quorum_votes: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateDisputed {
    #[topic]
    pub cert_id: u64,
    pub disputed: bool,
}

/// Emitted when anyone opens an evidence-backed challenge against a certificate.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeOpened {
    #[topic]
    pub challenge_id: u64,
    #[topic]
    pub cert_id: u64,
    pub challenger: Address,
    pub evidence_hash: BytesN<32>,
    pub evidence_uri: String,
}

/// Emitted when the admin or the certificate domain's steward resolves a challenge.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeResolved {
    #[topic]
    pub challenge_id: u64,
    #[topic]
    pub cert_id: u64,
    pub resolver: Address,
    pub upheld: bool,
}

/// Emitted when the admin swaps this contract's WASM in place (contract ID is preserved).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractUpgraded {
    pub new_wasm_hash: BytesN<32>,
}
