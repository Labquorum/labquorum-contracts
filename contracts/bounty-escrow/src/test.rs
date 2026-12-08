use soroban_sdk::{
    Address, Bytes, BytesN, Env, String, symbol_short,
    testutils::{Address as _, Events as _, Ledger as _},
    vec, xdr,
};

use replication_registry::{ReplicationRegistry, ReplicationRegistryClient};
use reviewer_registry::{
    ReviewerRegistry, ReviewerRegistryClient, types::ProtocolParams as RegistryParams,
};
use test_faucet::{TestFaucetToken, TestFaucetTokenClient};

use crate::errors::EscrowError;
use crate::types::{BountyStatus, VerdictOutcome};
use crate::{BountyEscrow, BountyEscrowClient};

struct Harness<'a> {
    env: Env,
    admin: Address,
    treasury: Address,
    sponsor: Address,
    claimant: Address,
    r1: Address,
    r2: Address,
    r3: Address,
    token: TestFaucetTokenClient<'a>,
    rev_reg: ReviewerRegistryClient<'a>,
    rep_reg: ReplicationRegistryClient<'a>,
    escrow: BountyEscrowClient<'a>,
}

fn setup<'a>() -> Harness<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000_000);

    let admin = Address::generate(&env);
    let treasury = Address::generate(&env);
    let sponsor = Address::generate(&env);
    let claimant = Address::generate(&env);
    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);
    let r3 = Address::generate(&env);

    let token_id = env.register(TestFaucetToken, ());
    let rev_id = env.register(ReviewerRegistry, ());
    let rep_id = env.register(ReplicationRegistry, ());
    let escrow_id = env.register(BountyEscrow, ());

    let token = TestFaucetTokenClient::new(&env, &token_id);
    let rev_reg = ReviewerRegistryClient::new(&env, &rev_id);
    let rep_reg = ReplicationRegistryClient::new(&env, &rep_id);
    let escrow = BountyEscrowClient::new(&env, &escrow_id);

    token.initialize(
        &admin,
        &7u32,
        &String::from_str(&env, "LabQuorum Test USDC"),
        &String::from_str(&env, "USDC"),
    );
    token.mint(&sponsor, &10_000_000_000);
    token.mint(&claimant, &500_0000000);

    rev_reg.initialize(
        &admin,
        &RegistryParams {
            min_bond_bps: 1_000,
            min_bond_amount: 5_0000000,
            default_quorum_k: 2,
            claim_window_secs: 7 * 86_400,
            review_window_secs: 5 * 86_400,
        },
    );
    rev_reg.set_escrow(&escrow_id);

    let aff = BytesN::from_array(&env, &[9u8; 32]);
    rev_reg.register_reviewer(&r1, &symbol_short!("CS_SYS"), &aff);
    rev_reg.register_reviewer(&r2, &symbol_short!("CS_SYS"), &aff);
    rev_reg.register_reviewer(&r3, &symbol_short!("ALL"), &aff);

    rep_reg.initialize(&admin);
    rep_reg.set_escrow(&escrow_id);

    escrow.initialize(&admin, &token_id, &rev_id, &rep_id, &treasury);

    Harness {
        env,
        admin,
        treasury,
        sponsor,
        claimant,
        r1,
        r2,
        r3,
        token,
        rev_reg,
        rep_reg,
        escrow,
    }
}

#[test]
fn test_full_replication_quorum_flow() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[1u8; 32]);
    let report = BytesN::from_array(&h.env, &[2u8; 32]);
    let notes = BytesN::from_array(&h.env, &[3u8; 32]);

    // 100 USDC reward + 21 USDC reviewer pool (odd split tests treasury remainder!)
    let bounty_id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Reproduce Raft Consensus TLA+ Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://bafyrubric"),
        &symbol_short!("CS_SYS"),
        &100_0000000,
        &21_0000001,
        &2u32,
        &(1_000_000 + 30 * 86_400),
    );
    assert_eq!(bounty_id, 1);
    assert_eq!(h.token.balance(&h.escrow.address), 121_0000001);

    h.escrow.claim_bounty(&h.claimant, &bounty_id);
    // 10% of 100 USDC = 10 USDC bond
    assert_eq!(h.token.balance(&h.claimant), 490_0000000);
    assert_eq!(h.token.balance(&h.escrow.address), 131_0000001);

    h.escrow.submit_replication(
        &h.claimant,
        &bounty_id,
        &report,
        &String::from_str(&h.env, "ipfs://bafyreport"),
    );

    // r1 votes FailedToReproduce (dissenting), r2 & r3 vote Reproduced (quorum=2)
    h.escrow.cast_verdict(
        &h.r1,
        &bounty_id,
        &VerdictOutcome::FailedToReproduce,
        &notes,
    );
    h.escrow
        .cast_verdict(&h.r2, &bounty_id, &VerdictOutcome::Reproduced, &notes);
    h.escrow
        .cast_verdict(&h.r3, &bounty_id, &VerdictOutcome::Reproduced, &notes);

    let b = h.escrow.get_bounty(&bounty_id).unwrap();
    assert_eq!(b.status, BountyStatus::Finalized);
    assert_eq!(b.final_outcome, VerdictOutcome::Reproduced);
    assert_eq!(b.certificate_id, Some(1));

    // Replicator receives 100 USDC reward + 10 USDC bond back = 600 USDC total
    assert_eq!(h.token.balance(&h.claimant), 600_0000000);
    // r2 and r3 each receive 10_5000000; 1 stroop remainder goes to treasury
    assert_eq!(h.token.balance(&h.r2), 10_5000000);
    assert_eq!(h.token.balance(&h.r3), 10_5000000);
    assert_eq!(h.token.balance(&h.r1), 0);
    assert_eq!(h.token.balance(&h.treasury), 1);
    assert_eq!(h.token.balance(&h.escrow.address), 0);

    // Certificate minted and reviewer stats updated
    let cert = h.rep_reg.get_certificate(&1).unwrap();
    assert_eq!(cert.replicator, h.claimant);
    assert_eq!(
        cert.outcome,
        replication_registry::types::VerdictOutcome::Reproduced
    );

    let p1 = h.rev_reg.get_reviewer(&h.r1).unwrap();
    assert_eq!(p1.verdicts_submitted, 1);
    assert_eq!(p1.quorum_agreements, 0);

    let p2 = h.rev_reg.get_reviewer(&h.r2).unwrap();
    assert_eq!(p2.verdicts_submitted, 1);
    assert_eq!(p2.quorum_agreements, 1);
}

