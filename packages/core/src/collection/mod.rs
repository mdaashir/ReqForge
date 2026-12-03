//! Collection types and storage
//!
//! Collections group related requests into a folder tree. They are persisted
//! to disk as YAML files for Git-friendly versioning.

mod model;
mod runner;
mod storage;

use crate::request::Request;

pub use model::{Collection, CollectionItem, CollectionMap};
pub use runner::{CollectionRunResult, CollectionRunSummary, CollectionRunner, RunMode};
pub use storage::CollectionStorage;

/// Clone a request and apply collection auth and enabled headers as defaults.
///
/// Request-level auth and same-name headers take precedence over collection values.
pub fn apply_request_defaults(collection: &Collection, request: &Request) -> Request {
    let mut request = request.clone();
    request.auth = request.auth.or_else(|| collection.auth.clone());

    for header in collection.headers.iter().filter(|header| header.enabled) {
        let is_overridden = request
            .headers
            .iter()
            .any(|request_header| request_header.key.eq_ignore_ascii_case(&header.key));
        if !is_overridden {
            request.headers.push(header.clone());
        }
    }

    request
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{Auth, AuthType, HttpMethod, KeyValue};
    use std::collections::HashMap;

    fn header(key: &str, value: &str, enabled: bool) -> KeyValue {
        KeyValue {
            key: key.to_string(),
            value: value.to_string(),
            enabled,
            description: None,
        }
    }

    #[test]
    fn request_defaults_preserve_request_auth_and_headers() {
        let mut collection = Collection::new("defaults");
        collection.auth = Some(Auth {
            auth_type: AuthType::Bearer,
            config: HashMap::from([("token".to_string(), "collection".to_string())]),
        });
        collection.headers = vec![
            header("X-Shared", "collection", true),
            header("X-Disabled", "ignored", false),
        ];

        let mut request = Request::new(HttpMethod::Get, "http://localhost/");
        request.auth = Some(Auth {
            auth_type: AuthType::Basic,
            config: HashMap::from([("username".to_string(), "user".to_string())]),
        });
        request.headers = vec![header("x-shared", "request", true)];

        let effective = apply_request_defaults(&collection, &request);

        assert_eq!(effective.auth.unwrap().auth_type, AuthType::Basic);
        assert_eq!(effective.headers.len(), 1);
        assert_eq!(effective.headers[0].key, "x-shared");
        assert_eq!(effective.headers[0].value, "request");
        assert!(request
            .headers
            .iter()
            .all(|header| header.key != "X-Disabled"));
    }

    #[test]
    fn request_defaults_inherit_collection_auth_and_enabled_headers() {
        let mut collection = Collection::new("defaults");
        collection.auth = Some(Auth {
            auth_type: AuthType::Bearer,
            config: HashMap::from([("token".to_string(), "collection".to_string())]),
        });
        collection.headers = vec![
            header("X-Shared", "shared", true),
            header("X-Disabled", "ignored", false),
        ];
        let request = Request::new(HttpMethod::Get, "http://localhost/");

        let effective = apply_request_defaults(&collection, &request);

        assert_eq!(effective.auth.unwrap().auth_type, AuthType::Bearer);
        assert_eq!(effective.headers.len(), 1);
        assert_eq!(effective.headers[0].key, "X-Shared");
        assert_eq!(effective.headers[0].value, "shared");
        assert!(request.headers.is_empty());
    }
}
