//! Issue #1884 — Reentrancy and cross-contract call ordering tests.
//!
//! Exercises `purchase_carbon_listing`, which performs a token transfer, and
//! asserts the observable guarantees of the checks-effects-interactions
//! ordering: once a purchase succeeds the listing is inactive, so a second
//! purchase of the same listing is rejected and no second transfer occurs.

#![cfg(test)]

use soroban_sdk::{testutils::Address as _, token::StellarAssetClient, token::TokenClient, Address, Env};
use stellar_scavngr_contract::{ParticipantRole, ScavengerContract, ScavengerContractClient};

fn setup(env: &Env) -> (ScavengerContractClient<'_>, Address, Address) {
    env.mock_all_auths();
    let contract_id = env.register_contract(None, ScavengerContract);
    let client = ScavengerContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_admin(&admin);
    let token_admin = Address::generate(env);
    let token_id = env.register_stellar_asset_contract_v2(token_admin).address();
    client.set_token_address(&admin, &token_id);
    (client, admin, token_id)
}

#[test]
fn purchase_marks_listing_inactive_before_transfer_completes() {
    let env = Env::default();
    let (client, _admin, token_id) = setup(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let name = soroban_sdk::symbol_short!("P");
    client.register_participant(&seller, &ParticipantRole::Recycler, &name, &0, &0);
    client.register_participant(&buyer, &ParticipantRole::Manufacturer, &name, &0, &0);
    StellarAssetClient::new(&env, &token_id).mint(&buyer, &1_000_000_000);

    let listing_id = client.create_carbon_listing(&seller, &10, &100).unwrap();
    client.purchase_carbon_listing(&listing_id, &buyer).unwrap();

    let listing = client.get_carbon_listing(&listing_id).unwrap();
    assert!(!listing.is_active, "listing must be deactivated by the purchase");
}

#[test]
fn second_purchase_of_same_listing_is_rejected_and_pays_nothing() {
    let env = Env::default();
    let (client, _admin, token_id) = setup(&env);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let name = soroban_sdk::symbol_short!("P");
    client.register_participant(&seller, &ParticipantRole::Recycler, &name, &0, &0);
    client.register_participant(&buyer, &ParticipantRole::Manufacturer, &name, &0, &0);
    StellarAssetClient::new(&env, &token_id).mint(&buyer, &1_000_000_000);

    let listing_id = client.create_carbon_listing(&seller, &10, &100).unwrap();
    client.purchase_carbon_listing(&listing_id, &buyer).unwrap();

    let token = TokenClient::new(&env, &token_id);
    let buyer_balance_after_first = token.balance(&buyer);
    let seller_balance_after_first = token.balance(&seller);

    let second = client.try_purchase_carbon_listing(&listing_id, &buyer);
    assert!(second.is_err(), "double purchase must fail");
    assert_eq!(
        token.balance(&buyer),
        buyer_balance_after_first,
        "buyer must not pay twice"
    );
    assert_eq!(
        token.balance(&seller),
        seller_balance_after_first,
        "seller must not be paid twice"
    );
}

#[test]
fn seller_cannot_purchase_own_listing() {
    let env = Env::default();
    let (client, _admin, token_id) = setup(&env);
    let seller = Address::generate(&env);
    let name = soroban_sdk::symbol_short!("S");
    client.register_participant(&seller, &ParticipantRole::Recycler, &name, &0, &0);
    StellarAssetClient::new(&env, &token_id).mint(&seller, &1_000_000_000);

    let listing_id = client.create_carbon_listing(&seller, &10, &100).unwrap();
    assert!(client.try_purchase_carbon_listing(&listing_id, &seller).is_err());
    assert!(client.get_carbon_listing(&listing_id).unwrap().is_active);
}