#[test]
fn test_slash_expired_claim_and_reopen() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[4u8; 32]);
    let bounty_id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Verify CRISPR Off-Target Notebook"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric"),
        &symbol_short!("ALL"),
        &100_0000000,
        &20_0000000,
        &2u32,
        &(1_000_000 + 30 * 86_400),
    );

    h.escrow.claim_bounty(&h.claimant, &bounty_id);
    // Advance past 7-day claim window
    h.env.ledger().set_timestamp(1_000_000 + 7 * 86_400 + 1);

    h.escrow.slash_expired_claim(&h.admin, &bounty_id);
    let b = h.escrow.get_bounty(&bounty_id).unwrap();
    assert_eq!(b.status, BountyStatus::Open);
    assert_eq!(b.reward_amount, 110_0000000);
    assert_eq!(b.claim_bond_held, 0);
}

#[test]
fn test_inconclusive_quorum_slashes_bond_and_reopens() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[5u8; 32]);
    let report = BytesN::from_array(&h.env, &[6u8; 32]);
    let notes = BytesN::from_array(&h.env, &[7u8; 32]);

    let bounty_id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Econometrics Panel Replication"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric"),
        &symbol_short!("CS_SYS"),
        &100_0000000,
        &20_0000000,
        &2u32,
        &(1_000_000 + 30 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &bounty_id);
    h.escrow.submit_replication(
        &h.claimant,
        &bounty_id,
        &report,
        &String::from_str(&h.env, "ipfs://bad-report"),
    );

    h.escrow
        .cast_verdict(&h.r1, &bounty_id, &VerdictOutcome::Inconclusive, &notes);
    h.escrow
        .cast_verdict(&h.r2, &bounty_id, &VerdictOutcome::Inconclusive, &notes);

    let b = h.escrow.get_bounty(&bounty_id).unwrap();
    assert_eq!(b.status, BountyStatus::Open);
    assert_eq!(b.reproduced_votes, 0);
    // 10 USDC bond split between r1 and r2
    assert_eq!(h.token.balance(&h.r1), 5_0000000);
    assert_eq!(h.token.balance(&h.r2), 5_0000000);
    // Original sponsor escrow remains intact
    assert_eq!(h.token.balance(&h.escrow.address), 120_0000000);
}

#[test]
fn test_guards_conflict_double_vote_cancel_expire() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[8u8; 32]);
    let notes = BytesN::from_array(&h.env, &[9u8; 32]);

    let b1 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Cancelable Bounty"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r1"),
        &symbol_short!("CS_SYS"),
        &50_0000000,
        &10_0000000,
        &2u32,
        &(1_000_000 + 10 * 86_400),
    );
    h.escrow.cancel_bounty(&h.sponsor, &b1);
    assert_eq!(
        h.escrow.get_bounty(&b1).unwrap().status,
        BountyStatus::Cancelled
    );
    assert_eq!(h.token.balance(&h.sponsor), 10_000_000_000);

    let b2 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Guard Check Bounty"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r2"),
        &symbol_short!("CS_SYS"),
        &50_0000000,
        &10_0000000,
        &2u32,
        &(1_000_000 + 20 * 86_400),
    );
    // Self-claim forbidden
    assert_eq!(
        h.escrow.try_claim_bounty(&h.sponsor, &b2),
        Err(Ok(EscrowError::SelfClaimForbidden))
    );
    h.escrow.claim_bounty(&h.claimant, &b2);
    h.escrow.submit_replication(
        &h.claimant,
        &b2,
        &artifact,
        &String::from_str(&h.env, "ipfs://rep"),
    );

    // Double vote forbidden
    h.escrow
        .cast_verdict(&h.r1, &b2, &VerdictOutcome::Reproduced, &notes);
    assert_eq!(
        h.escrow
            .try_cast_verdict(&h.r1, &b2, &VerdictOutcome::Reproduced, &notes),
        Err(Ok(EscrowError::AlreadyVoted))
    );

    // Advance past 5-day review window without quorum -> expire returns bond + sponsor refund
    h.env.ledger().set_timestamp(1_000_000 + 5 * 86_400 + 1);
    h.escrow.expire_bounty(&h.admin, &b2);
    assert_eq!(
        h.escrow.get_bounty(&b2).unwrap().status,
        BountyStatus::Expired
    );
    assert_eq!(h.token.balance(&h.escrow.address), 0);
}

