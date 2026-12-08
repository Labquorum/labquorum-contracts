use soroban_sdk::{
    Address, BytesN, Env, symbol_short,
    testutils::{Address as _, Events as _},
    xdr,
};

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
fn test_reviewer_pagination() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);

    let admin = Address::generate(&env);
    client.initialize(&admin, &default_params());

    let aff = BytesN::from_array(&env, &[1u8; 32]);
    let mut reviewers = soroban_sdk::Vec::new(&env);
    for _ in 0..5 {
        let r = Address::generate(&env);
        reviewers.push_back(r.clone());
        client.register_reviewer(&r, &symbol_short!("TEST"), &aff);
    }

    assert_eq!(client.reviewer_count(), 5);

    // Page 1: 0-3
    let page1 = client.get_reviewers_paginated(&0, &3);
    assert_eq!(page1.len(), 3);
    assert_eq!(page1.get(0).unwrap().reviewer, reviewers.get(0).unwrap());
    assert_eq!(page1.get(1).unwrap().reviewer, reviewers.get(1).unwrap());
    assert_eq!(page1.get(2).unwrap().reviewer, reviewers.get(2).unwrap());

    // Page 2: 3-5
    let page2 = client.get_reviewers_paginated(&3, &3);
    assert_eq!(page2.len(), 2);
    assert_eq!(page2.get(0).unwrap().reviewer, reviewers.get(3).unwrap());
    assert_eq!(page2.get(1).unwrap().reviewer, reviewers.get(4).unwrap());

    // Offset beyond count
    let page3 = client.get_reviewers_paginated(&5, &3);
    assert_eq!(page3.len(), 0);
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

#[test]
fn test_steward_and_params_updated_events() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let steward = Address::generate(&env);

    client.initialize(&admin, &default_params());
    client.set_domain_steward(&symbol_short!("CS_SYS"), &Some(steward.clone()));
    let steward_events = env.events().all().filter_by_contract(&id);
    assert_eq!(steward_events.events().len(), 1);
    let xdr::ContractEventBody::V0(sv0) = &steward_events.events()[0].body;
    assert_eq!(
        sv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("steward_updated".try_into().unwrap()))
    );
    assert_eq!(
        client.get_domain_steward(&symbol_short!("CS_SYS")),
        Some(steward)
    );

    client.set_domain_steward(&symbol_short!("CS_SYS"), &None);
    assert_eq!(env.events().all().filter_by_contract(&id).events().len(), 1);
    assert_eq!(client.get_domain_steward(&symbol_short!("CS_SYS")), None);

    let mut updated = default_params();
    updated.min_bond_bps = 1_500;
    updated.default_quorum_k = 3;
    client.update_params(&updated);
    let params_events = env.events().all().filter_by_contract(&id);
    assert_eq!(params_events.events().len(), 1);
    let xdr::ContractEventBody::V0(pv0) = &params_events.events()[0].body;
    assert_eq!(
        pv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("params_updated".try_into().unwrap()))
    );
    assert_eq!(client.get_params(), updated);
}

#[test]
fn test_admin_transfer_negative_guards() {
    let env = Env::default();
    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    env.mock_all_auths();
    client.initialize(&admin, &default_params());

    // Cannot accept admin before nominate_admin has been called
    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(RegistryError::NoPendingAdmin))
    );

    // Unauthenticated callers cannot nominate_admin or accept_admin
    env.set_auths(&[]);
    assert!(client.try_nominate_admin(&new_admin).is_err());

    env.mock_all_auths();
    client.nominate_admin(&new_admin);
    env.set_auths(&[]);
    assert!(client.try_accept_admin().is_err());

    // Valid handoff clears pending admin so repeated accept_admin fails
    env.mock_all_auths();
    client.accept_admin();
    assert_eq!(client.get_admin(), new_admin);
    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(RegistryError::NoPendingAdmin))
    );
}

#[test]
fn test_update_affiliation_hash_by_admin_and_steward() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let steward_cs = Address::generate(&env);
    let steward_bio = Address::generate(&env);
    let reviewer = Address::generate(&env);
    let outsider = Address::generate(&env);

    let aff_v1 = BytesN::from_array(&env, &[1u8; 32]);
    let aff_v2 = BytesN::from_array(&env, &[2u8; 32]);
    let aff_v3 = BytesN::from_array(&env, &[3u8; 32]);

    client.initialize(&admin, &default_params());
    client.set_domain_steward(&symbol_short!("CS_SYS"), &Some(steward_cs.clone()));
    client.set_domain_steward(&symbol_short!("BIOMED"), &Some(steward_bio.clone()));
    client.register_reviewer(&reviewer, &symbol_short!("CS_SYS"), &aff_v1);

    // Wrong domain steward and outsider are rejected
    assert_eq!(
        client.try_update_affiliation_hash(&steward_bio, &reviewer, &aff_v2),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );
    assert_eq!(
        client.try_update_affiliation_hash(&outsider, &reviewer, &aff_v2),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );
    assert_eq!(
        client.try_update_affiliation_hash(&admin, &outsider, &aff_v2),
        Err(Ok(RegistryError::ReviewerNotFound))
    );

    // Matching domain steward updates affiliation_hash and emits event
    client.update_affiliation_hash(&steward_cs, &reviewer, &aff_v2);
    let events = env.events().all().filter_by_contract(&id);
    assert_eq!(events.events().len(), 1);
    let xdr::ContractEventBody::V0(ev0) = &events.events()[0].body;
    assert_eq!(
        ev0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol(
            "reviewer_affiliation_updated".try_into().unwrap()
        ))
    );
    assert_eq!(
        client.get_reviewer(&reviewer).unwrap().affiliation_hash,
        aff_v2
    );

    // Admin can also rotate affiliation_hash directly
    client.update_affiliation_hash(&admin, &reviewer, &aff_v3);
    assert_eq!(
        client.get_reviewer(&reviewer).unwrap().affiliation_hash,
        aff_v3
    );
}

