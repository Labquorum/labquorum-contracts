
use soroban_sdk::{
    Address, BytesN, Env, String, Symbol, symbol_short,
    testutils::{Address as _, Ledger as _},
};

use reviewer_registry::{ReviewerRegistry, ReviewerRegistryClient, types::ProtocolParams};

use crate::errors::RepRegistryError;
use crate::types::{CHALLENGE_WINDOW_SECS, ChallengeStatus, VerdictOutcome};
use crate::{ReplicationRegistry, ReplicationRegistryClient};

struct Setup<'a> {
    env: Env,
    client: ReplicationRegistryClient<'a>,
    admin: Address,
    replicator: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000_000);

    let id = env.register(ReplicationRegistry, ());
    let client = ReplicationRegistryClient::new(&env, &id);
    let admin = Address::generate(&env);
    let escrow = Address::generate(&env);
    let replicator = Address::generate(&env);
    client.initialize(&admin);
    client.set_escrow(&Address::generate(&env));
    client.set_escrow(&escrow);

    client.mint_certificate(
        &1u64,
        &BytesN::from_array(&env, &[1u8; 32]),
        &String::from_str(&env, "https://github.com/example/lab"),
        &BytesN::from_array(&env, &[2u8; 32]),
        &String::from_str(&env, "ipfs://report"),
        &symbol_short!("BIOMED"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &2u32,
    );

    Setup {
        env,
        client,
        admin,
        replicator,
    }
}

fn evidence(env: &Env) -> (BytesN<32>, String) {
    (
        BytesN::from_array(env, &[9u8; 32]),
        String::from_str(env, "ipfs://bafyevidence"),
    )
}

#[test]
fn test_open_and_uphold_challenge_by_admin() {
    let s = setup();
    let challenger = Address::generate(&s.env);
    let (hash, uri) = evidence(&s.env);

    let cid = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    assert_eq!(cid, 1);
    assert_eq!(s.client.challenge_count(), 1);
    assert_eq!(s.client.get_open_challenge(&1u64), Some(1));

    // A second challenge on the same certificate is blocked while one is open.
    let other = Address::generate(&s.env);
    assert_eq!(
        s.client.try_open_challenge(&other, &1u64, &hash, &uri),
        Err(Ok(RepRegistryError::ChallengeAlreadyOpen))
    );

    s.client.resolve_challenge(&s.admin, &cid, &true);
    let c = s.client.get_challenge(&cid).unwrap();
    assert_eq!(c.status, ChallengeStatus::Upheld);
    assert_eq!(c.resolver, Some(s.admin.clone()));
    assert!(s.client.get_certificate(&1u64).unwrap().disputed);
    assert_eq!(s.client.get_open_challenge(&1u64), None);

    // Disputed certificates cannot be challenged again.
    assert_eq!(
        s.client.try_open_challenge(&other, &1u64, &hash, &uri),
        Err(Ok(RepRegistryError::CertAlreadyDisputed))
    );
    // Resolving twice fails.
    assert_eq!(
        s.client.try_resolve_challenge(&s.admin, &cid, &false),
        Err(Ok(RepRegistryError::ChallengeNotOpen))
    );
}

#[test]
fn test_reject_challenge_allows_new_challenge() {
    let s = setup();
    let challenger = Address::generate(&s.env);
    let (hash, uri) = evidence(&s.env);

    let first = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    s.client.resolve_challenge(&s.admin, &first, &false);
    assert_eq!(
        s.client.get_challenge(&first).unwrap().status,
        ChallengeStatus::Rejected
    );
    assert!(!s.client.get_certificate(&1u64).unwrap().disputed);

    let second = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    assert_eq!(second, 2);
    let ids = s.client.get_cert_challenges(&1u64);
    assert_eq!(ids.len(), 2);
    assert_eq!(s.client.get_challenges_paginated(&0u64, &10u32).len(), 2);
    assert_eq!(s.client.get_challenges_paginated(&1u64, &10u32).len(), 1);
}

