use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum EscrowError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidAmount = 3,
    InvalidDeadline = 4,
    InvalidQuorum = 5,
    BountyNotFound = 6,
    InvalidStatus = 7,
    SelfClaimForbidden = 8,
    ClaimWindowActive = 9,
    ClaimWindowExpired = 10,
    UnauthorizedClaimant = 11,
    ReviewerNotAccredited = 12,
    ConflictOfInterest = 13,
    AlreadyVoted = 14,
    ReviewWindowExpired = 15,
    ReviewWindowActive = 16,
    DeadlineNotReached = 17,
    Overflow = 18,
    BatchTooLarge = 19,
    AlreadyCommitted = 20,
    CommitmentMissing = 21,
    InvalidCommitment = 22,
    NoPendingAdmin = 23,
}
