//! Public Stellar RPC client behavior that must hold while the module is refactored (#1866).
//!
//! Stellar Horizon and Soroban RPC are mocked with `wiremock`, so these tests
//! exercise retry/backoff, timeouts and response decoding without a live node.

use std::time::Duration;

use scavenger_backend::rpc::{RetryConfig, RpcError, StellarRpcClient, StellarRpcConfig};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn config_for(server: &MockServer, request_timeout: Duration) -> StellarRpcConfig {
    StellarRpcConfig {
        horizon_url: server.uri(),
        soroban_rpc_url: server.uri(),
        network_passphrase: "Test SDF Network ; September 2015".to_string(),
        contract_id: "CCONTRACT".to_string(),
        request_timeout,
        retry: RetryConfig {
            max_attempts: 3,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(5),
            retryable_status: vec![500, 502, 503, 504, 408],
        },
    }
}

fn ledger_page() -> serde_json::Value {
    json!({
        "_embedded": {
            "records": [{
                "sequence": 42,
                "closed_at": "2026-12-17T00:00:00Z",
                "transaction_count": 3,
                "operation_count": 7,
                "successful_transaction_count": 3,
                "failed_transaction_count": 0
            }]
        }
    })
}

#[tokio::test]
async fn latest_ledger_is_decoded_from_horizon_embedded_records() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ledgers"))
        .respond_with(ResponseTemplate::new(200).set_body_json(ledger_page()))
        .mount(&server)
        .await;

    let client = StellarRpcClient::new(config_for(&server, Duration::from_millis(500))).unwrap();
    let ledger = client.get_latest_ledger().await.unwrap();

    assert_eq!(ledger.sequence, 42);
    assert_eq!(ledger.transaction_count, 3);
    assert_eq!(ledger.operation_count, 7);
}

#[tokio::test]
async fn transient_503_is_retried_until_the_node_recovers() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ledgers"))
        .respond_with(ResponseTemplate::new(503).set_body_string("busy"))
        .up_to_n_times(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/ledgers"))
        .respond_with(ResponseTemplate::new(200).set_body_json(ledger_page()))
        .mount(&server)
        .await;

    let client = StellarRpcClient::new(config_for(&server, Duration::from_millis(500))).unwrap();
    let ledger = client.get_latest_ledger().await.unwrap();

    assert_eq!(ledger.sequence, 42);
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn missing_account_fails_fast_without_retrying() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/accounts/GMISSING"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .mount(&server)
        .await;

    let client = StellarRpcClient::new(config_for(&server, Duration::from_millis(500))).unwrap();
    let err = client.get_account("GMISSING").await.unwrap_err();

    assert!(matches!(err, RpcError::Http { status: 404, .. }), "got {err:?}");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn slow_node_hits_request_timeout_and_retries_are_exhausted() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ledgers"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(ledger_page())
                .set_delay(Duration::from_millis(300)),
        )
        .mount(&server)
        .await;

    let client = StellarRpcClient::new(config_for(&server, Duration::from_millis(50))).unwrap();
    let err = client.get_latest_ledger().await.unwrap_err();

    match err {
        RpcError::RetriesExhausted { attempts, .. } => assert_eq!(attempts, 3),
        other => panic!("expected RetriesExhausted, got {other:?}"),
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn health_check_sends_get_health_over_json_rpc() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/"))
        .and(body_partial_json(json!({ "jsonrpc": "2.0", "method": "getHealth" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": { "status": "healthy" }
        })))
        .mount(&server)
        .await;

    let client = StellarRpcClient::new(config_for(&server, Duration::from_millis(500))).unwrap();
    client.health_check().await.unwrap();
}

#[tokio::test]
async fn client_exposes_the_configuration_it_was_built_with() {
    let server = MockServer::start().await;
    let config = config_for(&server, Duration::from_millis(500));
    let expected_horizon = config.horizon_url.clone();
    let client = StellarRpcClient::new(config).unwrap();

    assert_eq!(client.horizon_url(), expected_horizon);
    assert_eq!(client.contract_id(), "CCONTRACT");
    assert_eq!(client.network_passphrase(), "Test SDF Network ; September 2015");
}
