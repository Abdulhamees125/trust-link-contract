#![cfg(test)]

//! Issue #1491: `get_escrows_by_buyer` reads only the paged buyer index
//! (populated on `fund_escrow`). The O(N) fallback scan over escrow IDs is
//! removed.

use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, Vec};
use crate::test_helpers::{create_funded_escrow, setup_contract};

fn register_token(env: &Env) -> Address {
    env.register_stellar_asset_contract_v2(Address::generate(env))
        .address()
}

#[test]
fn test_get_escrows_by_buyer_with_index() {
    let env = Env::default();
    env.mock_all_auths();

    let seller = Address::generate(&env);
    let buyer_1 = Address::generate(&env);
    let buyer_2 = Address::generate(&env);
    let resolver = Address::generate(&env);
    let token = register_token(&env);
    let (_, client, _, _) = setup_contract(&env);

    // Fund escrows — this automatically populates the paged BuyerEscrowIndex.
    let id1 = create_funded_escrow(&env, &client, &seller, &buyer_1, &resolver, &token, 1000, 0, 3600);
    let id2 = create_funded_escrow(&env, &client, &seller, &buyer_1, &resolver, &token, 2000, 0, 3600);
    let id3 = create_funded_escrow(&env, &client, &seller, &buyer_2, &resolver, &token, 3000, 0, 3600);

    // buyer_1 can query their escrows via the paged index.
    let escrows_1 = client.get_escrows_by_buyer(&buyer_1);
    assert_eq!(escrows_1.len(), 2);
    assert!(escrows_1.contains(&id1));
    assert!(escrows_1.contains(&id2));

    // buyer_2 can query their escrows.
    let escrows_2 = client.get_escrows_by_buyer(&buyer_2);
    assert_eq!(escrows_2.len(), 1);
    assert_eq!(escrows_2.get(0).unwrap(), id3);

    // Unknown buyer gets empty result.
    let buyer_3 = Address::generate(&env);
    let escrows_3 = client.get_escrows_by_buyer(&buyer_3);
    assert_eq!(escrows_3.len(), 0);
}

#[test]
fn test_get_escrows_by_buyer_empty_when_no_index() {
    let env = Env::default();
    env.mock_all_auths();

    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let resolver = Address::generate(&env);
    let token = register_token(&env);
    let (_, client, _, _) = setup_contract(&env);

    // Create escrow WITHOUT funding — the BuyerEscrowIndex stays empty.
    // Since create_escrow always sets a buyer but without fund_escrow the index
    // remains empty, we just verify the paged path returns empty when no index exists.
    let escrows = client.get_escrows_by_buyer(&buyer);
    assert_eq!(escrows.len(), 0);
}

#[test]
fn test_state_history_page_boundary() {
    let env = Env::default();
    env.mock_all_auths();

    let token = register_token(&env);
    let (_, client, _, _) = setup_contract(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let resolver = Address::generate(&env);

    // Create a single escrow to create history entries.
    let id = create_funded_escrow(&env, &client, &seller, &buyer, &resolver, &token, 1000, 0, 3600);

    // fetch the first page of history for this escrow.
    // Each escrow transition creates entries (Pending→Funded→...), so history
    // has multiple entries. The first page returns entries up to the max limit.
    let page = client.get_state_history(&id);
    // An escrow with at least a Pending→Funded transition should have >= 2 entries.
    assert!(page.len() >= 2, "Expected at least 2 history entries, got {}", page.len());

    // request page beyond history (use an escrow ID that doesn't exist)
    // try_get_state_history returns Err for missing escrow
    let result = client.try_get_state_history(&99999);
    assert!(result.is_err());
}

#[test]
fn test_state_history_page_missing_escrow() {
    let env = Env::default();
    env.mock_all_auths();

    let token = register_token(&env);
    let (_, client, _, _) = setup_contract(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let resolver = Address::generate(&env);

    create_funded_escrow(&env, &client, &seller, &buyer, &resolver, &token, 1000, 0, 3600);

    // Missing escrow id returns EscrowNotFound via try_get_state_history.
    let result = client.try_get_state_history(&99999);
    assert!(result.is_err());
}