#[test]
fn test_odd_three_way_split_and_batch_expire_pagination() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[12u8; 32]);
    let report = BytesN::from_array(&h.env, &[13u8; 32]);
    let notes = BytesN::from_array(&h.env, &[14u8; 32]);

    // 3-way split on 10_0000001 stroops: each reviewer gets 3_3333333, treasury gets 2 stroops
    let b1 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "3-Way Split Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-3"),
        &symbol_short!("CS_SYS"),
        &50_0000000,
        &10_0000001,
        &3u32,
        &(1_000_000 + 10 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &b1);
    h.escrow.submit_replication(
        &h.claimant,
        &b1,
        &report,
        &String::from_str(&h.env, "ipfs://rep-3"),
    );
    h.escrow
        .cast_verdict(&h.r1, &b1, &VerdictOutcome::FailedToReproduce, &notes);
    h.escrow
        .cast_verdict(&h.r2, &b1, &VerdictOutcome::FailedToReproduce, &notes);
    h.escrow
        .cast_verdict(&h.r3, &b1, &VerdictOutcome::FailedToReproduce, &notes);

    assert_eq!(
        h.escrow.get_bounty(&b1).unwrap().final_outcome,
        VerdictOutcome::FailedToReproduce
    );
    assert_eq!(h.token.balance(&h.r1), 3_3333333);
    assert_eq!(h.token.balance(&h.r2), 3_3333333);
    assert_eq!(h.token.balance(&h.r3), 3_3333333);
    assert_eq!(h.token.balance(&h.treasury), 2);

    // Create 2 more bounties with different deadlines for batch_expire + pagination
    let b2 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Short Deadline Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r-short"),
        &symbol_short!("STEM"),
        &25_0000000,
        &5_0000000,
        &2u32,
        &(1_000_000 + 2 * 86_400),
    );
    let b3 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Long Deadline Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r-long"),
        &symbol_short!("STEM"),
        &25_0000000,
        &5_0000000,
        &2u32,
        &(1_000_000 + 20 * 86_400),
    );

    h.env.ledger().set_timestamp(1_000_000 + 3 * 86_400);
    let expired = h
        .escrow
        .batch_expire_bounties(&h.admin, &vec![&h.env, b1, b2, b3]);
    assert_eq!(expired, 1);
    assert_eq!(
        h.escrow.get_bounty(&b2).unwrap().status,
        BountyStatus::Expired
    );
    assert_eq!(h.escrow.get_bounty(&b3).unwrap().status, BountyStatus::Open);

    let page = h.escrow.get_bounties_paginated(&1u64, &2u32);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap().id, b2);
    assert_eq!(page.get(1).unwrap().id, b3);
}

#[test]
fn test_top_up_bounty_guards_and_event() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[15u8; 32]);
    let bounty_id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Top-Up Escrow Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-topup"),
        &symbol_short!("CS_SYS"),
        &50_0000000,
        &10_0000000,
        &2u32,
        &(1_000_000 + 10 * 86_400),
    );

    // Reject invalid amount and non-sponsor top-ups
    assert_eq!(
        h.escrow.try_top_up_bounty(&h.sponsor, &bounty_id, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
    assert_eq!(
        h.escrow
            .try_top_up_bounty(&h.claimant, &bounty_id, &25_0000000),
        Err(Ok(EscrowError::UnauthorizedClaimant))
    );

    // Valid sponsor top-up updates reward_amount, escrow balance, and emits BountyToppedUp
    let new_reward = h.escrow.top_up_bounty(&h.sponsor, &bounty_id, &25_0000000);
    let events = h.env.events().all().filter_by_contract(&h.escrow.address);
    assert_eq!(events.events().len(), 1);
    let xdr::ContractEventBody::V0(v0) = &events.events()[0].body;
    assert_eq!(
        v0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("bounty_topped_up".try_into().unwrap()))
    );
    assert_eq!(new_reward, 75_0000000);
    assert_eq!(
        h.escrow.get_bounty(&bounty_id).unwrap().reward_amount,
        75_0000000
    );
    assert_eq!(h.token.balance(&h.escrow.address), 85_0000000);

    // Cannot top up once claimed, and cancelling open topped-up bounty refunds full sum
    let b2 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Top-Up Cancel Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-topup-cancel"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(1_000_000 + 10 * 86_400),
    );
    h.escrow.top_up_bounty(&h.sponsor, &b2, &15_0000000);
    h.escrow.cancel_bounty(&h.sponsor, &b2);

    h.escrow.claim_bounty(&h.claimant, &bounty_id);
    assert_eq!(
        h.escrow
            .try_top_up_bounty(&h.sponsor, &bounty_id, &10_0000000),
        Err(Ok(EscrowError::InvalidStatus))
    );
    // Advancing past deadline blocks top-ups on still-Open bounties
    let b3 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Expired Top-Up Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-topup-expired"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(1_000_000 + 2 * 86_400),
    );
    h.env.ledger().set_timestamp(1_000_000 + 2 * 86_400 + 1);
    assert_eq!(
        h.escrow.try_top_up_bounty(&h.sponsor, &b3, &5_0000000),
        Err(Ok(EscrowError::InvalidDeadline))
    );
}

