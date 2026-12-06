use soroban_sdk::{symbol_short, testutils::Address as _, Address, BytesN, Env, String};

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
