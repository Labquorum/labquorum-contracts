use soroban_sdk::{Address, BytesN, Symbol, contractevent};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryInitialized {
    #[topic]
    pub admin: Address,
    pub default_quorum_k: u32,
    pub min_bond_bps: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewerRegistered {
    #[topic]
    pub reviewer: Address,
    #[topic]
    pub domain: Symbol,
    pub affiliation_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewerStatusUpdated {
    #[topic]
    pub reviewer: Address,
    pub active: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParamsUpdated {
    pub min_bond_bps: u32,
    pub min_bond_amount: i128,
    pub default_quorum_k: u32,
    pub claim_window_secs: u64,
    pub review_window_secs: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StewardUpdated {
    #[topic]
    pub domain: Symbol,
    pub steward: Option<Address>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewerAffiliationUpdated {
    #[topic]
    pub reviewer: Address,
    pub affiliation_hash: BytesN<32>,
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