#[test]
fn test_zero_stroop_escrow_conservation_matrix() {
    let h = setup();
    let total_supply = 10_000_000_000i128 + 500_0000000i128;

    let cases: [(i128, i128, i128, u32, VerdictOutcome); 4] = [
        (37_0000001, 1, 0, 1, VerdictOutcome::Reproduced),
        (
            51_0000003,
            7,
            13_0000007,
            2,
            VerdictOutcome::FailedToReproduce,
        ),
        (
            100_0000007,
            10_0000003,
            5_0000001,
            3,
            VerdictOutcome::Reproduced,
        ),
        (
            19_0000009,
            3,
            2_0000001,
            2,
            VerdictOutcome::FailedToReproduce,
        ),
    ];

    for (idx, (reward, pool, top_up, quorum, outcome)) in cases.iter().enumerate() {
        let artifact = BytesN::from_array(&h.env, &[(idx as u8) + 40; 32]);
        let report = BytesN::from_array(&h.env, &[(idx as u8) + 80; 32]);
        let notes = BytesN::from_array(&h.env, &[(idx as u8) + 120; 32]);
        let now = h.env.ledger().timestamp();

        let id = h.escrow.create_bounty(
            &h.sponsor,
            &String::from_str(&h.env, "Invariant Matrix Lab"),
            &artifact,
            &String::from_str(&h.env, "ipfs://rubric-inv"),
            &symbol_short!("CS_SYS"),
            reward,
            pool,
            quorum,
            &(now + 10 * 86_400),
        );
        if *top_up > 0 {
            h.escrow.top_up_bounty(&h.sponsor, &id, top_up);
        }

        h.escrow.claim_bounty(&h.claimant, &id);
        h.escrow.submit_replication(
            &h.claimant,
            &id,
            &report,
            &String::from_str(&h.env, "ipfs://rep-inv"),
        );

        let reviewers = [&h.r1, &h.r2, &h.r3];
        for r in reviewers.iter().take(*quorum as usize) {
            h.escrow.cast_verdict(r, &id, outcome, &notes);
        }

        // After every terminal settlement, zero stroops remain in escrow and total supply is conserved
        assert_eq!(h.token.balance(&h.escrow.address), 0);
        let circulating = h.token.balance(&h.sponsor)
            + h.token.balance(&h.claimant)
            + h.token.balance(&h.r1)
            + h.token.balance(&h.r2)
            + h.token.balance(&h.r3)
            + h.token.balance(&h.treasury)
            + h.token.balance(&h.escrow.address);
        assert_eq!(circulating, total_supply);
    }
}

#[test]
fn test_top_up_bounty_with_pool_and_batch_expire_limits() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[31u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Pool Top-Up Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-pool"),
        &symbol_short!("CS_SYS"),
        &40_0000000,
        &10_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );

    assert_eq!(
        h.escrow
            .try_top_up_bounty_with_pool(&h.sponsor, &id, &0, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
    assert_eq!(
        h.escrow
            .try_top_up_bounty_with_pool(&h.sponsor, &id, &-1, &5_0000000),
        Err(Ok(EscrowError::InvalidAmount))
    );

    let updated_reward = h
        .escrow
        .top_up_bounty_with_pool(&h.sponsor, &id, &10_0000000, &6_0000000);
    let topup_events = h.env.events().all().filter_by_contract(&h.escrow.address);
    assert_eq!(topup_events.events().len(), 2);
    let xdr::ContractEventBody::V0(tv0) = &topup_events.events()[0].body;
    assert_eq!(
        tv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("bounty_topped_up".try_into().unwrap()))
    );
    let xdr::ContractEventBody::V0(pv0) = &topup_events.events()[1].body;
    assert_eq!(
        pv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("bounty_pool_topped_up".try_into().unwrap()))
    );
    assert_eq!(updated_reward, 50_0000000);
    let b = h.escrow.get_bounty(&id).unwrap();
    assert_eq!(b.reviewer_pool, 16_0000000);
    let sponsor_after_topup = h.token.balance(&h.sponsor);

    // Exceeding max 20 batch limit returns BatchTooLarge cleanly
    let mut over_batch = vec![&h.env];
    for idx in 1..=21u64 {
        over_batch.push_back(idx);
    }
    assert_eq!(
        h.escrow.try_batch_expire_bounties(&h.admin, &over_batch),
        Err(Ok(EscrowError::BatchTooLarge))
    );

    // Cancel id so batch_expire skips Cancelled + unknown IDs and sponsor recovers reward + pool
    h.escrow.cancel_bounty(&h.sponsor, &id);
    assert_eq!(
        h.token.balance(&h.sponsor),
        sponsor_after_topup + 50_0000000 + 16_0000000
    );
    let expired_due = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Due For Batch Expire"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-due"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(now + 86_400),
    );
    h.env.ledger().set_timestamp(now + 86_400 + 1);
    let mixed = vec![&h.env, id, expired_due, 999u64];
    assert_eq!(h.escrow.batch_expire_bounties(&h.admin, &mixed), 1);
    assert_eq!(
        h.escrow.get_bounty(&expired_due).unwrap().status,
        BountyStatus::Expired
    );
    assert_eq!(h.token.balance(&h.escrow.address), 0);
}

