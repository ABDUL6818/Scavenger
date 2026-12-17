//! Issue #1882 — Gas and CPU budget regression tests.
//!
//! Records the Soroban CPU-instruction budget for hot paths and asserts:
//! 1. Measurements are deterministic (repeating the same call costs the same).
//! 2. Read-only hot paths are cheaper than the equivalent write path.
//! 3. Each hot path stays under a recorded ceiling, so a regression that
//!    adds storage reads/writes is caught.

#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, String};
use stellar_scavngr_contract::{ParticipantRole, ScavengerContract, ScavengerContractClient, WasteType};

fn setup(env: &Env) -> (ScavengerContractClient<'_>, Address) {
    env.mock_all_auths();
    let contract_id = env.register_contract(None, ScavengerContract);
    let client = ScavengerContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize_admin(&admin);
    let recycler = Address::generate(env);
    client.register_participant(
        &recycler,
        &ParticipantRole::Recycler,
        &soroban_sdk::symbol_short!("R"),
        &0,
        &0,
    );
    (client, recycler)
}

/// Runs `f` with an unlimited budget and returns the CPU instructions it consumed.
fn measure<F: FnOnce()>(env: &Env, f: F) -> u64 {
    env.budget().reset_unlimited();
    let before = env.budget().cpu_instruction_cost();
    f();
    env.budget().cpu_instruction_cost() - before
}

#[test]
fn submit_material_cost_is_deterministic() {
    let env = Env::default();
    let (client, recycler) = setup(&env);
    let desc = String::from_str(&env, "plastic bottles");

    let first = measure(&env, || {
        client.submit_material(&WasteType::Plastic, &5000, &recycler, &desc);
    });
    let second = measure(&env, || {
        client.submit_material(&WasteType::Plastic, &5000, &recycler, &desc);
    });

    assert!(first > 0, "write path must consume budget");
    // Both writes touch the same number of storage slots, so cost must match
    // within a small tolerance for id-length differences.
    let diff = first.abs_diff(second);
    assert!(
        diff * 100 <= first * 5,
        "cost drifted >5%: first={first} second={second}"
    );
}

#[test]
fn get_waste_read_is_cheaper_than_submit_write() {
    let env = Env::default();
    let (client, recycler) = setup(&env);
    let desc = String::from_str(&env, "glass");

    let mut waste_id = 0;
    let write_cost = measure(&env, || {
        waste_id = client.submit_material(&WasteType::Glass, &1000, &recycler, &desc).id;
    });
    let read_cost = measure(&env, || {
        let _ = client.get_waste(&waste_id);
    });

    assert!(
        read_cost < write_cost,
        "read ({read_cost}) must cost less than write ({write_cost})"
    );
}

#[test]
fn hot_path_costs_stay_under_recorded_ceiling() {
    let env = Env::default();
    let (client, recycler) = setup(&env);
    let desc = String::from_str(&env, "metal");

    let write_cost = measure(&env, || {
        client.submit_material(&WasteType::Metal, &2000, &recycler, &desc);
    });
    // Recorded ceiling (CPU instructions) for a single submit_material call.
    // Raise deliberately, with a before/after note, if a change legitimately needs more.
    const SUBMIT_CEILING: u64 = 50_000_000;
    assert!(
        write_cost < SUBMIT_CEILING,
        "submit_material cost {write_cost} exceeds ceiling"
    );
}

#[test]
fn repeated_reads_do_not_change_stored_state() {
    let env = Env::default();
    let (client, recycler) = setup(&env);
    let desc = String::from_str(&env, "paper");
    let id = client.submit_material(&WasteType::Paper, &300, &recycler, &desc).id;

    let a = client.get_waste(&id);
    let b = client.get_waste(&id);
    assert_eq!(a, b, "read-only calls must be idempotent");
}
