use soroban_sdk::{Address, BytesN, String, Symbol, contracttype};

pub const INSTANCE_BUMP_AMOUNT: u32 = 518_400;
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_AMOUNT: u32 = 1_036_800;
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = 241_920;

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum VerdictOutcome {
    Reproduced,
    FailedToReproduce,
    Inconclusive,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplicationCertificate {
    pub cert_id: u64,
    pub bounty_id: u64,
    pub artifact_hash: BytesN<32>,
    pub target_uri: String,
    pub report_hash: BytesN<32>,
    pub report_uri: String,
    pub domain: Symbol,
    pub replicator: Address,
    pub outcome: VerdictOutcome,
    pub quorum_votes: u32,
    pub issued_at: u64,
    pub disputed: bool,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    PendingAdmin,
    EscrowContract,
    CertCount,
    Cert(u64),
    ArtifactCerts(BytesN<32>),
}