#[test]
fn test_expire_submitted_unreviewed_bounty_and_event() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[41u8; 32]);
    let report = BytesN::from_array(&h.env, &[42u8; 32]);
    let notes = BytesN::from_array(&h.env, &[43u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Partial Quorum Timeout Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-partial"),
        &symbol_short!("CS_SYS"),
        &80_0000000,
        &20_0000000,
        &2u32,
        &(now + 20 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-partial"),
    );

    // Only 1 of 2 required reviewers votes before review_expires_at
    h.escrow
        .cast_verdict(&h.r1, &id, &VerdictOutcome::Reproduced, &notes);
    assert_eq!(
        h.escrow.try_expire_bounty(&h.admin, &id),
        Err(Ok(EscrowError::ReviewWindowActive))
    );

    let sponsor_before = h.token.balance(&h.sponsor);
    let claimant_before = h.token.balance(&h.claimant);
    let review_expires = h.escrow.get_bounty(&id).unwrap().review_expires_at;
    h.env.ledger().set_timestamp(review_expires + 1);

    h.escrow.expire_bounty(&h.admin, &id);
    let exp_events = h.env.events().all().filter_by_contract(&h.escrow.address);
    assert_eq!(exp_events.events().len(), 1);
    let xdr::ContractEventBody::V0(ev0) = &exp_events.events()[0].body;
    assert_eq!(
        ev0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("bounty_expired".try_into().unwrap()))
    );

    // Sponsor gets reward + reviewer_pool back; claimant recovers 8 USDC bond (10% of 80 USDC)
    assert_eq!(
        h.escrow.get_bounty(&id).unwrap().status,
        BountyStatus::Expired
    );
    assert_eq!(h.token.balance(&h.sponsor), sponsor_before + 100_0000000);
    assert_eq!(h.token.balance(&h.claimant), claimant_before + 8_0000000);
    assert_eq!(h.token.balance(&h.escrow.address), 0);
}

fn test_commit_digest(env: &Env, tag: u8, notes: &BytesN<32>, salt: &BytesN<32>) -> BytesN<32> {
    let mut preimage = Bytes::new(env);
    preimage.push_back(tag);
    preimage.append(&Bytes::from_array(env, &notes.to_array()));
    preimage.append(&Bytes::from_array(env, &salt.to_array()));
    env.crypto().sha256(&preimage).to_bytes()
}

#[test]
fn test_commit_reveal_verdicts_and_tamper_rejection() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[51u8; 32]);
    let report = BytesN::from_array(&h.env, &[52u8; 32]);
    let notes1 = BytesN::from_array(&h.env, &[53u8; 32]);
    let notes2 = BytesN::from_array(&h.env, &[54u8; 32]);
    let salt1 = BytesN::from_array(&h.env, &[61u8; 32]);
    let salt2 = BytesN::from_array(&h.env, &[62u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Commit-Reveal Quorum Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-cr"),
        &symbol_short!("CS_SYS"),
        &100_0000000,
        &20_0000000,
        &2u32,
        &(now + 15 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-cr"),
    );

    // Reveal without prior commit fails cleanly
    assert_eq!(
        h.escrow
            .try_reveal_verdict(&h.r1, &id, &VerdictOutcome::Reproduced, &notes1, &salt1),
        Err(Ok(EscrowError::CommitmentMissing))
    );

    let c1 = test_commit_digest(&h.env, 1, &notes1, &salt1);
    let c2 = test_commit_digest(&h.env, 1, &notes2, &salt2);
    h.escrow.commit_verdict(&h.r1, &id, &c1);
    let commit_events = h.env.events().all().filter_by_contract(&h.escrow.address);
    assert_eq!(commit_events.events().len(), 1);
    let xdr::ContractEventBody::V0(cv0) = &commit_events.events()[0].body;
    assert_eq!(
        cv0.topics[0],
        xdr::ScVal::Symbol(xdr::ScSymbol("verdict_committed".try_into().unwrap()))
    );
    assert_eq!(
        h.escrow.get_verdict_commitment(&id, &h.r1),
        Some(c1.clone())
    );
    assert_eq!(
        h.escrow.try_commit_verdict(&h.r1, &id, &c1),
        Err(Ok(EscrowError::AlreadyCommitted))
    );

    h.escrow.commit_verdict(&h.r2, &id, &c2);

    // Tampered verdict outcome or salt must fail with InvalidCommitment
    assert_eq!(
        h.escrow.try_reveal_verdict(
            &h.r1,
            &id,
            &VerdictOutcome::FailedToReproduce,
            &notes1,
            &salt1
        ),
        Err(Ok(EscrowError::InvalidCommitment))
    );
    assert_eq!(
        h.escrow
            .try_reveal_verdict(&h.r1, &id, &VerdictOutcome::Reproduced, &notes1, &salt2),
        Err(Ok(EscrowError::InvalidCommitment))
    );

    // Valid reveals settle bounty and mint certificate cleanly
    h.escrow
        .reveal_verdict(&h.r1, &id, &VerdictOutcome::Reproduced, &notes1, &salt1);
    assert_eq!(h.escrow.get_verdict_commitment(&id, &h.r1), None);

    h.escrow
        .reveal_verdict(&h.r2, &id, &VerdictOutcome::Reproduced, &notes2, &salt2);
    let final_bounty = h.escrow.get_bounty(&id).unwrap();
    assert_eq!(final_bounty.status, BountyStatus::Finalized);
    assert_eq!(final_bounty.final_outcome, VerdictOutcome::Reproduced);
    assert_eq!(final_bounty.certificate_id, Some(1));
    assert_eq!(h.token.balance(&h.r1), 10_0000000);
    assert_eq!(h.token.balance(&h.r2), 10_0000000);
    assert_eq!(h.token.balance(&h.escrow.address), 0);
}

#[test]
fn test_pending_verdict_rejected_in_cast_and_reveal() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[71u8; 32]);
    let report = BytesN::from_array(&h.env, &[72u8; 32]);
    let notes = BytesN::from_array(&h.env, &[73u8; 32]);
    let salt = BytesN::from_array(&h.env, &[74u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Pending Verdict Guard Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-pending"),
        &symbol_short!("CS_SYS"),
        &60_0000000,
        &10_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-pending"),
    );

    assert_eq!(
        h.escrow
            .try_cast_verdict(&h.r1, &id, &VerdictOutcome::Pending, &notes),
        Err(Ok(EscrowError::InvalidStatus))
    );
    assert_eq!(h.escrow.get_votes(&id).len(), 0);

    let commitment = test_commit_digest(&h.env, 1, &notes, &salt);
    h.escrow.commit_verdict(&h.r1, &id, &commitment);
    assert_eq!(
        h.escrow
            .try_reveal_verdict(&h.r1, &id, &VerdictOutcome::Pending, &notes, &salt),
        Err(Ok(EscrowError::InvalidStatus))
    );
    assert_eq!(
        h.escrow.get_verdict_commitment(&id, &h.r1),
        Some(commitment)
    );
    assert_eq!(h.escrow.get_votes(&id).len(), 0);
}

