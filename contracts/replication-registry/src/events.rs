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
    /// Bond locked by the challenger (0 when no bond is configured).
    pub bond_amount: i128,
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

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminNominated {
    #[topic]
    pub nominee: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferred {
    #[topic]
    pub previous: Address,
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EscrowUpdated {
    #[topic]
    pub escrow: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewerRegistryUpdated {
    #[topic]
    pub registry: Address,
}

/// Emitted when the admin swaps this contract's WASM in place (contract ID is preserved).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractUpgraded {
    pub new_wasm_hash: BytesN<32>,
}

/// Emitted when a resolved challenge's bond is paid out: refunded to the challenger if upheld,
/// or paid to the certificate's replicator if rejected.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeBondSettled {
    #[topic]
    pub challenge_id: u64,
    #[topic]
    pub cert_id: u64,
    pub recipient: Address,
    pub amount: i128,
    pub refunded: bool,
}

/// Emitted when the admin sets or clears the challenge bond.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeBondUpdated {
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeWindowUpdated {
    pub secs: u64,
}

