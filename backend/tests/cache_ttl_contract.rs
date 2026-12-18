//! TTL behavior shared by the local and distributed cache APIs (#1862).

use scavenger_backend::cache::{Cache, DistributedCache};
use std::time::Duration;

#[test]
fn local_cache_respects_default_and_explicit_ttl() {
    let cache = Cache::new(60);
    cache.set("default".into(), b"value".to_vec());
    cache.set_with_ttl("expired".into(), b"old".to_vec(), Duration::ZERO);
    assert_eq!(cache.get("default"), Some(b"value".to_vec()));
    assert_eq!(cache.get("expired"), None);

    cache.set_with_ttl("expired".into(), b"new".to_vec(), Duration::from_secs(60));
    assert_eq!(cache.clone().get("expired"), Some(b"new".to_vec()));
}

#[test]
fn distributed_cache_respects_the_same_ttl_contract_without_redis() {
    let cache = DistributedCache::new(60, None);
    cache.set("default".into(), b"value".to_vec());
    cache.set_with_ttl("expired".into(), b"old".to_vec(), Duration::ZERO);
    assert_eq!(cache.get("default"), Some(b"value".to_vec()));
    assert_eq!(cache.get("expired"), None);

    cache.set_with_ttl("expired".into(), b"new".to_vec(), Duration::from_secs(60));
    assert_eq!(cache.clone().get("expired"), Some(b"new".to_vec()));
}

#[test]
fn replacing_a_value_restarts_its_ttl_in_both_cache_implementations() {
    let local = Cache::new(0);
    let distributed = DistributedCache::new(0, None);
    local.set("key".into(), b"expired".to_vec());
    distributed.set("key".into(), b"expired".to_vec());
    assert_eq!(local.get("key"), None);
    assert_eq!(distributed.get("key"), None);

    local.set_with_ttl("key".into(), b"fresh".to_vec(), Duration::from_secs(60));
    distributed.set_with_ttl("key".into(), b"fresh".to_vec(), Duration::from_secs(60));
    assert_eq!(local.get("key"), Some(b"fresh".to_vec()));
    assert_eq!(distributed.get("key"), Some(b"fresh".to_vec()));
}
