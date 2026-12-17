//! Observable search behavior to preserve behind SearchService (#1867).

use scavenger_backend::search::{build_search_query, format_search_response};
use serde_json::json;

#[test]
fn request_translation_preserves_pagination_and_discards_invalid_filters() {
    let body = build_search_query(
        "recycled glass",
        25,
        10,
        &["title".to_string(), "description".to_string()],
        &[
            "status:active".to_string(),
            "unknown:ignored".to_string(),
            "broken-filter".to_string(),
        ],
    );

    assert_eq!(body["from"], 25);
    assert_eq!(body["size"], 10);
    let clauses = body["query"]["bool"]["must"].as_array().unwrap();
    assert_eq!(clauses.len(), 2);
    assert_eq!(clauses[0]["multi_match"]["query"], "recycled glass");
    assert_eq!(clauses[1], json!({ "term": { "status": "active" } }));
}

#[test]
fn response_translation_preserves_hits_facets_and_elapsed_time() {
    let raw = json!({
        "hits": {
            "total": { "value": 1 },
            "hits": [{
                "_id": "item-1",
                "_score": 2.0,
                "_source": { "title": "Glass" },
                "highlight": { "title": ["<em>Glass</em>"] }
            }]
        },
        "aggregations": { "status": { "buckets": [] } }
    });

    let result = format_search_response(&raw, 17);
    assert_eq!(result.total, 1);
    assert_eq!(result.took_ms, 17);
    assert_eq!(result.hits[0]["title"], "Glass");
    assert_eq!(result.hits[0]["_id"], "item-1");
    assert_eq!(result.hits[0]["_highlight"]["title"][0], "<em>Glass</em>");
    assert!(result.facets.unwrap().get("status").is_some());
}
