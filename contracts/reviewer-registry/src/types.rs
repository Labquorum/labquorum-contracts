use soroban_sdk::{Address, BytesN, Symbol, contracttype};

pub const INSTANCE_BUMP_AMOUNT: u32 = 518_400; // ~30 days at 5s ledgers
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = 120_960; // ~7 days
pub const PERSISTENT_BUMP_AMOUNT: u32 = 1_036_800; // ~60 days
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = 241_920; // ~14 days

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
pub struct ReviewerProfile {
    pub reviewer: Address,
    pub domain: Symbol,
    pub affiliation_hash: BytesN<32>,
    pub active: bool,
    pub verdicts_submitted: u64,
    pub quorum_agreements: u64,
    pub registered_at: u64,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    PendingAdmin,
    EscrowContract,
    Params,
    ReviewerCount,
    ReviewersPaginated(u64),
    Reviewer(Address),
    DomainSteward(Symbol),
}