#[test]
fn test_challenge_guards() {
    let s = setup();
    let challenger = Address::generate(&s.env);
    let (hash, uri) = evidence(&s.env);

    assert_eq!(
        s.client
            .try_open_challenge(&s.replicator, &1u64, &hash, &uri),
        Err(Ok(RepRegistryError::SelfChallenge))
    );
    assert_eq!(
        s.client
            .try_open_challenge(&challenger, &99u64, &hash, &uri),
        Err(Ok(RepRegistryError::CertNotFound))
    );
    assert_eq!(
        s.client
            .try_open_challenge(&challenger, &1u64, &hash, &String::from_str(&s.env, "")),
        Err(Ok(RepRegistryError::InvalidEvidence))
    );

    let cid = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.client.try_resolve_challenge(&stranger, &cid, &true),
        Err(Ok(RepRegistryError::Unauthorized))
    );
    assert_eq!(
        s.client.try_resolve_challenge(&s.admin, &42u64, &true),
        Err(Ok(RepRegistryError::ChallengeNotFound))
    );
}

#[test]
fn test_challenge_window_closes() {
    let s = setup();
    let challenger = Address::generate(&s.env);
    let (hash, uri) = evidence(&s.env);
    s.env
        .ledger()
        .set_timestamp(1_000_000 + CHALLENGE_WINDOW_SECS + 1);
    assert_eq!(
        s.client.try_open_challenge(&challenger, &1u64, &hash, &uri),
        Err(Ok(RepRegistryError::ChallengeWindowClosed))
    );
}

#[test]
fn test_domain_steward_can_resolve_only_own_domain() {
    let s = setup();
    let rev_id = s.env.register(ReviewerRegistry, ());
    let rev = ReviewerRegistryClient::new(&s.env, &rev_id);
    rev.initialize(
        &s.admin,
        &ProtocolParams {
            min_bond_bps: 1000,
            min_bond_amount: 50_000_000,
            default_quorum_k: 2,
            claim_window_secs: 604_800,
            review_window_secs: 432_000,
        },
    );
    let biomed_steward = Address::generate(&s.env);
    let econ_steward = Address::generate(&s.env);
    rev.set_domain_steward(&symbol_short!("BIOMED"), &Some(biomed_steward.clone()));
    rev.set_domain_steward(&Symbol::new(&s.env, "ECON"), &Some(econ_steward.clone()));

    let challenger = Address::generate(&s.env);
    let (hash, uri) = evidence(&s.env);
    let cid = s.client.open_challenge(&challenger, &1u64, &hash, &uri);

    // Without a bound registry, stewards have no authority.
    assert_eq!(
        s.client.try_resolve_challenge(&biomed_steward, &cid, &true),
        Err(Ok(RepRegistryError::Unauthorized))
    );

    s.client.set_reviewer_registry(&rev_id);
    assert_eq!(s.client.get_reviewer_registry(), Some(rev_id));
    assert_eq!(
        s.client.try_resolve_challenge(&econ_steward, &cid, &true),
        Err(Ok(RepRegistryError::Unauthorized))
    );
    s.client.resolve_challenge(&biomed_steward, &cid, &true);
    assert!(s.client.get_certificate(&1u64).unwrap().disputed);
}

fn setup_bond<'a>(s: &Setup<'a>, amount: i128) -> (soroban_sdk::token::TokenClient<'a>, Address) {
    let issuer = Address::generate(&s.env);
    let sac = s.env.register_stellar_asset_contract_v2(issuer);
    let token = soroban_sdk::token::TokenClient::new(&s.env, &sac.address());
    let challenger = Address::generate(&s.env);
    soroban_sdk::token::StellarAssetClient::new(&s.env, &sac.address()).mint(&challenger, &100);
    s.client.set_challenge_bond(&sac.address(), &amount);
    (token, challenger)
}

#[test]
fn test_rejected_challenge_pays_bond_to_replicator() {
    let s = setup();
    let (token, challenger) = setup_bond(&s, 40);
    let bond = s.client.get_challenge_bond().unwrap();
    assert_eq!(bond.amount, 40);

    let (hash, uri) = evidence(&s.env);
    let id = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    assert_eq!(token.balance(&challenger), 60);
    assert_eq!(token.balance(&s.client.address), 40);
    assert_eq!(s.client.get_challenge_bond_held(&id).unwrap().amount, 40);

    // Raising the bond later does not change what an open challenge locked.
    s.client.set_challenge_bond(&token.address, &70);

    s.client.resolve_challenge(&s.admin, &id, &false);
    assert_eq!(token.balance(&s.replicator), 40);
    assert_eq!(token.balance(&s.client.address), 0);
    assert!(s.client.get_challenge_bond_held(&id).is_none());
    assert!(!s.client.get_certificate(&1u64).unwrap().disputed);
}