#[test]
fn test_inconclusive_reveal_clears_votes_and_pending_commitments() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[81u8; 32]);
    let report = BytesN::from_array(&h.env, &[82u8; 32]);
    let notes = BytesN::from_array(&h.env, &[83u8; 32]);
    let salt1 = BytesN::from_array(&h.env, &[84u8; 32]);
    let salt2 = BytesN::from_array(&h.env, &[85u8; 32]);
    let salt3 = BytesN::from_array(&h.env, &[86u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Inconclusive Commit-Reveal Reopen Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-inc-cr"),
        &symbol_short!("CS_SYS"),
        &100_0000000,
        &20_0000000,
        &2u32,
        &(now + 20 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-inc-cr"),
    );

    // Three reviewers commit; r1 and r2 reveal Inconclusive while r3 remains unrevealed
    let c1 = test_commit_digest(&h.env, 3, &notes, &salt1);
    let c2 = test_commit_digest(&h.env, 3, &notes, &salt2);
    let c3 = test_commit_digest(&h.env, 1, &notes, &salt3);
    h.escrow.commit_verdict(&h.r1, &id, &c1);
    h.escrow.commit_verdict(&h.r2, &id, &c2);
    h.escrow.commit_verdict(&h.r3, &id, &c3);

    h.escrow
        .reveal_verdict(&h.r1, &id, &VerdictOutcome::Inconclusive, &notes, &salt1);
    h.escrow
        .reveal_verdict(&h.r2, &id, &VerdictOutcome::Inconclusive, &notes, &salt2);

    let reopened = h.escrow.get_bounty(&id).unwrap();
    assert_eq!(reopened.status, BountyStatus::Open);
    assert_eq!(reopened.reproduced_votes, 0);
    assert_eq!(reopened.inconclusive_votes, 0);
    assert_eq!(h.escrow.get_votes(&id).len(), 0);
    // Unrevealed commitment from r3 must be cleared so r3 is not locked out next round
    assert_eq!(h.escrow.get_verdict_commitment(&id, &h.r3), None);

    // Next claim + submission cycle allows r3 to commit fresh
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-inc-cr-2"),
    );
    h.escrow.commit_verdict(&h.r3, &id, &c3);
    assert_eq!(h.escrow.get_verdict_commitment(&id, &h.r3), Some(c3));
}

#[test]
fn test_get_bounties_by_status_pagination() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[91u8; 32]);
    let now = h.env.ledger().timestamp();

    let id1 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Open One"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r1"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );
    let id2 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Claimed One"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r2"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );
    let id3 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Open Two"),
        &artifact,
        &String::from_str(&h.env, "ipfs://r3"),
        &symbol_short!("CS_SYS"),
        &20_0000000,
        &5_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );

    h.escrow.claim_bounty(&h.claimant, &id2);

    let open_page0 = h.escrow.get_bounties_by_status(&BountyStatus::Open, &0, &1);
    assert_eq!(open_page0.len(), 1);
    assert_eq!(open_page0.get(0).unwrap().id, id1);

    let open_page1 = h
        .escrow
        .get_bounties_by_status(&BountyStatus::Open, &1, &10);
    assert_eq!(open_page1.len(), 1);
    assert_eq!(open_page1.get(0).unwrap().id, id3);

    let claimed = h
        .escrow
        .get_bounties_by_status(&BountyStatus::Claimed, &0, &10);
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed.get(0).unwrap().id, id2);
}

