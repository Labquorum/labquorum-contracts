use soroban_sdk::{Address, BytesN, String, Symbol, contractevent};

use crate::types::VerdictOutcome;

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyCreated {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub sponsor: Address,
    pub domain: Symbol,
    pub artifact_hash: BytesN<32>,
    pub reward_amount: i128,
    pub reviewer_pool: i128,
    pub required_quorum: u32,
    pub claim_deadline: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyToppedUp {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub sponsor: Address,
    pub additional_amount: i128,
    pub new_reward_amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyPoolToppedUp {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub sponsor: Address,
    pub pool_added: i128,
    pub new_reviewer_pool: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyCancelled {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub sponsor: Address,
    pub refunded_amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyClaimed {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub claimant: Address,
    pub bond_amount: i128,
    pub claim_expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimSlashed {
    #[topic]
    pub bounty_id: u64,
    pub forfeited_bond: i128,
    pub expired_bounty: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplicationSubmitted {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub claimant: Address,
    pub report_hash: BytesN<32>,
    pub report_uri: String,
    pub review_expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerdictCommitted {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub reviewer: Address,
    pub commitment: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerdictCast {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub reviewer: Address,
    pub verdict: VerdictOutcome,
    pub notes_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyFinalized {
    #[topic]
    pub bounty_id: u64,
    pub outcome: VerdictOutcome,
    pub replicator: Address,
    pub reward_paid: i128,
    pub reviewer_fee_paid: i128,
    pub certificate_id: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubmissionRejected {
    #[topic]
    pub bounty_id: u64,
    pub bond_slashed: i128,
    pub reopened: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyExpired {
    #[topic]
    pub bounty_id: u64,
    pub sponsor_refund: i128,
    pub claimant_bond_refund: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyDeadlineExtended {
    #[topic]
    pub bounty_id: u64,
    #[topic]
    pub sponsor: Address,
    pub old_deadline: u64,
    pub new_deadline: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreasuryUpdated {
    pub treasury: Address,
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

/// Emitted when the admin swaps this contract's WASM in place (contract ID is preserved).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractUpgraded {
    pub new_wasm_hash: BytesN<32>,
}

