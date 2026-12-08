use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RepRegistryError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    CertNotFound = 3,
    Overflow = 4,
    NoPendingAdmin = 5,
    ChallengeWindowClosed = 6,
    ChallengeAlreadyOpen = 7,
    ChallengeNotFound = 8,
    ChallengeNotOpen = 9,
    Unauthorized = 10,
    InvalidEvidence = 11,
    SelfChallenge = 12,
    CertAlreadyDisputed = 13,
    InvalidBond = 14,
    InvalidChallengeWindow = 15,
}