#[test]
fn test_extend_claim_deadline_and_admin_governance() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[95u8; 32]);
    let now = h.env.ledger().timestamp();
    let orig_deadline = now + 5 * 86_400;

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Extendable Open Bounty"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-ext"),
        &symbol_short!("CS_SYS"),
        &40_0000000,
        &10_0000000,
        &2u32,
        &orig_deadline,
    );

    // Non-sponsor and shorter/equal deadlines must fail
    assert_eq!(
        h.escrow
            .try_extend_claim_deadline(&h.claimant, &id, &(orig_deadline + 86_400)),
        Err(Ok(EscrowError::UnauthorizedClaimant))
    );
    assert_eq!(
        h.escrow
            .try_extend_claim_deadline(&h.sponsor, &id, &orig_deadline),
        Err(Ok(EscrowError::InvalidDeadline))
    );

    let new_deadline = orig_deadline + 14 * 86_400;
    h.escrow
        .extend_claim_deadline(&h.sponsor, &id, &new_deadline);
    assert_eq!(
        h.escrow.get_bounty(&id).unwrap().claim_deadline,
        new_deadline
    );

    // Admin handoff & treasury rotation
    let new_admin = Address::generate(&h.env);
    let new_treasury = Address::generate(&h.env);
    assert_eq!(
        h.escrow.try_accept_admin(),
        Err(Ok(EscrowError::NoPendingAdmin))
    );
    h.escrow.nominate_admin(&new_admin);
    h.escrow.accept_admin();
    h.escrow.update_treasury(&new_treasury);
    let cfg = h.escrow.get_config();
    assert_eq!(cfg.admin, new_admin);
    assert_eq!(cfg.treasury, new_treasury);
}

#[test]
fn test_get_committers_tracks_unrevealed_only() {
    let h = setup();
    let artifact = BytesN::from_array(&h.env, &[96u8; 32]);
    let report = BytesN::from_array(&h.env, &[97u8; 32]);
    let notes = BytesN::from_array(&h.env, &[98u8; 32]);
    let salt1 = BytesN::from_array(&h.env, &[99u8; 32]);
    let salt2 = BytesN::from_array(&h.env, &[100u8; 32]);
    let now = h.env.ledger().timestamp();

    let id = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "Committer Queue Lab"),
        &artifact,
        &String::from_str(&h.env, "ipfs://rubric-cq"),
        &symbol_short!("CS_SYS"),
        &40_0000000,
        &10_0000000,
        &2u32,
        &(now + 10 * 86_400),
    );
    h.escrow.claim_bounty(&h.claimant, &id);
    h.escrow.submit_replication(
        &h.claimant,
        &id,
        &report,
        &String::from_str(&h.env, "ipfs://rep-cq"),
    );

    let c1 = test_commit_digest(&h.env, 1, &notes, &salt1);
    let c2 = test_commit_digest(&h.env, 1, &notes, &salt2);
    h.escrow.commit_verdict(&h.r1, &id, &c1);
    h.escrow.commit_verdict(&h.r2, &id, &c2);

    let both = h.escrow.get_committers(&id);
    assert_eq!(both.len(), 2);

    h.escrow
        .reveal_verdict(&h.r1, &id, &VerdictOutcome::Reproduced, &notes, &salt1);
    let remaining = h.escrow.get_committers(&id);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining.get(0).unwrap(), h.r2);
}

