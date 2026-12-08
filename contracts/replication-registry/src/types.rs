use soroban_sdk::{Address, BytesN, String, Symbol, contracttype};

pub const INSTANCE_BUMP_AMOUNT: u32 = 518_400;
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_AMOUNT: u32 = 1_036_800;
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = 241_920;

/// Window after issuance during which a certificate can be publicly challenged (30 days).
pub const CHALLENGE_WINDOW_SECS: u64 = 2_592_000;
/// Maximum byte length of a challenge evidence URI.
pub const MAX_EVIDENCE_URI_LEN: u32 = 256;

/// Bond a challenger must lock to open a challenge. Stored once by the admin.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeBondConfig {
    pub token: Address,
    pub amount: i128,
}

/// Bond locked by one challenge, snapshotted at open so later config changes do not affect it.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChallengeBond {
    pub token: Address,
    pub amount: i128,
}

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

/// Lifecycle of a public certificate challenge.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ChallengeStatus {
    Open,
    Upheld,
    Rejected,
}

/// A public, evidence-backed challenge against a minted certificate.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateChallenge {
    pub challenge_id: u64,
    pub cert_id: u64,
    pub challenger: Address,
    pub evidence_hash: BytesN<32>,
    pub evidence_uri: String,
    pub opened_at: u64,
    pub status: ChallengeStatus,
    pub resolver: Option<Address>,
    pub resolved_at: u64,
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
    ReviewerRegistry,
    ChallengeCount,
    Challenge(u64),
    CertChallenges(u64),
    OpenChallenge(u64),
    ChallengeBondConfig,
    ChallengeBond(u64),
    ChallengeWindow,
}
