//! Issue #1885 — Pause / emergency-stop consistency tests.
//!
//! Every mutating entry point that is guarded by `require_not_paused` must
//! reject calls while paused with "Contract is paused", and must work again
//! after unpause. Entry points that currently lack the guard are listed as
//! ignored tests so the gap stays visible until the guard is added.

#![cfg(test)]

use soroban_sdk::{symbol_short, testutils::Address as _, Address, Env, String, Vec};
use stellar_scavngr_contract::{ParticipantRole, ScavengerContract, ScavengerContractClient, WasteType};

fn setup(env: &Env) -> (ScavengerContractClient<'_>, Address) {
    env.mock_all_auths();
    let contract_id = env.register_contract(None, ScavengerContract);
    let client = ScavengerContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_admin(&admin);
    (client, admin)
}

#[test]
fn pause_flag_round_trips() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    assert!(!client.is_paused());
    client.pause(&admin);
    assert!(client.is_paused());
    client.unpause(&admin);
    assert!(!client.is_paused());
}

#[test]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_update_role() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    client.pause(&admin);
    client.update_role(&user, &ParticipantRole::Collector);
}

#[test]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_create_auction() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    client.pause(&admin);
    client.create_auction(&user, &1, &100, &3600);
}

#[test]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_create_dispute() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    client.pause(&admin);
    client.create_dispute(&user, &1, &String::from_str(&env, "reason"));
}

#[test]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_create_carbon_listing() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    client.pause(&admin);
    let _ = client.create_carbon_listing(&user, &10, &100);
}

#[test]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_split_waste() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    let waste = client.submit_material(&WasteType::Plastic, &1000, &user, &String::from_str(&env, ""));
    client.pause(&admin);
    let weights: Vec<u128> = Vec::from_array(&env, [500u128, 500u128]);
    let _ = client.split_waste(&(waste.id as u128), &user, &weights);
}

#[test]
fn mutators_work_again_after_unpause() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    client.pause(&admin);
    client.unpause(&admin);
    client.update_role(&user, &ParticipantRole::Collector);
    let p = client.get_participant(&user).unwrap();
    assert_eq!(p.role, ParticipantRole::Collector);
}

#[test]
#[ignore = "gap #1885: deactivate_waste has no require_not_paused guard"]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_deactivate_waste() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("U"), &0, &0);
    let waste = client.submit_material(&WasteType::Plastic, &1000, &user, &String::from_str(&env, ""));
    client.pause(&admin);
    client.deactivate_waste(&(waste.id as u128), &admin);
}

#[test]
#[ignore = "gap #1885: set_waste_ttl has no require_not_paused guard"]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_set_waste_ttl() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    client.pause(&admin);
    client.set_waste_ttl(&admin, &WasteType::Plastic, &3600);
}

#[test]
#[ignore = "gap #1885: set_percentages has no require_not_paused guard"]
#[should_panic(expected = "Contract is paused")]
fn paused_blocks_set_percentages() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    client.pause(&admin);
    client.set_percentages(&admin, &50, &50);
}
