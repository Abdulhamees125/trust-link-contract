#![cfg(test)]

//! Issue #1494: config and stats queries must fail cleanly with
//! `NotInitialized` (35) on a deployed-but-uninitialized WASM instead of
//! returning synthetic zero/default values.

use crate::{ContractError, DataKey, Escrow, EscrowClient};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env};

macro_rules! assert_not_initialized {
    ($res:expr) => {
        assert_eq!($res, Err(Ok(ContractError::NotInitialized)));
    };
}

fn fresh_contract(env: &Env) -> (Address, EscrowClient<'_>) {
    let id = env.register(Escrow, ());
    let client = EscrowClient::new(env, &id);
    (id, client)
}

#[test]
fn config_and_stats_queries_reject_uninitialized_contract() {
    let env = Env::default();
    let (_, client) = fresh_contract(&env);
    let admin = Address::generate(&env);

    assert_eq!(client.get_version(), crate::CONTRACT_VERSION);
    assert!(!client.is_contract_initialized());

    assert_not_initialized!(client.try_get_public_config());
    assert_not_initialized!(client.try_get_contract_config());
    assert_not_initialized!(client.try_get_fee_config());
    assert_not_initialized!(client.try_get_stats());
    assert_not_initialized!(client.try_get_arbitration_fee());
    assert_not_initialized!(client.try_get_appeal_fee());
    assert_not_initialized!(client.try_get_allowed_tokens());
    assert_not_initialized!(client.try_get_platform_fee_bps());
    assert_not_initialized!(client.try_get_merchant_fee_discount(&admin));
    assert_not_initialized!(client.try_get_max_appeals());
    assert_not_initialized!(client.try_get_max_basket_size());
    assert_not_initialized!(client.try_get_dispute_timeout());
    assert_not_initialized!(client.try_get_approved_resolvers());
    assert_not_initialized!(client.try_is_resolver_strict());
    assert_not_initialized!(client.try_get_accumulated_fees(&admin));
    assert_not_initialized!(client.try_get_total_arbitration_fees(&admin));
    assert_not_initialized!(client.try_get_treasury());
}

#[test]
fn config_and_stats_queries_work_after_initialize() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = fresh_contract(&env);
    let admin = Address::generate(&env);
    let collector = Address::generate(&env);

    client.initialize(&admin, &collector, &25_u32);
    assert!(client.is_contract_initialized());

    let public = client.get_public_config();
    assert_eq!(public.arbitration_fee_bps, 25);
    assert_eq!(public.escrow_count, 0);
    assert!(!public.paused);
    assert_eq!(client.get_fee_config().arbitration_fee_bps, 25);
    assert_eq!(client.get_stats().total_created, 0);
    assert_eq!(client.get_contract_config().fee_collector, collector);
}

#[test]
fn legacy_admin_only_deployment_is_detected_as_initialized() {
    let env = Env::default();
    let (contract_id, client) = fresh_contract(&env);
    let admin = Address::generate(&env);

    env.as_contract(&contract_id, || {
        env.storage().instance().set(&DataKey::Admin, &admin);
    });

    assert!(client.is_contract_initialized());
    // With only the legacy Admin key present, config readers fall back to
    // legacy defaults rather than reporting an uninitialized contract.
    assert_eq!(client.get_fee_config().arbitration_fee_bps, 0);
}
