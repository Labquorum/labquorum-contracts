use soroban_sdk::{
    Address, Env, String,
    testutils::{Address as _, Ledger as _},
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
