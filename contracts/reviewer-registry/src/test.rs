use soroban_sdk::{Address, BytesN, Env, symbol_short, testutils::Address as _};

use crate::errors::RegistryError;
use crate::types::ProtocolParams;
use crate::{ReviewerRegistry, ReviewerRegistryClient};

fn default_params() -> ProtocolParams {
    ProtocolParams {
        min_bond_bps: 1_000,
        min_bond_amount: 5_000_000,
        default_quorum_k: 2,
        claim_window_secs: 7 * 86_400,
        review_window_secs: 5 * 86_400,
    }
}

#[test]
fn test_initialize_and_register_reviewer() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);

    let admin = Address::generate(&env);
    let reviewer = Address::generate(&env);
    let aff = BytesN::from_array(&env, &[7u8; 32]);

    client.initialize(&admin, &default_params());
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.reviewer_count(), 0);

    client.register_reviewer(&reviewer, &symbol_short!("CS_SYS"), &aff);
    assert_eq!(client.reviewer_count(), 1);
    assert!(client.is_active_reviewer(&reviewer, &symbol_short!("CS_SYS")));
    assert!(!client.is_active_reviewer(&reviewer, &symbol_short!("BIOMED")));

    client.set_reviewer_status(&reviewer, &false);
    assert!(!client.is_active_reviewer(&reviewer, &symbol_short!("CS_SYS")));
}

#[test]
fn test_all_domain_and_admin_handoff() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);
    let reviewer = Address::generate(&env);
    let aff = BytesN::from_array(&env, &[3u8; 32]);

    client.initialize(&admin, &default_params());
    client.register_reviewer(&reviewer, &symbol_short!("ALL"), &aff);
    assert!(client.is_active_reviewer(&reviewer, &symbol_short!("BIOMED")));

    client.nominate_admin(&new_admin);
    client.accept_admin();
    assert_eq!(client.get_admin(), new_admin);
}

#[test]
fn test_reject_double_init_and_invalid_params() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);

    let mut bad = default_params();
    bad.min_bond_bps = 6_000;
    assert_eq!(
        client.try_initialize(&admin, &bad),
        Err(Ok(RegistryError::InvalidParams))
    );

    client.initialize(&admin, &default_params());
    assert_eq!(
        client.try_initialize(&admin, &default_params()),
        Err(Ok(RegistryError::AlreadyInitialized))
    );
}

#[test]
fn test_domain_steward_isolation() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let steward = Address::generate(&env);
    let rev_ok = Address::generate(&env);
    let rev_wrong = Address::generate(&env);
    let aff = BytesN::from_array(&env, &[5u8; 32]);

    client.initialize(&admin, &default_params());
    client.set_domain_steward(&symbol_short!("BIOMED"), &Some(steward.clone()));
    assert_eq!(
        client.get_domain_steward(&symbol_short!("BIOMED")),
        Some(steward.clone())
    );

    client.register_reviewer_by_steward(&steward, &rev_ok, &symbol_short!("BIOMED"), &aff);
    assert!(client.is_active_reviewer(&rev_ok, &symbol_short!("BIOMED")));

    assert_eq!(
        client.try_register_reviewer_by_steward(
            &steward,
            &rev_wrong,
            &symbol_short!("CS_SYS"),
            &aff
        ),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );
}
