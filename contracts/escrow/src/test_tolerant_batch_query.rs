#![cfg(test)]

//! Issue #1492: batch escrow lookups must tolerate absent/expired IDs without
//! aborting the whole call, enforce the 50-ID cap, and avoid TTL-extension
//! write side effects.

use crate::test_helpers::{create_funded_escrow, setup_contract};
use crate::{ContractError, DataKey, DEFAULT_TTL_EXTENSION};
use soroban_sdk::testutils::{storage::Persistent as _, Address as _, Ledger};
use soroban_sdk::{Address, Env, Vec};

fn register_token(env: &Env) -> Address {
    env.register_stellar_asset_contract_v2(Address::generate(env))
        .address()
}

#[test]
fn optional_batch_lookup_returns_positionally_aligned_options() {
    let env = Env::default();
    env.mock_all_auths();
    let token = register_token(&env);
    let (_, client, _, _) = setup_contract(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let resolver = Address::generate(&env);
    let id1 = create_funded_escrow(&env, &client, &seller, &buyer, &resolver, &token, 1000, 0, 3600);
    let id2 = create_funded_escrow(&env, &client, &seller, &buyer, &resolver, &token, 2000, 0, 3600);
    assert_eq!(id1, 1);
    assert_eq!(id2, 2);

    let mut ids = Vec::new(&env);
    ids.push_back(id1);
    ids.push_back(99999);
    ids.push_back(id2);

    let result = client.get_escrows_by_ids_optional(&ids);
    assert_eq!(result.len(), 3);
    assert_eq!(result.get(0).unwrap().unwrap().amount, 1000);
    assert!(result.get(1).unwrap().is_none());
    assert_eq!(result.get(2).unwrap().unwrap().amount, 2000);

    // Legacy entry point keeps the same tolerant semantics.
    let legacy = client.get_escrows_by_ids(&ids);
    assert_eq!(legacy.len(), 3);
    assert!(legacy.get(1).unwrap().is_none());
}

#[test]
fn optional_batch_lookup_enforces_fifty_id_cap() {
    let env = Env::default();
    let (_, client, _, _) = setup_contract(&env);

    let mut at_cap = Vec::new(&env);
    for id in 1..=crate::MAX_IDS_PER_QUERY as u64 {
        at_cap.push_back(id);
    }
    assert_eq!(client.get_escrows_by_ids_optional(&at_cap).len(), 50);

    at_cap.push_back(51);
    assert_eq!(
        client.try_get_escrows_by_ids_optional(&at_cap),
        Err(Ok(ContractError::InputTooLong))
    );

    // Existing get_escrows_by_ids keeps its documented truncation semantics.
    assert_eq!(client.get_escrows_by_ids(&at_cap).len(), 50);
}

#[test]
fn batch_reads_do_not_extend_escrow_ttl() {
    let env = Env::default();
    env.mock_all_auths();
    let token = register_token(&env);
    let (contract_id, client, _, _) = setup_contract(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let resolver = Address::generate(&env);
    let id = create_funded_escrow(&env, &client, &seller, &buyer, &resolver, &token, 1000, 0, 3600);

    let mut info = env.ledger().get();
    info.sequence_number += DEFAULT_TTL_EXTENSION / 2;
    env.ledger().set(info);
    let ttl_before = env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Escrow(id))
    });

    let mut ids = Vec::new(&env);
    ids.push_back(id);
    ids.push_back(99999);
    assert!(client.get_escrows_by_ids_optional(&ids).get(0).unwrap().is_some());
    assert!(client.get_escrows_by_ids(&ids).get(0).unwrap().is_some());

    let ttl_after = env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Escrow(id))
    });
    assert_eq!(ttl_after, ttl_before);
}
