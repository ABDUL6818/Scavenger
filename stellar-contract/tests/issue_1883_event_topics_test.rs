//! Issue #1883 — Event emission standardization tests.
//!
//! Asserts that events emitted by the contract use consistent topic symbols
//! and that the expected event is published for each state change.

#![cfg(test)]

use soroban_sdk::{symbol_short, testutils::Address as _, testutils::Events, Address, Env, IntoVal};
use stellar_scavngr_contract::{ParticipantRole, ScavengerContract, ScavengerContractClient, WasteType};

mod common;
use common::event_helpers::*;

fn setup(env: &Env) -> (ScavengerContractClient<'_>, Address) {
    env.mock_all_auths();
    let contract_id = env.register_contract(None, ScavengerContract);
    let client = ScavengerContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_admin(&admin);
    (client, admin)
}

#[test]
fn pause_emits_paused_topic() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    client.pause(&admin);
    assert_last_event_symbol(&env, symbol_short!("paused"));
}

#[test]
fn unpause_emits_unpaused_topic() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    client.pause(&admin);
    client.unpause(&admin);
    assert_last_event_symbol(&env, symbol_short!("unpaused"));
}

#[test]
fn register_participant_emits_reg_topic_from_contract() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let user = Address::generate(&env);
    let before = snapshot(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("Alice"), &0, &0);
    let new_events = events_since(&env, before);
    assert!(!new_events.is_empty(), "registration must emit at least one event");
    let (emitter, topics, _data) = new_events.last().unwrap().clone();
    assert_eq!(emitter, client.address);
    assert_eq!(topics.get(0).unwrap(), symbol_short!("reg").into_val(&env));
}

#[test]
fn submit_material_emits_event_with_contract_as_emitter() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let user = Address::generate(&env);
    client.register_participant(&user, &ParticipantRole::Recycler, &symbol_short!("Bob"), &0, &0);
    let before = snapshot(&env);
    client.submit_material(
        &WasteType::Plastic,
        &100,
        &user,
        &soroban_sdk::String::from_str(&env, ""),
    );
    let new_events = events_since(&env, before);
    assert!(!new_events.is_empty());
    for (emitter, topics, _) in new_events.iter() {
        assert_eq!(*emitter, client.address, "every event must come from the contract");
        assert!(!topics.is_empty(), "every event must carry a topic");
    }
}

#[test]
fn pause_and_unpause_events_are_ordered() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let before = snapshot(&env);
    client.pause(&admin);
    client.unpause(&admin);
    let evs = events_since(&env, before);
    assert_eq!(evs.len(), 2);
    assert_eq!(evs[0].1.get(0).unwrap(), symbol_short!("paused").into_val(&env));
    assert_eq!(evs[1].1.get(0).unwrap(), symbol_short!("unpaused").into_val(&env));
}
