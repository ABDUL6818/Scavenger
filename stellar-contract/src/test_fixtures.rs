//! Shared test fixtures for the contract test modules (issue #1888).
//!
//! Centralises the repeated `Env` / contract-client / admin setup so that test
//! modules don't each re-implement it. Test-only; compiled under `cfg(test)`.

#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::{ScavengerContract, ScavengerContractClient};

/// Registers the contract, mocks auths, and initialises an admin.
/// Returns the client and the admin address.
pub fn setup_admin_contract(env: &Env) -> (ScavengerContractClient<'_>, Address) {
    let contract_id = env.register_contract(None, ScavengerContract);
    let client = ScavengerContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    env.mock_all_auths();
    client.initialize_admin(&admin);
    (client, admin)
}