#[test]
fn test_upheld_challenge_refunds_bond() {
    let s = setup();
    let (token, challenger) = setup_bond(&s, 25);
    let (hash, uri) = evidence(&s.env);
    let id = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    assert_eq!(token.balance(&challenger), 75);

    s.client.resolve_challenge(&s.admin, &id, &true);
    assert_eq!(token.balance(&challenger), 100);
    assert_eq!(token.balance(&s.replicator), 0);
    assert!(s.client.get_certificate(&1u64).unwrap().disputed);
}

#[test]
fn test_challenge_bond_config_guards() {
    let s = setup();
    let (token, challenger) = setup_bond(&s, 500);

    // Challenger cannot afford the bond: the whole call reverts and nothing is recorded.
    let (hash, uri) = evidence(&s.env);
    assert!(
        s.client
            .try_open_challenge(&challenger, &1u64, &hash, &uri)
            .is_err()
    );
    assert_eq!(s.client.challenge_count(), 0);
    assert!(s.client.get_open_challenge(&1u64).is_none());

    assert_eq!(
        s.client.try_set_challenge_bond(&token.address, &-1),
        Err(Ok(RepRegistryError::InvalidBond))
    );

    // Clearing the bond makes challenges free again.
    s.client.set_challenge_bond(&token.address, &0);
    assert!(s.client.get_challenge_bond().is_none());
    let id = s.client.open_challenge(&challenger, &1u64, &hash, &uri);
    assert!(s.client.get_challenge_bond_held(&id).is_none());
    assert_eq!(token.balance(&challenger), 100);

    // Only the admin can change the bond.
    s.env.set_auths(&[]);
    assert!(
        s.client
            .try_set_challenge_bond(&token.address, &10)
            .is_err()
    );
}


#[test]
fn test_challenge_window_configuration() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let replicator = Address::generate(&env);
    let challenger = Address::generate(&env);

    let contract_id = env.register_contract(None, ReplicationRegistry);
    let client = ReplicationRegistryClient::new(&env, &contract_id);
    client.initialize(&admin);
    client.set_escrow(&Address::generate(&env));

    // Default window
    assert_eq!(client.get_challenge_window(), 2_592_000);

    // Update window (admin)
    client.set_challenge_window(&86_400); // 1 day
    assert_eq!(client.get_challenge_window(), 86_400);

    // Update window outside bounds
    let res = client.try_set_challenge_window(&86_399);
    assert_eq!(res.unwrap_err(), Ok(RepRegistryError::InvalidChallengeWindow));

    let res = client.try_set_challenge_window(&15_552_001);
    assert_eq!(res.unwrap_err(), Ok(RepRegistryError::InvalidChallengeWindow));

    // Mint a certificate
    let issued_at = 100_000;
    env.ledger().set_timestamp(issued_at);

    client.mint_certificate(
        &1,
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://artifact"),
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://report"),
        &Symbol::new(&env, "biotech"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &10,
    );

    // Advance time within window
    env.ledger().set_timestamp(issued_at + 86_000);
    client.open_challenge(&challenger, &1, &BytesN::from_array(&env, &[0; 32]), &String::from_str(&env, "ipfs://ev"));

    // Shrink window - already issued certs are affected by current config
    let cert_id_2 = 2;
    client.mint_certificate(
        &2,
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://artifact"),
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://report"),
        &Symbol::new(&env, "biotech"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &10,
    );

    client.set_challenge_window(&(3600 * 24 * 40)); // 40 days
    
    // Advance 35 days
    env.ledger().set_timestamp(issued_at + 3600 * 24 * 35);
    // Should pass with 40-day window
    client.open_challenge(&challenger, &cert_id_2, &BytesN::from_array(&env, &[0; 32]), &String::from_str(&env, "ipfs://ev"));

    // Shrink to 2 days
    client.set_challenge_window(&(3600 * 24 * 2));
    
    let cert_id_3 = 3;
    client.mint_certificate(
        &3,
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://artifact"),
        &BytesN::from_array(&env, &[0; 32]),
        &String::from_str(&env, "ipfs://report"),
        &Symbol::new(&env, "biotech"),
        &replicator,
        &VerdictOutcome::Reproduced,
        &10,
    );

    // Advance 3 days
    env.ledger().set_timestamp(env.ledger().timestamp() + 3600 * 24 * 3);
    let res = client.try_open_challenge(&challenger, &cert_id_3, &BytesN::from_array(&env, &[0; 32]), &String::from_str(&env, "ipfs://ev"));
    assert_eq!(res.unwrap_err(), Ok(RepRegistryError::ChallengeWindowClosed));
}
