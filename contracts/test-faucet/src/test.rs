use soroban_sdk::{
    Address, Env, String, Vec,
    testutils::{Address as _, Events as _, Ledger as _},
    vec, xdr,
};

use crate::{TestFaucetToken, TestFaucetTokenClient, TokenError};

#[test]
fn test_faucet_drip_and_cooldown() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(100_000);

    let id = env.register(TestFaucetToken, ());
    let client = TestFaucetTokenClient::new(&env, &id);

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let recipient = Address::generate(&env);

    client.initialize(
        &admin,
        &7,
        &String::from_str(&env, "LabQuorum Test USDC"),
        &String::from_str(&env, "USDC"),
    );

    let dripped = client.faucet_drip(&user);
    let drip_events = env.events().all().filter_by_contract(&id);
    assert_eq!(drip_events.events().len(), 1);
    let xdr::ContractEventBody::V0(dv0) = &drip_events.events()[0].body;
    assert_eq!(
        dv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("mint".try_into().unwrap()))
    );
    assert_eq!(dripped, 100_0000000);
    assert_eq!(client.balance(&user), 100_0000000);

    assert_eq!(
        client.try_faucet_drip(&user),
        Err(Ok(TokenError::FaucetCooldown))
    );

    env.ledger().set_timestamp(100_000 + 86_400);
    client.faucet_drip(&user);
    assert_eq!(client.balance(&user), 200_0000000);

    client.transfer(&user, &recipient, &25_0000000);
    assert_eq!(client.balance(&user), 175_0000000);
    assert_eq!(client.balance(&recipient), 25_0000000);
}

#[test]
fn test_batch_mint_workshop_cohort_and_limits() {
    let env = Env::default();
    env.mock_all_auths();

    let id = env.register(TestFaucetToken, ());
    let client = TestFaucetTokenClient::new(&env, &id);
    let admin = Address::generate(&env);

    client.initialize(
        &admin,
        &7,
        &String::from_str(&env, "LabQuorum Test USDC"),
        &String::from_str(&env, "USDC"),
    );

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);
    let r3 = Address::generate(&env);
    let cohort = vec![&env, r1.clone(), r2.clone(), r3.clone()];

    assert_eq!(
        client.try_batch_mint(&cohort, &0),
        Err(Ok(TokenError::InvalidAmount))
    );
    assert_eq!(client.batch_mint(&cohort, &150_0000000), 3);
    let batch_events = env.events().all().filter_by_contract(&id);
    assert_eq!(batch_events.events().len(), 3);
    for ev in batch_events.events() {
        let xdr::ContractEventBody::V0(mv0) = &ev.body;
        assert_eq!(
            mv0.topics[0],
            xdr::ScVal::Symbol(xdr::ScSymbol("mint".try_into().unwrap()))
        );
    }
    assert_eq!(client.balance(&r1), 150_0000000);
    assert_eq!(client.balance(&r2), 150_0000000);
    assert_eq!(client.balance(&r3), 150_0000000);

    let mut oversized = Vec::new(&env);
    for _ in 0..51 {
        oversized.push_back(Address::generate(&env));
    }
    assert_eq!(
        client.try_batch_mint(&oversized, &10_0000000),
        Err(Ok(TokenError::BatchTooLarge))
    );
}

#[test]
fn test_version_and_upgrade_requires_admin() {
    use soroban_sdk::testutils::Address as _;
    let env = soroban_sdk::Env::default();
    env.mock_all_auths();
    let id = env.register(crate::TestFaucetToken, ());
    let client = crate::TestFaucetTokenClient::new(&env, &id);
    let admin = soroban_sdk::Address::generate(&env);
    client.initialize(
        &admin,
        &7u32,
        &soroban_sdk::String::from_str(&env, "USDC"),
        &soroban_sdk::String::from_str(&env, "USDC"),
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
