use std::sync::Arc;

use scavenger_backend::services::verification::{
    DefaultVerificationService, InMemoryVerificationRepository, VerificationRepository, VerificationService,
};

#[tokio::test]
async fn saving_a_snapshot_replaces_only_the_matching_participant() {
    let repo: Arc<dyn VerificationRepository> = Arc::new(InMemoryVerificationRepository::new());
    let service = DefaultVerificationService::with_repository(repo.clone());
    assert!(repo.get("alice").await.unwrap().is_none());
    service.start_verification("alice".into()).await.unwrap();
    service.start_verification("bob".into()).await.unwrap();

    let mut snapshot = repo.get("alice").await.unwrap().unwrap();
    snapshot.notes = Some("needs review".into());
    assert!(repo.get("alice").await.unwrap().unwrap().notes.is_none());
    repo.save(snapshot).await.unwrap();

    assert_eq!(repo.list().await.unwrap().len(), 2);
    let alice = repo.get("alice").await.unwrap().unwrap();
    assert_eq!(alice.notes.as_deref(), Some("needs review"));
    assert!(repo.get("bob").await.unwrap().unwrap().notes.is_none());
}

#[tokio::test]
async fn document_updates_are_scoped_to_the_owner_and_never_insert_unknown_ids() {
    let repo: Arc<dyn VerificationRepository> = Arc::new(InMemoryVerificationRepository::new());
    let service = DefaultVerificationService::with_repository(repo.clone());
    for id in ["alice", "bob"] {
        service.start_verification(id.into()).await.unwrap();
        service
            .submit_document(id.into(), "passport".into(), format!("https://example.org/{id}"))
            .await
            .unwrap();
    }

    let alice = repo.get("alice").await.unwrap().unwrap();
    let mut doc = repo.find_document(&alice.documents[0].id).await.unwrap().unwrap();
    doc.verified = true;
    repo.update_document(doc.clone()).await.unwrap();

    doc.id = "unknown".into();
    assert!(repo.update_document(doc).await.is_err());
    assert!(repo.find_document("unknown").await.unwrap().is_none());
    let updated = repo.get("alice").await.unwrap().unwrap();
    assert_eq!(updated.documents.len(), 1);
    assert!(updated.documents[0].verified);
    assert!(!repo.get("bob").await.unwrap().unwrap().documents[0].verified);
}
