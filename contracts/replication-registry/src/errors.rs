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
}
