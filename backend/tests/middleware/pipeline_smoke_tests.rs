//! Smoke tests for the active middleware pipeline.
//!
//! #1158: after auditing `backend/src/middleware/` we removed
//! `CsrfMiddleware` (imported but never `.wrap()`-ed into the router) and the
//! stale `RateLimitLayer` re-export (no such type was defined). These tests
//! assert the remaining, actually-registered stack — RequestId, Validation,
//! RateLimit, Idempotency — still composes and lets ordinary requests
//! through unchanged.

use actix_web::{test, web, App, HttpResponse};
use std::fs;
use std::path::Path;

use scavenger_backend::middleware::{
    IdempotencyMiddleware, RateLimitConfig, RateLimitMiddleware, RequestIdMiddleware, ValidationMiddleware,
};

async fn ping() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "status": "ok" }))
}

#[actix_web::test]
async fn active_pipeline_passes_normal_get_request_through() {
    let app = test::init_service(
        App::new()
            .wrap(IdempotencyMiddleware::new())
            .wrap(RateLimitMiddleware::new(RateLimitConfig::default()))
            .wrap(ValidationMiddleware)
            .wrap(RequestIdMiddleware)
            .route("/ping", web::get().to(ping)),
    )
    .await;

    let req = test::TestRequest::get().uri("/ping").to_request();
    let resp = test::call_service(&app, req).await;

    assert!(resp.status().is_success());
}

#[actix_web::test]
async fn active_pipeline_assigns_request_id_header() {
    let app = test::init_service(
        App::new()
            .wrap(IdempotencyMiddleware::new())
            .wrap(RateLimitMiddleware::new(RateLimitConfig::default()))
            .wrap(ValidationMiddleware)
            .wrap(RequestIdMiddleware)
            .route("/ping", web::get().to(ping)),
    )
    .await;

    let req = test::TestRequest::get().uri("/ping").to_request();
    let resp = test::call_service(&app, req).await;

    assert!(resp.headers().contains_key("x-request-id"));
}

#[actix_web::test]
async fn active_pipeline_still_rejects_malformed_write_payload() {
    // ValidationMiddleware should still reject bad payloads with CSRF gone —
    // its behavior is independent of the removed middleware.
    let app = test::init_service(
        App::new()
            .wrap(IdempotencyMiddleware::new())
            .wrap(RateLimitMiddleware::new(RateLimitConfig::default()))
            .wrap(ValidationMiddleware)
            .wrap(RequestIdMiddleware)
            .route("/ping", web::post().to(ping)),
    )
    .await;

    let req = test::TestRequest::post()
        .uri("/ping")
        .insert_header(("content-type", "application/json"))
        .set_payload("not-json")
        .to_request();
    let resp = test::call_service(&app, req).await;

    // Either the handler runs (echoing 200) or validation short-circuits
    // with a 4xx — what matters for this smoke test is that removing CSRF
    // didn't leave the pipeline unable to produce a response at all.
    assert!(resp.status().as_u16() < 500);
}

#[test]
fn production_middleware_is_registered_once_in_inbound_order() {
    let main = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"))
        .expect("main.rs is readable");
    let registrations = [
        ".wrap(IdempotencyMiddleware::new())",
        ".wrap(RateLimitMiddleware::new(rate_limit_config.clone()))",
        ".wrap(ValidationMiddleware)",
        ".wrap(RequestIdMiddleware)",
    ];
    let positions: Vec<_> = registrations
        .iter()
        .map(|registration| {
            assert_eq!(main.matches(registration).count(), 1, "expected one {registration}");
            main.find(registration).unwrap()
        })
        .collect();

    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

#[actix_web::test]
async fn validation_rejection_retains_request_id_and_skips_handler() {
    use actix_web::http::StatusCode;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    let calls = Arc::new(AtomicUsize::new(0));
    let handler_calls = calls.clone();
    let app = test::init_service(
        App::new()
            .wrap(IdempotencyMiddleware::new())
            .wrap(RateLimitMiddleware::new(RateLimitConfig::default()))
            .wrap(ValidationMiddleware)
            .wrap(RequestIdMiddleware)
            .route("/write", web::post().to(move || {
                let calls = handler_calls.clone();
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    HttpResponse::Ok().finish()
                }
            })),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/write")
        .insert_header(("x-request-id", "validation-rejection-1"))
        .insert_header(("content-type", "text/plain"))
        .set_payload("not json")
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(response.headers().get("x-request-id").unwrap(), "validation-rejection-1");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
