use soroban_sdk::{Address, BytesN, String, Symbol, contracttype};

pub const INSTANCE_BUMP_AMOUNT: u32 = 518_400;
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = 120_960;
pub const PERSISTENT_BUMP_AMOUNT: u32 = 1_036_800;
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = 241_920;
pub const BPS_DENOMINATOR: i128 = 10_000;

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BountyStatus {
    Open,
    Claimed,
    Submitted,
    Finalized,
    Expired,
    Cancelled,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum VerdictOutcome {
    Pending,
    Reproduced,
    FailedToReproduce,
    Inconclusive,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtocolParams {
    pub min_bond_bps: u32,
    pub min_bond_amount: i128,
    pub default_quorum_k: u32,
    pub claim_window_secs: u64,
    pub review_window_secs: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EscrowConfig {
    pub admin: Address,
    pub token: Address,
    pub reviewer_registry: Address,
    pub replication_registry: Address,
    pub treasury: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bounty {
    pub id: u64,
    pub sponsor: Address,
    pub title: String,
    pub artifact_hash: BytesN<32>,
    pub rubric_uri: String,
    pub domain: Symbol,
    pub reward_amount: i128,
    pub reviewer_pool: i128,
    pub required_quorum: u32,
    pub claim_deadline: u64,
    pub status: BountyStatus,
    pub claimant: Option<Address>,
    pub claim_bond_held: i128,
    pub claim_expires_at: u64,
    pub report_hash: Option<BytesN<32>>,
    pub report_uri: Option<String>,
    pub review_expires_at: u64,
    pub reproduced_votes: u32,
    pub failed_votes: u32,
    pub inconclusive_votes: u32,
    pub final_outcome: VerdictOutcome,
    pub certificate_id: Option<u64>,
    pub created_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoteRecord {
    pub reviewer: Address,
    pub verdict: VerdictOutcome,
    pub notes_hash: BytesN<32>,
    pub cast_at: u64,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    PendingAdmin,
    BountyCount,
    Bounty(u64),
    BountyVoters(u64),
    Vote(u64, Address),
    BountyCommitters(u64),
    VerdictCommit(u64, Address),
}
