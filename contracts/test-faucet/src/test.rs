use soroban_sdk::{
    Address, Env, String, Vec,
    testutils::{Address as _, Ledger as _},
    vec,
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
