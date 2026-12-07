#![no_std]

#[cfg(test)]
mod test;

use soroban_sdk::{
    Address, BytesN, Env, String, Vec, contract, contracterror, contractevent, contractimpl,
    contracttype,
};

const INSTANCE_BUMP: u32 = 518_400;
const INSTANCE_THRESHOLD: u32 = 120_960;
const PERSISTENT_BUMP: u32 = 1_036_800;
const PERSISTENT_THRESHOLD: u32 = 241_920;
const FAUCET_DRIP_AMOUNT: i128 = 100_0000000; // 100 USDC (7 decimals)
const FAUCET_COOLDOWN_SECS: u64 = 86_400;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum TokenError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidAmount = 3,
    InsufficientBalance = 4,
    InsufficientAllowance = 5,
    FaucetCooldown = 6,
    Overflow = 7,
    BatchTooLarge = 8,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Name,
    Symbol,
    Decimals,
    Balance(Address),
    Allowance(Address, Address),
    LastDrip(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowanceValue {
    pub amount: i128,
    pub expiration_ledger: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transfer {
    #[topic]
    pub from: Address,
    #[topic]
    pub to: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mint {
    #[topic]
    pub to: Address,
    pub amount: i128,
}

/// Emitted when the admin swaps this contract's WASM in place (contract ID is preserved).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractUpgraded {
    pub new_wasm_hash: BytesN<32>,
}

#[contract]
pub struct TestFaucetToken;

fn ext_inst(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

fn read_bal(env: &Env, addr: &Address) -> i128 {
    let key = DataKey::Balance(addr.clone());
    let val: Option<i128> = env.storage().persistent().get(&key);
    if val.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
    }
    val.unwrap_or(0)
}

fn write_bal(env: &Env, addr: &Address, amount: i128) {
    let key = DataKey::Balance(addr.clone());
    env.storage().persistent().set(&key, &amount);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
}

fn mint_to_recipient(env: &Env, to: Address, amount: i128) -> Result<(), TokenError> {
    let next = read_bal(env, &to)
        .checked_add(amount)
        .ok_or(TokenError::Overflow)?;
    write_bal(env, &to, next);
    Mint { to, amount }.publish(env);
    Ok(())
}

#[contractimpl]
impl TestFaucetToken {
    /// Initializes SEP-41 token metadata and admin address.
    pub fn initialize(
        env: &Env,
        admin: Address,
        decimals: u32,
        name: String,
        symbol: String,
    ) -> Result<(), TokenError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(TokenError::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Decimals, &decimals);
        env.storage().instance().set(&DataKey::Name, &name);
        env.storage().instance().set(&DataKey::Symbol, &symbol);
        ext_inst(env);
        Ok(())
    }

    /// Upgrades this contract's code in place to an already-uploaded WASM `new_wasm_hash`.
    ///
    /// Storage and the contract ID are preserved. Admin only.
    pub fn upgrade(env: &Env, new_wasm_hash: BytesN<32>) -> Result<(), TokenError> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(TokenError::NotInitialized)?;
        admin.require_auth();
        env.deployer()
            .update_current_contract(soroban_sdk::ContractExecutable::Wasm(new_wasm_hash.clone()));
        ContractUpgraded { new_wasm_hash }.publish(env);
        Ok(())
    }

    /// Returns the crate version this WASM was built from (e.g. `"0.6.0"`).
    pub fn version(env: &Env) -> String {
        String::from_str(env, env!("CARGO_PKG_VERSION"))
    }

    /// Mints `amount` stroops to `to` under admin authorization.
    pub fn mint(env: &Env, to: Address, amount: i128) -> Result<(), TokenError> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(TokenError::NotInitialized)?;
        admin.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        mint_to_recipient(env, to, amount)?;
        ext_inst(env);
        Ok(())
    }

    /// Mints an identical workshop stipend to up to 50 cohort addresses in one transaction.
    pub fn batch_mint(
        env: &Env,
        recipients: Vec<Address>,
        amount_each: i128,
    ) -> Result<u32, TokenError> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(TokenError::NotInitialized)?;
        admin.require_auth();
        if amount_each <= 0 {
            return Err(TokenError::InvalidAmount);
        }
        if recipients.len() > 50 {
            return Err(TokenError::BatchTooLarge);
        }
        for recipient in recipients.iter() {
            mint_to_recipient(env, recipient, amount_each)?;
        }
        ext_inst(env);
        Ok(recipients.len())
    }

    /// Drips 100 test USDC to `to` once every 24 hours.
    pub fn faucet_drip(env: &Env, to: Address) -> Result<i128, TokenError> {
        if !env.storage().instance().has(&DataKey::Admin) {
            return Err(TokenError::NotInitialized);
        }
        to.require_auth();
        let now = env.ledger().timestamp();
        let drip_key = DataKey::LastDrip(to.clone());
        if let Some(last) = env.storage().persistent().get::<DataKey, u64>(&drip_key)
            && now < last.saturating_add(FAUCET_COOLDOWN_SECS)
        {
            return Err(TokenError::FaucetCooldown);
        }
        let next = read_bal(env, &to)
            .checked_add(FAUCET_DRIP_AMOUNT)
            .ok_or(TokenError::Overflow)?;
        write_bal(env, &to, next);
        env.storage().persistent().set(&drip_key, &now);
        env.storage()
            .persistent()
            .extend_ttl(&drip_key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
        ext_inst(env);
        Mint {
            to,
            amount: FAUCET_DRIP_AMOUNT,
        }
        .publish(env);
        Ok(FAUCET_DRIP_AMOUNT)
    }

    pub fn allowance(env: &Env, from: Address, spender: Address) -> i128 {
        let key = DataKey::Allowance(from, spender);
        if let Some(val) = env
            .storage()
            .temporary()
            .get::<DataKey, AllowanceValue>(&key)
            && val.expiration_ledger >= env.ledger().sequence()
        {
            return val.amount;
        }
        0
    }

    pub fn approve(
        env: &Env,
        from: Address,
        spender: Address,
        amount: i128,
        expiration_ledger: u32,
    ) -> Result<(), TokenError> {
        from.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        let key = DataKey::Allowance(from, spender);
        let val = AllowanceValue {
            amount,
            expiration_ledger,
        };
        env.storage().temporary().set(&key, &val);
        let live_for = expiration_ledger.saturating_sub(env.ledger().sequence());
        if live_for > 0 {
            env.storage()
                .temporary()
                .extend_ttl(&key, live_for, live_for);
        }
        ext_inst(env);
        Ok(())
    }

    /// Returns remaining token balance for `id`.
    pub fn balance(env: &Env, id: Address) -> i128 {
        read_bal(env, &id)
    }

    /// Transfers `amount` tokens from `from` to `to`.
    pub fn transfer(env: &Env, from: Address, to: Address, amount: i128) -> Result<(), TokenError> {
        from.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        let from_bal = read_bal(env, &from);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance);
        }
        write_bal(
            env,
            &from,
            from_bal.checked_sub(amount).ok_or(TokenError::Overflow)?,
        );
        let to_bal = read_bal(env, &to);
        write_bal(
            env,
            &to,
            to_bal.checked_add(amount).ok_or(TokenError::Overflow)?,
        );
        ext_inst(env);
        Transfer { from, to, amount }.publish(env);
        Ok(())
    }

    pub fn transfer_from(
        env: &Env,
        spender: Address,
        from: Address,
        to: Address,
        amount: i128,
    ) -> Result<(), TokenError> {
        spender.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        let allowed = Self::allowance(env, from.clone(), spender.clone());
        if allowed < amount {
            return Err(TokenError::InsufficientAllowance);
        }
        let from_bal = read_bal(env, &from);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance);
        }
        let key = DataKey::Allowance(from.clone(), spender);
        if let Some(mut val) = env
            .storage()
            .temporary()
            .get::<DataKey, AllowanceValue>(&key)
        {
            val.amount = allowed.checked_sub(amount).ok_or(TokenError::Overflow)?;
            env.storage().temporary().set(&key, &val);
        }
        write_bal(
            env,
            &from,
            from_bal.checked_sub(amount).ok_or(TokenError::Overflow)?,
        );
        let to_bal = read_bal(env, &to);
        write_bal(
            env,
            &to,
            to_bal.checked_add(amount).ok_or(TokenError::Overflow)?,
        );
        ext_inst(env);
        Transfer { from, to, amount }.publish(env);
        Ok(())
    }

    pub fn burn(env: &Env, from: Address, amount: i128) -> Result<(), TokenError> {
        from.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        let bal = read_bal(env, &from);
        if bal < amount {
            return Err(TokenError::InsufficientBalance);
        }
        write_bal(
            env,
            &from,
            bal.checked_sub(amount).ok_or(TokenError::Overflow)?,
        );
        ext_inst(env);
        Ok(())
    }

    pub fn burn_from(
        env: &Env,
        spender: Address,
        from: Address,
        amount: i128,
    ) -> Result<(), TokenError> {
        spender.require_auth();
        if amount < 0 {
            return Err(TokenError::InvalidAmount);
        }
        let allowed = Self::allowance(env, from.clone(), spender.clone());
        if allowed < amount {
            return Err(TokenError::InsufficientAllowance);
        }
        let bal = read_bal(env, &from);
        if bal < amount {
            return Err(TokenError::InsufficientBalance);
        }
        let key = DataKey::Allowance(from.clone(), spender);
        if let Some(mut val) = env
            .storage()
            .temporary()
            .get::<DataKey, AllowanceValue>(&key)
        {
            val.amount = allowed.checked_sub(amount).ok_or(TokenError::Overflow)?;
            env.storage().temporary().set(&key, &val);
        }
        write_bal(
            env,
            &from,
            bal.checked_sub(amount).ok_or(TokenError::Overflow)?,
        );
        ext_inst(env);
        Ok(())
    }

    pub fn decimals(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::Decimals)
            .unwrap_or(7)
    }

    pub fn name(env: &Env) -> String {
        env.storage()
            .instance()
            .get(&DataKey::Name)
            .unwrap_or_else(|| String::from_str(env, "LabQuorum Test USDC"))
    }

    pub fn symbol(env: &Env) -> String {
        env.storage()
            .instance()
            .get(&DataKey::Symbol)
            .unwrap_or_else(|| String::from_str(env, "USDC"))
    }
}
