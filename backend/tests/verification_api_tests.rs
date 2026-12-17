//! Comprehensive integration tests for the verification API module
//! Tests for verification request/response contracts and API handlers

use scavenger_backend::validation::{validate_doc_type, validate_required, validate_url};

#[test]
fn test_validate_required_with_empty_string() {
    let result = validate_required("", "test_field");
    assert!(result.is_some());
    assert_eq!(result.unwrap().field, "test_field");
}

#[test]
fn test_validate_required_with_whitespace_only() {
    let result = validate_required("   ", "test_field");
    assert!(result.is_some());
}

#[test]
fn test_validate_required_with_valid_string() {
    let result = validate_required("valid_value", "test_field");
    assert!(result.is_none());
}

#[test]
fn test_validate_doc_type_valid_passport() {
    let result = validate_doc_type("passport");
    assert!(result.is_none());
}

#[test]
fn test_validate_doc_type_valid_national_id() {
    let result = validate_doc_type("national_id");
    assert!(result.is_none());
}

#[test]
fn test_validate_doc_type_valid_driver_license() {
    let result = validate_doc_type("driver_license");
    assert!(result.is_none());
}

#[test]
fn test_validate_doc_type_empty_string() {
    let result = validate_doc_type("");
    assert!(result.is_some());
}

#[test]
fn test_validate_doc_type_exceeds_max_length() {
    let long_doc_type = "a".repeat(65);
    let result = validate_doc_type(&long_doc_type);
    assert!(result.is_some());
}

#[test]
fn test_validate_doc_type_at_max_length() {
    let doc_type = "a".repeat(64);
    let result = validate_doc_type(&doc_type);
    assert!(result.is_none());
}

#[test]
fn test_validate_url_https_valid() {
    let result = validate_url("https://example.com/document.pdf", "url");
    assert!(result.is_none());
}

#[test]
fn test_validate_url_http_valid() {
    let result = validate_url("http://example.com/document.pdf", "url");
    assert!(result.is_none());
}

#[test]
fn test_validate_url_https_with_query_params() {
    let result = validate_url("https://example.com/doc?v=1&token=abc", "url");
    assert!(result.is_none());
}

#[test]
fn test_validate_url_empty_string() {
    let result = validate_url("", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_no_scheme() {
    let result = validate_url("example.com/document.pdf", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_invalid_scheme_ftp() {
    let result = validate_url("ftp://example.com/document.pdf", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_invalid_scheme_file() {
    let result = validate_url("file:///path/to/document.pdf", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_whitespace_only() {
    let result = validate_url("   ", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_malformed_https() {
    let result = validate_url("https://", "url");
    assert!(result.is_some());
}

#[test]
fn test_validate_url_with_special_characters_in_path() {
    let result = validate_url("https://example.com/doc%20name.pdf", "url");
    assert!(result.is_none());
}

#[test]
fn test_validate_url_with_port() {
    let result = validate_url("https://example.com:8080/document.pdf", "url");
    assert!(result.is_none());
}

#[test]
fn test_validate_url_with_subdomain() {
    let result = validate_url("https://cdn.example.com/documents/doc.pdf", "url");
    assert!(result.is_none());
}

mod handler_contracts {
    use std::sync::Arc;

    use actix_web::{body::to_bytes, http::StatusCode, web, HttpResponse};
    use scavenger_backend::{
        api::verification::{
            approve_participant, reject_participant, retry_verification, submit_document, ApprovalRequest,
            DocumentUploadRequest, RejectionRequest,
        },
        services::{verification::MAX_VERIFICATION_RETRIES, DefaultVerificationService, VerificationService},
    };
    use serde_json::{json, Value};

    use super::{validate_doc_type, validate_required, validate_url};

    async fn response_json(response: HttpResponse) -> Value {
        serde_json::from_slice(&to_bytes(response.into_body()).await.unwrap()).unwrap()
    }

    #[actix_web::test]
    async fn retry_handler_respects_attempts_already_used_through_the_service() {
        let service: Arc<dyn VerificationService> = Arc::new(DefaultVerificationService::new());
        service.start_verification("alice".into()).await.unwrap();
        for _ in 1..MAX_VERIFICATION_RETRIES {
            service.retry_verification("alice".into()).await.unwrap();
        }

        let data = web::Data::new(service.clone());
        let last = retry_verification(web::Path::from(" alice ".to_owned()), data.clone()).await;
        assert_eq!(last.status(), StatusCode::OK);
        let body = response_json(last).await;
        assert_eq!(body["success"], true);
        assert_eq!(body["data"]["participant_id"], "alice");
        assert_eq!(body["data"]["retry_count"], MAX_VERIFICATION_RETRIES);

        let before = service.get_verification_status("alice".into()).await.unwrap();
        let error = service.retry_verification("alice".into()).await.unwrap_err();
        let denied = retry_verification(web::Path::from("alice".to_owned()), data).await;
        assert_eq!(denied.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response_json(denied).await,
            json!({"success": false, "data": null, "error": error})
        );
        let after = service.get_verification_status("alice".into()).await.unwrap();
        assert_eq!(after.retry_count, MAX_VERIFICATION_RETRIES);
        assert_eq!(after.last_retry_at, before.last_retry_at);
    }
    #[actix_web::test]
    async fn approval_and_rejection_report_the_same_required_fields() {
        let service: Arc<dyn VerificationService> = Arc::new(DefaultVerificationService::new());
        let data = web::Data::new(service);
        let approval = web::Json(ApprovalRequest {
            participant_id: "  ".into(),
            reviewer_id: "\t".into(),
        });
        let rejection = web::Json(RejectionRequest {
            participant_id: approval.participant_id.clone(),
            reviewer_id: approval.reviewer_id.clone(),
            reason: "missing ID".into(),
        });
        let expected = json!([
            validate_required("", "participant_id").unwrap(),
            validate_required("", "reviewer_id").unwrap(),
        ]);

        for response in [
            approve_participant(approval, data.clone()).await,
            reject_participant(rejection, data).await,
        ] {
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(response_json(response).await["error"]["fields"], expected);
        }
    }

    #[actix_web::test]
    async fn document_upload_returns_all_shared_validation_errors_after_sanitization() {
        let service: Arc<dyn VerificationService> = Arc::new(DefaultVerificationService::new());
        let request = web::Json(DocumentUploadRequest {
            participant_id: " \0 ".into(),
            doc_type: "\t".into(),
            url: " ftp://example.org/id ".into(),
        });
        let response = submit_document(request, web::Data::new(service)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            response_json(response).await["error"]["fields"],
            json!([
                validate_required("", "participant_id").unwrap(),
                validate_doc_type("").unwrap(),
                validate_url("ftp://example.org/id", "url").unwrap(),
            ])
        );
    }
}
