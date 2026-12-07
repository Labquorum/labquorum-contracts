use soroban_sdk::{
    Address, BytesN, Env, String, symbol_short,
    testutils::{Address as _, Events as _},
    xdr,
};

use crate::errors::RepRegistryError;
use crate::types::VerdictOutcome;
use crate::{ReplicationRegistry, ReplicationRegistryClient};

#[test]
fn test_mint_and_query_certificate() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);

    let admin = Address::generate(&env);
    let escrow = Address::generate(&env);
    let replicator = Address::generate(&env);

    client.initialize(&admin);
    client.set_escrow(&escrow);

    let artifact_hash = BytesN::from_array(&env, &[11u8; 32]);
    let report_hash = BytesN::from_array(&env, &[22u8; 32]);

    let cert_id = client.mint_certificate(
        &1u64,
        &artifact_hash,
        &String::from_str(&env, "https://github.com/example/lab/commit/abc"),
        &report_hash,
        &String::from_str(&env, "ipfs://bafybeireport"),
        &symbol_short!("CS_SYS"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &2u32,
    );

    assert_eq!(cert_id, 1);
    assert_eq!(client.cert_count(), 1);
    let cert = client.get_certificate(&1).unwrap();
    assert_eq!(cert.outcome, VerdictOutcome::Reproduced);
    assert!(!cert.disputed);

    let by_art = client.get_certs_by_artifact(&artifact_hash);
    assert_eq!(by_art.len(), 1);
    assert_eq!(by_art.get(0).unwrap(), 1);

    client.flag_disputed(&1, &true);
    assert!(client.get_certificate(&1).unwrap().disputed);
}

#[test]
fn test_mint_requires_escrow_init() {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    client.initialize(&admin);

    let res = client.try_mint_certificate(
        &1u64,
        &BytesN::from_array(&env, &[1u8; 32]),
        &String::from_str(&env, "uri"),
        &BytesN::from_array(&env, &[2u8; 32]),
        &String::from_str(&env, "rep"),
        &symbol_short!("STEM"),
        &Address::generate(&env),
        &VerdictOutcome::Reproduced,
        &2u32,
    );
    assert_eq!(res, Err(Ok(RepRegistryError::NotInitialized)));
}

#[test]
fn test_certificates_pagination() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let escrow = Address::generate(&env);
    let replicator = Address::generate(&env);

    client.initialize(&admin);
    client.set_escrow(&escrow);

    for i in 1..=4u64 {
        client.mint_certificate(
            &i,
            &BytesN::from_array(&env, &[i as u8; 32]),
            &String::from_str(&env, "uri"),
            &BytesN::from_array(&env, &[(i + 10) as u8; 32]),
            &String::from_str(&env, "rep"),
            &symbol_short!("STEM"),
            &replicator,
            &VerdictOutcome::Reproduced,
            &2u32,
        );
    }

    let page1 = client.get_certificates_paginated(&0u64, &2u32);
    assert_eq!(page1.len(), 2);
    assert_eq!(page1.get(0).unwrap().cert_id, 1);
    assert_eq!(page1.get(1).unwrap().cert_id, 2);

    let page2 = client.get_certificates_paginated(&2u64, &10u32);
    assert_eq!(page2.len(), 2);
    assert_eq!(page2.get(0).unwrap().cert_id, 3);
    assert_eq!(page2.get(1).unwrap().cert_id, 4);

    assert_eq!(client.get_certificates_paginated(&4u64, &5u32).len(), 0);
}

#[test]
fn test_certificate_event_assertions() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let escrow = Address::generate(&env);
    let replicator = Address::generate(&env);

    client.initialize(&admin);
    client.set_escrow(&escrow);

    let cert_id = client.mint_certificate(
        &7u64,
        &BytesN::from_array(&env, &[0xde; 32]),
        &String::from_str(&env, "https://example.org/spec"),
        &BytesN::from_array(&env, &[0xad; 32]),
        &String::from_str(&env, "ipfs://bafybeicert"),
        &symbol_short!("BIOMED"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &3u32,
    );
    assert_eq!(cert_id, 1);

    let mint_events = env.events().all().filter_by_contract(&id);
    assert_eq!(mint_events.events().len(), 1);
    let xdr::ContractEventBody::V0(mv0) = &mint_events.events()[0].body;
    assert_eq!(
        mv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("certificate_minted".try_into().unwrap()))
    );

    client.flag_disputed(&cert_id, &true);
    let dispute_events = env.events().all().filter_by_contract(&id);
    assert_eq!(dispute_events.events().len(), 1);
    let xdr::ContractEventBody::V0(dv0) = &dispute_events.events()[0].body;
    assert_eq!(
        dv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("certificate_disputed".try_into().unwrap()))
    );
    assert!(client.get_certificate(&cert_id).unwrap().disputed);
}

#[test]
fn test_nominate_and_accept_admin() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let next_admin = Address::generate(&env);

    client.initialize(&admin);
    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(RepRegistryError::NoPendingAdmin))
    );

    client.nominate_admin(&next_admin);
    client.accept_admin();
    assert_eq!(client.get_admin(), next_admin);
}

#[test]
fn test_version_and_upgrade_requires_admin() {
    use soroban_sdk::testutils::Address as _;
    let env = soroban_sdk::Env::default();
    env.mock_all_auths();
    let id = env.register(crate::ReplicationRegistry, ());
    let client = crate::ReplicationRegistryClient::new(&env, &id);
    let admin = soroban_sdk::Address::generate(&env);
    client.initialize(&admin);

    assert_eq!(
        client.version(),
        soroban_sdk::String::from_str(&env, env!("CARGO_PKG_VERSION"))
    );

    // With no authorizations mocked, a non-admin upgrade attempt is rejected.
    env.set_auths(&[]);
    let hash = soroban_sdk::BytesN::from_array(&env, &[7u8; 32]);
    assert!(client.try_upgrade(&hash).is_err());
}
