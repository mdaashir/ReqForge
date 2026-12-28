use crate::request::{Auth, KeyValue, Request};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A single item inside a collection: either a folder or a request.
///
/// The `Request` variant is intentionally large because it carries every
/// detail needed to fire an HTTP request without further lookups. The
/// size mismatch with `Folder` is a deliberate API tradeoff — serialising
/// entire requests inline keeps the collection model self-contained.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum CollectionItem {
    Folder {
        id: String,
        name: String,
        description: Option<String>,
        #[serde(default)]
        children: Vec<CollectionItem>,
        #[serde(default)]
        auth: Option<Auth>,
    },
    Request {
        // Identity lives on the request; the item serialises as the request
        // fields plus the `type: request` tag. Declaring `id`/`name` here as
        // well produced duplicate YAML keys that could not be read back.
        #[serde(flatten)]
        request: Request,
    },
}

impl CollectionItem {
    pub fn id(&self) -> &str {
        match self {
            CollectionItem::Folder { id, .. } => id,
            CollectionItem::Request { request } => &request.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            CollectionItem::Folder { name, .. } => name,
            CollectionItem::Request { request } => &request.name,
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self, CollectionItem::Folder { .. })
    }

    pub fn is_request(&self) -> bool {
        matches!(self, CollectionItem::Request { .. })
    }
}

/// A ReqForge collection: a named tree of requests/folders
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub auth: Option<Auth>,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub variables: Vec<KeyValue>,
    #[serde(default)]
    pub items: Vec<CollectionItem>,
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
    #[serde(default = "Utc::now")]
    pub updated_at: DateTime<Utc>,
}

impl Collection {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            description: None,
            auth: None,
            headers: Vec::new(),
            variables: Vec::new(),
            items: Vec::new(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    /// Recursively count requests in this collection
    pub fn request_count(&self) -> usize {
        fn count(items: &[CollectionItem]) -> usize {
            items
                .iter()
                .map(|item| match item {
                    CollectionItem::Request { .. } => 1,
                    CollectionItem::Folder { children, .. } => count(children),
                })
                .sum()
        }
        count(&self.items)
    }

    /// Find a request by id (recursive)
    pub fn find_request(&self, id: &str) -> Option<&Request> {
        fn find<'a>(items: &'a [CollectionItem], id: &str) -> Option<&'a Request> {
            for item in items {
                match item {
                    CollectionItem::Request { request } => {
                        if request.id == id {
                            return Some(request);
                        }
                    }
                    CollectionItem::Folder { children, .. } => {
                        if let Some(found) = find(children, id) {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        find(&self.items, id)
    }

    /// Find a request by id (recursive, mutable)
    pub fn find_request_mut(&mut self, id: &str) -> Option<&mut Request> {
        fn find<'a>(items: &'a mut [CollectionItem], id: &str) -> Option<&'a mut Request> {
            for item in items {
                match item {
                    CollectionItem::Request { request } => {
                        if request.id == id {
                            return Some(request);
                        }
                    }
                    CollectionItem::Folder { children, .. } => {
                        if let Some(found) = find(children, id) {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        find(&mut self.items, id)
    }
}

/// A map of collection id -> collection (for in-memory workspace state)
pub type CollectionMap = BTreeMap<String, Collection>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::HttpMethod;

    #[test]
    fn test_new_collection() {
        let col = Collection::new("Test API");
        assert_eq!(col.name, "Test API");
        assert_eq!(col.request_count(), 0);
    }

    fn request_item(id: &str, name: &str, url: &str) -> CollectionItem {
        let mut request = Request::new(HttpMethod::Get, url);
        request.id = id.to_string();
        request.name = name.to_string();
        CollectionItem::Request { request }
    }

    #[test]
    fn test_request_count_with_folders() {
        let mut col = Collection::new("Test");
        col.items.push(CollectionItem::Folder {
            id: "f1".to_string(),
            name: "Folder 1".to_string(),
            description: None,
            children: vec![
                request_item("r1", "Get Users", "https://api.example.com/users"),
                request_item("r2", "Get Posts", "https://api.example.com/posts"),
            ],
            auth: None,
        });
        col.items.push(request_item(
            "r3",
            "Get Comments",
            "https://api.example.com/comments",
        ));

        assert_eq!(col.request_count(), 3);
    }

    #[test]
    fn test_find_request() {
        let mut col = Collection::new("Test");
        col.items.push(request_item(
            "abc",
            "Get Users",
            "https://api.example.com/users",
        ));

        let found = col.find_request("abc");
        assert!(found.is_some());
        assert_eq!(found.unwrap().url, "https://api.example.com/users");
    }

    #[test]
    fn test_request_item_round_trips_through_yaml_without_duplicate_keys() {
        let mut col = Collection::new("Round trip");
        col.items.push(request_item(
            "abc",
            "Get Users",
            "https://api.example.com/users",
        ));

        let yaml = serde_yaml::to_string(&col).expect("serialize collection");
        let round_tripped: Collection =
            serde_yaml::from_str(&yaml).expect("deserialize collection");

        assert_eq!(round_tripped.items.len(), 1);
        assert_eq!(round_tripped.items[0].id(), "abc");
        assert_eq!(round_tripped.items[0].name(), "Get Users");
        assert!(round_tripped.find_request("abc").is_some());
    }
}
