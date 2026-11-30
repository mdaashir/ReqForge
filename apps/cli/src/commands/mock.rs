//! `reqforge mock` — start a local mock server from a collection.
//!
//! Serves mock responses from collection rules on a local port.

use anyhow::Result;
use reqforge_core::collection::{Collection, CollectionItem, CollectionStorage};
use reqforge_core::mock::{MockRule, MockServer};
use reqforge_core::request::Request as CoreRequest;
use std::collections::HashMap;
use std::path::Path;

/// Extract the path portion of a URL string.
pub fn extract_path(url: &str) -> String {
    let url = url.trim();
    if url.starts_with('/') {
        return url.to_string();
    }
    if let Some(pos) = url.find("://") {
        let after_scheme = &url[pos + 3..];
        if let Some(slash_pos) = after_scheme.find('/') {
            return after_scheme[slash_pos..].to_string();
        }
    } else if let Some(slash_pos) = url.find('/') {
        return url[slash_pos..].to_string();
    }
    format!("/{url}")
}

/// Convert a single collection request into a `MockRule`.
pub fn rule_from_request(collection_name: &str, req_name: &str, req: &CoreRequest) -> MockRule {
    let path = extract_path(&req.url);

    let mut headers = HashMap::new();
    for h in &req.headers {
        if h.enabled {
            headers.insert(h.key.clone(), h.value.clone());
        }
    }

    let body = if !req.body.content.is_empty() {
        req.body.content.clone()
    } else {
        format!("{{\"message\":\"Mock response for {req_name}\"}}")
    };

    MockRule {
        id: req.id.clone(),
        name: format!("{collection_name} - {req_name}"),
        method: req.method.to_string(),
        url_pattern: if path.is_empty() { "*".into() } else { path },
        status: 200,
        headers,
        body,
        delay_ms: 0,
        enabled: true,
    }
}

/// Flatten all requests in a collection into `MockRule` items.
pub fn rules_from_collection(collection: &Collection) -> Vec<MockRule> {
    fn walk(collection_name: &str, items: &[CollectionItem], out: &mut Vec<MockRule>) {
        for item in items {
            match item {
                CollectionItem::Request { name, request, .. } => {
                    if !request.url.trim().is_empty() {
                        out.push(rule_from_request(collection_name, name, request));
                    }
                }
                CollectionItem::Folder { children, .. } => {
                    walk(collection_name, children, out);
                }
            }
        }
    }

    let mut rules = Vec::new();
    walk(&collection.name, &collection.items, &mut rules);
    rules
}

pub async fn execute(workspace: &str, port: Option<u16>) -> Result<()> {
    let mut server = MockServer::new();
    let workspace_path = Path::new(workspace);

    // Load mock rules from workspace collections if available
    let storage = CollectionStorage::new(workspace_path);
    if let Ok(collections) = storage.list_all().await {
        let mut total_rules = 0;
        for col in &collections {
            let rules = rules_from_collection(col);
            for rule in rules {
                total_rules += 1;
                server.set_rule(rule).await;
            }
        }
        if total_rules > 0 {
            println!(
                "Loaded {} mock rule(s) from {} collection(s)",
                total_rules,
                collections.len()
            );
        }
    }

    let bind_port = port.unwrap_or(0);
    let addr = server.start_on_port(bind_port).await?;
    println!("Mock server started: http://localhost:{}/", addr.port());
    println!("Press Ctrl+C to stop...");

    tokio::signal::ctrl_c().await?;
    server.stop();
    println!("Mock server stopped.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqforge_core::request::HttpMethod;

    #[test]
    fn test_extract_path() {
        assert_eq!(extract_path("https://api.example.com/users"), "/users");
        assert_eq!(extract_path("http://localhost:8080/v1/data"), "/v1/data");
        assert_eq!(extract_path("/health"), "/health");
        assert_eq!(extract_path("status"), "/status");
    }

    #[test]
    fn test_rules_from_collection() {
        let mut col = Collection::new("Demo API");
        let req1 = CoreRequest::new(HttpMethod::Get, "https://api.example.com/users");
        let mut req2 = CoreRequest::new(HttpMethod::Post, "https://api.example.com/users");
        req2.body.content = "{\"created\": true}".into();

        col.items.push(CollectionItem::Request {
            id: "req-1".into(),
            name: "Get Users".into(),
            request: req1,
        });

        col.items.push(CollectionItem::Folder {
            id: "folder-1".into(),
            name: "Nested".into(),
            description: None,
            children: vec![CollectionItem::Request {
                id: "req-2".into(),
                name: "Create User".into(),
                request: req2,
            }],
            auth: None,
        });

        let rules = rules_from_collection(&col);
        assert_eq!(rules.len(), 2);

        assert_eq!(rules[0].name, "Demo API - Get Users");
        assert_eq!(rules[0].method, "GET");
        assert_eq!(rules[0].url_pattern, "/users");

        assert_eq!(rules[1].name, "Demo API - Create User");
        assert_eq!(rules[1].method, "POST");
        assert_eq!(rules[1].body, "{\"created\": true}");
    }
}