#[test]
fn test_version_and_upgrade_requires_admin() {
    use soroban_sdk::testutils::Address as _;
    let env = soroban_sdk::Env::default();
    env.mock_all_auths();
    let id = env.register(crate::BountyEscrow, ());
    let client = crate::BountyEscrowClient::new(&env, &id);
    let admin = soroban_sdk::Address::generate(&env);
    client.initialize(
        &admin,
        &soroban_sdk::Address::generate(&env),
        &soroban_sdk::Address::generate(&env),
        &soroban_sdk::Address::generate(&env),
        &admin,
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
fn test_non_happy_path_escrow_conservation_matrix() {
    let h = setup();
    let total_supply = 10_000_000_000i128 + 500_0000000i128;
    let artifact = BytesN::from_array(&h.env, &[200u8; 32]);
    let report = BytesN::from_array(&h.env, &[201u8; 32]);
    let notes = BytesN::from_array(&h.env, &[202u8; 32]);
    let salt = BytesN::from_array(&h.env, &[203u8; 32]);
    let now = h.env.ledger().timestamp();

    // Helper to assert invariant
    let assert_inv = |h: &Harness| {
        let b_escrow = h.token.balance(&h.escrow.address);
        let mut sum_live = 0i128;
        for i in 1..=20 {
            if let Some(b) = h.escrow.get_bounty(&(i as u64)) {
                if b.status != BountyStatus::Finalized && b.status != BountyStatus::Cancelled && b.status != BountyStatus::Expired {
                    sum_live += b.reward_amount + b.reviewer_pool + b.claim_bond_held;
                }
            }
        }
        assert_eq!(b_escrow, sum_live, "Escrow balance must match sum of live bounty funds");
        
        let circulating = h.token.balance(&h.sponsor)
            + h.token.balance(&h.claimant)
            + h.token.balance(&h.r1)
            + h.token.balance(&h.r2)
            + h.token.balance(&h.r3)
            + h.token.balance(&h.treasury)
            + h.token.balance(&h.escrow.address);
        assert_eq!(circulating, total_supply, "Total supply must be conserved");
    };

    // Case 1: cancel of an Open bounty (with top-ups)
    let id1 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Cancel Case"), &artifact, &String::from_str(&h.env, "ipfs://1"), &symbol_short!("ALL"), &100_0000000, &20_0000000, &2u32, &(now + 10 * 86_400));
    assert_inv(&h);
    h.escrow.top_up_bounty(&h.sponsor, &id1, &50_0000000);
    assert_inv(&h);
    h.escrow.cancel_bounty(&h.sponsor, &id1);
    assert_inv(&h);

    // Case 2: expire_bounty on Open
    let id2 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Expire Open"), &artifact, &String::from_str(&h.env, "ipfs://2"), &symbol_short!("ALL"), &100_0000000, &20_0000000, &2u32, &(now + 1 * 86_400));
    assert_inv(&h);
    h.env.ledger().set_timestamp(now + 1 * 86_400 + 1);
    h.escrow.expire_bounty(&h.admin, &id2);
    assert_inv(&h);

    // Case 3: expire_bounty on unreviewed Submitted (bond refund to claimant)
    h.env.ledger().set_timestamp(now + 2_000); // Reset time bit forward
    let id3 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Expire Submitted"), &artifact, &String::from_str(&h.env, "ipfs://3"), &symbol_short!("ALL"), &100_0000000, &20_0000000, &2u32, &(now + 20 * 86_400));
    h.escrow.claim_bounty(&h.claimant, &id3);
    assert_inv(&h);
    h.escrow.submit_replication(&h.claimant, &id3, &report, &String::from_str(&h.env, "ipfs://3r"));
    assert_inv(&h);
    let b3 = h.escrow.get_bounty(&id3).unwrap();
    h.env.ledger().set_timestamp(b3.review_expires_at + 1);
    h.escrow.expire_bounty(&h.admin, &id3);
    assert_inv(&h);

    // Case 4: claim bond slashing (slash_expired_claim)
    h.env.ledger().set_timestamp(now + 10_000); 
    let id4 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Slash Case"), &artifact, &String::from_str(&h.env, "ipfs://4"), &symbol_short!("ALL"), &100_0000000, &20_0000000, &2u32, &(now + 30 * 86_400));
    h.escrow.claim_bounty(&h.claimant, &id4);
    assert_inv(&h);
    h.env.ledger().set_timestamp(h.env.ledger().timestamp() + 7 * 86_400 + 1);
    h.escrow.slash_expired_claim(&h.admin, &id4);
    assert_inv(&h);

    // Case 5: Inconclusive outcome -> reopened
    // Using r3 who is registered for ALL
    h.env.ledger().set_timestamp(now + 20_000);
    let id5 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Inc Case"), &artifact, &String::from_str(&h.env, "ipfs://5"), &symbol_short!("ALL"), &100_0000000, &20_0000000, &2u32, &(now + 40 * 86_400));
    h.escrow.claim_bounty(&h.claimant, &id5);
    h.escrow.submit_replication(&h.claimant, &id5, &report, &String::from_str(&h.env, "ipfs://5r"));
    assert_inv(&h);
    // r3 is ALL, we need one more. r1 and r2 are CS_SYS. 
    // Wait, the setup registers r1: CS_SYS, r2: CS_SYS, r3: ALL.
    // If I use symbol ALL for the bounty, ONLY r3 can vote? 
    // Let's use CS_SYS for the bounty so r1 and r2 can vote.
    let id6 = h.escrow.create_bounty(&h.sponsor, &String::from_str(&h.env, "Inc Case CS"), &artifact, &String::from_str(&h.env, "ipfs://6"), &symbol_short!("CS_SYS"), &100_0000000, &20_0000000, &2u32, &(now + 50 * 86_400));
    h.escrow.claim_bounty(&h.claimant, &id6);
    h.escrow.submit_replication(&h.claimant, &id6, &report, &String::from_str(&h.env, "ipfs://6r"));
    assert_inv(&h);
    h.escrow.cast_verdict(&h.r1, &id6, &VerdictOutcome::Inconclusive, &notes);
    assert_inv(&h);
    h.escrow.cast_verdict(&h.r2, &id6, &VerdictOutcome::Inconclusive, &notes);
    assert_inv(&h);
    let b6 = h.escrow.get_bounty(&id6).unwrap();
    assert_eq!(b6.status, BountyStatus::Open);

    // Case 6: commit-reveal verdicts reaching finalize
    h.env.ledger().set_timestamp(now + 100_000);
    let id7 = h.escrow.create_bounty(
        &h.sponsor,
        &String::from_str(&h.env, "CR Case"),
        &artifact,
        &String::from_str(&h.env, "ipfs://7"),
        &symbol_short!("CS_SYS"),
        &100_0000000,
        &20_0000000,
        &2u32,
        &(now + 150_000),
    );
    h.escrow.claim_bounty(&h.claimant, &id7);
    h.escrow.submit_replication(
        &h.claimant,
        &id7,
        &report,
        &String::from_str(&h.env, "ipfs://7r"),
    );
    assert_inv(&h);
    let c1 = test_commit_digest(&h.env, 1, &notes, &salt);
    let c2 = test_commit_digest(&h.env, 1, &notes, &salt);
    h.escrow.commit_verdict(&h.r1, &id7, &c1);
    assert_inv(&h);
    h.escrow.commit_verdict(&h.r2, &id7, &c2);
    assert_inv(&h);
    h.escrow
        .reveal_verdict(&h.r1, &id7, &VerdictOutcome::Reproduced, &notes, &salt);
    assert_inv(&h);
    h.escrow
        .reveal_verdict(&h.r2, &id7, &VerdictOutcome::Reproduced, &notes, &salt);
    assert_inv(&h);
    let b7 = h.escrow.get_bounty(&id7).unwrap();
    assert_eq!(b7.status, BountyStatus::Finalized);
}
