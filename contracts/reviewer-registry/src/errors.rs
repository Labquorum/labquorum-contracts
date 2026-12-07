use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RegistryError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidParams = 3,
    ReviewerAlreadyExists = 4,
    ReviewerNotFound = 5,
    NoPendingAdmin = 6,
    Overflow = 7,
    UnauthorizedSteward = 8,
    BatchTooLarge = 9,
    LengthMismatch = 10,
}