#[test]
fn test_steward_set_reviewer_status_and_batch_register() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let steward_cs = Address::generate(&env);
    let steward_econ = Address::generate(&env);
    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);
    let outsider = Address::generate(&env);

    client.initialize(&admin, &default_params());
    client.set_domain_steward(&symbol_short!("CS_SYS"), &Some(steward_cs.clone()));
    client.set_domain_steward(&symbol_short!("ECON"), &Some(steward_econ.clone()));

    let aff1 = BytesN::from_array(&env, &[10u8; 32]);
    let aff2 = BytesN::from_array(&env, &[20u8; 32]);

    // Mismatched vector lengths fail cleanly
    let mut rev_vec = soroban_sdk::Vec::new(&env);
    rev_vec.push_back(r1.clone());
    rev_vec.push_back(r2.clone());
    let mut bad_affs = soroban_sdk::Vec::new(&env);
    bad_affs.push_back(aff1.clone());
    assert_eq!(
        client.try_batch_register_reviewers(
            &steward_cs,
            &rev_vec,
            &symbol_short!("CS_SYS"),
            &bad_affs
        ),
        Err(Ok(RegistryError::LengthMismatch))
    );

    let mut affs = soroban_sdk::Vec::new(&env);
    affs.push_back(aff1);
    affs.push_back(aff2);

    // Cross-domain steward cannot batch register into CS_SYS
    assert_eq!(
        client.try_batch_register_reviewers(
            &steward_econ,
            &rev_vec,
            &symbol_short!("CS_SYS"),
            &affs
        ),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );

    // Matching steward registers cohort and can suspend/reactivate within CS_SYS only
    let added =
        client.batch_register_reviewers(&steward_cs, &rev_vec, &symbol_short!("CS_SYS"), &affs);
    assert_eq!(added, 2);
    assert_eq!(client.reviewer_count(), 2);
    assert!(client.is_active_reviewer(&r1, &symbol_short!("CS_SYS")));

    assert_eq!(
        client.try_set_reviewer_status_by_steward(&steward_econ, &r1, &false),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );
    assert_eq!(
        client.try_set_reviewer_status_by_steward(&outsider, &r1, &false),
        Err(Ok(RegistryError::UnauthorizedSteward))
    );

    client.set_reviewer_status_by_steward(&steward_cs, &r1, &false);
    assert!(!client.is_active_reviewer(&r1, &symbol_short!("CS_SYS")));

    client.set_reviewer_status_by_steward(&steward_cs, &r1, &true);
    assert!(client.is_active_reviewer(&r1, &symbol_short!("CS_SYS")));
}

#[test]
fn test_version_and_upgrade_requires_admin() {
    use soroban_sdk::testutils::Address as _;
    let env = soroban_sdk::Env::default();
    env.mock_all_auths();
    let id = env.register(crate::ReviewerRegistry, ());
    let client = crate::ReviewerRegistryClient::new(&env, &id);
    let admin = soroban_sdk::Address::generate(&env);
    client.initialize(
        &admin,
        &crate::types::ProtocolParams {
            min_bond_bps: 1000,
            min_bond_amount: 50_000_000,
            default_quorum_k: 2,
            claim_window_secs: 604_800,
            review_window_secs: 432_000,
        },
    );

    assert_eq!(
        client.version(),
        soroban_sdk::String::from_str(&env, env!("CARGO_PKG_VERSION"))
    );

    // With no authorizations mocked, a non-admin upgrade attempt is rejected.
    env.set_auths(&[]);
    let hash = soroban_sdk::BytesN::from_array(&env, &[7u8; 32]);
    assert!(client.try_upgrade(&hash).is_err());
}

#[test]
fn test_admin_event_emission() {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(ReviewerRegistry, ());
    let client = ReviewerRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let nominee = Address::generate(&env);

    client.initialize(&admin, &default_params());
    
    // Clear initial events
    env.events().all();

    client.nominate_admin(&nominee);
    let events = env.events().all().filter_by_contract(&id);
    assert_eq!(events.events().len(), 1);
    
    client.accept_admin();
    let events = env.events().all().filter_by_contract(&id);
    assert_eq!(events.events().len(), 1); // accept_admin event
}

