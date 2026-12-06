use soroban_sdk::{Address, BytesN, Symbol, contractevent};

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
